package web

import (
	"bufio"
	"context"
	"crypto/sha256"
	"crypto/tls"
	"crypto/x509"
	"encoding/base64"
	"encoding/hex"
	"encoding/json"
	"fmt"
	"net/http"
	"net/http/httptest"
	"net/url"
	"os"
	"os/exec"
	"path/filepath"
	"runtime"
	"strings"
	"sync"
	"testing"
	"time"

	"github.com/ropepop/ops/workloads/ticket-remote/internal/config"
)

// This is the existing TLS/durable-claim primary, moved to the current Go owner.
func TestMonitoringTLSClaimsAndShutdown(t *testing.T) {
	binary := filepath.Join(t.TempDir(), "synthetic-crypto")
	build := exec.Command(filepath.Join(runtime.GOROOT(), "bin", "go"), "build", "-mod=readonly", "-p=1", "-buildvcs=false", "-trimpath", "-o", binary, "./proof/auth-compat")
	build.Dir = "../.."
	if output, err := build.CombinedOutput(); err != nil {
		t.Fatalf("current synthetic helper: %v\n%s", err, output)
	}
	probe := exec.Command(binary)
	stdin, err := probe.StdinPipe()
	if err != nil {
		t.Fatal(err)
	}
	stdout, err := probe.StdoutPipe()
	if err != nil {
		t.Fatal(err)
	}
	if err = probe.Start(); err != nil {
		t.Fatal(err)
	}
	reader := bufio.NewReader(stdout)
	t.Cleanup(func() {
		_ = stdin.Close()
		if err := probe.Wait(); err != nil {
			t.Error(err)
		}
	})
	ask := func(value any) map[string]any {
		raw, _ := json.Marshal(value)
		if _, err := stdin.Write(append(raw, '\n')); err != nil {
			t.Fatal(err)
		}
		line, err := reader.ReadBytes('\n')
		if err != nil {
			t.Fatal(err)
		}
		v, err := decodeJSON(line)
		if err != nil {
			t.Fatal(err)
		}
		out := object(v)
		if out["error"] != nil {
			t.Fatal(out)
		}
		return object(out["value"])
	}
	keys := ask(map[string]any{"command": "push_fixture"})
	provider := exec.Command(binary, "push-provider")
	output, err := provider.StdoutPipe()
	if err != nil {
		t.Fatal(err)
	}
	if err = provider.Start(); err != nil {
		t.Fatal(err)
	}
	messages := make(chan map[string]any, 32)
	readerDone := make(chan struct{})
	go func() {
		defer close(readerDone)
		scanner := bufio.NewScanner(output)
		scanner.Buffer(make([]byte, 4096), 1<<20)
		for scanner.Scan() {
			value, err := decodeJSON(scanner.Bytes())
			if err == nil {
				messages <- object(value)
			}
		}
	}()
	t.Cleanup(func() { _ = provider.Process.Kill(); _ = provider.Wait(); <-readerDone })
	message := func() map[string]any {
		select {
		case value := <-messages:
			return value
		case <-time.After(5 * time.Second):
			t.Fatal("synthetic provider did not reply")
			return nil
		}
	}
	noMessage := func() {
		select {
		case value := <-messages:
			t.Fatalf("unexpected provider call: %v", value["path"])
		default:
		}
	}
	info := message()
	der, err := base64.RawURLEncoding.DecodeString(text(info, "certificate"))
	if err != nil {
		t.Fatal(err)
	}
	certificate, err := x509.ParseCertificate(der)
	if err != nil {
		t.Fatal(err)
	}
	roots := x509.NewCertPool()
	roots.AddCert(certificate)
	proxy, err := url.Parse(text(info, "proxy"))
	if err != nil {
		t.Fatal(err)
	}
	client := &http.Client{Transport: &http.Transport{Proxy: http.ProxyURL(proxy), TLSClientConfig: &tls.Config{RootCAs: roots}}, Timeout: 2 * time.Second, CheckRedirect: func(*http.Request, []*http.Request) error { return http.ErrUseLastResponse }}
	t.Cleanup(client.CloseIdleConnections)
	row := map[string]any{"id": "delivery", "subscriptionId": "subscription", "incidentId": "private-incident", "kind": "problem", "reason": "login", "endpoint": "https://web.push.apple.com/201", "p256dh": keys["p256dh"], "auth": keys["auth"], "attempts": 0, "nextAttemptAtMs": 0}
	var mutex sync.Mutex
	var calls []struct {
		path  string
		value map[string]any
	}
	var claim map[string]any
	revoked, finishFail := false, false
	events := make(chan struct{}, 1)
	side := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		var input map[string]any
		if r.Method == http.MethodPost {
			_ = json.NewDecoder(r.Body).Decode(&input)
		}
		mutex.Lock()
		calls = append(calls, struct {
			path  string
			value map[string]any
		}{r.URL.Path, input})
		status, value := 200, any(map[string]any{})
		switch r.URL.Path {
		case "/internal/v1/push-deliveries":
			value = map[string]any{"deliveries": []any{row}}
		case "/internal/v1/reducers/claim-push-delivery":
			claim = input
		case "/internal/v1/push-delivery":
			if !revoked && r.URL.Query().Get("claimId") == text(claim, "claimId") {
				value = map[string]any{"delivery": row}
			}
		case "/internal/v1/reducers/finish-push-delivery":
			if finishFail {
				status, value = 503, map[string]any{"error": "synthetic uncertain receipt"}
			}
		case "/internal/v1/monitoring/events":
			select {
			case events <- struct{}{}:
			default:
			}
			mutex.Unlock()
			w.Header().Set("Content-Type", "text/event-stream")
			w.WriteHeader(200)
			w.(http.Flusher).Flush()
			<-r.Context().Done()
			return
		}
		mutex.Unlock()
		w.WriteHeader(status)
		_ = json.NewEncoder(w).Encode(value)
	}))
	defer side.Close()
	directory := t.TempDir()
	token := filepath.Join(directory, "token")
	if err = os.WriteFile(token, []byte("synthetic-monitoring-sidecar-token-32-bytes"), 0600); err != nil {
		t.Fatal(err)
	}
	keyfile := filepath.Join(directory, "push.json")
	raw, _ := json.Marshal(map[string]any{"publicKey": keys["publicKey"], "privateKey": keys["privateKey"]})
	if err = os.WriteFile(keyfile, raw, 0600); err != nil {
		t.Fatal(err)
	}
	app, err := New(config.Config{TicketID: "monitoring-fixture", PublicBaseURL: "https://ticket.example.test", State: config.StateConfig{SpacetimeClientURL: side.URL, SpacetimeSidecarWriteTokenFile: token, HTTPTimeout: 2 * time.Second}, WebPushKeyFile: keyfile})
	if err != nil {
		t.Fatal(err)
	}
	defer app.Close()
	app.push.client = client
	for _, test := range []struct {
		status  int
		outcome string
	}{{201, "sent"}, {204, "sent"}, {404, "invalid"}, {410, "invalid"}, {429, "retry"}, {503, "retry"}, {400, "failed"}, {302, "failed"}} {
		mutex.Lock()
		row["endpoint"] = fmt.Sprintf("https://web.push.apple.com/%d", test.status)
		calls = nil
		mutex.Unlock()
		if next := app.deliverPush(context.Background()); next != 30*time.Second {
			t.Fatal(next)
		}
		request := message()
		if request["path"] != fmt.Sprintf("/%d", test.status) {
			t.Fatal(request["path"])
		}
		headers := object(request["headers"])
		first := func(name string) string { return array(headers[name])[0].(string) }
		if first("Content-Encoding") != "aes128gcm" || first("Ttl") != "300" || first("Urgency") != "normal" {
			t.Fatal(headers)
		}
		auth := strings.TrimPrefix(first("Authorization"), "vapid t=")
		auth, _, _ = strings.Cut(auth, ", k=")
		vapid := ask(map[string]any{"command": "push_verify", "token": auth, "claims": map[string]any{"public": keys["publicKey"]}})
		expiry, _ := intValue(vapid["exp"])
		if vapid["sub"] != "https://ticket.example.test" || vapid["aud"] != "https://web.push.apple.com" || expiry-time.Now().Unix()-43200 > 2 || expiry-time.Now().Unix()-43200 < -2 {
			t.Fatal(vapid)
		}
		plain := ask(map[string]any{"command": "push_decrypt", "token": request["body"], "claims": map[string]any{"private": keys["receiverPrivate"], "auth": keys["auth"]}})
		sum := sha256.Sum256([]byte("private-incident"))
		tag := "ticket-" + hex.EncodeToString(sum[:12])
		if plain["title"] != "Ticket" || plain["body"] != "Two checks in a row found the same ticket problem. Open Ticket to check it." || plain["tag"] != tag || first("Topic") != tag {
			t.Fatal(plain)
		}
		mutex.Lock()
		claimed, read, finished := -1, -1, -1
		for i, call := range calls {
			switch call.path {
			case "/internal/v1/reducers/claim-push-delivery":
				claimed = i
			case "/internal/v1/push-delivery":
				read = i
			case "/internal/v1/reducers/finish-push-delivery":
				finished = i
				if call.value["outcome"] != test.outcome {
					t.Error(call.value)
				}
			}
		}
		if claimed < 0 || read <= claimed || finished <= read || len(text(claim, "claimId")) != 32 {
			t.Error("claim/read/send/finish ordering changed")
		}
		mutex.Unlock()
	}
	for _, suppressed := range []struct{ kind, reason string }{
		{"recovery", "ticket_ready"}, {"problem", "capture_unavailable"}, {"problem", "observation_overdue"},
		{"problem", "busy"}, {"problem", "unknown"}, {"future_kind", "login"},
	} {
		mutex.Lock()
		row["kind"], row["reason"] = suppressed.kind, suppressed.reason
		row["endpoint"] = "https://web.push.apple.com/201"
		calls = nil
		mutex.Unlock()
		app.deliverPush(context.Background())
		noMessage()
		mutex.Lock()
		settled := false
		for _, call := range calls {
			if strings.HasSuffix(call.path, "/finish-push-delivery") && call.value["outcome"] == "failed" {
				settled = true
			}
		}
		mutex.Unlock()
		if !settled {
			t.Fatalf("legacy %s/%s was not suppressed after claim", suppressed.kind, suppressed.reason)
		}
	}
	mutex.Lock()
	row["kind"], row["reason"] = "problem", "login"
	mutex.Unlock()
	mutex.Lock()
	calls = nil
	revoked = true
	mutex.Unlock()
	if app.deliverPush(context.Background()) != 30*time.Second {
		t.Fatal("revoked claim wait changed")
	}
	noMessage()
	mutex.Lock()
	for _, call := range calls {
		if strings.HasSuffix(call.path, "/finish-push-delivery") {
			t.Error("revoked claim completed")
		}
	}
	revoked, finishFail = false, true
	calls = nil
	mutex.Unlock()
	app.deliverPush(context.Background())
	message()
	noMessage()
	mutex.Lock()
	count := 0
	for _, call := range calls {
		if strings.HasSuffix(call.path, "/claim-push-delivery") {
			count++
		}
	}
	if count != 1 {
		t.Error("uncertain finish retried delivery")
	}
	finishFail = false
	row["auth"] = "bad"
	calls = nil
	mutex.Unlock()
	app.deliverPush(context.Background())
	noMessage()
	mutex.Lock()
	found := false
	for _, call := range calls {
		if strings.HasSuffix(call.path, "/finish-push-delivery") && call.value["outcome"] == "invalid" {
			found = true
		}
	}
	if !found {
		t.Error("invalid stored key did not settle without provider")
	}
	row["auth"] = keys["auth"]
	row["nextAttemptAtMs"] = time.Now().UnixMilli() + 120000
	calls = nil
	mutex.Unlock()
	if next := app.deliverPush(context.Background()); next <= 110*time.Second || next > 120*time.Second {
		t.Fatal(next)
	}
	mutex.Lock()
	for _, call := range calls {
		if strings.HasSuffix(call.path, "/claim-push-delivery") {
			t.Error("future delivery claimed early")
		}
	}
	mutex.Unlock()
	done := make(chan struct{})
	go func() { defer close(done); app.monitoringLoop() }()
	select {
	case <-events:
	case <-time.After(2 * time.Second):
		t.Fatal("monitoring watcher absent")
	}
	app.cancel()
	select {
	case <-done:
	case <-time.After(time.Second):
		t.Fatal("monitoring shutdown exceeded1s")
	}
	noMessage()
}
