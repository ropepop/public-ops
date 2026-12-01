package web

import (
	"strings"
	"testing"
)

func TestAdminHealthRedactionPreservesSource(t *testing.T) {
	raw := `{"details":{"controlCodeRequest":{"value":"private-code","status":"ready"}}}`
	source := Snapshot{"phone": map[string]any{"healthJson": raw}}
	safe := text(object(redactStatistics(source)["phone"]), "healthJson")
	if strings.Contains(safe, "private-code") || !strings.Contains(safe, "ready") {
		t.Fatalf("unsafe or unusable health: %q", safe)
	}
	if text(object(source["phone"]), "healthJson") != raw {
		t.Fatal("redaction changed its source snapshot")
	}
}
