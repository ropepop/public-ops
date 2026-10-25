package main

import (
	"bytes"
	"encoding/json"
	"encoding/pem"
	"net/http"
	"net/http/httptest"
	"os"
	"path/filepath"
	"reflect"
	"strings"
	"testing"
	"time"
)

func fixtureHealth(t *testing.T) object {
	t.Helper()
	var h object
	decoder := json.NewDecoder(strings.NewReader(`{"ok":true,"sessionState":"live","streamActive":true,"streamVerdict":"live","hardwareH264":{"active":true,"available":true,"lastVisibilityCheckResult":"visible"},"recovery":{"streamStage":"healthy","lastStreamRecoveryResult":"none","lastStreamRecoveryFailureReason":null},"ticketState":{"state":"live"},"viviState":{"state":"TICKET_DETAIL"},"streamPipeline":{"videoClients":1,"lastFrameSentAgoMillis":100}}`))
	decoder.UseNumber()
	err := decoder.Decode(&h)
	if err != nil {
		t.Fatal(err)
	}
	return h
}

func TestCurrentHealthAdmissionAndRedaction(t *testing.T) {
	if !pixelContract(fixtureHealth(t)) {
		t.Fatal("current healthy report rejected")
	}
	h := fixtureHealth(t)
	h["visibleFrame"] = object{"lastFrameAgoMillis": 60000}
	h["streamPipeline"].(map[string]any)["encoderRunning"] = false
	selected := selectPixelHealth(h)
	if !pixelContract(h) || selected["visible_frame_age_millis"] != int64(100) || get(selected, "stream_pipeline", "encoder_running") != true {
		t.Fatal("noncanonical fields overrode the current frame or encoder owner", selected)
	}
	delete(h["streamPipeline"].(map[string]any), "lastFrameSentAgoMillis")
	if pixelContract(h) {
		t.Fatal("a redundant frame copy concealed missing canonical frame age")
	}
	for _, row := range []struct {
		path  []string
		value any
	}{
		{[]string{"ok"}, "true"}, {[]string{"streamActive"}, 1}, {[]string{"sessionState"}, "private-state"},
		{[]string{"hardwareH264", "active"}, "true"}, {[]string{"hardwareH264", "available"}, nil},
		{[]string{"streamPipeline", "videoClients"}, -1}, {[]string{"streamPipeline", "lastFrameSentAgoMillis"}, "100"},
		{[]string{"recovery", "lastStreamRecoveryFailureReason"}, 42}, {[]string{"recovery", "lastDesiredRecoveryFailureReason"}, 42},
		{[]string{"ticketState", "state"}, "private-state"},
	} {
		h := fixtureHealth(t)
		owner := h
		for _, part := range row.path[:len(row.path)-1] {
			owner = owner[part].(map[string]any)
		}
		owner[row.path[len(row.path)-1]] = row.value
		if pixelContract(h) {
			t.Fatalf("malformed health admitted: %v", row.path)
		}
	}
	h = fixtureHealth(t)
	h["sessionState"] = "safe_but_unapproved"
	h["streamVerdict"] = "private user@example.invalid"
	h["ticketState"].(map[string]any)["state"] = "made_up"
	h["viviState"].(map[string]any)["state"] = "PRIVATE_SCREEN"
	h["hardwareH264"].(map[string]any)["lastVisibilityCheckResult"] = "secret_state"
	h["recovery"].(map[string]any)["lastStreamRecoveryFailureReason"] = "private user@example.invalid"
	h["recovery"].(map[string]any)["lastDesiredRecoveryFailureReason"] = "private user@example.invalid"
	selected = selectPixelHealth(h)
	raw, _ := json.Marshal(selected)
	for _, forbidden := range []string{"user@example.invalid", "safe_but_unapproved", "secret_state", "PRIVATE_SCREEN"} {
		if bytes.Contains(raw, []byte(forbidden)) {
			t.Fatalf("private health leaked: %s", raw)
		}
	}
	if selected["session_state"] != "other" || selected["stream_verdict"] != "other" || selected["ticket_state"] != "other" || get(selected, "hardware_h264", "visibility") != "other" || get(selected, "vivi_state") != "OTHER_VIVI" || get(selected, "recovery", "desired_failure") != "reported" || get(selected, "recovery", "stream_failure") != "reported" {
		t.Fatal(selected)
	}
}

