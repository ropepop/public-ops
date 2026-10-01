use crate::{
    app::{App, RequestContext, api_error, empty, random_id, response},
    store::Store,
    stream::{clean, trace_id},
    templates::script_json,
};
use axum::{http::Method, response::Response};
use chrono::Utc;
use regex::Regex;
use serde::Deserialize;
use serde_json::{Map, Value, json};
use std::{sync::LazyLock, time::Duration};
use subtle::ConstantTimeEq;
use tokio::time::{Instant, timeout};
static PATTERNS: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    [
    r#"(?i)https?://[^\s"']+|\b(?:bearer|token|password|secret|cookie|authorization|prompt)\b|\b\d{2,}\b"#,
    r"[A-Za-z0-9+/=_-]{32,}",r"(?i)[A-Z0-9._%+-]+@[A-Z0-9.-]+\.[A-Z]{2,}",r"\b(?:[0-9]{1,3}\.){3}[0-9]{1,3}\b",r#"(?i)(?:/Users/|/home/|/root/|[A-Z]:\\Users\\)[^\s"']*"#
].into_iter().map(|p|Regex::new(p).unwrap()).collect()
});
pub fn redact(value: &str) -> String {
    let mut value = value.split_whitespace().collect::<Vec<_>>().join(" ");
    if value.len() > 240 {
        value.truncate(value.floor_char_boundary(240));
    }
    for pattern in PATTERNS.iter() {
        value = pattern.replace_all(&value, "[redacted]").into_owned();
    }
    value
}
pub fn safe_detail(value: Value) -> Value {
    let mut out = Map::new();
    if let Some(input) = value.as_object() {
        for (key, value) in input {
            if out.len() == 32 {
                break;
            }
            let key: String = clean(key, "field")
                .chars()
                .map(|c| {
                    if c.is_ascii_alphanumeric() || "_-".contains(c) {
                        c
                    } else {
                        '_'
                    }
                })
                .take(64)
                .collect();
            let normalized = key.to_lowercase().replace(['_', '-'], "");
            if matches!(
                normalized.as_str(),
                "code" | "value" | "image" | "payload" | "raw" | "detailjson" | "row"
            ) || [
                "token",
                "password",
                "secret",
                "authorization",
                "cookie",
                "digits",
                "controlcode",
                "imagebase64",
                "payloadjson",
                "prompt",
                "telegram",
                "userid",
                "chatid",
                "email",
                "session",
                "jwt",
                "credential",
                "privatekey",
                "apikey",
                "resulttext",
                "ocr",
                "rawpayload",
            ]
            .iter()
            .any(|part| normalized.contains(part))
            {
                continue;
            }
            let value = match value {
                Value::Null | Value::Bool(_) | Value::Number(_) => value.clone(),
                Value::String(value) => {
                    let metric = [
                        "age",
                        "agemillis",
                        "bytes",
                        "clients",
                        "count",
                        "duration",
                        "durationmillis",
                        "epoch",
                        "frames",
                        "height",
                        "length",
                        "millis",
                        "restarts",
                        "sequence",
                        "timestamp",
                        "timestampmillis",
                        "width",
                    ]
                    .iter()
                    .any(|suffix| normalized.ends_with(suffix));
                    if metric
                        && !value.is_empty()
                        && value.len() <= 16
                        && let Ok(number) = value.parse::<i64>()
                        && (0..=9_999_999_999_999_999).contains(&number)
                    {
                        out.insert(key, json!(number));
                        continue;
                    }
                    json!(redact(value))
                }
                _ => json!("present"),
            };
            out.insert(key, value);
        }
    }
    Value::Object(out)
}
pub fn failed(event: &str, level: &str) -> bool {
    matches!(level, "warn" | "failed" | "error")
        || ["failed", "timeout", "error"]
            .iter()
            .any(|part| event.contains(part))
}
pub fn compact(event: &str, level: &str) -> String {
    match event {
        "video_socket_open" | "video_socket_opened" | "relay_viewer_added" => {
            "stream_opened".into()
        }
        "video_socket_closed"
        | "video_socket_closed_intentional"
        | "relay_viewer_removed"
        | "viewer_idle_disconnected"
        | "stream_desired_state_idle_released" => "stream_closed".into(),
        "keyframe_request"
        | "stream_keyframe_command_queued"
        | "keyframe_while_phone_disconnected"
        | "h264_first_frame_nudge" => "keyframe_requested".into(),
        "stream_desired_state_publish_ok" => "stream_changed".into(),
        _ if event.contains("keyframe") => if failed(event, level) {
            "keyframe_failed"
        } else {
            "keyframe_requested"
        }
        .into(),
        _ if event.contains("recover") => if failed(event, level) {
            "stream_failed"
        } else {
            "stream_recovery_requested"
        }
        .into(),
        _ => event.into(),
    }
}
pub fn error_kind(error: &str) -> &'static str {
    let error = error.to_lowercase();
    for (markers, kind) in [
        (&["cancelled", "canceled"][..], "cancelled"),
        (&["timeout", "timed out", "deadline"][..], "timeout"),
        (&["rate limit", "too many requests"][..], "rate_limited"),
        (
            &[
                "unauthorized",
                "forbidden",
                "permission denied",
                "authentication",
            ][..],
            "authorization_failed",
        ),
        (&["not found"][..], "not_found"),
        (&["conflict", "already exists"][..], "conflict"),
        (
            &["invalid", "bad request", "validation"][..],
            "invalid_request",
        ),
        (
            &[
                "connection refused",
                "no such host",
                "unreachable",
                "tls",
                "x509",
            ][..],
            "network_error",
        ),
    ] {
        if markers.iter().any(|part| error.contains(part)) {
            return kind;
        }
    }
    "operation_failed"
}
pub async fn write(
    store: &Store,
    source: &str,
    level: &str,
    event: &str,
    id: &str,
    detail: Value,
    budget: Duration,
) {
    let source = clean(source, "ticket_remote");
    let level = clean(level, "info");
    let event = compact(&clean(event, "runtime_event"), &level);
    let now = Utc::now();
    let mut body = script_json(&safe_detail(detail));
    if body.len() > 1024 {
        body = "{\"truncated\":true}".into();
    }
    let _=timeout(budget,store.reducer("append-safe-operational-log",json!({"id":format!("log_{}_{}",now.timestamp_nanos_opt().unwrap(),&random_id()[..12]),"ticketId":store.ticket_id(),"source":source,"level":level,"event":event,"correlationId":clean(id,""),"detailJson":body,"nowArg":now}))).await;
}
impl App {
    pub fn log_runtime(&self, source: &str, level: &str, event: &str, id: &str, detail: Value) {
        let store = self.store.clone();
        let (source, level, event, id) = (
            source.to_owned(),
            level.to_owned(),
            event.to_owned(),
            id.to_owned(),
        );
        let detail = safe_detail(detail);
        tokio::spawn(async move {
            write(
                &store,
                &source,
                &level,
                &event,
                &id,
                detail,
                Duration::from_secs(2),
            )
            .await;
        });
    }
    pub fn log_error(&self, event: &str, id: &str, error: &str, mut detail: Value) {
        if !detail.is_object() {
            detail = json!({});
        }
        detail["error"] = json!(error_kind(error));
        self.log_runtime("ticket_remote", "warn", event, id, detail);
    }
    pub fn audit(&self, actor: &str, event: &str, detail: Value) {
        let store = self.store.clone();
        let id = trace_id("actor", &actor.trim().to_lowercase());
        let event = event.to_owned();
        let detail = safe_detail(detail);
        tokio::spawn(async move {
            write(
                &store,
                "ticket_remote_audit",
                "info",
                &event,
                &id,
                detail,
                Duration::from_millis(750),
            )
            .await;
        });
    }
}
#[derive(Default)]
pub struct Rate {
    at: Option<Instant>,
    count: usize,
}
impl Rate {
    pub fn allow(&mut self) -> bool {
        let now = Instant::now();
        if self
            .at
            .is_none_or(|at| now.duration_since(at) >= Duration::from_secs(60))
        {
            self.at = Some(now);
            self.count = 0;
        }
        if self.count >= 60 {
            return false;
        }
        self.count += 1;
        true
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BrowserLog {
    #[serde(rename = "type")]
    kind: String,
    event: String,
    detail: String,
}
pub fn browser_log(bytes: &[u8]) -> Option<(String, Value)> {
    if bytes.is_empty() || bytes.len() > 4096 {
        return None;
    }
    let input: BrowserLog = serde_json::from_slice(bytes).ok()?;
    let event = input.event.trim();
    if input.kind != "client_log"
        || !matches!(event, "ticket_v2_failure" | "ticket_opening")
        || input.detail.len() > 1024
    {
        return None;
    }
    let value: Value = serde_json::from_str(&input.detail).ok()?;
    if !value.is_object() && !value.is_null() {
        return None;
    }
    let mut out = json!({});
    if event == "ticket_opening" {
        for key in [
            "firstPresentedMillis",
            "tenPresentedMillis",
            "presentedFrames",
            "reconnects",
        ] {
            if value[key]
                .as_f64()
                .is_some_and(|v| (0.0..=120000.0).contains(&v))
            {
                out[key] = value[key].clone();
            }
        }
        if matches!(
            value["openingClass"].as_str(),
            Some("warm" | "cold" | "recovery" | "unknown")
        ) {
            out["openingClass"] = value["openingClass"].clone();
        }
    } else {
        for key in ["reason", "errorKind", "pageVersion"] {
            if let Some(value) = value[key].as_str() {
                out[key] = json!(redact(value));
            }
        }
        for (key, allowed) in [
            (
                "hdrStage",
                &[
                    "capability",
                    "initialize",
                    "render",
                    "present",
                    "device",
                    "unknown",
                ][..],
            ),
            (
                "hdrReason",
                &[
                    "unsupported",
                    "initialization_failed",
                    "initialization_timeout",
                    "render_failed",
                    "present_failed",
                    "device_lost",
                    "gpu_error",
                    "display_timeout",
                    "unknown",
                ][..],
            ),
            (
                "browserFamily",
                &["safari", "chromium", "firefox", "other"][..],
            ),
            ("visibility", &["visible", "hidden"][..]),
        ] {
            if value[key].as_str().is_some_and(|v| allowed.contains(&v)) {
                out[key] = value[key].clone();
            }
        }
        for (key, min, max) in [("hdrBoost", 2.0, 6.0), ("mediaAgeMillis", 0.0, 120000.0)] {
            if value[key]
                .as_f64()
                .is_some_and(|v| v >= min && v <= max && v.fract() == 0.0)
            {
                out[key] = value[key].clone();
            }
        }
        if value["hdrRecovering"].is_boolean() {
            out["hdrRecovering"] = value["hdrRecovering"].clone();
        }
    }
    Some((event.into(), out))
}
struct ProductEvent(Value);
impl<'de> Deserialize<'de> for ProductEvent {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, 2001:db8::1rror> {
        struct Event;
        impl<'de> serde::de::Visitor<'de> for Event {
            type Value = ProductEvent;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("a service event object")
            }
            fn visit_unit<E: serde::de::Error>(self) -> Result<Self::Value, E> {
                Ok(ProductEvent(json!({})))
            }
            fn visit_map<M: serde::de::MapAccess<'de>>(
                self,
                mut fields: M,
            ) -> Result<Self::Value, M::Error> {
                let mut out = Map::new();
                while let Some(key) = fields.next_key::<String>()? {
                    let name = [
                        "source",
                        "category",
                        "action",
                        "status",
                        "reason",
                        "commandId",
                        "backendId",
                        "correlationId",
                        "safeState",
                        "count",
                    ]
                    .into_iter()
                    .find(|known| known.eq_ignore_ascii_case(&key));
                    match name {
                        Some("count") => {
                            if let Some(count) = fields.next_value::<Option<i64>>()? {
                                out.insert("count".into(), json!(count));
                            }
                        }
                        Some("safeState") => {
                            match fields.next_value::<Option<Map<String, Value>>>()? {
                                Some(state) => out
                                    .entry("safeState")
                                    .or_insert_with(|| json!({}))
                                    .as_object_mut()
                                    .unwrap()
                                    .extend(state),
                                None => {
                                    out.remove("safeState");
                                }
                            }
                        }
                        Some(name) => {
                            if let Some(value) = fields.next_value::<Option<String>>()? {
                                out.insert(name.into(), json!(value));
                            }
                        }
                        None => {
                            fields.next_value::<serde::de::IgnoredAny>()?;
                        }
                    }
                }
                Ok(ProductEvent(Value::Object(out)))
            }
        }
        deserializer.deserialize_any(Event)
    }
}
pub async fn service_event(app: &App, req: &mut RequestContext) -> Response {
    if req.method != Method::POST {
        return empty(405);
    }
    let expected = app.cfg.service_events.token.trim();
    let provided = req
        .header("authorization")
        .strip_prefix("Bearer ")
        .unwrap_or(req.header("authorization"))
        .trim();
    if expected.is_empty() {
        return api_error(404, "service_events_disabled", "");
    }
    if expected.len() != provided.len()
        || !bool::from(expected.as_bytes().ct_eq(provided.as_bytes()))
    {
        let _ = req.bytes(16 * 1024).await;
        return api_error(403, "forbidden", "");
    }
    let value = match req
        .json_prefix_bytes(16 * 1024)
        .await
        .ok()
        .and_then(|bytes| serde_json::from_slice::<ProductEvent>(&bytes).ok())
    {
        Some(ProductEvent(value)) => value,
        None => return api_error(400, "bad_request", ""),
    };
    let field = |key| crate::store::text(&value, key);
    if ["source", "category", "action"]
        .iter()
        .any(|key| field(key).trim().is_empty())
    {
        return api_error(400, "bad_request", "");
    }
    let category = clean(field("category"), "runtime");
    let action = clean(field("action"), "event");
    let status = clean(field("status"), "ok");
    let mut detail = json!({"category":category,"action":action,"status":status,"reason":redact(field("reason")),"backendId":clean(field("backendId"),""),"count":value["count"].as_i64().unwrap_or(0)});
    if let Some(state) = value["safeState"].as_object() {
        for (key, value) in state {
            detail[format!("state_{}", clean(key, "field"))] = value.clone();
        }
    }
    let id = if field("correlationId").trim().is_empty() {
        field("commandId").trim()
    } else {
        field("correlationId").trim()
    };
    write(
        &app.store,
        &clean(field("source"), "ticket_remote"),
        if failed(&action, &status) {
            "warn"
        } else {
            "info"
        },
        &format!("{category}_{action}"),
        id,
        detail,
        Duration::from_secs(2),
    )
    .await;
    response(202, json!({"ok":true}))
}
