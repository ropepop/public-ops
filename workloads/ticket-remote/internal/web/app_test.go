package web

import (
	"testing"

	"github.com/ropepop/ops/workloads/ticket-remote/internal/config"
	"github.com/ropepop/ops/workloads/ticket-remote/internal/phone"
)

func TestSnapshotCacheIsolatesCallerMutationAndRedaction(t *testing.T) {
	const owner = "user@example.invalid"
	input := Snapshot{
		"ticket": map[string]any{"id": "fixture"},
		"members": []any{
			map[string]any{"email": owner, "role": "owner", "active": true, "accountScopeId": "synthetic-owner-scope"},
			map[string]any{"email": "user@example.invalid", "role": "member", "active": true},
		},
		"phone":             map[string]any{"id": "previous", "healthJson": "original"},
		"pageActivityDaily": []any{map[string]any{"day": "2026-10-23"}},
	}
	a := &App{backend: config.PhoneBackend{ID: "active", AttachName: "Active phone", BaseURL: "http://synthetic.invalid"}, relay: phone.NewRelay(phone.RelayConfig{})}
	a.cacheSnapshot(input)
	object(array(input["members"])[0])["active"] = false
	object(input["phone"])["healthJson"] = "caller mutation"
	delete(input, "pageActivityDaily")

	first := a.cachedSnapshot()
	if !first.Owner(owner) || text(object(first["phone"]), "healthJson") != "original" || len(array(first["pageActivityDaily"])) != 1 {
		t.Fatal("cache retained aliases to its writer's mutable data")
	}
	overlaid := a.withActiveBackend(first)
	p := object(overlaid["phone"])
	if text(p, "id") != "active" || text(p, "attachName") != "Active phone" || text(p, "baseUrl") != "http://synthetic.invalid" || text(p, "desiredState") != "idle" {
		t.Fatalf("active backend overlay is incomplete: %v", p)
	}
	if _, exists := p["healthJson"]; exists {
		t.Fatal("previous backend health survived a backend change")
	}
	statisticsView := statistics(overlaid)
	if text(object(array(statisticsView["members"])[1]), "accountScopeId") == "" {
		t.Fatal("statistics did not fill the missing member scope")
	}
	redacted := redactStatistics(overlaid)
	if _, exists := redacted["pageActivityDaily"]; exists {
		t.Fatal("redaction retained private statistics")
	}
	if _, exists := object(array(redacted["members"])[0])["accountScopeId"]; exists {
		t.Fatal("redaction retained the private member scope")
	}
	if text(object(array(overlaid["members"])[0]), "accountScopeId") != "synthetic-owner-scope" || text(object(array(overlaid["members"])[1]), "accountScopeId") != "" || len(array(overlaid["pageActivityDaily"])) != 1 {
		t.Fatal("statistics or redaction changed their source snapshot")
	}
	object(array(first["members"])[0])["active"] = false
	delete(first, "pageActivityDaily")
	second := a.cachedSnapshot()
	if !second.Owner(owner) || text(object(second["phone"]), "id") != "previous" || text(object(second["phone"]), "healthJson") != "original" || len(array(second["pageActivityDaily"])) != 1 {
		t.Fatal("request mutation or overlay changed the shared cache")
	}
}
