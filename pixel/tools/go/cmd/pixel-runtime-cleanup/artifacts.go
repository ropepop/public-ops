package main

func (owner *cleanup) artifacts() {
	notifier := joined(owner.termux, "telegram-train-app/workloads/site-notifications/.artifacts/site-notifier")
	owner.retainNewest(notifier, "site-notifier-bundle-site-notifier-", true)
	local := joined(owner.termux, "telegram-train-app/orchestrator/.artifacts/runtime-local")
	owner.retainNewest(local, "", false)
	owner.retainNewest(owner.termux, "site-notifications-build", false)
	first := []string{"-mindepth", "1", "-maxdepth", "1"}
	for _, row := range []struct {
		detail string
		tail   []string
	}{
		{"pixel_orchestrator_runtime_dir", []string{"-type", "d", "-name", "pixel-orchestrator-runtime-*"}},
		{"orchestrator_runtime_dir", []string{"-type", "d", "-name", "orchestrator-runtime-*"}},
		{"site_notifier_build_dir", []string{"-type", "d", "-name", "site-notifications-build*"}},
		{"ticket_capture_dir", []string{"-type", "d", "(", "-name", "ticket-poll-*", "-o", "-name", "ticket-capture-*", ")"}},
		{"runtime_bundle", []string{"-type", "f", "(", "-name", "adguardhome-rootfs*.tar", "-o", "-name", "*-rootfs-*.tar", "-o", "-name", "dropbear-bundle*.tar", "-o", "-name", "tailscale-bundle*.tar", "-o", "-name", "site-notifier-bundle*.tar", "-o", "-name", "source-site-notifier-*.tar", "-o", "-name", "train-bot-bundle*.tar", "-o", "-name", "satiksme-bot-bundle*.tar", "-o", "-name", "subscription-bot-bundle*.tar", "-o", "-name", "pixel-orchestrator-runtime-*.tar", ")"}},
		{"debug_apk", []string{"-type", "f", "(", "-name", "*-debug.apk", "-o", "-name", "app-debug.apk", "-o", "-name", "pixel-orchestrator*.apk", ")"}},
		{"ticket_capture_file", []string{"-type", "f", "(", "-name", "ticket-poll-*", "-o", "-name", "ticket-capture-*", "-o", "-name", "pixel-ticket-*capture*", ")"}},
	} {
		owner.oldScan("tmp_artifact", row.detail, owner.temporary, append(append([]string{}, first...), row.tail...), owner.artifactAge)
	}
	for _, row := range []struct {
		category, detail, root string
		tail                   []string
	}{
		{"app_cache", "runtime_artifact_cache", joined(owner.cache, "runtime-artifacts"), []string{"(", "-type", "f", "-o", "-type", "d", ")"}},
		{"app_cache", "staged_asset_temp", owner.cache, []string{"-type", "f", "-name", "asset-stage-*"}},
		{"app_cache", "cache_temp", owner.cache, []string{"-type", "f", "-name", "*.tmp"}},
		{"runtime_artifact", "runtime_manifest_artifacts", joined(owner.stack, "conf/runtime/artifacts"), []string{"-type", "f"}},
		{"runtime_artifact", "unreferenced_canonical_artifact", joined(owner.stack, "conf/runtime/artifacts/sha256"), []string{"-type", "f"}},
		{"termux_artifact", "site_notifier_artifact", notifier, []string{"-type", "f"}},
		{"termux_artifact", "site_notifier_component_release", joined(owner.termux, "telegram-train-app/workloads/site-notifications/.artifacts/component-releases"), []string{"-type", "d"}},
		{"termux_artifact", "orchestrator_runtime_local", local, []string{"-type", "d"}},
		{"termux_artifact", "site_notifier_build_dir", owner.termux, []string{"-type", "d", "-name", "site-notifications-build*"}},
	} {
		owner.oldScan(row.category, row.detail, row.root, append(append([]string{}, first...), row.tail...), owner.artifactAge)
	}
	owner.scan("support_bundle", "stale_private_support_archive", joined(owner.cache, "support-bundles"), []string{"-mindepth", "1", "-maxdepth", "1", "-type", "f", "(", "-name", "pixel-stack-support-*.zip", "-o", "-name", "*.zip.tmp", ")", "-mmin", "+1440"})
	owner.oldScan("component_artifact", "component_manifest_artifacts", joined(owner.stack, "conf/runtime/components"), []string{"-mindepth", "3", "-maxdepth", "3", "-type", "f", "-path", "*/artifacts/*"}, owner.artifactAge)
	for _, name := range []string{"train-bot", "satiksme-bot", "site-notifications", "subscription-bot"} {
		owner.oldScan("release_dir", "non_current_release", joined(owner.stack, "apps/"+name+"/releases"), append(append([]string{}, first...), "-type", "d"), owner.artifactAge)
	}
	owner.oldScan("cleanup_report", "old_cleanup_report", joined(owner.stack, "logs/events"), append(append([]string{}, first...), "-type", "f", "-name", "cleanup-*.json"), owner.logAge)
	for _, name := range []string{"dnscrypt-static-test.log", "manual-dns-start.log", "manual-dns-stop.log", "pihole-rooted-boot.log", "pihole-rooted-runtime.log", "pihole-rooted-service-loop.log", "pixel-dns-start-manual.log", "vpn-break-glass.log"} {
		owner.oldScan("legacy_log", "legacy_debug_log", joined(owner.stack, "logs"), append(append([]string{}, first...), "-type", "f", "-name", name), owner.logAge)
	}
}

