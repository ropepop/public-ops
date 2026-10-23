package web

import (
	"bytes"
	"context"
	"crypto/hmac"
	"crypto/sha256"
	"encoding/base64"
	"encoding/binary"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"net"
	"net/http"
	"net/http/httptest"
	"os"
	"os/exec"
	"path/filepath"
	"reflect"
	"runtime"
	"strings"
	"sync"
	"sync/atomic"
	"syscall"
	"testing"
	"time"

	"github.com/coder/websocket"
)

const processKey = "synthetic-stream-contract-signing-key-not-real"
const processToken = "synthetic-stream-sidecar-token-not-real"

var processBuild struct {
	once              sync.Once
	directory, binary string
	err               error
}

func TestMain(m *testing.M) {
	code := m.Run()
	if processBuild.directory != "" {
		_ = os.RemoveAll(processBuild.directory)
	}
	os.Exit(code)
}
func processBinary(t *testing.T) string {
	t.Helper()
	processBuild.once.Do(func() {
		processBuild.directory, processBuild.err = os.MkdirTemp("", "ticket-go-process-build-")
		if processBuild.err != nil {
			return
		}
		processBuild.binary = filepath.Join(processBuild.directory, "ticket-remote")
		cmd := exec.Command(filepath.Join(runtime.GOROOT(), "bin", "go"), "build", "-mod=readonly", "-p=1", "-buildvcs=false", "-trimpath", "-o", processBuild.binary, "./cmd/ticket-remote")
		cmd.Dir = "../.."
		out, err := cmd.CombinedOutput()
		if err != nil {
			processBuild.err = fmt.Errorf("current public build: %w\n%s", err, out)
		}
	})
	if processBuild.err != nil {
		t.Fatal(processBuild.err)
	}
	return processBuild.binary
}

type processCall struct {
	path  string
	value map[string]any
}
type processFixture struct {
	mu                                                                                                                            sync.Mutex
	snapshot, invitation                                                                                                          map[string]any
	calls                                                                                                                         []processCall
	events                                                                                                                        map[chan map[string]any]bool
	commands                                                                                                                      map[chan string]bool
	phones                                                                                                                        map[*websocket.Conn]bool
	captures                                                                                                                      []map[string]any
	reasons, errors                                                                                                               []string
	deliveries                                                                                                                    []any
	candidateRequest                                                                                                              string
	candidateSent                                                                                                                 []byte
	opened, closed, committed                                                                                                     atomic.Int64
	reserveMode, startDelay, configDelay, statisticsMode, handoff, authorityOffline, failAfterRemove, snapshotDelay, snapshotHeld atomic.Int64
	ctx                                                                                                                           context.Context
	cancel                                                                                                                        context.CancelFunc
	workers                                                                                                                       sync.WaitGroup
}

