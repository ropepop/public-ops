//! Public HTTP, asset and anonymous database contracts from the retained deploy owner.
mod public_http;
use public_http::{Response, Session};
use regex::Regex;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    env, fs,
    path::{Path, PathBuf},
    process,
};
type Result<T = ()> = std::result::Result<T, String>;
fn require(ok: bool, message: impl Into<String>) -> Result {
    if ok { Ok(()) } else { Err(message.into()) }
}
fn get<'a>(v: &'a Value, k: &str) -> &'a Value {
    v.get(k).unwrap_or(&Value::Null)
}
fn text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => "None".into(),
        Value::Bool(b) => if *b { "True" } else { "False" }.into(),
        _ => v.to_string(),
    }
}
fn field(v: &Value, k: &str) -> String {
    text(v.get(k).unwrap_or(&Value::String(String::new())))
        .trim()
        .into()
}
fn empty(v: &Value) -> bool {
    v.is_null()
        || v == ""
        || v.as_array().is_some_and(Vec::is_empty)
        || v.as_object().is_some_and(serde_json::Map::is_empty)
}
fn neutral(v: &Value) -> bool {
    empty(v) || v == false || v.as_f64() == Some(0.0)
}
fn parse(bytes: &[u8], label: &str) -> Result<Value> {
    serde_json::from_slice(bytes).map_err(|_| format!("{label} returned malformed JSON"))
}
fn quote(s: &str) -> String {
    s.as_bytes()
        .iter()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-._~".contains(b) {
                char::from(*b).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}
