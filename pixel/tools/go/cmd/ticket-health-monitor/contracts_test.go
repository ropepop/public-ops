package main

import (
	"bytes"
	"encoding/json"
	"encoding/pem"
	"net/http"
	"net/http/httptest"
	"os"
	"path/filepath"
	"strings"
	"testing"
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
	paused := fixtureHealth(t)
	paused["ticketState"].(map[string]any)["lastReason"] = "ticket_goal_observation_paused"
	if get(selectPixelHealth(paused), "ticket_goal_observation") != "paused" {
		t.Fatal("the fixed paused-observation reason was not preserved")
	}
	paused["ticketState"].(map[string]any)["lastReason"] = "private fixture reason"
	if get(selectPixelHealth(paused), "ticket_goal_observation") != "unknown" {
		t.Fatal("arbitrary reasons must not supply the warmth exception")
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
