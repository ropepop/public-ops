use super::{
    request::RequestData,
    server::{Server, read_live_active},
    *,
};
use crate::{Result, time::Time};
use serde_json::{Value, json};
impl Server {
    pub async fn health(&self, req: &mut RequestData, path: &str, now: Time) -> Result<Reply> {
        let internal = path == "/internal/health";
        if internal {
            if !req.peer.ip().is_loopback() {
                return Ok(not_found());
            }
            if req.method != "GET" {
                return Ok(error(405, "method not allowed"));
            }
        } else if let Some(reply) = methods(&req.method, &["GET", "HEAD"]) {
            return Ok(reply);
        }
        if path == "/livez" {
            return Ok(json_reply(200, json!({"ok":true})));
        }
        let catalog = self.catalog.snapshot().status;
        let runtime = self.runtime.read().unwrap().clone();
        let db_error = if internal {
            match tokio::time::timeout(
                std::time::Duration::from_secs(2),
                self.reports.db.health_check(),
            )
            .await
            {
                Ok(Ok(())) => String::new(),
                Ok(Err(e)) => e.to_string(),
                Err(_) => "context deadline exceeded".into(),
            }
        } else {
            String::new()
        };
        let stale = catalog.loaded
            && !catalog.generated_at.is_zero()
            && (now - catalog.generated_at)
                .to_std()
                .is_ok_and(|age| age > self.catalog.refresh_after() * 2);
        let mut reasons = Vec::new();
        let mut ok = true;
        for (condition, reason, fatal) in [
            (!catalog.loaded, "catalog_unavailable", true),
            (internal && !db_error.is_empty(), "db_unwritable", true),
            (
                runtime.web_enabled && !runtime.web_listening,
                "web_not_listening",
                true,
            ),
            (
                !runtime.last_fatal_error.trim().is_empty(),
                "fatal_error",
                true,
            ),
            (
                !catalog.last_refresh_error.trim().is_empty(),
                "catalog_refresh_error",
                false,
            ),
            (catalog.loaded_from_fallback, "catalog_fallback", false),
            (stale, "catalog_stale", false),
            (runtime.telegram_errors > 0, "telegram_errors", false),
            (!runtime.dump_error.is_empty(), "report_dump_error", false),
            (runtime.dump_pending > 0, "report_dump_pending", false),
        ] {
            if condition {
                reasons.push(reason);
                if fatal {
                    ok = false;
                }
            }
        }
        if !internal {
            return Ok(json_reply(
                if ok { 200 } else { 503 },
                json!({"ok":ok,"degraded":!reasons.is_empty()}),
            ));
        }
        let mut analyzer =
            json!({"enabled":false,"dryRun":runtime.analyzer_dry_run,"sessionState":"disabled"});
        for key in [
            "lastCollectAttempt",
            "lastCollectSuccess",
            "lastCollectErrorAt",
            "lastMaintenanceAttempt",
            "lastMaintenanceSuccess",
            "lastMaintenanceErrorAt",
            "lastProcessAttempt",
            "lastProcessSuccess",
            "lastProcessErrorAt",
            "lastMaintenanceErrorCode",
            "lastBatchId",
            "lastBatchStatus",
            "selectedModel",
            "lastErrorCode",
            "modelCircuitOpenUntil",
        ] {
            analyzer[key] = Value::Null;
        }
        for key in [
            "consecutiveCollectErrors",
            "lastCollectedCount",
            "lastSkippedStale",
            "skippedStaleTotal",
            "lastExpiredPending",
            "expiredPendingTotal",
            "consecutiveMaintenanceErrors",
            "consecutiveProcessErrors",
            "staleBatchesRecovered",
        ] {
            analyzer[key] = json!(0);
        }
        let bundle = crate::bundle::read_active(&self.cfg.satiksme_web_bundle_dir)
            .ok()
            .flatten();
        let payload = json!({"ok":ok,"degraded":!reasons.is_empty(),"reasons":reasons,
            "version":{"display":format!("{} ({}, {})",crate::runtime::Runtime::baked(runtime.commit,"dev"),crate::runtime::Runtime::baked(runtime.build_time,"unknown"),crate::runtime::Runtime::baked(runtime.dirty,"unknown")),"commit":crate::runtime::Runtime::baked(runtime.commit,"dev"),"buildTime":crate::runtime::Runtime::baked(runtime.build_time,"unknown"),"dirty":crate::runtime::Runtime::baked(runtime.dirty,"unknown"),"releaseId":crate::runtime::Runtime::baked(runtime.release_id,"unknown"),"sourceSha256":crate::runtime::Runtime::baked(runtime.source_sha256,"unknown")},
            "runtime":{"instanceId":self.assets.instance,"startedAt":optional_time(runtime.started_at),"uptimeSeconds":if runtime.started_at.is_zero(){0}else{(now-runtime.started_at).num_seconds()},"lastFatalError":optional_text(&runtime.last_fatal_error)},
            "assets":{"appJsSha256":self.assets.hash("app.js"),"appCssSha256":self.assets.hash("app.css"),"liveClientSha256":self.assets.hash("live-client.js")},
            "catalog":{"loaded":catalog.loaded,"loadedFromFallback":catalog.loaded_from_fallback,"generatedAt":optional_time(catalog.generated_at),"lastRefreshAttempt":optional_time(catalog.last_refresh_attempt),"lastRefreshSuccess":optional_time(catalog.last_refresh_success),"lastRefreshError":optional_text(&catalog.last_refresh_error),"stopCount":catalog.stop_count,"routeCount":catalog.route_count,"stale":stale,"ageSeconds":if catalog.generated_at.is_zero(){Value::Null}else{json!((now-catalog.generated_at).num_seconds().max(0))}},
            "telegram":{"lastSuccessAt":optional_time(runtime.telegram_success),"lastErrorAt":optional_time(runtime.telegram_error_at),"consecutiveErrors":runtime.telegram_errors,"lastError":optional_text(&runtime.telegram_error),"lastUpdateId":runtime.telegram_update_id},
            "reportDump":{"pending":runtime.dump_pending,"lastSuccessAt":optional_time(runtime.dump_success),"lastAttemptAt":optional_time(runtime.dump_attempt),"lastError":optional_text(&runtime.dump_error)},"chatAnalyzer":analyzer,
            "db":{"writable":db_error.is_empty(),"error":optional_text(&db_error)},
            "web":{"enabled":runtime.web_enabled,"listening":runtime.web_listening,"bindAddr":runtime.web_bind_addr,"publicBaseUrl":self.cfg.satiksme_web_public_base_url,"telegramAuthMode":"login_js","runtimeSpacetimeEnabled":self.cfg.satiksme_runtime_spacetime_enabled,"browserSpacetimeEnabled":self.cfg.satiksme_web_spacetime_enabled&&!self.cfg.satiksme_web_spacetime_host.trim().is_empty()&&!self.cfg.satiksme_web_spacetime_database.trim().is_empty(),"browserDirectDataEnabled":self.direct(),"liveTransportSnapshotLookupEnabled":self.snapshot_lookup(),"liveTransportRealtimeEnabled":self.direct()},
            "bundle":bundle,"liveSnapshot":read_live_active(&self.cfg.satiksme_web_live_snapshot_dir).ok().flatten(),"catalogStops":catalog.stop_count});
        Ok(json_reply(if ok { 200 } else { 503 }, payload))
    }
}
fn optional_time(time: Time) -> Value {
    if time.is_zero() {
        Value::Null
    } else {
        json!(time.utc())
    }
}
fn optional_text(raw: &str) -> Value {
    let value = raw.trim();
    if value.is_empty() {
        Value::Null
    } else {
        json!(value)
    }
}