fn matches(pattern: &str, s: &str) -> bool {
    Regex::new(pattern)
        .expect("fixed validator pattern")
        .is_match(s)
}
fn opaque(v: &Value, prefix: &str) -> bool {
    let value = text(v);
    let Some(s) = value.trim().strip_prefix(prefix) else {
        return false;
    };
    s.len() == 8
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
fn no_internal(v: &Value) -> Result {
    match v {
        Value::Object(m) => {
            for (k, c) in m {
                require(
                    !["liveId", "nearbyStopIds", "liveRowId", "scopeKey"].contains(&k.as_str())
                        || neutral(c),
                    "public data exposes a non-empty internal compatibility field",
                )?;
                no_internal(c)?;
            }
        }
        Value::Array(a) => {
            for c in a {
                no_internal(c)?;
            }
        }
        _ => {}
    }
    Ok(())
}
fn read_config(path: &str, workload: &str) -> Result<(String, String)> {
    let s = fs::read_to_string(path)
        .map_err(|_| format!("{workload} Spacetime validation config cannot be read"))?;
    let line_breaks = Regex::new(r"\r\n|[\n\r\x0b\x0c\x1c-\x1e\x{85}\x{2028}\x{2029}]").unwrap();
    let lines: Vec<_> = line_breaks.split(&s).map(str::trim).collect();
    require(
        lines.len() >= 2 && !lines[0].is_empty() && !lines[1].is_empty(),
        format!("{workload}_bot container did not expose Spacetime validation config"),
    )?;
    Ok((lines[0].trim_end_matches('/').into(), quote(lines[1])))
}
fn rows(session: &mut Session, path: &str, table: &str) -> Result<Vec<Value>> {
    let r = session.post_plain(path, &format!("SELECT * FROM {table}"))?;
    require(
        (200..300).contains(&r.status),
        format!("anonymous SQL could not inspect {table}: HTTP {}", r.status),
    )?;
    let statements = parse(&r.body, table)?;
    let statements = statements
        .as_array()
        .ok_or_else(|| format!("anonymous SQL returned malformed {table} data"))?;
    let mut rows = Vec::new();
    for statement in statements {
        require(
            statement.is_object(),
            format!("anonymous SQL returned malformed {table} statement"),
        )?;
        let empty_schema = json!({});
        let empty_rows = json!([]);
        let empty_name = Value::String(String::new());
        let schema = statement.get("schema").unwrap_or(&empty_schema);
        require(
            schema.is_object(),
            format!("anonymous SQL returned malformed {table} schema"),
        )?;
        let names = schema
            .get("elements")
            .unwrap_or(&empty_rows)
            .as_array()
            .ok_or_else(|| format!("anonymous SQL returned malformed {table} schema"))?
            .iter()
            .map(|e| {
                let n = e.get("name").unwrap_or(&empty_name);
                let n = if n.is_object() {
                    n.get("some")
                        .or_else(|| n.get("Some"))
                        .unwrap_or(&empty_name)
                } else {
                    n
                };
                text(n)
            })
            .collect::<Vec<_>>();
        let values = statement
            .get("rows")
            .unwrap_or(&empty_rows)
            .as_array()
            .ok_or_else(|| format!("anonymous SQL returned malformed {table} rows"))?;
        for value in values {
            let a = value
                .as_array()
                .ok_or_else(|| format!("anonymous SQL returned malformed {table} row"))?;
            require(
                a.len() == names.len(),
                format!("anonymous SQL returned malformed {table} row"),
            )?;
            rows.push(Value::Object(
                names.iter().cloned().zip(a.iter().cloned()).collect(),
            ));
        }
    }
    Ok(rows)
}
fn anonymous(workload: &str, config: &str, page: Option<&str>) -> Result {
    if workload == "train" {
        let html = fs::read_to_string(page.ok_or("train anonymous validation requires its page")?)
            .map_err(|_| "public page cannot be read")?;
        for name in ["spacetimeHost", "spacetimeDatabase"] {
            let re = Regex::new(&format!(r#"{name}:\s*"([^"]*)""#)).unwrap();
            let m = re
                .captures(&html)
                .ok_or("public page missing explicit empty spacetime host/database fields")?;
            require(
                m[1].trim().is_empty(),
                "public page exposes spacetime host/database config",
            )?;
        }
    }
    let (host, db) = read_config(config, workload)?;
    let mut session = Session::new(&host)?;
    let base = format!("/v1/database/{db}");
    let sql = format!("{base}/sql");
    let private: &[&str] = if workload == "train" {
        &[
            "trainbot_service_day",
            "trainbot_trip",
            "trainbot_activity",
            "trainbot_feed_event",
            "trainbot_import_chunk",
        ]
    } else {
        &[
            "satiksmebot_live_viewer_state",
            "satiksmebot_reporter_identity",
            "satiksmebot_stop_sighting",
            "satiksmebot_vehicle_sighting",
            "satiksmebot_area_report",
            "satiksmebot_incident_vote",
            "satiksmebot_incident_vote_event",
            "satiksmebot_incident_comment",
            "satiksmebot_report_dump",
            "satiksmebot_report_dedupe",
            "satiksmebot_import_chunk",
            "satiksmebot_chat_analyzer_checkpoint",
            "satiksmebot_chat_analyzer_message",
            "satiksmebot_chat_analyzer_batch",
            "satiksmebot_chat_analyzer_batch_message",
        ]
    };
    for table in private {
        let r = session.post_plain(&sql, &format!("SELECT * FROM {table} WHERE 1 = 0"))?;
        require(
            !(200..300).contains(&r.status),
            format!(
                "anonymous SQL unexpectedly reached private table {table}: {}",
                r.status
            ),
        )?;
    }
    if workload == "train" {
        for table in [
            "trainbot_trip_public",
            "trainbot_trip_timeline_bucket",
            "trainbot_incident_event",
        ] {
            let r = session.post_plain(&sql, &format!("SELECT * FROM {table} WHERE 1 = 0"))?;
            require(
                (200..300).contains(&r.status),
                format!(
                    "anonymous SQL could not inspect public train table {table}: {}",
                    r.status
                ),
            )?;
            let body = String::from_utf8_lossy(&r.body);
            for key in [
                "sourceVersion",
                "signal",
                "stableId",
                "telegramUserId",
                "payloadJson",
                "nonceHash",
            ] {
                require(
                    !body.contains(key),
                    format!("public train table {table} exposes {key}"),
                )?;
            }
        }
        for table in [
            "trainbot_my_profile",
            "trainbot_my_favorites",
            "trainbot_my_current_ride",
            "trainbot_my_train_prefs",
            "trainbot_my_incident_votes",
        ] {
            let r = session.post_plain(&sql, &format!("SELECT * FROM {table}"))?;
            if !(200..300).contains(&r.status) {
                continue;
            }
            let body = String::from_utf8_lossy(&r.body);
            require(
                !body.contains("telegram:"),
                format!("anonymous train view {table} returned Telegram-backed user data"),
            )?;
            for key in ["stableId", "nickname", "trainInstanceId", "incidentId"] {
                require(
                    !matches(&format!(r#""{key}"\s*:\s*"[^"]+"#), &body),
                    format!("anonymous train view {table} returned user data field {key}"),
                )?;
            }
        }
    } else {
        require(
            rows(&mut session, &sql, "satiksmebot_live_viewer_heartbeat")?.is_empty(),
            "legacy public viewer heartbeat table is not empty",
        )?;
        for row in rows(&mut session, &sql, "satiksmebot_stop_catalog")? {
            require(
                neutral(get(&row, "liveId")) && neutral(get(&row, "nearbyStopIds")),
                "public stop catalog exposes internal compatibility data",
            )?;
        }
        for row in rows(&mut session, &sql, "satiksmebot_public_live_snapshot_state")? {
            for key in [
                "hash",
                "publishedAt",
                "lastSuccessAt",
                "lastAttemptAt",
                "status",
                "consecutiveFailures",
                "vehicleCount",
            ] {
                require(
                    neutral(get(&row, key)),
                    "public live snapshot state exposes internal diagnostic data",
                )?;
            }
        }
        for (table, prefix) in [
            ("satiksmebot_public_stop_sighting", "stop-report:pub-"),
            ("satiksmebot_public_vehicle_sighting", "vehicle-report:pub-"),
            ("satiksmebot_public_area_report", "area-report:pub-"),
        ] {
            for row in rows(&mut session, &sql, table)? {
                require(
                    opaque(get(&row, "id"), prefix),
                    format!("direct public {table} id is not opaque"),
                )?;
                if table.contains("vehicle") {
                    require(
                        opaque(get(&row, "incidentId"), "vehicle:pub-"),
                        "direct public vehicle incident id is not opaque",
                    )?;
                    no_internal(&row)?;
                }
                if table.contains("area") {
                    require(
                        opaque(get(&row, "incidentId"), "area:pub-"),
                        "direct public area incident id is not opaque",
                    )?;
                    for key in ["latitude", "longitude"] {
                        let v = get(&row, key);
                        let coordinate = v
                            .as_f64()
                            .or_else(|| v.as_str().and_then(|s| s.parse().ok()))
                            .or_else(|| v.as_bool().map(|b| 2001:db8::1rom(u8::from(b))))
                            .ok_or("direct public area report coordinate is malformed")?;
                        require(
                            coordinate.is_finite()
                                && (coordinate * 1000.0 - (coordinate * 1000.0).round()).abs()
                                    <= 1e-8,
                            "direct public area report coordinate is too precise",
                        )?;
                    }
                    let radius = get(&row, "radiusMeters");
                    let radius_ok = if let Some(text) = radius.as_str() {
                        // Python int accepts decimal integers, not decimal or
                        // exponent strings. Compare digits without an overflow
                        // limit, matching the old arbitrary-precision integer.
                        let text = text.trim().strip_prefix('+').unwrap_or(text.trim());
                        let digits = text.trim_start_matches('0');
                        !text.is_empty()
                            && text.bytes().all(|c| c.is_ascii_digit())
                            && (digits.len() > 3 || (digits.len() == 3 && digits >= "250"))
                    } else {
                        radius
                            .as_f64()
                            .is_some_and(|n| n.is_finite() && n.trunc() >= 250.0)
                    };
                    require(radius_ok, "direct public area report radius is too precise")?;
                }
            }
        }
        for row in rows(&mut session, &sql, "satiksmebot_public_incident")? {
            let scope = field(&row, "scope");
            if ["area", "vehicle"].contains(&scope.as_str()) {
                require(
                    opaque(get(&row, "id"), &format!("{scope}:pub-")),
                    "direct public incident id is not opaque",
                )?;
                require(
                    field(&row, "subjectId").is_empty(),
                    "direct public incident exposes an internal subject id",
                )?;
            }
            require(
                field(&row, "lastReporter") == "anonīmi",
                "direct public incident exposes a reporter identity",
            )?;
            no_internal(&row)?;
        }
        for (table, prefix) in [
            ("satiksmebot_public_incident_event", "incident-event:pub-"),
            (
                "satiksmebot_public_incident_comment",
                "incident-comment:pub-",
            ),
        ] {
            for row in rows(&mut session, &sql, table)? {
                require(
                    opaque(get(&row, "id"), prefix),
                    "direct public incident event/comment id is not opaque",
                )?;
                require(
                    field(&row, "nickname") == "anonīmi",
                    "direct public incident event/comment exposes a reporter identity",
                )?;
            }
        }
    }
    let calls: Vec<(&str, Value)> = if workload == "train" {
        vec![
            ("trainbot_bootstrap_me", json!([])),
            ("trainbot_get_current_ride", json!([])),
            (
                "trainbot_submit_report",
                json!(["audit-invalid-train", "INSPECTION_STARTED", "", ""]),
            ),
            (
                "trainbot_vote_incident",
                json!(["audit-invalid-incident", "ONGOING"]),
            ),
            (
                "trainbot_comment_incident",
                json!(["audit-invalid-incident", "audit"]),
            ),
            ("trainbot_service_get_schedule", json!(["1970-01-01"])),
            ("trainbot_service_list_activities", json!(["", "", "", ""])),
            (
                "trainbot_begin_service_day_import",
                json!(["audit-invalid-import", "1970-01-01", "audit"]),
            ),
            (
                "trainbot_run_trainbot_job",
                json!([{"scheduled_id":0,"scheduled_at":"1970-01-01T00:00:00Z","jobId":"audit-invalid-job","kind":"runtime_refresh","subjectId":"","serviceDate":"","createdAt":"1970-01-01T00:00:00Z","payloadJson":"{}"}]),
            ),
        ]
    } else {
        vec![
            ("satiksmebot_bootstrap_me", json!([])),
            (
                "satiksmebot_list_recent_reports",
                json!(["audit-invalid-no-mutate", 1]),
            ),
            (
                "satiksmebot_submit_stop_report",
                json!(["audit-invalid-no-mutate", "", ""]),
            ),
            (
                "satiksmebot_submit_vehicle_report",
                json!(["audit-invalid-stop", "bus", "1", "", "audit", 0, "", "", ""]),
            ),
            (
                "satiksmebot_submit_area_report",
                json!([56.9, 24.1, 100, "audit", "", ""]),
            ),
            (
                "satiksmebot_vote_incident",
                json!(["audit-invalid-no-mutate", "ONGOING"]),
            ),
            (
                "satiksmebot_comment_incident",
                json!(["audit-invalid-no-mutate", "audit"]),
            ),
            (
                "satiksmebot_heartbeat_live_viewer",
                json!(["audit-invalid-no-mutate", "public"]),
            ),
            (
                "satiksmebot_set_live_viewer_state",
                json!(["audit-invalid-no-mutate", "public", true]),
            ),
            ("satiksmebot_service_pending_report_dump_count", json!([])),
        ]
    };
    let forbidden: &[&str] = if workload == "train" {
        &[
            "active ride required",
            "duplicate report",
            "schedule import not found",
            "unsupported report signal",
        ]
    } else {
        &[
            "incident not found",
            "bundle identity",
            "stale bundle",
            "accepted",
            "deduped",
            "lastSeenAt",
        ]
    };
    for (name, args) in calls {
        let r = session.fetch(
            &format!("{base}/call/{}", quote(name)),
            "POST",
            Some(&args.to_string()),
            &[],
            true,
        )?;
        require(
            !(200..300).contains(&r.status),
            format!("anonymous call unexpectedly succeeded: {name} {}", r.status),
        )?;
        let body = String::from_utf8_lossy(&r.body);
        for marker in forbidden {
            require(
                !body.contains(marker),
                format!("anonymous call reached application logic before auth denial: {name}"),
            )?;
        }
    }
    Ok(())
}

fn body(r: &Response) -> String {
    String::from_utf8_lossy(&r.body).into_owned()
}
fn h<'a>(r: &'a Response, k: &str) -> &'a str {
    r.headers.get(k).map(String::as_str).unwrap_or("")
}
fn store(path: &str, r: &Response) -> Result {
    for key in ["cache-control", "cdn-cache-control"] {
        require(
            h(r, key).to_lowercase().contains("no-store"),
            format!("{path} missing no-store {key}"),
        )?;
    }
    Ok(())
}
fn index(path: &str, r: &Response) -> Result {
    require(
        h(r, "x-robots-tag") == "noindex, noarchive",
        format!("{path} unexpected X-Robots-Tag"),
    )
}
fn internal(path: &str, r: &Response, workload: &str) -> Result {
    require(
        !r.headers
            .keys()
            .any(|key| key.starts_with(&format!("x-{workload}-bot-"))),
        format!("{path} leaked internal {workload} header"),
    )
}
fn cors(path: &str, r: &Response) -> Result {
    for key in [
        "access-control-allow-origin",
        "access-control-allow-methods",
        "access-control-allow-headers",
    ] {
        require(
            h(r, key).is_empty(),
            format!("{path} unexpectedly sets {key}"),
        )?;
    }
    Ok(())
}
fn security(path: &str, r: &Response) -> Result {
    for key in [
        "strict-transport-security",
        "content-security-policy",
        "x-frame-options",
        "x-content-type-options",
        "referrer-policy",
        "permissions-policy",
    ] {
        require(
            !h(r, key).is_empty(),
            format!("{path} missing security header {key}"),
        )?;
    }
    require(
        h(r, "strict-transport-security") == "max-age=31536000",
        format!("{path} unexpected HSTS header"),
    )
}
fn immutable(path: &str, r: &Response) -> Result {
    for key in ["cache-control", "cdn-cache-control"] {
        let v = h(r, key).to_lowercase();
        require(
            v.contains("immutable") && v.contains("max-age=31536000"),
            format!("{path} missing immutable public asset cache in {key}"),
        )?;
    }
    Ok(())
}
fn json_cache(path: &str, r: &Response) -> Result {
    let value = h(r, "cache-control");
    let lower = value.to_lowercase();
    require(
        !lower.contains("immutable"),
        format!("{path} public JSON cache is immutable"),
    )?;
    if lower.contains("no-store") {
        return Ok(());
    }
    let re = Regex::new(r"max-age=(\d+)").unwrap();
    let m = re
        .captures(value)
        .ok_or_else(|| format!("{path} public JSON cache missing max-age/no-store"))?;
    require(
        m[1].parse::<u64>().is_ok_and(|v| v <= 60),
        format!("{path} public JSON max-age too large"),
    )
}
fn framing(path: &str, r: &Response, telegram: bool) -> Result {
    let csp = h(r, "content-security-policy");
    let sources: Vec<Vec<_>> = csp
        .split([',', '\n'])
        .flat_map(|p| p.split(';'))
        .map(|s| s.split_whitespace().collect::<Vec<_>>())
        .filter(|v| {
            v.first()
                .is_some_and(|s| s.eq_ignore_ascii_case("frame-ancestors"))
        })
        .map(|v| v[1..].to_vec())
        .collect();
    if telegram {
        require(
            h(r, "x-frame-options").is_empty(),
            format!("{path} blocks Telegram Web with X-Frame-Options"),
        )?;
        require(
            !sources.is_empty(),
            format!("{path} CSP does not allow Telegram Web framing"),
        )?;
        for source in sources {
            require(
                source.contains(&"https://web.telegram.org") && !source.contains(&"'none'"),
                format!("{path} has a conflicting frame-ancestors policy"),
            )?;
        }
    } else {
        require(
            h(r, "x-frame-options").eq_ignore_ascii_case("deny"),
            format!("{path} unexpected X-Frame-Options"),
        )?;
        require(
            sources.contains(&vec!["'none'"]),
            format!("{path} CSP does not deny framing"),
        )?;
    }
    Ok(())
}
fn shell_content(path: &str, r: &Response, workload: &str) -> Result {
    let csp = h(r, "content-security-policy");
    for (ok, reason) in [
        (!csp.contains("'unsafe-inline'"), "allows inline code"),
        (
            csp.contains("script-src 'self' 'nonce-"),
            "missing script nonce",
        ),
        (csp.contains("style-src 'self'"), "missing strict style-src"),
    ] {
        require(ok, format!("{path} CSP {reason}"))?;
    }
    let text = body(r);
    require(
        text.contains("<meta name=\"robots\" content=\"noindex, noarchive\">"),
        format!("{path} shell missing robots noindex meta"),
    )?;
    for needle in [
        "<meta property=\"og:",
        "<meta property='og:",
        "<meta name=\"twitter:",
        "<meta name='twitter:",
        "<meta name=\"description\"",
        "<meta name='description'",
    ] {
        require(
            !text.to_lowercase().contains(needle),
            format!("public shell exposes preview metadata: {path}"),
        )?;
    }
    if workload == "train" {
        require(
            !csp.contains("connect-src 'self' https: wss:"),
            format!("{path} CSP allows all HTTPS/WSS connections"),
        )?;
        require(
            matches(r#"<script\b[^>]*\bnonce=""#, &text),
            format!("{path} shell missing script nonce"),
        )?;
        require(
            !text.contains("sourceVersion"),
            format!("{path} shell exposes sourceVersion"),
        )?;
        for needle in [
            "<script data-cfasync=\"false\" nonce=\"",
            "<script data-cfasync=\"false\" defer src=\"/assets/vendor/leaflet.js",
            "<script data-cfasync=\"false\" defer src=\"/assets/external-feed.js",
            "<script data-cfasync=\"false\" defer src=\"/assets/app.js",
        ] {
            require(
                text.contains(needle),
                format!("{path} shell missing Cloudflare script-order guard"),
            )?;
        }
    } else {
        require(
            path == "/" || matches(r"<script\b[^>]*\bnonce=", &text),
            format!("{path} shell missing script nonce"),
        )?;
        for needle in [
            "\"spacetimeHost\"",
            "\"spacetimeDatabase\"",
            "/assets/live-client.js",
            "maincloud.spacetimedb.com",
        ] {
            require(
                !text.contains(needle),
                format!("{path} shell exposes browser-direct Spacetime config"),
            )?;
        }
    }
    Ok(())
}
fn strip_function(source: &str, name: &str) -> Result<String> {
    let marker = format!("\n  function {name}(");
    let start = source
        .find(&marker)
        .ok_or_else(|| format!("function {name} marker not found in release app.js"))?;
    let open = source[start..]
        .find('{')
        .map(|v| start + v)
        .ok_or_else(|| format!("function {name} opening brace not found"))?;
    let mut depth = 0;
    for (offset, c) in source[open..].char_indices() {
        if c == '{' {
            depth += 1
        } else if c == '}' {
            depth -= 1;
            if depth == 0 {
                let mut end = open + offset + 1;
                if source.as_bytes().get(end) == Some(&b'\n') {
                    end += 1
                }
                return Ok(format!("{}{}", &source[..start], &source[end..]));
            }
        }
    }
    Err(format!("function {name} closing brace not found"))
}
struct Probe {
    session: Session,
    workload: String,
    root: String,
    static_root: PathBuf,
    hashes: BTreeMap<String, String>,
}
impl Probe {
    fn new(workload: &str, root: &str, release: &str) -> Result<Self> {
        Ok(Self {
            session: Session::new(root)?,
            workload: workload.into(),
            root: root.into(),
            static_root: Path::new(release)
                .join(format!("workloads/{workload}-bot/internal/web/static")),
            hashes: BTreeMap::new(),
        })
    }
    fn request(
        &mut self,
        path: &str,
        method: &str,
        data: Option<&str>,
        headers: &[(&str, &str)],
        follow: bool,
    ) -> Result<Response> {
        self.session.fetch(path, method, data, headers, follow)
    }
    fn get(&mut self, path: &str) -> Result<Response> {
        self.request(path, "GET", None, &[], true)
    }
    fn status(
        &mut self,
        path: &str,
        method: &str,
        status: u16,
        data: Option<&str>,
        headers: &[(&str, &str)],
    ) -> Result<Response> {
        let r = self.request(path, method, data, headers, true)?;
        require(
            r.status == status,
            format!(
                "{method} {} returned {}, want {status}",
                path.split('?').next().unwrap_or(path),
                r.status
            ),
        )?;
        Ok(r)
    }
    fn json(&mut self, path: &str) -> Result<Value> {
        let r = self.status(path, "GET", 200, None, &[])?;
        internal(path, &r, &self.workload)?;
        index(path, &r)?;
        json_cache(path, &r)?;
        let v = parse(&r.body, path)?;
        if self.workload == "satiksme" {
            satiksme_json(path, &v)?;
        }
        Ok(v)
    }
    fn hash(&mut self, path: &str) -> Result<String> {
        if let Some(h) = self.hashes.get(path) {
            return Ok(h.clone());
        }
        let mut bytes = fs::read(self.static_root.join(path))
            .map_err(|_| format!("release asset {path} cannot be read"))?;
        if path == "app.js" {
            let source = String::from_utf8(bytes).map_err(|_| "release app.js is not UTF-8")?;
            let source = strip_function(&source, "resetStateForTest")?;
            let (start_marker, end_marker, tail) = if self.workload == "train" {
                (
                    "\n  if (typeof module === \"object\" && module.exports) {\n    const exported = {};",
                    "\n    module.exports = exported;\n  }\n})();",
                    "\n})();\n",
                )
            } else {
                (
                    "\n  var exported = {};\n  if (typeof module === \"object\" && module.exports) {",
                    "\n  return exported;\n});",
                    "\n  return {};\n});\n",
                )
            };
            let start = source
                .find(start_marker)
                .ok_or_else(|| format!("{} app test harness markers not found", self.workload))?;
            let end = source
                .rfind(end_marker)
                .ok_or_else(|| format!("{} app test harness markers not found", self.workload))?;
            require(end > start, "app test harness markers are inverted")?;
            bytes = (source[..start].to_owned() + tail).into_bytes();
        }
        let hash = format!("{:x}", Sha256::digest(bytes));
        self.hashes.insert(path.into(), hash.clone());
        Ok(hash)
    }
    fn assets(&mut self, root_body: &str) -> Result {
        let assets: &[&str] = if self.workload == "train" {
            &[
                "app.js",
                "app.css",
                "external-feed.js",
                "vendor/leaflet.js",
                "vendor/leaflet.css",
            ]
        } else {
            &[
                "app.js",
                "app.css",
                "leaflet/leaflet.js",
                "leaflet/leaflet.css",
            ]
        };
        for asset in assets {
            let hash = self.hash(asset)?;
            require(
                root_body.contains(&format!("/assets/{asset}?v={hash}")),
                format!("root shell does not reference release asset hash for {asset}"),
            )?;
            let path = format!("/assets/{asset}");
            let r = self.status(&path, "GET", 200, None, &[])?;
            internal(&path, &r, &self.workload)?;
            if self.workload == "train" && *asset == "app.js" {
                let text = body(&r);
                for pattern in [
                    r"(?i)(?:https?:)?//[^\s<>]+\.local(?:[:/?#]|$)",
                    r"(?i)\b[a-z0-9-]+(?:\.[a-z0-9-]+)*\.local(?:[:/?#]|$)",
                ] {
                    require(
                        !matches(pattern, &text),
                        "public app.js exposes private hostname",
                    )?;
                }
                for needle in [
                    "localhost",
                    "127.0.0.1",
                    "0.0.0.0",
                    "cloudflared",
                    "trycloudflare",
                    "cfargotunnel",
                    "argotunnel",
                ] {
                    require(
                        !text.contains(needle),
                        "public app.js exposes private hostname",
                    )?;
                }
            }
            require(
                format!("{:x}", Sha256::digest(&r.body)) == hash,
                format!("public asset {asset} hash does not match release hash"),
            )?;
            let versioned = format!("{path}?v={hash}");
            let r = self.status(&versioned, "GET", 200, None, &[])?;
            internal(&versioned, &r, &self.workload)?;
            security(&versioned, &r)?;
            index(&versioned, &r)?;
            immutable(&versioned, &r)?;
        }
        for asset in assets {
            let path = format!("/assets/{asset}");
            let r = self.status(&path, "GET", 200, None, &[("Range", "bytes=0-63")])?;
            store(&path, &r)?;
            index(&path, &r)?;
            internal(&path, &r, &self.workload)?;
            security(&path, &r)?;
            require(
                h(&r, "content-range").is_empty(),
                format!("{path} range request returned Content-Range"),
            )?;
        }
        Ok(())
    }
    fn shell(&mut self, path: &str, mode: &str, leaflet: bool, telegram: bool) -> Result {
        let r = self.status(path, "GET", 200, None, &[])?;
        store(path, &r)?;
        index(path, &r)?;
        let head = self.status(path, "HEAD", 200, None, &[])?;
        store(path, &head)?;
        index(path, &head)?;
        framing(path, &r, telegram)?;
        framing(path, &head, telegram)?;
        if self.workload == "satiksme" {
            internal(path, &r, &self.workload)?;
        }
        shell_content(path, &r, &self.workload)?;
        let text = body(&r);
        let marker = if self.workload == "train" {
            format!("mode: \"{mode}\"")
        } else {
            format!("\"mode\":\"{mode}\"")
        };
        require(
            text.contains(&marker),
            format!("{path} shell missing expected mode {mode}"),
        )?;
        for asset in ["app.js", "app.css"] {
            let hash = self.hash(asset)?;
            require(
                text.contains(&format!("/assets/{asset}?v={hash}")),
                format!("{path} shell does not reference release asset hash for {asset}"),
            )?;
        }
        if self.workload == "satiksme" {
            for asset in ["leaflet/leaflet.js", "leaflet/leaflet.css"] {
                let hash = self.hash(asset)?;
                let has = text.contains(&format!("/assets/{asset}?v={hash}"));
                require(
                    has == leaflet,
                    format!("{path} shell unexpected Leaflet asset {asset}"),
                )?;
            }
            require(
                text.contains("\"liveTransportViewerHeartbeatEnabled\":true"),
                format!("{path} shell missing public live viewer heartbeat writes"),
            )?;
            require(
                text.contains("\"telegramMiniApp\":true") == telegram,
                format!("{path} unexpected Telegram Mini App flag"),
            )?;
            if !telegram {
                require(
                    !text.contains("\"telegramMiniApp\""),
                    format!("{path} public shell exposes Telegram Mini App flag"),
                )?;
            }
        }
        require(
            !text.contains("telegram-login.js"),
            format!("{path} shell contains unexpected public login script"),
        )?;
        require(
            text.contains("telegram-web-app.js") == telegram,
            format!("{path} shell has unexpected Telegram WebApp script"),
        )?;
        Ok(())
    }
    fn missing(&mut self, path: &str, status: u16, noindex: bool) -> Result {
        let r = self.status(path, "GET", status, None, &[])?;
        store(path, &r)?;
        if noindex {
            index(path, &r)?;
        }
        Ok(())
    }
    fn methods(&mut self, path: &str, allow: &str, post: bool, no_store: bool) -> Result {
        let r = self.status(path, "HEAD", 200, None, &[])?;
        if no_store && allow.is_empty() {
            store(path, &r)?;
            internal(path, &r, &self.workload)?;
        }
        for method in if post {
            &["POST", "OPTIONS"][..]
        } else {
            &["OPTIONS"][..]
        } {
            let r = self.status(path, method, 405, (*method == "POST").then_some(""), &[])?;
            require(
                allow.is_empty() || h(&r, "allow") == allow,
                format!("{method} {path} unexpected Allow header"),
            )?;
            if no_store {
                store(path, &r)?;
            }
            cors(path, &r)?;
        }
        Ok(())
    }
    fn common(&mut self) -> Result {
        let r = self.status("/", "GET", 200, None, &[])?;
        store("/", &r)?;
        index("/", &r)?;
        security("/", &r)?;
        internal("/", &r, &self.workload)?;
        let head = self.status("/", "HEAD", 200, None, &[])?;
        store("/ HEAD", &head)?;
        index("/ HEAD", &head)?;
        security("/ HEAD", &head)?;
        if self.workload == "satiksme" {
            internal("/ HEAD", &head, &self.workload)?;
        }
        shell_content("/", &r, &self.workload)?;
        let text = body(&r);
        for marker in ["telegram-login.js", "telegram-web-app.js"] {
            require(
                !text.contains(marker),
                "root shell contains unexpected public script",
            )?;
        }
        self.assets(&text)?;
        let stale = if self.workload == "train" {
            [
                "a08517707053599dc09d4d2acf472823e8004ff9974ba9cb1c05c22adc5cefeb",
                "34d419df4452e674611f7b6e1e0edad66a4b80b15411604f8ef4defa54505809",
                "0fc720290bcf0817a48baf95a8b555b15c730399b5e0439fac0b2f00c352ccd0",
            ]
        } else {
            [
                "69ddc87459d415b408883c0c3bb7ff7b3f2e22908ac22d49eb63afdde4610130",
                "f3a074c862bb6b3615a67b892e4de1d2c8cec5875bba505c082afb8ed19160ad",
                "ab16173027320d77bea9d20493eb2184ba371c1cee5e52110a580802589ac1e2",
            ]
        };
        for (asset, saved) in [("app.js", &stale[..2]), ("app.css", &stale[2..])] {
            let hash = self.hash(asset)?;
            let changed = if hash.starts_with('0') { "1" } else { "0" }.to_owned() + &hash[1..];
            for old in std::iter::once(changed.as_str()).chain(saved.iter().copied()) {
                if old == hash {
                    continue;
                }
                let path = format!("/assets/{asset}?v={old}");
                let r = self.get(&path)?;
                if r.status == 200 && h(&r, "cf-cache-status").eq_ignore_ascii_case("hit") {
                    continue;
                }
                require(
                    [404, 410].contains(&r.status),
                    "stale query-versioned asset remained public",
                )?;
                store(&path, &r)?;
                index(&path, &r)?;
            }
        }
        let robots = self.status("/robots.txt", "GET", 200, None, &[])?;
        let head = self.status("/robots.txt", "HEAD", 200, None, &[])?;
        let lower = body(&robots).to_lowercase();
        if lower.contains("begin cloudflare managed content") {
            for marker in ["user-agent:", "content-signal:", "ai-train=no"] {
                require(
                    lower.contains(marker),
                    "Cloudflare-managed robots.txt missing expected signals",
                )?;
            }
        } else {
            store("/robots.txt", &robots)?;
            index("/robots.txt", &robots)?;
            store("/robots.txt HEAD", &head)?;
            index("/robots.txt HEAD", &head)?;
            require(
                lower.contains("user-agent:") && lower.contains("disallow: /"),
                "robots.txt does not deny indexing",
            )?;
        }
        let config = self.status("/api/v1/auth/telegram/config", "GET", 200, None, &[])?;
        require(
            h(&config, "strict-transport-security") == "max-age=31536000",
            "auth config unexpected HSTS",
        )?;
        let cookies = h(&config, "set-cookie");
        let login = if self.workload == "train" {
            cookies.split(';').next().unwrap_or("")
        } else {
            cookies
                .lines()
                .map(|s| s.split(';').next().unwrap_or(""))
                .find(|s| s.starts_with("satiksme_login_nonce="))
                .unwrap_or("")
        };
        if !login.is_empty() {
            let r = self.status(
                "/api/v1/auth/telegram/complete",
                "POST",
                401,
                Some(r#"{"idToken":"not.a.jwt"}"#),
                &[("Cookie", login)],
            )?;
            let text = body(&r);
            require(
                text.contains("invalid Telegram login"),
                "malformed Telegram login missing generic error",
            )?;
            for marker in [
                "decode",
                "base64",
                "issuer",
                "audience",
                "signature",
                "nonce",
                "id_token",
            ] {
                require(
                    !text.contains(marker),
                    "malformed Telegram login leaks validation detail",
                )?;
            }
        }
        for _ in 0..if self.workload == "train" { 3 } else { 1 } {
            let r = self.status(
                "/api/v1/auth/telegram",
                "POST",
                410,
                Some(r#"{"initData":"invalid"}"#),
                &[],
            )?;
            let text = body(&r);
            if self.workload == "train" {
                store("retired Telegram login", &r)?;
                require(
                    text.contains("/api/v1/auth/telegram/config"),
                    "legacy login missing config replacement flow",
                )?;
            }
            require(
                text.contains("/api/v1/auth/telegram/complete"),
                "legacy login missing complete replacement flow",
            )?;
            for marker in [
                "invalid Telegram login",
                "too many login attempts",
                "missing hash",
                "initData",
            ] {
                require(
                    !text.contains(marker),
                    "legacy malformed login leaks detail",
                )?;
            }
        }
        let me = self.status("/api/v1/me", "OPTIONS", 405, None, &[])?;
        require(
            h(&me, "allow") == "GET",
            "OPTIONS /api/v1/me unexpected Allow header",
        )?;
        store("/api/v1/me OPTIONS", &me)?;
        require(
            !body(&me).contains("missing session"),
            "OPTIONS /api/v1/me reached auth before method handling",
        )?;
        for path in ["/", "/assets/app.js"] {
            let r = self.status(path, "POST", 405, Some(""), &[])?;
            store(path, &r)?;
        }
        for path in ["/oidc/.well-known/openid-configuration", "/oidc/jwks.json"] {
            self.methods(path, "", false, true)?;
        }
        for (path, data, headers) in [
            (
                "/api/v1/auth/logout",
                None,
                vec![("Origin", "https://evil.example")],
            ),
            (
                "/api/v1/auth/telegram/complete",
                Some(r#"{"initData":"invalid"}"#),
                vec![("Origin", "https://evil.example")],
            ),
            (
                "/api/v1/auth/logout",
                None,
                vec![("Origin", "https://example.test")],
            ),
            (
                "/api/v1/auth/logout",
                None,
                vec![("Sec-Fetch-Site", "same-site")],
            ),
        ] {
            let r = self.status(path, "POST", 403, data, &headers)?;
            store(path, &r)?;
        }
        let app = self.status("/assets/app.js", "GET", 200, None, &[])?;
        let text = body(&app);
        let forbidden: &[&str] = if self.workload == "train" {
            &[
                "__test__",
                "\"__\" + \"test__\"",
                "test_ticket",
                "/auth/test",
                "stripTestTicketFromLocation",
            ]
        } else {
            &["__test__", "\"__\" + \"test__\"", "resetStateForTest"]
        };
        for marker in forbidden {
            require(
                !text.contains(marker),
                "production bundle exposes test harness marker",
            )?;
        }
        let js: &[&str] = if self.workload == "train" {
            &[
                "/assets/app.js",
                "/assets/external-feed.js",
                "/assets/vendor/leaflet.js",
            ]
        } else {
            &[
                "/assets/app.js",
                "/assets/live-client.js",
                "/assets/leaflet/leaflet.js",
            ]
        };
        for path in js {
            let r = self.get(path)?;
            if r.status == 200 {
                if self.workload == "train" {
                    internal(path, &r, &self.workload)?;
                }
                require(
                    !body(&r).contains("sourceMappingURL="),
                    "production JavaScript references unserved source map",
                )?;
            }
        }
        let unsafe_api = if self.workload == "train" {
            "feed"
        } else {
            "catalog"
        };
        for path in [
            "/assets/%2e%2e/app.js".into(),
            "/assets//app.js".into(),
            "/assets%5capp.js".into(),
            format!("/api%2fv1%2fpublic%2f{unsafe_api}"),
            format!("/api%5cv1%5cpublic%5c{unsafe_api}"),
        ] {
            self.status(&path, "GET", 400, None, &[])?;
        }
        Ok(())
    }
}
fn satiksme_json(path: &str, v: &Value) -> Result {
    fn walk(path: &str, v: &Value) -> Result {
        match v {
            Value::Object(m) => {
                for (k, c) in m {
                    require(
                        !["liveId", "nearbyStopIds", "liveRowId", "scopeKey"].contains(&k.as_str())
                            || empty(c),
                        format!("{path} exposes internal compatibility field {k}"),
                    )?;
                    if [
                        "updatedAt",
                        "generatedAt",
                        "createdAt",
                        "reportedAt",
                        "lastReportAt",
                        "publishedAt",
                    ]
                    .contains(&k.as_str())
                    {
                        require(
                            !c.as_str()
                                .is_some_and(|s| matches(r"T\d{2}:\d{2}:\d{2}\.\d+", s)),
                            format!("{path} exposes subsecond timestamp"),
                        )?;
                    }
                    walk(path, c)?;
                }
            }
            Value::Array(a) => {
                for c in a {
                    walk(path, c)?;
                }
            }
            _ => {}
        }
        Ok(())
    }
    walk(path, v)?;
    if let Some(vehicles) = get(v, "liveVehicles").as_array() {
        for vehicle in vehicles {
            if vehicle.is_object() {
                require(
                    field(vehicle, "id").matches(':').count() < 2,
                    format!("{path} live vehicle id looks like raw feed id"),
                )?;
            }
        }
    }
    Ok(())
}

fn health(probe: &mut Probe) -> Result {
    let r = probe.status("/api/v1/health", "GET", 200, None, &[])?;
    let v = parse(&r.body, "health")?;
    let m = v.as_object().ok_or("health payload is malformed")?;
    if probe.workload == "train" {
        require(
            m.len() == 1 && get(&v, "ok") == true,
            "health payload is not minimal",
        )?;
    } else {
        for key in [
            "runtime",
            "assets",
            "catalog",
            "telegram",
            "reportDump",
            "db",
            "web",
            "bundle",
            "liveSnapshot",
            "version",
        ] {
            require(!m.contains_key(key), "health payload leaks diagnostics")?;
        }
        require(m.contains_key("ok"), "health payload missing ok")?;
    }
    Ok(())
}
fn train_hardening(probe: &mut Probe) -> Result {
    probe.common()?;
    for (path, mode, telegram) in [
        ("/app", "mini-app", true),
        ("/stations", "public-stations", false),
        ("/incidents", "public-incidents", false),
        ("/events", "public-incidents", false),
        ("/map", "public-network-map", false),
        ("/feed", "public-dashboard", false),
        ("/departures", "public-dashboard", false),
    ] {
        probe.shell(path, mode, true, telegram)?;
    }
    let r = probe.status("/api/v1/public/dashboard?limit=1", "GET", 200, None, &[])?;
    let seed = parse(&r.body, "train-shell seed")?;
    if let Some(trains) = get(&seed, "trains").as_array().filter(|a| !a.is_empty()) {
        let id = field(get(&trains[0], "train"), "id");
        require(!id.is_empty(), "public dashboard first train missing id")?;
        let path = format!("/t/{}", quote(&id));
        probe.shell(&path, "public-train", true, false)?;
        probe.shell(&(path + "/map"), "public-map", true, false)?;
    }
    for path in [
        "/t/__outside-audit-fake-train",
        "/t/__outside-audit-fake-train/map",
        "/t/811",
        "/t/811/map",
    ] {
        probe.missing(path, 404, true)?;
        let r = probe.status(path, "HEAD", 404, None, &[])?;
        store(path, &r)?;
        index(path, &r)?;
    }
    for path in ["/pixel-stack/train", "/pixel-stack/train/api/v1/health"] {
        probe.missing(path, 404, false)?;
    }
    health(probe)?;
    let r = probe.status("/api/v1/ready", "GET", 200, None, &[])?;
    store("/api/v1/ready", &r)?;
    let v = parse(&r.body, "ready")?;
    require(
        v.as_object().is_some_and(|m| m.len() == 2)
            && get(&v, "ok") == true
            && get(&v, "ready") == true,
        "ready payload is not minimal",
    )?;
    let head = probe.status("/api/v1/ready", "HEAD", 200, None, &[])?;
    store("/api/v1/ready HEAD", &head)?;
    let r = probe.status("/api/v1/ready", "OPTIONS", 405, None, &[])?;
    require(
        h(&r, "allow") == "GET, HEAD",
        "OPTIONS /api/v1/ready unexpected Allow",
    )?;
    cors("/api/v1/ready", &r)?;
    for path in [
        "/api/v1/public/dashboard?limit=2001",
        "/api/v1/public/incidents?limit=2001",
        "/api/v1/public/dashboard?limit=1&limit=999",
        "/api/v1/public/incidents?limit=1&limit=999",
        "/api/v1/public/service-day-trains?debug=1",
        "/api/v1/public/dashboard?debug=1",
        "/api/v1/public/dashboard?CacheVersion=bogus",
        "/api/v1/public/map?cache=split",
        "/api/v1/messages?lang=lv&lang=en",
        "/api/v1/messages?lang=zz",
        "/api/v1/messages?lang=..%2Flv",
        "/api/v1/public/stations?q=ri&q=riga",
        "/api/v1/public/dashboard?cv=one&cv=two",
        "/api/v1/public/incidents?cv=one&cv=two",
    ] {
        let r = probe.status(path, "GET", 400, None, &[])?;
        store(path, &r)?;
        internal(path, &r, "train")?;
    }
    for path in [
        "/assets/app.test.js",
        "/assets/app.js.map",
        "/assets/live-client.test.js",
        "/assets/live-client.js",
    ] {
        require(
            probe.get(path)?.status != 200,
            "test-only or unused asset is public",
        )?;
    }
    let hash = probe.hash("app.js")?;
    for path in [
        format!("/assets/app.js?v={hash}&debug=1"),
        format!("/assets/app.js?v={hash}&v={hash}"),
    ] {
        probe.missing(&path, 404, true)?;
    }
    for path in [
        "/assets/app.js?v=wrong",
        "/__outside-audit-404",
        "/.well-known/security.txt",
        "/sitemap.xml",
        "/favicon.ico",
        "/site.webmanifest",
        "/apple-touch-icon.png",
        "/apple-touch-icon-precomposed.png",
        "/assets/app.js/",
        "/assets/bundles/active.json/",
        "/assets/bundles/outside-audit-missing.json",
        "/service-worker.js",
        "/manifest.json",
        "/spacetimedb/dist/bundle.js",
        "/deploy-validation-missing-path",
    ] {
        probe.missing(path, 404, true)?;
    }
    let active = probe.get("/assets/bundles/active.json")?;
    if active.status == 200 {
        store("active bundle", &active)?;
        index("active bundle", &active)?;
        require(
            !body(&active).contains("sourceVersion"),
            "train active bundle pointer exposes sourceVersion",
        )?;
        let v = parse(&active.body, "active bundle")?;
        let manifest = field(&v, "manifestPath");
        require(
            manifest.is_empty() || manifest.starts_with("bundles/"),
            "train active bundle manifest path is unexpected",
        )?;
        if !manifest.is_empty() {
            let path = format!("/assets/{manifest}");
            let r = probe.status(&path, "GET", 200, None, &[])?;
            internal(&path, &r, "train")?;
            index(&path, &r)?;
            immutable(&path, &r)?;
            require(
                !body(&r).contains("sourceVersion"),
                "train bundle manifest exposes sourceVersion",
            )?;
            probe.missing(&(path.clone() + "/"), 404, true)?;
            let v = parse(&r.body, "bundle manifest")?;
            for name in ["stations", "trains", "stops", "stationPasses", "trainGraph"] {
                let slice = field(get(&v, "slices"), name);
                if slice.is_empty() {
                    continue;
                }
                let dir = manifest
                    .rsplit_once('/')
                    .map(|p| p.0)
                    .unwrap_or(&manifest)
                    .trim_matches('/');
                let path = format!("/assets/{dir}/{slice}");
                let r = probe.status(&path, "HEAD", 200, None, &[])?;
                internal(&path, &r, "train")?;
                index(&path, &r)?;
                immutable(&path, &r)?;
            }
        }
    } else if active.status == 404 {
        store("active bundle", &active)?;
    } else {
        return Err("train active bundle pointer status is not 200 or 404".into());
    }
    let r = probe.status(
        "/api/v1/stations/riga/sightings",
        "POST",
        403,
        Some("{}"),
        &[("Origin", "https://evil.example")],
    )?;
    store("cross-site protected mutation", &r)?;
    let r = probe.status(
        "/api/v1/me",
        "GET",
        401,
        None,
        &[("Cookie", "train_app_session=header.%%%%.signature")],
    )?;
    let text = body(&r);
    require(
        text.contains("invalid session"),
        "invalid session response missing generic error",
    )?;
    for marker in ["invalid session format", "base64", "decode"] {
        require(
            !text.contains(marker),
            "invalid session response leaks parser detail",
        )?;
    }
    for method in ["GET", "HEAD", "OPTIONS", "POST"] {
        let r = probe.status(
            "/api/v1/auth/test",
            method,
            404,
            (method == "POST").then_some(""),
            &[],
        )?;
        require(
            h(&r, "set-cookie").is_empty(),
            "auth test route set a cookie",
        )?;
    }
    for path in [
        "/api/v1/messages?lang=lv",
        "/api/v1/public/dashboard?limit=1",
        "/api/v1/public/service-day-trains",
        "/api/v1/public/map",
        "/api/v1/public/stations?q=riga",
        "/api/v1/public/stations/riga/departures",
        "/api/v1/public/trains/deploy-validation-train",
        "/api/v1/public/trains/deploy-validation-train/stops",
        "/api/v1/public/incidents?limit=1",
        "/api/v1/public/route-checkin-routes",
    ] {
        let r = probe.request(path, "HEAD", None, &[], true)?;
        require(
            [200, 404].contains(&r.status),
            format!("HEAD {path} status not 200 or 404"),
        )?;
        if r.status == 200 {
            index(path, &r)?;
        }
        let r = probe.get(path)?;
        require(
            [200, 404].contains(&r.status),
            format!("GET {path} status not 200 or 404"),
        )?;
        if r.status == 200 {
            index(path, &r)?;
            json_cache(path, &r)?;
        }
        let r = probe.status(path, "OPTIONS", 405, None, &[])?;
        require(
            h(&r, "allow") == "GET, HEAD",
            format!("OPTIONS {path} unexpected Allow"),
        )?;
        cors(path, &r)?;
    }
    for path in [
        "/api/v1/public/service-day-trains",
        "/api/v1/public/dashboard?limit=3",
        "/api/v1/public/feed?limit=1",
    ] {
        let r = probe.status(path, "GET", 200, None, &[])?;
        internal(path, &r, "train")?;
        index(path, &r)?;
        json_cache(path, &r)?;
        let text = body(&r);
        require(
            !text.contains("\"sourceVersion\"") && !text.contains("\"signal\""),
            "public train data exposes internal sourceVersion or signal",
        )?;
    }
    let path = "/api/v1/public/dashboard?limit=1";
    let r = probe.request(path, "GET", None, &[], false)?;
    internal(path, &r, "train")?;
    if [301, 302, 307, 308].contains(&r.status) {
        store(path, &r)?;
        index(path, &r)?;
        let location = h(&r, "location");
        require(
            !location.is_empty(),
            "public dashboard cache redirect missing Location",
        )?;
        let location = location
            .strip_prefix(&probe.root)
            .unwrap_or(location)
            .to_owned();
        require(
            location.starts_with('/'),
            "public dashboard cache redirect unexpected Location",
        )?;
        let head = probe.request(path, "HEAD", None, &[], false)?;
        require(
            head.status == r.status,
            "dashboard HEAD cache redirect status differs",
        )?;
        store(path, &head)?;
        index(path, &head)?;
        require(
            h(&head, "location")
                .strip_prefix(&probe.root)
                .unwrap_or(h(&head, "location"))
                == location,
            "dashboard HEAD cache redirect Location differs",
        )?;
        let r = probe.status(&location, "GET", 200, None, &[])?;
        internal(&location, &r, "train")?;
        index(&location, &r)?;
        json_cache(&location, &r)?;
    } else {
        require(
            r.status == 200,
            "public dashboard returned neither 200 nor redirect",
        )?;
        index(path, &r)?;
        json_cache(path, &r)?;
    }
    Ok(())
}
fn sighting_ids(path: &str, v: &Value) -> Result {
    require(v.is_object(), format!("{path} sightings payload malformed"))?;
    let sightings = if get(v, "sightings").is_object() {
        get(v, "sightings")
    } else {
        v
    };
    for (key, prefix, optional) in [
        ("stopSightings", "stop-report:pub-", false),
        ("vehicleSightings", "vehicle-report:pub-", false),
        ("areaReports", "area-report:pub-", true),
    ] {
        let rows = if optional && sightings.get(key).is_none() {
            &[][..]
        } else {
            get(sightings, key)
                .as_array()
                .ok_or_else(|| format!("{path} missing sighting collection {key}"))?
        };
        for row in rows {
            require(
                row.is_object() && opaque(get(row, "id"), prefix),
                format!("{path} non-opaque sighting id"),
            )?;
        }
    }
    Ok(())
}
fn area_ids(path: &str, v: &Value, map: bool) -> Result {
    require(v.is_object(), format!("{path} area payload malformed"))?;
    let sightings = if map { get(v, "sightings") } else { v };
    require(
        sightings.is_object(),
        format!("{path} missing area collections"),
    )?;
    let areas = if sightings.get("areaReports").is_none() {
        &[][..]
    } else {
        get(sightings, "areaReports")
            .as_array()
            .ok_or_else(|| format!("{path} missing area report list"))?
    };
    require(
        areas.len() < 500,
        format!("{path} reached area validation limit"),
    )?;
    for row in areas {
        require(
            row.is_object() && opaque(get(row, "incidentId"), "area:pub-"),
            format!("{path} non-opaque area sighting incident id"),
        )?;
    }
    if map {
        let incidents = if v.get("areaIncidents").is_none() {
            &[][..]
        } else {
            get(v, "areaIncidents")
                .as_array()
                .ok_or_else(|| format!("{path} missing area incidents"))?
        };
        for row in incidents {
            require(
                row.is_object() && opaque(get(row, "id"), "area:pub-"),
                format!("{path} non-opaque area incident id"),
            )?;
        }
    }
    Ok(())
}
fn incident_id(row: &Value) -> Result<String> {
    require(row.is_object(), "public incident row malformed")?;
    let id = field(row, "id");
    require(!id.is_empty(), "public incident row missing id")?;
    let scope = field(row, "scope");
    for kind in ["area", "vehicle"] {
        if scope == kind || id.starts_with(&format!("{kind}:")) {
            require(
                opaque(&Value::String(id.clone()), &format!("{kind}:pub-")),
                "public incident id is not opaque",
            )?;
        }
    }
    Ok(id)
}
fn satiksme_hardening(probe: &mut Probe) -> Result {
    probe.common()?;
    for (path, mode, leaflet, telegram) in [
        ("/app", "public", true, true),
        ("/app?view=incidents", "public-incidents", false, true),
        ("/incidents", "public-incidents", false, false),
        ("/-incidents", "public-incidents", false, false),
    ] {
        probe.shell(path, mode, leaflet, telegram)?;
    }
    health(probe)?;
    for (path, method, data) in [
        ("/api/v1/me", "GET", None),
        ("/api/v1/incidents/stop%3A3033/votes", "POST", Some("{}")),
    ] {
        let r = probe.status(path, method, 401, data, &[])?;
        store(path, &r)?;
    }
    let r = probe.get("/api/v1/public/live-viewer")?;
    store("live-viewer GET", &r)?;
    if r.status == 404 {
        index("live-viewer GET", &r)?;
    } else if r.status == 405 {
        require(h(&r, "allow") == "POST", "live-viewer GET unexpected Allow")?;
        let r = probe.status(
            "/api/v1/public/live-viewer",
            "POST",
            200,
            Some(r#"{"sessionId":"deploy-validation","page":"public","visible":false}"#),
            &[],
        )?;
        store("live-viewer POST", &r)?;
        require(
            body(&r).contains("\"ok\":true"),
            "live-viewer POST missing ok response",
        )?;
        let r = probe.status("/api/v1/public/live-viewer", "OPTIONS", 405, None, &[])?;
        store("live-viewer OPTIONS", &r)?;
        require(
            h(&r, "allow") == "POST",
            "live-viewer OPTIONS unexpected Allow",
        )?;
    } else {
        return Err("live-viewer GET route is neither disabled404 nor enabled405".into());
    }
    let r = probe.status(
        "/oidc/.well-known/openid-configuration",
        "GET",
        200,
        None,
        &[],
    )?;
    store("OIDC discovery", &r)?;
    internal("OIDC discovery", &r, "satiksme")?;
    let discovery = parse(&r.body, "OIDC discovery")?;
    require(
        !get(&discovery, "claims_supported")
            .as_array()
            .is_some_and(|a| a.iter().any(|v| v == "smoke")),
        "OIDC discovery exposes internal smoke claim",
    )?;
    for path in [
        "/assets/app.test.js",
        "/assets/app.js.map",
        "/assets/live-client.js",
    ] {
        let r = probe.get(path)?;
        require(
            r.status != 200,
            "test-only or browser-direct asset is public",
        )?;
        if [404, 410].contains(&r.status) {
            store(path, &r)?;
            index(path, &r)?;
        }
    }
    for path in [
        "/.well-known/security.txt",
        "/sitemap.xml",
        "/service-worker.js",
        "/manifest.json",
        "/favicon.ico",
        "/site.webmanifest",
        "/apple-touch-icon.png",
        "/apple-touch-icon-precomposed.png",
        "/assets/app.js/",
        "/bundles/active.json/",
        "/transport/live/active.json/",
        "/__outside-audit-404",
        "/deploy-validation-missing-path",
        "/bundles/no-such-version/manifest.json",
    ] {
        probe.missing(path, 404, true)?;
    }
    probe.json("/api/v1/public/catalog")?;
    for path in [
        "/api/v1/public/live-vehicles?limit=1",
        "/api/v1/public/map-live?limit=500",
        "/api/v1/public/map?limit=500",
    ] {
        let v = probe.json(path)?;
        if path.contains("/public/map") {
            area_ids(path, &v, true)?;
            sighting_ids(path, &v)?;
        }
    }
    let path = "/api/v1/public/sightings?limit=500";
    let v = probe.json(path)?;
    sighting_ids(path, &v)?;
    area_ids(path, &v, false)?;
    let v = probe.json("/api/v1/public/incidents")?;
    let incidents = get(&v, "incidents")
        .as_array()
        .ok_or("public incidents missing incident list")?;
    let ids = incidents
        .iter()
        .map(incident_id)
        .collect::<Result<Vec<_>>>()?;
    for (i, id) in ids.iter().enumerate() {
        let path = format!("/api/v1/public/incidents/{}", quote(id));
        let detail = probe.json(&path)?;
        let summary = get(&detail, "summary");
        require(
            incident_id(summary)? == *id,
            "public incident detail id does not match list id",
        )?;
        if let Some(events) = get(&detail, "events").as_array() {
            for event in events {
                if !event.is_object() {
                    continue;
                }
                let id = field(event, "id");
                require(
                    id.is_empty() || opaque(&Value::String(id.clone()), "incident-event:pub-"),
                    "public detail event id is not opaque",
                )?;
                for marker in [
                    "channel:",
                    "stop:",
                    "vehicle:",
                    "area:",
                    "liveRowId",
                    "scopeKey",
                ] {
                    require(
                        !id.contains(marker),
                        "public detail event id exposes raw marker",
                    )?;
                }
            }
        }
        if let Some(comments) = get(&detail, "comments").as_array() {
            for c in comments {
                require(
                    c.is_object() && opaque(get(c, "id"), "incident-comment:pub-"),
                    "public detail comment id is not opaque",
                )?;
                require(
                    field(c, "nickname") == "anonīmi",
                    "public detail comment exposes reporter identity",
                )?;
            }
        }
        if i == 0 {
            probe.methods(&path, "GET, HEAD", true, false)?;
        }
    }
    let path = "/bundles/active.json";
    let r = probe.status(path, "GET", 200, None, &[])?;
    store(path, &r)?;
    internal(path, &r, "satiksme")?;
    index(path, &r)?;
    let active = parse(&r.body, path)?;
    let version = field(&active, "version");
    let manifest = field(&active, "manifestPath")
        .trim_start_matches('/')
        .to_owned();
    require(
        !version.is_empty() && manifest.starts_with("bundles/"),
        "active public bundle invalid version/path",
    )?;
    probe.missing("/bundles/active.json?cache=split", 404, false)?;
    let path = format!("/{manifest}");
    let r = probe.status(&path, "GET", 200, None, &[])?;
    internal(&path, &r, "satiksme")?;
    index(&path, &r)?;
    immutable(&path, &r)?;
    probe.missing(&(path.clone() + "/"), 404, true)?;
    let v = parse(&r.body, "bundle manifest")?;
    require(
        field(&v, "version") == version,
        "active bundle manifest version mismatch",
    )?;
    let dir = manifest
        .rsplit_once('/')
        .map(|p| p.0)
        .unwrap_or(&manifest)
        .trim_matches('/');
    for name in ["stops", "routes"] {
        let slice = field(get(&v, "slices"), name);
        require(!slice.is_empty(), "bundle manifest missing required slice")?;
        let path = format!("/{dir}/{slice}");
        let r = probe.status(&path, "HEAD", 200, None, &[])?;
        internal(&path, &r, "satiksme")?;
        index(&path, &r)?;
        immutable(&path, &r)?;
    }
    probe.missing(&format!("/{dir}/"), 404, true)?;
    let path = "/transport/live/active.json";
    let r = probe.status(path, "GET", 200, None, &[])?;
    store(path, &r)?;
    internal(path, &r, "satiksme")?;
    index(path, &r)?;
    let active = parse(&r.body, path)?;
    for key in [
        "hash",
        "publishedAt",
        "vehicleCount",
        "lastSuccessAt",
        "lastAttemptAt",
        "status",
        "consecutiveFailures",
    ] {
        require(
            active.get(key).is_none(),
            "live snapshot active exposes diagnostic field",
        )?;
    }
    let path = field(&active, "path").trim_start_matches('/').to_owned();
    require(
        path.starts_with("transport/live/"),
        "live snapshot path is outside transport/live",
    )?;
    let path = format!("/{path}");
    let r = probe.status(&path, "GET", 200, None, &[])?;
    store(&path, &r)?;
    internal(&path, &r, "satiksme")?;
    index(&path, &r)?;
    require(
        h(&r, "content-type")
            .to_lowercase()
            .split(';')
            .next()
            .unwrap_or("")
            .trim()
            == "application/json",
        "live snapshot unexpected content type",
    )?;
    satiksme_json(&path, &parse(&r.body, &path)?)?;
    probe.missing(&(path.clone() + "/"), 404, true)?;
    probe.missing(&(path + "?cache=split"), 404, true)?;
    for path in [
        "/api/v1/public/catalog",
        "/api/v1/public/sightings?limit=1",
        "/api/v1/public/incidents?limit=1",
        "/api/v1/public/map?limit=1",
        "/api/v1/public/map-live?limit=1",
        "/api/v1/public/live-vehicles?limit=1",
    ] {
        probe.methods(path, "GET, HEAD", true, true)?;
    }
    for query in [
        "limit=abc",
        "limit=-1",
        "limit=2001",
        "limit=",
        "limit=1&limit=999",
        "limit=&limit=1",
    ] {
        let path = format!("/api/v1/public/incidents?{query}");
        let r = probe.status(&path, "GET", 400, None, &[])?;
        store(&path, &r)?;
        internal(&path, &r, "satiksme")?;
    }
    for path in [
        "/api/v1/public/sightings",
        "/api/v1/public/map",
        "/api/v1/public/map-live",
        "/api/v1/public/live-vehicles",
    ] {
        for query in [
            "limit=abc",
            "limit=-1",
            "limit=0",
            "limit=501",
            "limit=1&limit=2",
        ] {
            let path = format!("{path}?{query}");
            let r = probe.status(&path, "GET", 400, None, &[])?;
            store(&path, &r)?;
            internal(&path, &r, "satiksme")?;
        }
    }
    for path in [
        "/api/v1/public/catalog?cv=bogus",
        "/api/v1/public/catalog?debug=1",
        "/api/v1/public/catalog?CacheVersion=bogus",
        "/api/v1/public/incidents?limit=1&cv=bogus",
        "/api/v1/public/incidents?limit=1&debug=1",
        "/api/v1/public/incidents/stop:3012?debug=1",
        "/api/v1/public/sightings?stopId=3012&stopId=3013",
        "/api/v1/public/sightings?stopId=3012&cacheVersion=bogus",
        "/api/v1/public/map?limit=1&date=2026-05-10",
        "/api/v1/public/map-live?limit=1&date=2026-05-10&cv=bogus",
        "/api/v1/public/live-vehicles?limit=1&cacheVersion=bogus",
    ] {
        let r = probe.status(path, "GET", 400, None, &[])?;
        store(path, &r)?;
        internal(path, &r, "satiksme")?;
    }
    Ok(())
}
fn hardening(workload: &str, root: &str, release: &str) -> Result {
    let mut probe = Probe::new(workload, root, release)?;
    if workload == "train" {
        train_hardening(&mut probe)
    } else {
        satiksme_hardening(&mut probe)
    }
}

fn run() -> Result {
    let a: Vec<_> = env::args().skip(1).collect();
    match a.as_slice() {
        [help] if ["--help", "-h"].contains(&help.as_str()) => {
            println!(
                "arbuzas-public-validate hardening train|satiksme ROOT RELEASE | anonymous train PAGE CONFIG | anonymous satiksme CONFIG"
            );
            Ok(())
        }
        [owner, w, root, release]
            if owner == "hardening" && ["train", "satiksme"].contains(&w.as_str()) =>
        {
            hardening(w, root, release)
        }
        [owner, w, page, config] if owner == "anonymous" && w == "train" => {
            anonymous(w, config, Some(page))
        }
        [owner, w, config] if owner == "anonymous" && w == "satiksme" => anonymous(w, config, None),
        _ => Err("invalid public validation arguments".into()),
    }
}
fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        process::exit(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn framing_rejects_conflicting_telegram_policies() {
        let allowed = "default-src self; frame-ancestors https://web.telegram.org";
        for (csp, telegram, x_frame, accepted) in [
            (allowed.to_owned(), true, "", true),
            (
                format!("{allowed}\nframe-ancestors 'none'"),
                true,
                "",
                false,
            ),
            (
                format!("{allowed}\nframe-ancestors 'self'"),
                true,
                "",
                false,
            ),
            ("frame-ancestors 'none'".into(), false, "DENY", true),
        ] {
            let response = Response {
                headers: BTreeMap::from([
                    ("content-security-policy".into(), csp),
                    ("x-frame-options".into(), x_frame.into()),
                ]),
                ..Response::default()
            };
            assert_eq!(framing("/app", &response, telegram).is_ok(), accepted);
        }
    }
}