func cloneProcess(value any) any {
	raw, _ := json.Marshal(value)
	var out any
	d := json.NewDecoder(bytes.NewReader(raw))
	d.UseNumber()
	_ = d.Decode(&out)
	return out
}
func newProcessFixture() *processFixture {
	ctx, cancel := context.WithCancel(context.Background())
	return &processFixture{snapshot: map[string]any{"ticket": map[string]any{"id": "stream-contract", "displayName": "Synthetic stream"}, "members": []any{map[string]any{"email": "user@example.invalid", "role": "owner", "active": true}}, "viewers": []any{}, "phone": map[string]any{"id": "fixture", "attachName": "Fake Pixel"}, "stateBackend": "spacetime", "coldRestart": map[string]any{}}, invitation: map[string]any{"id": "fixture-invite", "ticketId": "stream-contract", "status": "trial_active", "activeSessionId": "guest-session", "leaseSequence": 8, "streamRemainingMs": 60000}, events: map[chan map[string]any]bool{}, commands: map[chan string]bool{}, phones: map[*websocket.Conn]bool{}, candidateRequest: "handoff-request", ctx: ctx, cancel: cancel}
}
func (f *processFixture) emit(value map[string]any) {
	f.mu.Lock()
	defer f.mu.Unlock()
	for ch := range f.events {
		select {
		case ch <- object(cloneProcess(value)):
		default:
			close(ch)
			delete(f.events, ch)
		}
	}
}
func (f *processFixture) command(t *testing.T, value string) {
	t.Helper()
	f.mu.Lock()
	defer f.mu.Unlock()
	if len(f.commands) == 0 {
		t.Fatalf("phone command receiver absent: opened=%d closed=%d reasons=%v", f.opened.Load(), f.closed.Load(), f.reasons)
	}
	for ch := range f.commands {
		select {
		case ch <- value:
		default:
			t.Fatal("phone fixture command queue overflow")
		}
	}
}
func (f *processFixture) authority(value map[string]any) map[string]any {
	f.mu.Lock()
	defer f.mu.Unlock()
	out := object(cloneProcess(value))
	emails := []any{}
	for _, v := range array(f.snapshot["members"]) {
		m := object(v)
		if m["active"] == true {
			emails = append(emails, m["email"])
		}
	}
	out["activeMemberEmails"], out["controlCodeDeliveries"] = emails, cloneProcess(f.deliveries)
	if out["controlCodeDeliveries"] == nil {
		out["controlCodeDeliveries"] = []any{}
	}
	return out
}
func (f *processFixture) sidecar(w http.ResponseWriter, r *http.Request) {
	if r.Header.Get("Authorization") != "Bearer "+processToken {
		f.mu.Lock()
		f.errors = append(f.errors, "sidecar credential missing")
		f.mu.Unlock()
		w.WriteHeader(401)
		return
	}
	var value map[string]any
	if r.Method != http.MethodGet {
		if err := json.NewDecoder(io.LimitReader(r.Body, 65537)).Decode(&value); err != nil && err != io.EOF {
			panic(err)
		}
	}
	path := r.URL.Path
	f.mu.Lock()
	f.calls = append(f.calls, processCall{path, object(cloneProcess(value))})
	f.mu.Unlock()
	reply := func(status int, v any) {
		w.Header().Set("Content-Type", "application/json")
		w.WriteHeader(status)
		_ = json.NewEncoder(w).Encode(v)
	}
	switch path {
	case "/snapshot":
		f.mu.Lock()
		snapshot := object(cloneProcess(f.snapshot))
		f.mu.Unlock()
		if f.failAfterRemove.Load() > 0 && object(array(snapshot["members"])[0])["active"] == false {
			reply(503, nil)
			return
		}
		if delay := f.snapshotDelay.Load(); delay > 0 {
			f.snapshotHeld.Store(1)
			select {
			case <-r.Context().Done():
				return
			case <-time.After(time.Duration(delay) * time.Millisecond):
			}
		}
		if r.URL.Query().Get("projection") == "membership" {
			snapshot = map[string]any{"members": snapshot["members"]}
		}
		reply(200, snapshot)
	case "/internal/v1/reducers/remove-member":
		f.mu.Lock()
		object(array(f.snapshot["members"])[0])["active"] = false
		f.mu.Unlock()
		reply(200, map[string]any{"ok": true})
	case "/internal/v1/reducers/record-streaming-second":
		switch f.statisticsMode.Load() {
		case 1:
			reply(503, map[string]any{"error": "fixture_failed_save"})
		case 2:
			select {
			case <-r.Context().Done():
				return
			case <-time.After(1700 * time.Millisecond):
			}
			reply(200, map[string]any{"ok": true})
		default:
			reply(200, map[string]any{"ok": true})
		}
	case "/internal/v1/invitations/status", "/internal/v1/invitations/release-stream":
		f.mu.Lock()
		v := cloneProcess(f.invitation)
		f.mu.Unlock()
		reply(200, v)
	case "/internal/v1/invitations/reserve-stream":
		mode := f.reserveMode.Load()
		if mode == 2 || mode == 1 && value["resultOnly"] != true {
			reply(403, map[string]any{"error": "trial viewing allowance ended"})
			return
		}
		f.mu.Lock()
		f.invitation["leaseSequence"], f.invitation["leaseUntilMs"] = value["sequence"], time.Now().UnixMilli()+5000
		v := cloneProcess(f.invitation)
		f.mu.Unlock()
		reply(200, v)
	case "/internal/v1/reducers/append-stream-command":
		f.committed.Add(1)
		select {
		case <-r.Context().Done():
			return
		case <-time.After(time.Duration(f.startDelay.Load()) * time.Millisecond):
		}
		reply(200, map[string]any{"ok": true})
	case "/internal/v1/stream-control/events":
		if f.authorityOffline.Load() > 0 {
			w.WriteHeader(503)
			return
		}
		ch := make(chan map[string]any, 32)
		f.mu.Lock()
		f.events[ch] = true
		f.mu.Unlock()
		defer func() { f.mu.Lock(); delete(f.events, ch); f.mu.Unlock() }()
		w.Header().Set("Content-Type", "application/x-ndjson")
		w.WriteHeader(200)
		flusher := w.(http.Flusher)
		write := func(v map[string]any) { _ = json.NewEncoder(w).Encode(f.authority(v)); flusher.Flush() }
		write(map[string]any{})
		timer := time.NewTicker(5 * time.Second)
		defer timer.Stop()
		for {
			select {
			case <-r.Context().Done():
				return
			case <-f.ctx.Done():
				return
			case v, ok := <-ch:
				if !ok || v["disconnect"] == true {
					return
				}
				write(v)
			case <-timer.C:
				_, _ = w.Write([]byte("\n"))
				flusher.Flush()
			}
		}
	case "/internal/v1/reducers/begin-cold-restart":
		f.mu.Lock()
		if value["actorEmail"] != "user@example.invalid" {
			f.errors = append(f.errors, "cold owner identity changed")
		}
		state := map[string]any{"operationId": value["operationId"], "phase": "quiescing", "startedAt": time.Now().UTC().Format(time.RFC3339Nano), "updatedAt": time.Now().UTC().Format(time.RFC3339Nano), "error": ""}
		f.snapshot["coldRestart"] = state
		f.mu.Unlock()
		f.emit(state)
		reply(200, map[string]any{"ok": true})
	case "/internal/v1/reducers/advance-cold-restart":
		f.mu.Lock()
		state := object(f.snapshot["coldRestart"])
		state["phase"] = value["phase"]
		copy := object(cloneProcess(state))
		f.mu.Unlock()
		f.emit(copy)
		reply(200, map[string]any{"ok": true})
	default:
		if strings.HasPrefix(path, "/internal/v1/reducers/") {
			reply(200, map[string]any{"ok": true})
		} else {
			w.WriteHeader(404)
		}
	}
}
func phoneProcessFrame(epoch, sequence uint64) []byte {
	capture := uint64(time.Now().UnixMicro() - 1000000000000000 - 50000)
	raw := []byte{'T', 'S', 'F', '3', 1}
	for _, v := range []uint64{epoch, sequence, 1, 1, capture, capture + 10000, capture + 20000, capture + 30000, capture + 40000, 0, 0} {
		raw = binary.BigEndian.AppendUint64(raw, v)
	}
	return append(raw, 0, 0, 0, 1, 0x65, 0x88)
}
func (f *processFixture) phone(w http.ResponseWriter, r *http.Request) {
	conn, err := websocket.Accept(w, r, &websocket.AcceptOptions{InsecureSkipVerify: true, CompressionMode: websocket.CompressionDisabled})
	if err != nil {
		return
	}
	epoch := uint64(f.opened.Add(1)-1) + 100
	commands := make(chan string, 8)
	f.mu.Lock()
	f.commands[commands], f.phones[conn] = true, true
	f.mu.Unlock()
	f.workers.Add(1)
	defer f.workers.Done()
	ctx, cancel := context.WithCancel(f.ctx)
	defer cancel()
	defer conn.CloseNow()
	reason := "socket_read_end"
	defer func() {
		f.closed.Add(1)
		f.mu.Lock()
		delete(f.commands, commands)
		delete(f.phones, conn)
		f.reasons = append(f.reasons, reason)
		f.mu.Unlock()
	}()
	var write sync.Mutex
	sequence := uint64(0)
	send := func(kind websocket.MessageType, raw []byte) error { return conn.Write(ctx, kind, raw) }
	sendJSON := func(value any) error { raw, _ := json.Marshal(value); return send(websocket.MessageText, raw) }
	done := make(chan struct{})
	go func() {
		defer close(done)
		for {
			select {
			case <-ctx.Done():
				return
			case command := <-commands:
				write.Lock()
				if command == "disconnect" {
					write.Unlock()
					_ = conn.Close(websocket.StatusNormalClosure, "")
					cancel()
					return
				}
				if command == "candidate" || command == "ordinary" || command == "expired_candidate" {
					sequence++
					if command != "ordinary" {
						f.mu.Lock()
						request := f.candidateRequest
						f.mu.Unlock()
						deadline := (time.Now().UnixMicro()-1000000000000000)/1000 + 19000
						if sendJSON(map[string]any{"type": "control_code_candidate", "version": 1, "requestId": request, "streamEpoch": fmt.Sprint(epoch), "frameSequence": fmt.Sprint(sequence), "ackDeadlinePhoneUptimeMillis": fmt.Sprint(deadline)}) != nil {
							write.Unlock()
							cancel()
							return
						}
					}
					raw := phoneProcessFrame(epoch, sequence)
					if command == "expired_candidate" {
						stale := uint64(time.Now().UnixMicro() - 1000000000000000 - 4000000)
						for i := 0; i < 5; i++ {
							binary.BigEndian.PutUint64(raw[37+i*8:45+i*8], stale+uint64(i)*10000)
						}
					}
					if send(websocket.MessageBinary, raw) != nil {
						write.Unlock()
						cancel()
						return
					}
					if command == "candidate" {
						f.mu.Lock()
						f.candidateSent = append([]byte(nil), raw...)
						f.mu.Unlock()
					}
				}
				write.Unlock()
			}
		}
	}()
	configured := false
	for {
		kind, raw, err := conn.Read(ctx)
		if err != nil {
			break
		}
		if kind != websocket.MessageText {
			continue
		}
		var value map[string]any
		d := json.NewDecoder(bytes.NewReader(raw))
		d.UseNumber()
		if d.Decode(&value) != nil {
			break
		}
		write.Lock()
		switch text(value, "type") {
		case "clock_probe":
			uptime := time.Now().UnixMicro() - 1000000000000000
			if sendJSON(map[string]any{"type": "clock_probe_result", "probeId": value["probeId"], "serverSendUnixMicros": value["serverSendUnixMicros"], "phoneReceiveUptimeMicros": uptime, "phoneSendUptimeMicros": uptime + 1}) != nil {
				reason = "clock_reply_write"
				write.Unlock()
				cancel()
				<-done
				return
			}
			if !configured {
				configured = true
				select {
				case <-ctx.Done():
					write.Unlock()
					<-done
					return
				case <-time.After(time.Duration(f.configDelay.Load()) * time.Millisecond):
				}
				config := canonicalConfig(epoch, uptime/1000)
				if f.handoff.Load() > 0 {
					config["controlCodeCandidateVersion"] = 1
				}
				if sendJSON(config) != nil {
					reason = "config_write"
					write.Unlock()
					cancel()
					<-done
					return
				}
			}
		case "control_code_handoff":
			if text(value, "streamEpoch") == fmt.Sprint(epoch) && f.handoff.Load() > 0 {
				if sendJSON(map[string]any{"type": "control_code_handoff_ready", "version": 1, "streamEpoch": fmt.Sprint(epoch)}) != nil {
					reason = "handoff_reply_write"
					write.Unlock()
					cancel()
					<-done
					return
				}
			}
		case "capture_demand":
			want, _ := uintValue(value["streamEpoch"])
			if want == epoch {
				ttl, _ := uintValue(value["ttlMillis"])
				f.mu.Lock()
				if ttl != 2500 {
					f.errors = append(f.errors, "capture lease TTL changed")
				}
				f.captures = append(f.captures, object(cloneProcess(value)))
				f.mu.Unlock()
				sequence++
				if send(websocket.MessageBinary, phoneProcessFrame(epoch, sequence)) != nil {
					reason = "capture_frame_write"
					write.Unlock()
					cancel()
					<-done
					return
				}
			}
		}
		write.Unlock()
	}
	cancel()
	<-done
}