func TestLifecycleSummaryKeepsCountsWithoutArguments(t *testing.T) {
	input := "PID PPID ELAPSED STAT NAME ARGS\n5983 814 12:28:28 Ss sh sh /data/local/pixel-stack/bin/pixel-ticket-start.sh\n9443 814 12:28:05 Ss sh sh /data/local/pixel-stack/bin/pixel-ticket-stop.sh\n9567 9443 12:28:03 R tr tr \\000\n9568 5983 12:28:03 R tr tr \\000\n222 1 00:00:30 S sh sh /data/local/pixel-stack/bin/pixel-ticket-start.sh\n333 1 4-01:02:03 S unrelated private user@example.invalid\n"
	got := lifecycle(input)
	expected := object{"ok": true, "stuck_helper_count": 2, "stuck_start_stop_count": 2, "oldest_age_seconds": int64(44908)}
	if !reflect.DeepEqual(got, expected) {
		t.Fatalf("%v, want %v", got, expected)
	}
	got = lifecycle("PID PPID ELAPSED STAT NAME ARGS\n9567 1 12:28:03 R tr tr \\000\n")
	if got["stuck_helper_count"] != 1 || got["oldest_age_seconds"] != int64(44883) {
		t.Fatal(got)
	}
}

func TestSQLTableWireCells(t *testing.T) {
	for _, row := range []struct {
		raw  string
		want []map[string]string
	}{
		{"desiredActive | viewerCount\n--------------+------------\nfalse | 0\n", []map[string]string{{"desiredActive": "false", "viewerCount": "0"}}},
		{"│ streamVerdict │ videoClients │\n├───────────────┼──────────────┤\n│ live │ 1 │\n", []map[string]string{{"streamVerdict": "live", "videoClients": "1"}}},
		{"status\n------\n\"succeeded\"\n\"pending\"\n", []map[string]string{{"status": "succeeded"}, {"status": "pending"}}},
		{"\"reason\"\n--------\n\"\"nested\"\"\n", []map[string]string{{"reason": "\"nested\""}}},
	} {
		_, got, malformed := sqlParts(row.raw)
		if malformed || !reflect.DeepEqual(got, row.want) {
			t.Fatalf("%q: %v %v", row.raw, got, malformed)
		}
	}
}

func TestTimestampAndWarmthBounds(t *testing.T) {
	now := time.Date(2026, 10, 25, 12, 0, 0, 0, time.UTC)
	for _, raw := range []string{"(none = ())", `(some = "")`, "null"} {
		got, err := optionalFrameAge(raw, now)
		if err != nil || got != nil {
			t.Fatal(raw, got, err)
		}
	}
	got, err := optionalFrameAge(`(some = "2026-10-25T11:59:56.999Z")`, now)
	if err != nil || got != int64(3001) {
		t.Fatal(got, err)
	}
	for _, raw := range []string{`(some = 123)`, `(some = "invalid")`, `(other = ())`} {
		if _, err := optionalFrameAge(raw, now); err == nil {
			t.Fatal("invalid timestamp admitted", raw)
		}
	}
	for _, row := range []struct {
		count  int
		expiry string
	}{
		{0, now.Format(time.RFC3339)}, {1, ""}, {1, now.Add(31 * time.Minute).Format(time.RFC3339)},
		{1, now.Add(-time.Second).Format(time.RFC3339)}, {-1, ""},
	} {
		_, err := pageWarm(object{"pageOpenWarm": object{"retainedSessions": row.count, "expiresAt": row.expiry}}, now.Format(time.RFC3339), now)
		if err == nil {
			t.Fatal("unbounded warmth admitted", row)
		}
	}
	input := object{"pageOpenWarm": object{"retainedSessions": 1, "expiresAt": now.Add(time.Second).Format(time.RFC3339)}}
	warm, err := pageWarm(input, now.Format(time.RFC3339), now)
	if err != nil || get(warm, "remaining_millis") != int64(1000) {
		t.Fatal(warm, err)
	}
	warm, err = pageWarm(input, now.Format(time.RFC3339), now.Add(time.Second))
	if err != nil || get(warm, "remaining_millis") != int64(0) {
		t.Fatal(warm, err)
	}
}

