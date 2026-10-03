// Early HTTP exits carry the finished response without a heap allocation.
#![allow(clippy::result_large_err)]
pub mod api;
pub mod assets;
pub mod auth;
pub mod edge;
pub mod pages;
pub mod request;
pub mod server;
use axum::{
    body::Body,
    http::{HeaderMap, HeaderValue, Response},
};
use serde_json::{Value, json};
pub type Reply = Response<Body>;
pub const NO_STORE: &str = "no-store, no-cache, must-revalidate, max-age=0";
pub fn header(headers: &mut HeaderMap, name: &'static str, value: &str) {
    if let Ok(value) = HeaderValue::from_str(value) {
        headers.insert(name, value);
    }
}
pub fn no_store(headers: &mut HeaderMap) {
    header(headers, "cache-control", NO_STORE);
    header(headers, "cdn-cache-control", "no-store");
    header(headers, "cloudflare-cdn-cache-control", "no-store");
}
pub fn no_index(headers: &mut HeaderMap) {
    header(headers, "x-robots-tag", "noindex, noarchive");
}
pub fn response(status: u16, kind: &str, body: impl Into<Body>) -> Reply {
    let mut reply = Response::new(body.into());
    *reply.status_mut() = axum::http::StatusCode::from_u16(status).unwrap();
    header(reply.headers_mut(), "content-type", kind);
    reply
}
pub fn json_reply(status: u16, payload: Value) -> Reply {
    let body = telegramweb::signing::go_json(&payload).unwrap_or_default() + "\n";
    let mut reply = response(status, "application/json; charset=utf-8", body);
    let h = reply.headers_mut();
    header(h, "vary", "Accept-Encoding");
    no_store(h);
    no_index(h);
    reply
}
pub fn error(status: u16, message: &str) -> Reply {
    json_reply(status, json!({"error":message.trim()}))
}
pub fn not_found() -> Reply {
    let mut reply = response(404, "text/plain; charset=utf-8", "404 page not found\n");
    no_store(reply.headers_mut());
    no_index(reply.headers_mut());
    reply
}
pub fn methods(method: &str, allowed: &[&str]) -> Option<Reply> {
    if allowed.contains(&method) {
        None
    } else {
        let mut reply = error(405, "method not allowed");
        header(reply.headers_mut(), "allow", &allowed.join(", "));
        Some(reply)
    }
}
pub fn public_reply(status: u16, mut payload: Value, ttl: Option<i64>) -> Reply {
    edge::redact(&mut payload);
    let mut reply = json_reply(status, payload);
    if let Some(ttl) = ttl {
        let h = reply.headers_mut();
        h.remove("cloudflare-cdn-cache-control");
        let value = format!("public, max-age={ttl}");
        header(h, "cache-control", &value);
        header(h, "cdn-cache-control", &value);
    }
    reply
}
pub fn app_error(error: crate::Error) -> Reply {
    let message = error.to_string();
    let mut cause: &(dyn std::error::Error + 'static) = error.as_ref();
    loop {
        if let Some(rate) = cause.downcast_ref::<crate::reports::RateLimit>() {
            let mut reply = crate::web::error(429, &message);
            if rate.remaining > chrono::Duration::zero() {
                header(
                    reply.headers_mut(),
                    "retry-after",
                    &((rate.remaining.num_milliseconds() + 500) / 1000).to_string(),
                )
            }
            return reply;
        }
        if let Some(err) = cause.downcast_ref::<crate::app::AppError>() {
            return crate::web::error(
                match err {
                    crate::app::AppError::NotFound => 404,
                    crate::app::AppError::CheckInUnavailable => 409,
                },
                &message,
            );
        }
        if cause.to_string() == "schedule unavailable" {
            return crate::web::error(503, &message);
        }
        match cause.source() {
            Some(source) => cause = source,
            None => break,
        }
    }
    crate::web::error(500, &message)
}