type processRun struct {
	t              *testing.T
	fixture        *processFixture
	origin, stderr string
	child          *exec.Cmd
	exited         chan struct{}
	exit           error
	http           *http.Client
	side, phone    *httptest.Server
	closeOnce      sync.Once
}

func (r *processRun) stop() {
	r.closeOnce.Do(func() {
		if r.child != nil {
			_ = r.child.Process.Kill()
			<-r.exited
		}
		r.fixture.cancel()
		r.fixture.mu.Lock()
		var phones []*websocket.Conn
		for c := range r.fixture.phones {
			phones = append(phones, c)
		}
		r.fixture.mu.Unlock()
		for _, c := range phones {
			_ = c.CloseNow()
		}
		r.side.Close()
		r.phone.Close()
		r.fixture.workers.Wait()
		r.http.CloseIdleConnections()
	})
}
func (r *processRun) hasExited() bool {
	select {
	case <-r.exited:
		return true
	default:
		return false
	}
}
func (r *processRun) stderrText() string {
	file, err := os.Open(r.stderr)
	if err != nil {
		return ""
	}
	defer file.Close()
	info, _ := file.Stat()
	start := max(0, info.Size()-65536)
	_, _ = file.Seek(start, io.SeekStart)
	raw, _ := io.ReadAll(io.LimitReader(file, 65536))
	if start > 0 {
		if i := bytes.IndexByte(raw, '\n'); i >= 0 {
			raw = raw[i+1:]
		}
	}
	return strings.ToValidUTF8(string(raw), "�")
}
func startProcess(t *testing.T) *processRun {
	t.Helper()
	binary := processBinary(t)
	deadline := time.Now().Add(15 * time.Second)
	for attempt := 1; attempt <= 3; attempt++ {
		fixture := newProcessFixture()
		side := httptest.NewServer(http.HandlerFunc(fixture.sidecar))
		phone := httptest.NewServer(http.HandlerFunc(fixture.phone))
		reserved, err := net.Listen("tcp", "127.0.0.1:0")
		if err != nil {
			t.Fatal(err)
		}
		address := reserved.Addr().String()
		_ = reserved.Close()
		directory := t.TempDir()
		token := filepath.Join(directory, "sidecar-token")
		if err = os.WriteFile(token, []byte(processToken), 0600); err != nil {
			t.Fatal(err)
		}
		stderr := filepath.Join(directory, "child.stderr")
		log, err := os.OpenFile(stderr, os.O_WRONLY|os.O_CREATE|os.O_EXCL, 0600)
		if err != nil {
			t.Fatal(err)
		}
		_, port, _ := net.SplitHostPort(address)
		origin := "http://" + address
		child := exec.Command(binary)
		child.Env = []string{"PATH=" + os.Getenv("PATH")}
		for key, value := range map[string]string{"BIND_ADDR": "127.0.0.1", "PORT": port, "PUBLIC_BASE_URL": origin, "TICKET_ID": "stream-contract", "BOOTSTRAP_ADMIN_EMAIL": "user@example.invalid", "AUTH_MODE": "spacetime", "SESSION_SIGNING_KEY": processKey, "SPACETIME_AUTH_CLIENT_ID": "synthetic", "SPACETIME_AUTH_ISSUER": side.URL + "/oidc", "STATE_BACKEND": "spacetime", "SPACETIME_DATABASE": "disposable", "SPACETIME_CLIENT_URL": side.URL, "SPACETIME_SIDECAR_WRITE_TOKEN_FILE": token, "PHONE_BASE_URL": phone.URL, "PHONE_BACKEND_ID": "fixture", "PHONE_NO_VIEWER_STOP_DELAY": "0s", "ACTIVE_PHONE_BACKEND_FILE": filepath.Join(directory, "active.json")} {
			child.Env = append(child.Env, "TICKET_REMOTE_"+key+"="+value)
		}
		child.Stderr = log
		run := &processRun{t: t, fixture: fixture, origin: origin, stderr: stderr, child: child, exited: make(chan struct{}), http: &http.Client{Timeout: 5 * time.Second}, side: side, phone: phone}
		if err = child.Start(); err != nil {
			_ = log.Close()
			fixture.cancel()
			side.Close()
			phone.Close()
			t.Fatal(err)
		}
		_ = log.Close()
		go func() { run.exit = child.Wait(); close(run.exited) }()
		retry := false
		for time.Now().Before(deadline) {
			if run.hasExited() {
				text := run.stderrText()
				if child.ProcessState.ExitCode() == 1 && strings.Contains(text, "bind: address already in use") && !strings.Contains(text, "ticket-remote listening on "+address) {
					retry = true
					break
				}
				run.stop()
				t.Fatalf("Ticket fixture startup: %v\n%s", run.exit, text)
			}
			ctx, cancel := context.WithTimeout(context.Background(), min(250*time.Millisecond, time.Until(deadline)))
			req, _ := http.NewRequestWithContext(ctx, http.MethodGet, origin+"/api/v1/livez", nil)
			resp, e := run.http.Do(req)
			valid := false
			if e == nil {
				var value map[string]any
				_ = json.NewDecoder(resp.Body).Decode(&value)
				_ = resp.Body.Close()
				valid = resp.StatusCode == 200 && value["ok"] == true
			}
			cancel()
			fixture.mu.Lock()
			subscribed := len(fixture.events) > 0
			fixture.mu.Unlock()
			if valid && subscribed && strings.Contains(run.stderrText(), "ticket-remote listening on "+address) && !run.hasExited() {
				t.Cleanup(run.stop)
				return run
			}
			time.Sleep(min(30*time.Millisecond, max(0, time.Until(deadline))))
		}
		run.stop()
		if !retry || attempt == 3 {
			t.Fatal("Ticket fixture startup15s deadline/bind retry limit exhausted")
		}
	}
	t.Fatal("Ticket fixture startup failed")
	return nil
}
func processCookie(email, session string) string {
	raw, _ := json.Marshal(map[string]any{"email": email, "subject": "synthetic", "emailVerified": true, "ver": 1, "iat": time.Now().Unix() - 60, "exp": time.Now().Unix() + 3600})
	payload := base64.RawURLEncoding.EncodeToString(raw)
	mac := hmac.New(sha256.New, []byte(processKey))
	_, _ = mac.Write([]byte(payload))
	return "ticket_remote_auth=trsess1." + payload + "." + base64.RawURLEncoding.EncodeToString(mac.Sum(nil)) + "; ticket_remote_session=" + session
}
func processOwnerCookie() string { return processCookie("user@example.invalid", "stream-contract") }
func processGuestCookie(session string) string {
	raw, _ := json.Marshal(map[string]any{"invitationId": "fixture-invite", "sessionId": session, "iat": time.Now().Unix() - 60, "exp": time.Now().Unix() + 3600})
	signed := "trguest1." + base64.RawURLEncoding.EncodeToString(raw)
	mac := hmac.New(sha256.New, []byte(processKey))
	_, _ = mac.Write([]byte(signed))
	return "ticket_remote_trial=" + signed + "." + base64.RawURLEncoding.EncodeToString(mac.Sum(nil))
}
func (r *processRun) connectAs(cookie, query string) (*websocket.Conn, int, error) {
	ctx, cancel := context.WithTimeout(context.Background(), 5*time.Second)
	defer cancel()
	conn, resp, err := websocket.Dial(ctx, strings.Replace(r.origin, "http", "ws", 1)+"/api/v1/stream?visibility=visible"+query, &websocket.DialOptions{HTTPHeader: http.Header{"Origin": {r.origin}, "Cookie": {cookie}}, Subprotocols: []string{"ticket.video.v1"}, CompressionMode: websocket.CompressionDisabled})
	status := 0
	if resp != nil {
		status = resp.StatusCode
	}
	if err == nil && conn.Subprotocol() != "ticket.video.v1" {
		_ = conn.CloseNow()
		return nil, status, fmt.Errorf("negotiated video subprotocol changed")
	}
	if err == nil {
		r.t.Cleanup(func() { _ = conn.CloseNow() })
	}
	return conn, status, err
}
func (r *processRun) connect() *websocket.Conn {
	conn, _, err := r.connectAs(processOwnerCookie(), "")
	if err != nil {
		r.t.Fatal(err)
	}
	return conn
}
func processRead(t *testing.T, conn *websocket.Conn, budget time.Duration) (websocket.MessageType, []byte, error) {
	t.Helper()
	ctx, cancel := context.WithTimeout(context.Background(), budget)
	defer cancel()
	return conn.Read(ctx)
}
func processSend(t *testing.T, conn *websocket.Conn, value any) {
	t.Helper()
	raw, _ := json.Marshal(value)
	ctx, cancel := context.WithTimeout(context.Background(), 3*time.Second)
	defer cancel()
	if err := conn.Write(ctx, websocket.MessageText, raw); err != nil {
		t.Fatal(err)
	}
}
func processPicture(t *testing.T, conn *websocket.Conn) (map[string]any, *Frame) {
	t.Helper()
	deadline := time.Now().Add(8 * time.Second)
	var config map[string]any
	for time.Now().Before(deadline) {
		kind, raw, err := processRead(t, conn, time.Until(deadline))
		if err != nil {
			t.Fatal(err)
		}
		if kind == websocket.MessageText {
			value, err := decodeJSON(raw)
			if err != nil {
				t.Fatal(err)
			}
			if object(value)["type"] == "config" {
				config = object(value)
			}
		} else {
			frame := parseFrame(raw)
			if frame == nil || frame.stages[0] <= 1000000000000000 {
				t.Fatal("actual browser TSF3 frame/converted clock missing")
			}
			if _, ok := frame.visualAge(time.Now().UnixMicro()); !ok {
				t.Fatal("actual browser picture stale")
			}
			return config, frame
		}
	}
	t.Fatal("actual browser picture8s deadline")
	return nil, nil
}
func processFeedback(t *testing.T, conn *websocket.Conn, config map[string]any, frame *Frame, visibility string) {
	processSend(t, conn, processFeedbackValue(config, frame, visibility))
}
func processFeedbackValue(config map[string]any, frame *Frame, visibility string) map[string]any {
	return map[string]any{"type": "stream_feedback", "version": 2, "epoch": frame.epoch, "configGeneration": config["feedbackConfigGeneration"], "receivedSequence": frame.sequence, "decodedSequence": frame.sequence, "renderedSequence": frame.sequence, "presentedSequence": frame.sequence, "renderedKeyframeSequence": frame.sequence, "decoderQueueSize": 0, "renderedVisualAgeMillis": 50, "ageKnown": true, "visibility": visibility}
}
func processAck(t *testing.T, conn *websocket.Conn, config map[string]any, frame *Frame) {
	processFeedback(t, conn, config, frame, "visible")
}
func processWait(t *testing.T, budget time.Duration, condition func() bool) {
	t.Helper()
	end := time.Now().Add(budget)
	for !condition() {
		if !time.Now().Before(end) {
			t.Fatal("owned fixture condition deadline", budget)
		}
		time.Sleep(min(25*time.Millisecond, time.Until(end)))
	}
}
func (r *processRun) calls(suffix string) []map[string]any {
	r.fixture.mu.Lock()
	defer r.fixture.mu.Unlock()
	var out []map[string]any
	for _, call := range r.fixture.calls {
		if strings.HasSuffix(call.path, suffix) {
			out = append(out, object(cloneProcess(call.value)))
		}
	}
	return out
}
func (f *processFixture) captureCount() int { f.mu.Lock(); defer f.mu.Unlock(); return len(f.captures) }
func (r *processRun) request(method, path string, value any) (int, map[string]any) {
	var body io.Reader
	if value != nil {
		raw, _ := json.Marshal(value)
		body = bytes.NewReader(raw)
	}
	req, _ := http.NewRequest(method, r.origin+path, body)
	req.Header.Set("Cookie", processOwnerCookie())
	req.Header.Set("Origin", r.origin)
	if body != nil {
		req.Header.Set("Content-Type", "application/json")
	}
	resp, err := r.http.Do(req)
	if err != nil {
		r.t.Fatal(err)
	}
	defer resp.Body.Close()
	raw, _ := io.ReadAll(resp.Body)
	v, _ := decodeJSON(raw)
	return resp.StatusCode, object(v)
}
func processClosed(t *testing.T, conn *websocket.Conn, budget time.Duration, noPicture bool) error {
	t.Helper()
	end := time.Now().Add(budget)
	for {
		kind, _, err := processRead(t, conn, time.Until(end))
		if err != nil {
			if errorsIsProcessDeadline(err) {
				t.Fatal("actual socket close deadline")
			}
			return err
		}
		if kind == websocket.MessageBinary && noPicture {
			t.Fatal("rejected/unacknowledged connection received a picture")
		}
	}
}
func errorsIsProcessDeadline(err error) bool { return errors.Is(err, context.DeadlineExceeded) }
func (r *processRun) terminate() {
	started := time.Now()
	if err := r.child.Process.Signal(syscall.SIGTERM); err != nil {
		r.t.Fatal(err)
	}
	processWait(r.t, 7*time.Second, r.hasExited)
	if time.Since(started) >= 6*time.Second {
		r.t.Fatal("shutdown exceeded6s")
	}
}
func (f *processFixture) check(t *testing.T) {
	t.Helper()
	f.mu.Lock()
	defer f.mu.Unlock()
	if len(f.errors) > 0 {
		t.Fatal(f.errors)
	}
}

