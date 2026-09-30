//! Existing Kontrole HTTP contracts; one owner for authentication and mutations.
#![allow(clippy::result_large_err)]
pub mod assets;
pub mod auth;
pub mod request;
pub mod server;
use axum::{
    body::Body,
    http::{HeaderMap, HeaderValue, Response},
};
use serde::Serialize;
use serde_json::json;
pub type Reply = Response<Body>;
pub fn header(headers: &mut HeaderMap, name: &'static str, value: &str) {
    if let Ok(value) = HeaderValue::from_str(value) {
        headers.insert(name, value);
    }
}
pub fn no_store(headers: &mut HeaderMap) {
    header(
        headers,
        "cache-control",
        "no-store, no-cache, must-revalidate, max-age=0",
    );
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
pub fn json_reply(status: u16, payload: impl Serialize) -> Reply {
    match telegramweb::signing::go_serialize(&payload) {
        Ok(body) => {
            let mut reply = response(status, "application/json; charset=utf-8", body + "\n");
            let h = reply.headers_mut();
            no_index(h);
            header(h, "x-content-type-options", "nosniff");
            header(h, "vary", "Accept-Encoding");
            reply
        }
        Err(_) => response(
            500,
            "application/json; charset=utf-8",
            "{\"error\":\"invalid response\"}\n",
        ),
    }
}
pub fn error(status: u16, message: &str) -> Reply {
    let mut reply = json_reply(status, json!({"error":message}));
    header(
        reply.headers_mut(),
        "cache-control",
        "no-store, no-cache, must-revalidate, max-age=0",
    );
    header(reply.headers_mut(), "cdn-cache-control", "no-store");
    reply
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

pub(crate) mod api;
mod health;