func TestPublicProbeDoesNotFollowLogin(t *testing.T) {
	logins := 0
	server := httptest.NewTLSServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if r.URL.Path == "/login" {
			logins++
		}
		w.Header().Set("Location", "/api/v1/auth/start?returnTo=%2F")
		if r.URL.Path == "/wrong" {
			w.Header().Set("Location", "/login")
		}
		w.WriteHeader(http.StatusFound)
	}))
	defer server.Close()
	certificate := filepath.Join(t.TempDir(), "ca.pem")
	if err := os.WriteFile(certificate, pem.EncodeToMemory(&pem.Block{Type: "CERTIFICATE", Bytes: server.Certificate().Raw}), 0600); err != nil {
		t.Fatal(err)
	}
	t.Setenv("CURL_CA_BUNDLE", certificate)
	if !yes(get(httpProbe(server.URL, 302, 2), "ok")) || yes(get(httpProbe(server.URL, 200, 2), "ok")) || yes(get(httpProbe(server.URL+"/wrong", 302, 2), "ok")) || logins != 0 {
		t.Fatalf("followed login: %d", logins)
	}
}

func TestCurrentReportReplacementAndRetention(t *testing.T) {
	root := t.TempDir()
	output := filepath.Join(root, "state/latest.json")
	evidence := filepath.Join(root, "evidence")
	for _, stamp := range []string{"20260101T000001Z", "20260101T000002Z", "20260101T000003Z", "20260101T000000Z"} {
		if err := atomicWrite(filepath.Join(evidence, stamp, "summary.json"), object{"timestamp": stamp}); err != nil {
			t.Fatal(err)
		}
	}
	preserved := filepath.Join(evidence, "20260101T000000Z", "notes.txt")
	if err := os.WriteFile(preserved, []byte("keep"), 0600); err != nil {
		t.Fatal(err)
	}
	if err := writeReport(object{"timestamp": "2026-01-01T00:00:04Z", "status": "degraded", "viewer_mode": "unknown"}, output, evidence, 2); err != nil {
		t.Fatal(err)
	}
	for _, name := range []string{"20260101T000004Z", "20260101T000003Z"} {
		info, err := os.Stat(filepath.Join(evidence, name, "summary.json"))
		if err != nil || info.Mode().Perm() != 0644 {
			t.Fatal(name, info, err)
		}
	}
	if _, err := os.Stat(filepath.Join(evidence, "20260101T000002Z")); !os.IsNotExist(err) {
		t.Fatal("stale evidence retained", err)
	}
	if raw, err := os.ReadFile(preserved); err != nil || string(raw) != "keep" {
		t.Fatal("operator evidence changed", err)
	}
	if err := atomicWrite(output, object{"status": "healthy_idle"}); err != nil {
		t.Fatal(err)
	}
	info, err := os.Stat(output)
	if err != nil || info.Mode().Perm() != 0644 {
		t.Fatal(info, err)
	}
}

func TestRunnerBoundsActualOutput(t *testing.T) {
	if mode := os.Getenv("MONITOR_OUTPUT_FIXTURE"); mode != "" {
		out := bytes.Repeat([]byte("x"), captureLimit+131072)
		if mode == "invalid" {
			out = bytes.Repeat([]byte{0xff}, captureLimit+131072)
		}
		_, _ = os.Stdout.Write(out)
		_, _ = os.Stderr.Write(out)
		os.Exit(0)
	}
	exe, err := os.Executable()
	if err != nil {
		t.Fatal(err)
	}
	for _, mode := range []string{"ascii", "invalid"} {
		t.Setenv("MONITOR_OUTPUT_FIXTURE", mode)
		got := run([]string{exe, "-test.run=^TestRunnerBoundsActualOutput$"}, 10)
		if got.code != 0 || len(got.out) > captureLimit || len(got.out) == 0 {
			t.Fatal(mode, got.code, len(got.out))
		}
		if mode == "ascii" && !strings.EqualFold(got.out, strings.Repeat("x", captureLimit)) {
			t.Fatal("stdout was not bounded exactly")
		}
	}
}