func TestProcessTrialOwnershipHiddenPauseResultOnlyAndNoFreePicture(t *testing.T) {
	r := startProcess(t)
	cookie := processGuestCookie("guest-session")
	page := "&trial_page=" + strings.Repeat("a", 32)
	socket, _, err := r.connectAs(cookie, page)
	if err != nil {
		t.Fatal(err)
	}
	config, first := processPicture(t, socket)
	sequence, _ := uintValue(r.calls("reserve-stream")[0]["sequence"])
	mustMedia(t, sequence == 9)
	other, status, err := r.connectAs(cookie, "&trial_page="+strings.Repeat("b", 32))
	if other != nil {
		_ = other.CloseNow()
	}
	mustMedia(t, err != nil && status == 409)
	processFeedback(t, socket, config, first, "hidden")
	processWait(t, 3*time.Second, func() bool { return len(r.calls("release-stream")) == 1 })
	mustMedia(t, reflect.DeepEqual(r.calls("release-stream")[0], r.calls("reserve-stream")[0]))
	captures := r.fixture.captureCount()
	time.Sleep(250 * time.Millisecond)
	mustMedia(t, captures == r.fixture.captureCount())
	processAck(t, socket, config, first)
	_, second := processPicture(t, socket)
	mustMedia(t, second.sequence > first.sequence)
	sequence, _ = uintValue(r.calls("reserve-stream")[1]["sequence"])
	mustMedia(t, sequence == 10)
	replacement, _, err := r.connectAs(cookie, page)
	if err != nil {
		t.Fatal(err)
	}
	processPicture(t, replacement)
	processWait(t, 3*time.Second, func() bool { return len(r.calls("release-stream")) == 2 })
	sequence, _ = uintValue(r.calls("release-stream")[1]["sequence"])
	mustMedia(t, sequence == 10)
	sequence, _ = uintValue(r.calls("reserve-stream")[2]["sequence"])
	mustMedia(t, sequence == 11)
	closeSocket(replacement, websocket.StatusNormalClosure, "", time.Second)
	processWait(t, 3*time.Second, func() bool { return len(r.calls("release-stream")) == 3 })
	sequence, _ = uintValue(r.calls("release-stream")[2]["sequence"])
	mustMedia(t, sequence == 11)
	r.fixture.reserveMode.Store(1)
	result, _, err := r.connectAs(cookie, page)
	if err != nil {
		t.Fatal(err)
	}
	processPicture(t, result)
	reserves := r.calls("reserve-stream")
	tail := reserves[len(reserves)-2:]
	mustMedia(t, reflect.DeepEqual(tail[0]["sequence"], tail[1]["sequence"]) && tail[0]["resultOnly"] == false && tail[1]["resultOnly"] == true)
	closeSocket(result, websocket.StatusNormalClosure, "", time.Second)
	processWait(t, 3*time.Second, func() bool { return len(r.calls("release-stream")) == 4 })
	mustMedia(t, reflect.DeepEqual(r.calls("release-stream")[3], tail[1]))
	r.fixture.reserveMode.Store(2)
	denied, _, err := r.connectAs(cookie, page)
	if err != nil {
		t.Fatal(err)
	}
	processClosed(t, denied, 5*time.Second, true)
	mustMedia(t, len(r.calls("release-stream")) == 4)
	r.fixture.check(t)
}
func TestProcessLastViewerClosesPhoneAndDurableIdleTimerCompletes(t *testing.T) {
	r := startProcess(t)
	socket := r.connect()
	config, frame := processPicture(t, socket)
	processAck(t, socket, config, frame)
	processPicture(t, socket)
	closeSocket(socket, websocket.StatusNormalClosure, "", time.Second)
	processWait(t, 3*time.Second, func() bool { return r.fixture.closed.Load() == r.fixture.opened.Load() })
	captures := r.fixture.captureCount()
	idle := time.Now()
	processWait(t, 65*time.Second, func() bool {
		for _, v := range r.calls("set-stream-desired-state") {
			if v["desiredActive"] == false {
				return true
			}
		}
		return false
	})
	mustMedia(t, time.Since(idle) >= 58*time.Second)
	mustMedia(t, captures == r.fixture.captureCount() && r.fixture.opened.Load() == 1)
	r.fixture.check(t)
}
func TestProcessIncompleteHeadersExpireAndShutdownBoundsOpenBody(t *testing.T) {
	r := startProcess(t)
	address := strings.TrimPrefix(r.origin, "http://")
	slow, err := net.Dial("tcp", address)
	if err != nil {
		t.Fatal(err)
	}
	defer slow.Close()
	_, _ = slow.Write([]byte("GET /api/v1/livez HTTP/1.1\r\nHost:"))
	started := time.Now()
	_ = slow.SetReadDeadline(time.Now().Add(12 * time.Second))
	raw, err := io.ReadAll(slow)
	if e, ok := err.(net.Error); ok && e.Timeout() {
		t.Fatal("header timeout did not close real connection")
	}
	mustMedia(t, time.Since(started) >= 9*time.Second && !strings.HasPrefix(string(raw), "HTTP/1.1 200"))
	body, err := net.Dial("tcp", address)
	if err != nil {
		t.Fatal(err)
	}
	defer body.Close()
	_, _ = fmt.Fprintf(body, "POST /api/v1/admin/members HTTP/1.1\r\nHost: %s\r\nCookie: %s\r\nOrigin: %s\r\nContent-Type: application/json\r\nContent-Length: 100\r\n\r\n{", address, processOwnerCookie(), r.origin)
	time.Sleep(100 * time.Millisecond)
	r.terminate()
}
func TestProcessShutdownDrainsAdmittedStartWithoutNewCommandOrPhoneOwner(t *testing.T) {
	r := startProcess(t)
	r.fixture.startDelay.Store(1000)
	r.fixture.configDelay.Store(100)
	socket := r.connect()
	processWait(t, 3*time.Second, func() bool { return len(r.calls("append-stream-command")) == 1 })
	initial := r.calls("append-stream-command")[0]
	r.terminate()
	processWait(t, 3*time.Second, func() bool { return r.fixture.committed.Load() == 1 })
	processWait(t, 3*time.Second, func() bool { return r.fixture.opened.Load() == r.fixture.closed.Load() })
	mustMedia(t, reflect.DeepEqual(r.calls("append-stream-command"), []map[string]any{initial}))
	captures := r.fixture.captureCount()
	time.Sleep(250 * time.Millisecond)
	mustMedia(t, captures == r.fixture.captureCount())
	_ = socket.CloseNow()
	r.fixture.check(t)
}
func TestProcessStreamReceiptsReconnectColdRestartAndShutdown(t *testing.T) {
	r := startProcess(t)
	socket := r.connect()
	config, first := processPicture(t, socket)
	version, _ := uintValue(config["feedbackVersion"])
	generation, _ := uintValue(config["feedbackConfigGeneration"])
	mustMedia(t, version == 2 && generation > 0 && first.sequence == 1)
	captures := r.fixture.captureCount()
	time.Sleep(250 * time.Millisecond)
	mustMedia(t, captures == r.fixture.captureCount())
	processAck(t, socket, config, first)
	_, second := processPicture(t, socket)
	mustMedia(t, second.sequence == 2)
	processClosed(t, socket, 5*time.Second, true)
	processWait(t, 2*time.Second, func() bool {
		for _, call := range r.calls("append-safe-operational-log") {
			if call["event"] == "stream_closed" {
				var detail map[string]any
				_ = json.Unmarshal([]byte(text(call, "detailJson")), &detail)
				if detail["closeReason"] != "receipt_timeout" {
					t.Fatalf("receipt timeout was lost during socket cleanup: %v", detail)
				}
				return true
			}
		}
		return false
	})
	processWait(t, 3*time.Second, func() bool { return r.fixture.closed.Load() >= 1 })
	socket = r.connect()
	config, frame := processPicture(t, socket)
	mustMedia(t, frame.epoch > first.epoch)
	processAck(t, socket, config, frame)
	opened := r.fixture.opened.Load()
	r.fixture.command(t, "disconnect")
	config, frame = processPicture(t, socket)
	if config == nil {
		config, frame = processPicture(t, socket)
	}
	generation, _ = uintValue(config["feedbackConfigGeneration"])
	mustMedia(t, generation >= 2 && r.fixture.opened.Load() > opened)
	processAck(t, socket, config, frame)
	status, _ := r.request(http.MethodPost, "/api/v1/admin/stream/cold-restart", map[string]any{"operationId": "fixture-cold-1"})
	mustMedia(t, status == 202)
	phase := func() string {
		r.fixture.mu.Lock()
		defer r.fixture.mu.Unlock()
		return text(object(r.fixture.snapshot["coldRestart"]), "phase")
	}
	processWait(t, 4*time.Second, func() bool { return phase() == "stopping" })
	processWait(t, 4*time.Second, func() bool { return r.fixture.opened.Load() == r.fixture.closed.Load() })
	r.fixture.mu.Lock()
	state := object(r.fixture.snapshot["coldRestart"])
	state["phase"] = "confirmed"
	event := object(cloneProcess(state))
	r.fixture.mu.Unlock()
	r.fixture.emit(event)
	processWait(t, 4*time.Second, func() bool { return phase() == "reloading" })
	_, health := r.request(http.MethodGet, "/api/v1/health", nil)
	viewers, _ := uintValue(object(health["phone"])["viewers"])
	epoch, _ := uintValue(object(health["directStream"])["streamEpoch"])
	mustMedia(t, object(health["phone"])["connected"] == false && viewers == 0 && epoch == 0)
	found := false
	for _, value := range r.calls("append-stream-command") {
		found = found || value["commandType"] == "start"
	}
	mustMedia(t, found)
	r.terminate()
	mustMedia(t, r.fixture.opened.Load() == r.fixture.closed.Load())
	r.fixture.check(t)
}
func TestProcessStreamingSecondsWrittenPicturesDeduplicateAndSkipFailedSaves(t *testing.T) {
	r := startProcess(t)
	reports := func() []map[string]any { return r.calls("/record-streaming-second") }
	time.Sleep(1200 * time.Millisecond)
	for _, v := range reports() {
		mustMedia(t, len(array(v["emails"])) == 0)
	}
	a, b := r.connect(), r.connect()
	ca, fa := processPicture(t, a)
	cb, fb := processPicture(t, b)
	pump := func(conn *websocket.Conn, config map[string]any, first *Frame) func() {
		done := make(chan struct{})
		ctx, cancel := context.WithCancel(context.Background())
		go func() {
			defer close(done)
			ack := func(frame *Frame) bool {
				raw, _ := json.Marshal(processFeedbackValue(config, frame, "visible"))
				send, stop := context.WithTimeout(ctx, 3*time.Second)
				err := conn.Write(send, websocket.MessageText, raw)
				stop()
				if err != nil {
					if ctx.Err() == nil {
						t.Error("actual statistics receipt", err)
					}
					return false
				}
				return true
			}
			if !ack(first) {
				return
			}
			for {
				read, stop := context.WithTimeout(ctx, 8*time.Second)
				kind, raw, err := conn.Read(read)
				stop()
				if err != nil {
					if ctx.Err() == nil {
						t.Error("actual statistics picture", err)
					}
					return
				}
				if kind == websocket.MessageText {
					value, err := decodeJSON(raw)
					if err != nil {
						t.Error(err)
						return
					}
					if object(value)["type"] == "config" {
						config = object(value)
					}
					continue
				}
				frame := parseFrame(raw)
				if frame == nil || frame.stages[0] <= 1000000000000000 {
					t.Error("actual statistics TSF3/converted clock missing")
					return
				}
				if _, ok := frame.visualAge(time.Now().UnixMicro()); !ok {
					t.Error("actual statistics picture stale")
					return
				}
				if !ack(frame) {
					return
				}
				select {
				case <-ctx.Done():
					return
				case <-time.After(150 * time.Millisecond):
				}
			}
		}()
		return func() { cancel(); _ = conn.CloseNow(); <-done }
	}
	stopA, stopB := pump(a, ca, fa), pump(b, cb, fb)
	defer func() { stopA(); stopB() }()
	processWait(t, 6*time.Second, func() bool {
		count := 0
		for _, v := range reports() {
			if reflect.DeepEqual(array(v["emails"]), []any{"user@example.invalid"}) {
				count++
			}
		}
		return count >= 3
	})
	r.fixture.statisticsMode.Store(1)
	time.Sleep(2200 * time.Millisecond)
	r.fixture.statisticsMode.Store(2)
	before := len(reports())
	time.Sleep(4500 * time.Millisecond)
	mustMedia(t, len(reports())-before <= 3)
	r.fixture.statisticsMode.Store(0)
	before = len(reports())
	time.Sleep(2200 * time.Millisecond)
	mustMedia(t, len(reports()) > before)
	values := reports()
	seconds := map[int64]bool{}
	for _, v := range values {
		second, _ := intValue(v["second"])
		seconds[second] = true
		mustMedia(t, len(array(v["emails"])) <= 1)
	}
	mustMedia(t, len(seconds) == len(values))
	stopA()
	stopB()
	stopA, stopB = func() {}, func() {}
	time.Sleep(4200 * time.Millisecond)
	before = len(reports())
	time.Sleep(1500 * time.Millisecond)
	mustMedia(t, len(reports()) == before)
	trial, _, err := r.connectAs(processGuestCookie("guest-session"), "&trial_page="+strings.Repeat("c", 32))
	if err != nil {
		t.Fatal(err)
	}
	config, frame := processPicture(t, trial)
	processAck(t, trial, config, frame)
	processWait(t, 6*time.Second, func() bool {
		for _, v := range reports() {
			count := 0
			for _, email := range array(v["emails"]) {
				if email == "guest:fixture-invite" {
					count++
				}
			}
			if count == 1 {
				return true
			}
		}
		return false
	})
}
func TestProcessRemovedAccessClosesQualifyingStream(t *testing.T) {
	r := startProcess(t)
	socket := r.connect()
	config, frame := processPicture(t, socket)
	processAck(t, socket, config, frame)
	status, _ := r.request(http.MethodDelete, "/api/v1/admin/members?email=user@example.invalid", nil)
	mustMedia(t, status == 200)
	processClosed(t, socket, 3*time.Second, false)
	time.Sleep(2200 * time.Millisecond)
	before := len(r.calls("record-streaming-second"))
	time.Sleep(1500 * time.Millisecond)
	mustMedia(t, len(r.calls("record-streaming-second")) == before)
}
func TestProcessDurableMembershipRevokesWithoutHTTPSnapshot(t *testing.T) {
	r := startProcess(t)
	socket := r.connect()
	config, frame := processPicture(t, socket)
	processAck(t, socket, config, frame)
	r.fixture.mu.Lock()
	object(array(r.fixture.snapshot["members"])[0])["active"] = false
	r.fixture.mu.Unlock()
	r.fixture.emit(map[string]any{})
	err := processClosed(t, socket, 2*time.Second, false)
	var close websocket.CloseError
	if !errors.As(err, &close) {
		t.Fatalf("explicit removal must identify close reason: %v", err)
	}
	mustMedia(t, close.Code == websocket.StatusPolicyViolation && close.Reason == "access_removed")
}
func TestProcessAdmissionTimingsUseExistingPrivateOpeningLog(t *testing.T) {
	for _, member := range []bool{true, false} {
		name := "guest"
		if member {
			name = "member"
		}
		t.Run(name, func(t *testing.T) {
			r := startProcess(t)
			r.fixture.snapshotDelay.Store(300)
			cookie, query := processOwnerCookie(), ""
			if !member {
				cookie, query = processGuestCookie("guest-session"), "&trial_page="+strings.Repeat("a", 32)
			}
			if _, _, err := r.connectAs(cookie, query); err != nil {
				t.Fatal(err)
			}
			var detail map[string]any
			processWait(t, 2*time.Second, func() bool {
				for _, call := range r.calls("append-safe-operational-log") {
					if call["event"] == "stream_opened" {
						if err := json.Unmarshal([]byte(text(call, "detailJson")), &detail); err != nil {
							t.Fatal(err)
						}
						return true
					}
				}
				return false
			})
			handler, ok := floatValue(detail["handlerToAcceptMillis"])
			if !ok || handler < 0 || handler > 120000 {
				t.Fatalf("missing or unbounded handler timing: %v", detail)
			}
			membership, measured := floatValue(detail["membershipMillis"])
			if member && (!measured || membership < 300 || membership > handler) {
				t.Fatalf("fresh membership delay was not measured: %v", detail)
			}
			if !member {
				if _, exists := detail["membershipMillis"]; exists {
					t.Fatalf("guest must not claim a member check: %v", detail)
				}
			}
		})
	}
}

