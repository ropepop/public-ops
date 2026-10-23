package web

import (
	"encoding/json"
	"testing"
)

func TestOpeningMetricsStayBoundedAndContentFree(t *testing.T) {
	detail, _ := json.Marshal(map[string]any{"firstReceivedMillis": 120, "firstDecodedMillis": 430, "firstDecodeDurationMillis": 12,
		"firstPresentedMillis": 450, "tenPresentedMillis": 9450, "openingClass": "cold", "receivedAt": -1,
		"privateTicket": "do not publish", "frameBytes": "private", "reconnects": 120001})
	raw, _ := json.Marshal(map[string]any{"type": "client_log", "event": "ticket_opening", "detail": string(detail)})
	event, fields := browserLog(raw)
	if event != "ticket_opening" || len(fields) != 6 {
		t.Fatalf("unexpected bounded opening projection: %v", fields)
	}
	for _, key := range []string{"firstReceivedMillis", "firstDecodedMillis", "firstDecodeDurationMillis", "firstPresentedMillis", "tenPresentedMillis"} {
		if _, ok := fields[key]; !ok {
			t.Fatalf("missing measured stage %s", key)
		}
	}
}