func (owner *cleanup) maintainRetiredDNS() {
	if !owner.retiredDNS {
		return
	}
	root := joined(owner.stack, "chroots/adguardhome")
	logs := joined(root, "var/log/adguardhome")
	if effect([]string{"pidof", "AdGuardHome", "pihole-FTL", "dnsmasq"}, true) || effect([]string{"pgrep", "-f", "[A]dGuardHome|[p]ihole-FTL|[p]ihole-rooted"}, true) {
		record("SKIP", "retired_dns_log", cleanupBytes(logs), logs, "runtime_still_active")
		return
	}
	for _, path := range []string{joined(root, "opt/adguardhome/work/data/querylog.json"), joined(owner.stack, "state/adguardhome/work/data/querylog.json")} {
		owner.delete("retired_dns_log", path, "retired_query_history")
		owner.delete("retired_dns_log", path+".1", "retired_query_history_rotation")
	}
	for _, row := range []struct{ name, detail string }{
		{"adguardhome-runtime.log", "retired_service_runtime_log"},
		{"adguardhome-service-loop.log", "retired_service_loop_log"},
	} {
		path := joined(joined(owner.stack, "logs"), row.name)
		owner.delete("retired_dns_log", path, row.detail)
		owner.delete("retired_dns_log", path+".1", row.detail+"_rotation")
	}
	for _, name := range []string{"adguardhome-runtime.log", "adguardhome.log", "doh-server.log", "nginx-access.log", "nginx-error.log", "nginx-doh-access.log", "remote-watchdog.log", "remote-nginx-access.log", "remote-nginx-error.log", "remote-nginx-doh-access.log", "remote-nginx-dot-access.log", "doh-identity-web.log", "train-bot-cloudflared.log"} {
		owner.delete("retired_dns_log", joined(logs, name), "retired_disabled_service_log")
		owner.delete("retired_dns_log", joined(logs, name+".1"), "retired_disabled_service_log_rotation")
	}
	owner.scan("retired_dns_log", "retired_start_attempt_log", logs, []string{"-mindepth", "1", "-maxdepth", "1", "-type", "f", "-name", "adguardhome-start-attempt-*.log"})
	for _, row := range []struct {
		directory string
		names     []string
	}{
		{"pihole", []string{"pihole.log", "FTL.log"}},
		{"pihole-rooted", []string{"doh-server.log", "nginx-access.log", "nginx-doh-access.log", "nginx-error.log"}},
	} {
		for _, name := range row.names {
			for _, suffix := range []string{"", ".1"} {
				owner.delete("retired_dns_log", joined(owner.stack, "chroots/pihole/var/log/"+row.directory+"/"+name+suffix), "retired_disabled_service_log")
			}
		}
	}
}

func (owner *cleanup) run() {
	if !owner.frequent {
		owner.artifacts()
	}
	owner.scan("action_result", "unconsumed_action_result", joined(owner.stack, "run/orchestrator-action-results"), []string{"-mindepth", "1", "-maxdepth", "1", "-type", "f", "-name", "*.json", "-mmin", "+1440"})
	owner.maintainLogs()
	owner.maintainDB()
	if owner.frequent {
		record("OBSERVE", "superuser_log_db", owner.dbBytes(), owner.db, "after_maintenance")
		record("OBSERVE", "runtime_log_total", owner.logTotal(true), joined(owner.stack, "logs"), "after_maintenance")
	} else {
		owner.maintainRetiredDNS()
	}
}
