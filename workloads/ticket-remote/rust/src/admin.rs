use crate::{
    app::{App, Member, RequestContext, api_error, api_response, empty, redirect, response},
    config::{PhoneBackend, find_phone_backend, write_active_phone_backend_id},
    pages,
    store::{Snapshot, normalize_email, text},
};
use axum::{http::Method, response::Response};
use chrono::Utc;
use futures_util::StreamExt;
use serde_json::{Value, json};
use std::time::Duration;
pub fn form(req: &RequestContext) -> bool {
    req.header("content-type")
        .to_lowercase()
        .starts_with("application/x-www-form-urlencoded")
}
pub fn form_redirect(req: &RequestContext) -> Option<Response> {
    if !form(req) {
        return None;
    }
    let tab = match req.uri.path() {
        "/api/v1/admin/members" => "?tab=members",
        "/api/v1/admin/phone/backend" => "?tab=settings",
        "/api/v1/admin/ticket/reselect-latest/schedule" => "?tab=tickets",
        _ => "",
    };
    Some(redirect(303, &format!("/admin{tab}")))
}
pub async fn input(
    req: &mut RequestContext,
    limit: usize,
    fields: Option<&[&str]>,
) -> Result<Value, String> {
    if form(req) {
        let bytes = req.bytes(limit.min(10 * 1024 * 1024)).await?;
        let mut value = json!({});
        for (k, v) in url::form_urlencoded::parse(&bytes) {
            if value.get(k.as_ref()).is_none() {
                value[k.as_ref()] = json!(v);
            }
        }
        for (k, v) in &req.query {
            if value.get(k).is_none() {
                value[k] = json!(v);
            }
        }
        return Ok(value);
    }
    use serde::de::{DeserializeSeed, Error, IgnoredAny, MapAccess, Visitor};
    struct Fields<'a> {
        names: &'a [&'a str],
        strict: bool,
    }
    impl<'de> DeserializeSeed<'de> for Fields<'_> {
        type Value = Value;
        fn deserialize<D: serde::Deserializer<'de>>(self, decoder: D) -> Result<Value, 2001:db8::1rror> {
            decoder.deserialize_any(self)
        }
    }
    impl<'de> Visitor<'de> for Fields<'_> {
        type Value = Value;
        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("a JSON object")
        }
        fn visit_unit<E: Error>(self) -> Result<Value, E> {
            Ok(json!({}))
        }
        fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Value, M::Error> {
            let mut out = json!({});
            while let Some(key) = map.next_key::<String>()? {
                if let Some(name) = self
                    .names
                    .iter()
                    .find(|name| name.eq_ignore_ascii_case(&key))
                {
                    if let Some(value) = map.next_value::<Option<String>>()? {
                        out[*name] = json!(value);
                    }
                } else if self.strict {
                    return Err(M::Error::custom(format!("json: unknown field {key:?}")));
                } else {
                    map.next_value::<IgnoredAny>()?;
                }
            }
            Ok(out)
        }
    }
    let names = fields.unwrap_or(&["action", "email", "role", "backendId", "operationId"]);
    let bytes = req.json_prefix_bytes(limit).await?;
    Fields {
        names,
        strict: fields.is_some(),
    }
    .deserialize(&mut serde_json::Deserializer::from_slice(&bytes))
    .map_err(|e| e.to_string())
}
pub async fn handle(app: &App, req: &mut RequestContext, path: &str) -> Option<Response> {
    if !matches!(
        path,
        "/api/v1/health"
            | "/api/v1/admin/statistics"
            | "/api/v1/admin/state"
            | "/api/v1/admin/members"
            | "/api/v1/admin/phone/backends"
            | "/api/v1/admin/phone/backend"
            | "/api/v1/admin/stream/cold-restart"
            | "/api/v1/admin/ticket/reselect-latest/schedule"
            | "/owner/hdr-diagnostic"
            | "/owner/hdr-diagnostic/app.js"
    ) {
        return None;
    }
    let member = if matches!(
        path,
        "/api/v1/admin/stream/cold-restart"
            | "/owner/hdr-diagnostic"
            | "/owner/hdr-diagnostic/app.js"
    ) {
        app.require_owner(req).await
    } else {
        app.require_admin(req).await
    };
    let member = match member {
        Ok(m) => m,
        Err(out) => return Some(out),
    };
    let out = match path {
        "/api/v1/health" => health(app, member.snapshot),
        "/api/v1/admin/statistics" => {
            if req.method != Method::GET {
                let mut out = empty(405);
                out.headers_mut()
                    .insert("allow", axum::http::HeaderValue::from_static("GET"));
                out
            } else {
                response(200, pages::statistics(&member.snapshot))
            }
        }
        "/api/v1/admin/state" => {
            let mut snapshot = app.with_active_backend(member.snapshot);
            let backend = app.active_backend();
            if !backend.id.is_empty() && !backend.base_url.trim().is_empty() {
                match phone_health(&backend).await {
                    Ok(raw) => {
                        snapshot.0["phone"]["healthJson"] = json!(raw);
                        snapshot.0["phone"]["lastError"] = json!("");
                        snapshot.0["phone"]["lastSeenAt"] =
                            json!(Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true));
                    }
                    Err(error) => app.log_error(
                        "admin_phone_health_refresh_failed",
                        &backend.id,
                        &error,
                        json!({"backendId":backend.id}),
                    ),
                }
            }
            response(
                200,
                api_response(true, Some(pages::redact_statistics(snapshot).0), Some(app.phone_health())),
            )
        }
        "/api/v1/admin/members" => members(app, req, &member).await,
        "/api/v1/admin/phone/backends" => backends(app, req).await,
        "/api/v1/admin/phone/backend" => switch_backend(app, req, &member).await,
        "/api/v1/admin/stream/cold-restart" => cold_restart(app, req, &member).await,
        "/api/v1/admin/ticket/reselect-latest/schedule" => {
            crate::schedule::cancel(app, req, &member).await
        }
        _ => {
            if req.method != Method::GET {
                empty(405)
            } else {
                pages::diagnostic(app, path.ends_with("app.js"))
            }
        }
    };
    Some(out)
}
pub fn health(app: &App, snapshot: Snapshot) -> Response {
    let mut snapshot = pages::redact_statistics(app.with_active_backend(snapshot));
    for key in ["memberHDRBoosts", "memberHDRPreferences"] {
        snapshot.0.as_object_mut().unwrap().remove(key);
    }
    let raw = text(&snapshot.0["phone"], "healthJson").trim();
    if !raw.is_empty() {
        let redacted = serde_json::from_str::<Value>(raw)
            .map(|mut v| {
                redact_health(&mut v);
                crate::templates::script_json(&v)
            })
            .unwrap_or_else(|_| raw.into());
        snapshot.0["phone"]["healthJson"] = json!(redacted);
    }
    let valid = !text(&snapshot.0["ticket"], "id").is_empty();
    let reasons = if snapshot.0["stateBackend"] == "memory" {
        vec!["state backend is memory; configure SpacetimeDB for production"]
    } else {
        Vec::new()
    };
    let mut out = response(
        200,
        json!({"ok":valid,"serverVersion":crate::app::SERVER_VERSION,"reasons":reasons,"stateBackendFresh":valid,"stateBackendWarning":"","state":snapshot.0,"phone":app.phone_health(),"activePhoneBackend":app.active_backend(),"directStream":app.stream.get().map(|s|s.stream_status(true)).unwrap_or_else(||app.hub.lock().unwrap().snapshot(crate::protocol::now_us(),&app.phone_health())),"pageOpenWarm":app.stream.get().map(|s|s.page_warm()).unwrap_or_else(||json!({"retainedSessions":0,"expiresAt":""})),"experimentalMedia":{"enabled":true,"browserOnly":true,"pipelineVersion":"webgpu-mainthread-edr-v2"}}),
    );
    crate::http::release_headers(out.headers_mut());
    out
}
fn redact_health(value: &mut Value) {
    match value {
        Value::Object(map) => {
            for (key, fields) in [
                (
                    "controlCodeRequest",
                    &[
                        "requestId",
                        "value",
                        "digits",
                        "totalDurationMillis",
                        "phases",
                        "imageBase64",
                        "imageMime",
                    ][..],
                ),
                (
                    "ticketStateEvent",
                    &["requestId", "value", "totalDurationMillis", "phases"][..],
                ),
            ] {
                if let Some(Value::Object(item)) = map.get_mut(key) {
                    for field in fields {
                        item.remove(*field);
                    }
                }
            }
            for child in map.values_mut() {
                redact_health(child);
            }
        }
        Value::Array(items) => {
            for child in items {
                redact_health(child);
            }
        }
        _ => {}
    }
}
async fn members(app: &App, req: &mut RequestContext, member: &Member) -> Response {
    let (reducer, email, role) = match req.method {
        Method::POST => {
            let value = match input(req, usize::MAX, None).await {
                Ok(v) => v,
                Err(e) => return api_error(400, "bad_request", &e),
            };
            if form(req) && text(&value, "action") == "remove" {
                (
                    "remove-member",
                    normalize_email(text(&value, "email")),
                    String::new(),
                )
            } else {
                let role = text(&value, "role").trim().to_lowercase();
                if !matches!(role.as_str(), "member" | "admin" | "owner") {
                    return api_error(400, "bad_role", "invalid_role");
                }
                (
                    "upsert-member",
                    normalize_email(text(&value, "email")),
                    role,
                )
            }
        }
        Method::DELETE => (
            "remove-member",
            normalize_email(req.q("email")),
            String::new(),
        ),
        _ => return empty(405),
    };
    let event = if reducer == "remove-member" {
        "member_remove"
    } else {
        "member_upsert"
    };
    let mut value = json!({"ticketId":app.cfg.ticket_id,"actorEmail":normalize_email(&member.identity.email),"email":email,"nowArg":Utc::now()});
    if reducer == "upsert-member" {
        value["role"] = json!(role);
    }
    let result = match app.store.reducer(reducer, value).await {
        Ok(_) => {
            if reducer == "remove-member" {
                app.revoke_member_streams(&email);
            }
            app.store.snapshot().await
        }
        Err(error) => Err(error),
    };
    match result {
        Ok(snapshot) => {
            let snapshot = app.with_active_backend(snapshot);
            app.cache_snapshot(snapshot.clone());
            app.audit(&member.identity.email, event, Value::Null);
            if let Some(out) = form_redirect(req) {
                return out;
            }
            response(
                200,
                api_response(true, Some(pages::redact_statistics(snapshot).0), Some(app.phone_health())),
            )
        }
        Err(error) => {
            app.log_error(
                "state_mutation_failed",
                event,
                &error.to_string(),
                json!({"event":event}),
            );
            let (code, status) = match error.code() {
                "forbidden" => ("forbidden", 403),
                "not_member" => ("not_member", 403),
                "invalid_role" => ("bad_role", 400),
                "owner_protected" => ("owner_protected", 409),
                _ => ("error", 409),
            };
            api_error(status, code, &error.to_string())
        }
    }
}
async fn cold_restart(app: &App, req: &mut RequestContext, member: &Member) -> Response {
    if req.method != Method::POST {
        return empty(405);
    }
    let value = match input(req, 1024, None).await {
        Ok(v) => v,
        Err(_) => return api_error(400, "invalid_cold_restart_id", ""),
    };
    let id = text(&value, "operationId");
    if id.is_empty() || id.len() > 100 {
        return api_error(400, "invalid_cold_restart_id", "");
    }
    match app.store.reducer("begin-cold-restart",json!({"ticketId":app.cfg.ticket_id,"backendId":app.active_backend().id,"operationId":id,"actorEmail":member.identity.email})).await{Ok(_)=>response(202,json!({"ok":true})),Err(e)=>api_error(409,"cold_restart_rejected",&e.to_string())}
}
async fn backends(app: &App, req: &mut RequestContext) -> Response {
    if req.method != Method::GET {
        return empty(405);
    }
    let active = app.active_backend();
    let mut items = Vec::new();
    for backend in &app.cfg.phone.backends {
        let mut item = json!({"id":backend.id,"attachName":backend.attach_name,"baseUrl":backend.base_url,"active":backend.id==active.id,"relay":if backend.id==active.id{app.phone_health()}else{Default::default()},"healthOk":false});
        match probe(backend).await {
            Ok(status) => {
                item["healthOk"] = json!((200..300).contains(&status));
                item["statusCode"] = json!(status);
                if !(200..300).contains(&status) {
                    item["error"] = json!(format!("health returned {status}"));
                }
            }
            Err(e) => item["error"] = json!(e),
        }
        items.push(item);
    }
    response(
        200,
        json!({"ok":true,"activeBackendId":active.id,"backends":items}),
    )
}
async fn switch_backend(app: &App, req: &mut RequestContext, member: &Member) -> Response {
    if req.method != Method::POST {
        return empty(405);
    }
    let input = match input(req, usize::MAX, None).await {
        Ok(v) => v,
        Err(e) => return api_error(400, "bad_request", &e),
    };
    let Some(backend) =
        find_phone_backend(&app.cfg.phone.backends, text(&input, "backendId")).cloned()
    else {
        return api_error(400, "unknown_backend", "Unknown phone backend.");
    };
    let previous = app.active_backend();
    if let Err(error) =
        write_active_phone_backend_id(&app.cfg.phone.active_backend_file, &backend.id)
    {
        return api_error(500, "persist_backend", &error);
    }
    *app.backend.write().unwrap() = backend.clone();
    app.relay.switch_backend(backend.clone());
    let health = app.phone_health();
    let result=app.store.reducer("update-phone",json!({"ticketId":app.cfg.ticket_id,"backendId":backend.id,"attachName":backend.attach_name,"baseUrl":backend.base_url,"desiredState":health.stream_state,"healthJson":"","lastError":health.last_error,"nowArg":Utc::now()})).await;
    let result = match result {
        Ok(_) => app.store.snapshot().await,
        Err(e) => Err(e),
    };
    let snapshot = match result {
        Ok(s) => s,
        Err(e) => {
            app.log_error(
                "backend_switch_phone_state_update_failed",
                &backend.id,
                &e.to_string(),
                json!({"backendId":backend.id}),
            );
            Snapshot(crate::app::api_response(false, None, None)["state"].clone())
        }
    };
    let snapshot = app.with_active_backend(snapshot);
    app.cache_snapshot(snapshot.clone());
    app.audit(
        &member.identity.email,
        "phone_backend_switched",
        json!({"from":previous.id,"to":backend.id}),
    );
    if let Some(out) = form_redirect(req) {
        return out;
    }
    response(
        200,
        json!({"ok":true,"state":pages::redact_statistics(snapshot).0,"phone":health,"activePhoneBackend":backend}),
    )
}
async fn limited_get(url: String, limit: usize) -> Result<(u16, Vec<u8>), String> {
    tokio::time::timeout(Duration::from_secs(2), async {
        let response = reqwest::Client::new()
            .get(url)
            .send()
            .await
            .map_err(|e| e.to_string())?;
        let status = response.status().as_u16();
        let mut stream = response.bytes_stream();
        let mut body = Vec::new();
        while body.len() < limit {
            let Some(chunk) = stream.next().await else {
                break;
            };
            let chunk = chunk.map_err(|e| e.to_string())?;
            body.extend_from_slice(&chunk[..chunk.len().min(limit - body.len())]);
        }
        Ok((status, body))
    })
    .await
    .map_err(|_| "context deadline exceeded".to_owned())?
}
async fn probe(backend: &PhoneBackend) -> Result<u16, String> {
    let base = backend.base_url.trim().trim_end_matches('/');
    if base.is_empty() {
        return Err("base URL is empty".into());
    }
    limited_get(format!("{base}/api/v1/health"), 1024)
        .await
        .map(|v| v.0)
}
async fn phone_health(backend: &PhoneBackend) -> Result<String, String> {
    let base = backend.base_url.trim().trim_end_matches('/');
    let mut last = "base URL is empty".into();
    if !base.is_empty() {
        for path in ["/api/v1/upstream/health", "/api/v1/health"] {
            let result = limited_get(format!("{base}{path}"), 256 * 1024)
                .await
                .and_then(|(status, body)| {
                    if !(200..300).contains(&status) {
                        return Err(format!("health returned {status}"));
                    }
                    if serde_json::from_slice::<Value>(&body).is_err() {
                        return Err("health returned invalid JSON".into());
                    }
                    Ok(String::from_utf8_lossy(&body).into_owned())
                });
            match result {
                Ok(v) => return Ok(v),
                Err(e) => last = e,
            }
        }
    }
    Err(last)
}