func TestProcessSocketDiagnosticsRetainOnlySafeCauseFields(t *testing.T) {
	r := startProcess(t)
	socket := r.connect()
	config, frame := processPicture(t, socket)
	processAck(t, socket, config, frame)
	processSend(t, socket, map[string]any{"type": "client_log", "event": "ticket_v2_failure", "detail": `{"reason":"video_freshness_lost","mediaAgeMillis":3040,"mediaFailed":false,"hasPicture":true,"hasClock":true,"untrusted":"private-diagnostic-content"}`})
	processWait(t, 2*time.Second, func() bool {
		for _, call := range r.calls("append-safe-operational-log") {
			if call["event"] == "ticket_v2_failure" {
				var detail map[string]any
				_ = json.Unmarshal([]byte(text(call, "detailJson")), &detail)
				if !reflect.DeepEqual(detail, map[string]any{"reason": "video_freshness_lost", "mediaAgeMillis": float64(3040), "mediaFailed": false, "hasPicture": true, "hasClock": true}) {
					t.Fatalf("browser cause fields were lost or private fields escaped: %v", detail)
				}
				return true
			}
		}
		return false
	})
	_ = socket.Close(websocket.StatusNormalClosure, "private-peer-close-content")
	processWait(t, 2*time.Second, func() bool {
		for _, call := range r.calls("append-safe-operational-log") {
			if call["event"] == "stream_closed" {
				var detail map[string]any
				_ = json.Unmarshal([]byte(text(call, "detailJson")), &detail)
				if detail["peerCloseCode"] != float64(1000) || detail["closeReason"] == "" || strings.Contains(text(call, "detailJson"), "private-peer-close-content") {
					t.Fatalf("normal peer close was lost or private text escaped: %v", detail)
				}
				return true
			}
		}
		return false
	})
}

