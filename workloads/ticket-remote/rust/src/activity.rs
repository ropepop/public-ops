//! Authenticated version checks only; browsers cannot submit usage measurements.
use crate::app::{App, RequestContext, SERVER_VERSION, account_scope, empty, no_store, response};
use axum::{
    http::{HeaderValue, Method},
    response::Response,
};
use serde_json::json;

pub async fn handle(app: &App, req: &mut RequestContext) -> Response {
    let mut out = if req.method != Method::POST {
        let mut out = empty(405);
        out.headers_mut()
            .insert("allow", HeaderValue::from_static("POST"));
        out
    } else if !crate::browser_socket::origin_allowed(app, req.header("origin")) {
        empty(403)
    } else {
        match app.auth.identity_from_headers(&req.headers).await {
            Ok(id) => response(
                200,
                json!({"accountScopeId":account_scope(&id.email),"serverVersion":SERVER_VERSION,"serverTime":chrono::Utc::now()}),
            ),
            Err(_) => empty(401),
        }
    };
    no_store(out.headers_mut());
    out
}