func TestProcessMembershipFencesFailedSnapshotAdmissionRaceAndEventDisconnect(t *testing.T) {
	t.Run("failed-final-snapshot", func(t *testing.T) {
		r := startProcess(t)
		socket := r.connect()
		config, frame := processPicture(t, socket)
		processAck(t, socket, config, frame)
		r.fixture.failAfterRemove.Store(1)
		response := make(chan int, 1)
		go func() {
			status := 0
			defer func() { response <- status }()
			status, _ = r.request(http.MethodDelete, "/api/v1/admin/members?email=user@example.invalid", nil)
		}()
		processClosed(t, socket, 2*time.Second, false)
		status := <-response
		mustMedia(t, status < 200 || status >= 300)
	})
	t.Run("revocation-during-admission", func(t *testing.T) {
		r := startProcess(t)
		r.fixture.snapshotDelay.Store(300)
		type result struct {
			conn *websocket.Conn
			err  error
		}
		connected := make(chan result, 1)
		go func() { conn, _, err := r.connectAs(processOwnerCookie(), ""); connected <- result{conn, err} }()
		processWait(t, 2*time.Second, func() bool { return r.fixture.snapshotHeld.Load() > 0 })
		r.fixture.mu.Lock()
		object(array(r.fixture.snapshot["members"])[0])["active"] = false
		r.fixture.mu.Unlock()
		r.fixture.emit(map[string]any{})
		value := <-connected
		if value.conn != nil {
			_ = value.conn.CloseNow()
		}
		mustMedia(t, value.err != nil)
	})
	t.Run("unchanged-membership-update", func(t *testing.T) {
		r := startProcess(t)
		r.fixture.snapshotDelay.Store(300)
		type result struct {
			conn *websocket.Conn
			err  error
		}
		connected := make(chan result, 1)
		go func() { conn, _, err := r.connectAs(processOwnerCookie(), ""); connected <- result{conn, err} }()
		processWait(t, 2*time.Second, func() bool { return r.fixture.snapshotHeld.Load() > 0 })
		r.fixture.emit(map[string]any{})
		value := <-connected
		if value.conn != nil {
			_ = value.conn.CloseNow()
		}
		mustMedia(t, value.err == nil)
	})
	t.Run("authority-disconnect-and-restore", func(t *testing.T) {
		r := startProcess(t)
		socket := r.connect()
		processPicture(t, socket)
		r.fixture.authorityOffline.Store(1)
		r.fixture.emit(map[string]any{"disconnect": true})
		processClosed(t, socket, 2*time.Second, false)
		denied, _, err := r.connectAs(processOwnerCookie(), "")
		if denied != nil {
			_ = denied.CloseNow()
		}
		mustMedia(t, err != nil)
		r.fixture.authorityOffline.Store(0)
		var restored *websocket.Conn
		processWait(t, 4*time.Second, func() bool { restored, _, err = r.connectAs(processOwnerCookie(), ""); return err == nil })
		processPicture(t, restored)
	})
}
func processCoordinatedPicture(t *testing.T, conn *websocket.Conn) (map[string]any, *Frame) {
	t.Helper()
	end := time.Now().Add(5 * time.Second)
	var config map[string]any
	for {
		kind, raw, err := processRead(t, conn, time.Until(end))
		if err != nil {
			t.Fatal("negotiated handoff configuration", err)
		}
		if kind == websocket.MessageText {
			value, _ := decodeJSON(raw)
			if object(value)["type"] == "config" {
				config = object(value)
			}
		} else {
			frame := parseFrame(raw)
			if frame == nil {
				t.Fatal("coordinated TSF3 frame missing")
			}
			version, _ := uintValue(config["controlCodeHandoffVersion"])
			if version == 1 {
				return config, frame
			}
			processAck(t, conn, config, frame)
		}
	}
}
func processArm(t *testing.T, conn *websocket.Conn, config map[string]any, request string) {
	t.Helper()
	processSend(t, conn, map[string]any{"type": "control_code_arm", "version": 1, "requestId": request, "configGeneration": config["feedbackConfigGeneration"]})
	end := time.Now().Add(2 * time.Second)
	for {
		kind, raw, err := processRead(t, conn, time.Until(end))
		if err != nil {
			t.Fatal("arm acknowledgement before action", err)
		}
		if kind != websocket.MessageText {
			t.Fatal("unexpected arm picture")
		}
		value, _ := decodeJSON(raw)
		v := object(value)
		if v["type"] == "control_code_armed" {
			mustMedia(t, v["requestId"] == request && reflect.DeepEqual(v["configGeneration"], config["feedbackConfigGeneration"]))
			return
		}
	}
}
func TestProcessCoordinatedHandoffTargetsExactSessionAndPinsOrderedPicture(t *testing.T) {
	r := startProcess(t)
	r.fixture.handoff.Store(1)
	r.fixture.mu.Lock()
	r.fixture.snapshot["members"] = append(array(r.fixture.snapshot["members"]), map[string]any{"email": "user@example.invalid", "role": "member", "active": true})
	r.fixture.deliveries = append(r.fixture.deliveries, map[string]any{"requestId": "handoff-request", "ticketId": "stream-contract", "actorId": "user@example.invalid", "sessionId": "stream-contract", "status": "running", "expiresAt": "2099-01-01T00:00:00Z"})
	r.fixture.mu.Unlock()
	r.fixture.emit(map[string]any{})
	var requester *websocket.Conn
	processWait(t, 3*time.Second, func() bool {
		var err error
		requester, _, err = r.connectAs(processOwnerCookie(), "")
		return err == nil
	})
	requestConfig, first := processCoordinatedPicture(t, requester)
	other, _, err := r.connectAs(processCookie("user@example.invalid", "other-session"), "")
	if err != nil {
		t.Fatal(err)
	}
	otherConfig, otherFirst := processCoordinatedPicture(t, other)
	actor, _, err := r.connectAs(processCookie("user@example.invalid", "stream-contract"), "")
	if err != nil {
		t.Fatal(err)
	}
	actorConfig, actorFirst := processCoordinatedPicture(t, actor)
	processArm(t, requester, requestConfig, "handoff-request")
	processArm(t, other, otherConfig, "handoff-request")
	processArm(t, actor, actorConfig, "handoff-request")
	r.fixture.command(t, "candidate")
	processAck(t, other, otherConfig, otherFirst)
	observer := func(conn *websocket.Conn) *Frame {
		end := time.Now().Add(2 * time.Second)
		for {
			kind, raw, err := processRead(t, conn, time.Until(end))
			if err != nil {
				t.Fatal(err)
			}
			if kind == websocket.MessageText {
				value, _ := decodeJSON(raw)
				mustMedia(t, object(value)["type"] != "control_code_candidate")
			} else {
				frame := parseFrame(raw)
				if frame == nil {
					t.Fatal("observer TSF3 frame missing")
				}
				return frame
			}
		}
	}
	observed := observer(other)
	processAck(t, actor, actorConfig, actorFirst)
	observer(actor)
	r.fixture.command(t, "ordinary")
	processAck(t, other, otherConfig, observed)
	end := time.Now().Add(2 * time.Second)
	for {
		kind, _, err := processRead(t, other, time.Until(end))
		if err != nil {
			t.Fatal(err)
		}
		if kind == websocket.MessageBinary {
			break
		}
	}
	processAck(t, requester, requestConfig, first)
	var notice map[string]any
	end = time.Now().Add(2 * time.Second)
	for {
		kind, raw, err := processRead(t, requester, time.Until(end))
		if err != nil {
			t.Fatal(err)
		}
		if kind != websocket.MessageText {
			t.Fatal("candidate overwritten or delivered without announcement")
		}
		value, _ := decodeJSON(raw)
		if object(value)["type"] == "control_code_candidate" {
			notice = object(value)
			break
		}
	}
	kind, raw, err := processRead(t, requester, 2*time.Second)
	if err != nil || kind != websocket.MessageBinary {
		t.Fatal("candidate announcement and binary must be adjacent", err)
	}
	candidate := parseFrame(raw)
	if candidate == nil {
		t.Fatal("candidate TSF3 frame missing")
	}
	mustMedia(t, notice["frameSequence"] == fmt.Sprint(candidate.sequence) && notice["streamEpoch"] == fmt.Sprint(candidate.epoch) && notice["requestId"] == "handoff-request")
	var emitted []byte
	processWait(t, 2*time.Second, func() bool {
		r.fixture.mu.Lock()
		defer r.fixture.mu.Unlock()
		emitted = append([]byte(nil), r.fixture.candidateSent...)
		return emitted != nil
	})
	mustMedia(t, len(raw) >= 93 && len(emitted) >= 93 && bytes.Equal(raw[:37], emitted[:37]) && bytes.Equal(raw[93:], emitted[93:]))
	_, valid := candidate.visualAge(time.Now().UnixMicro())
	until, _ := intValue(notice["ackDeadlineUnixMillis"])
	_, actorPresent := notice["actorId"]
	_, phoneDeadlinePresent := notice["ackDeadlinePhoneUptimeMillis"]
	mustMedia(t, valid && until > time.Now().UnixMilli() && !actorPresent && !phoneDeadlinePresent)
	r.fixture.check(t)
}
