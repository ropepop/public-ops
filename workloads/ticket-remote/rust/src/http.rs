use crate::{
    app::{
        self, App, RequestContext, api_error, asset_version, empty, no_store, not_found, response,
        security,
    },
    templates::asset,
};
use axum::{
    body::Body,
    extract::{FromRequestParts, WebSocketUpgrade},
    http::{HeaderMap, HeaderValue, Method, Request},
    response::{IntoResponse, Response},
};
use serde_json::json;
use std::{net::SocketAddr, sync::Arc};
pub async fn serve(app: Arc<App>, request: Request<Body>, remote: SocketAddr) -> Response {
    let (mut parts, body) = request.into_parts();
    let upgrade = WebSocketUpgrade::from_request_parts(&mut parts, &()).await;
    let mut req = RequestContext::new(Request::from_parts(parts, body), remote);
    let out = dispatch(&app, &mut req, upgrade).await;
    req.finish(out)
}
async fn dispatch(
    app: &Arc<App>,
    req: &mut RequestContext,
    upgrade: Result<WebSocketUpgrade, axum::extract::ws::rejection::WebSocketUpgradeRejection>,
) -> Response {
    if let Some(out) = https_redirect(app, req) {
        return out;
    }
    let raw = percent_encoding::percent_decode_str(req.uri.path())
        .decode_utf8_lossy()
        .into_owned();
    let path = raw.trim_end_matches('/');
    let path = if path.is_empty() { "/" } else { path };
    if !matches!(req.method, Method::GET | Method::HEAD | Method::OPTIONS)
        && !req.header("origin").trim().is_empty()
        && !crate::browser_socket::origin_allowed(app, req.header("origin"))
    {
        return api_error(403, "bad_origin", "Request origin is not allowed.");
    }
    if path == "/" && req.query.contains_key("invite") {
        return crate::invitations::landing(app, req).await;
    }
    if let Some(out) = crate::invitations::handle(app, req, path).await {
        return out;
    }
    if let Some(out) = crate::monitoring::handle(app, req, path).await {
        return out;
    }
    if let Some((key, mime)) = public_asset(&raw) {
        if !matches!(req.method, Method::GET | Method::HEAD) {
            let mut out = empty(405);
            out.headers_mut()
                .insert("allow", HeaderValue::from_static("GET, HEAD"));
            return out;
        }
        let Some(bytes) = asset(key) else {
            return not_found();
        };
        let mut out = ([("content-type", mime)], bytes).into_response();
        security(out.headers_mut(), "", &[]);
        out.headers_mut().insert(
            "cache-control",
            HeaderValue::from_static("public, max-age=3600"),
        );
        return out;
    }
    if let Some(out) = crate::auth_routes::handle(app, req, path).await {
        return out;
    }
    if let Some(out) = crate::admin::handle(app, req, path).await {
        return out;
    }
    if retired_path(path) {
        return retired();
    }
    match path {
        "/api/v1/livez" => {
            let mut out = response(
                200,
                json!({"ok":true,"serverVersion":app::SERVER_VERSION,"assetVersion":asset_version()}),
            );
            release_headers(out.headers_mut());
            out
        }
        "/api/v1/stream" => crate::browser_socket::upgrade(app.clone(), req, upgrade).await,
        "/api/v1/stream/prewarm" => {
            if crate::invitations::guest_from_request(app, req)
                .await
                .is_ok()
            {
                return response(200, json!({"ok":true}));
            }
            let member = match app.require_member(req).await {
                Ok(m) => m,
                Err(out) => return out,
            };
            if req.method != Method::POST {
                return empty(405);
            }
            let _ = req.bytes(1024).await;
            if let Some(runtime) = app.stream.get() {
                runtime
                    .prewarm(&member.session_id, "stream_prewarm", None)
                    .await;
            }
            response(
                202,
                json!({"ok":true,"prewarmMs":30000,"streamMode":"root_hardware_h264"}),
            )
        }
        "/api/v1/internal/service-events" => crate::logging::service_event(app, req).await,
        "/api/v1/activity" => crate::activity::handle(app, req).await,
        "/" => crate::pages::index(app, req).await,
        "/admin" => crate::pages::admin(app, req).await,
        _ if path.starts_with("/static/") => {
            if !crate::invitations::guest_asset_allowed(app, req).await
                && let Err(out) = app.require_member(req).await
            {
                return out;
            }
            static_asset(req, &raw)
        }
        _ => not_found(),
    }
}
fn public_asset(path: &str) -> Option<(&str, &str)> {
    Some(match path {
        "/manifest.webmanifest" => ("pwa/manifest.webmanifest", "application/manifest+json"),
        "/pwa/icon-192.png"
        | "/pwa/icon-512.png"
        | "/pwa/icon-maskable.png"
        | "/pwa/apple-touch-icon.png" => (path.trim_start_matches('/'), "image/png"),
        "/pwa/welcome.js" => ("pwa/welcome.js", "text/javascript; charset=utf-8"),
        "/pwa/install-guide.css" => ("pwa/install-guide.css", "text/css; charset=utf-8"),
        "/pwa/install-apple.png" => ("static/install-apple.png", "image/png"),
        "/pwa/install-firefox.png" => ("static/install-firefox.png", "image/png"),
        "/pwa/install-chrome-choice.png" => ("static/install-chrome-choice.png", "image/png"),
        "/pwa/install-chrome-confirm.png" => ("static/install-chrome-confirm.png", "image/png"),
        "/pwa/install-safari-steps.jpg" => ("static/install-safari-steps.jpg", "image/jpeg"),
        "/pwa/install-safari-add.jpg" => ("static/install-safari-add.jpg", "image/jpeg"),
        _ => return None,
    })
}
fn static_asset(req: &RequestContext, path: &str) -> Response {
    let mut parts = Vec::new();
    for part in path.trim_start_matches("/static/").split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            _ => parts.push(part),
        }
    }
    let key = format!("static/{}", parts.join("/"));
    let Some(bytes) = asset(&key) else {
        return not_found();
    };
    let mime = match key.rsplit('.').next().unwrap_or("") {
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "html" | "tmpl" => "text/html; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "woff2" => "font/woff2",
        "json" => "application/json",
        "map" => "application/octet-stream",
        _ => "application/octet-stream",
    };
    let mut status = 200;
    let mut data = bytes;
    let mut content_range = None;
    if let Some(range) = req.header("range").strip_prefix("bytes=")
        && let Some((a, b)) = range.split_once('-')
    {
        let bounds = if a.is_empty() {
            b.parse::<usize>()
                .ok()
                .filter(|n| *n > 0)
                .map(|n| (bytes.len().saturating_sub(n), bytes.len()))
        } else {
            a.parse::<usize>().ok().zip(if b.is_empty() {
                Some(bytes.len())
            } else {
                b.parse::<usize>()
                    .ok()
                    .and_then(|n| n.checked_add(1))
                    .map(|n| n.min(bytes.len()))
            })
        };
        if let Some((start, end)) =
            bounds.filter(|(start, end)| start < end && *start < bytes.len())
        {
            data = &bytes[start..end];
            status = 206;
            content_range = Some(format!("bytes {start}-{}/{}", end - 1, bytes.len()));
        } else {
            return (
                axum::http::StatusCode::RANGE_NOT_SATISFIABLE,
                [("content-range", format!("bytes */{}", bytes.len()))],
                "invalid range: failed to overlap\n",
            )
                .into_response();
        }
    }
    let mut out = (
        axum::http::StatusCode::from_u16(status).unwrap(),
        [("content-type", mime), ("accept-ranges", "bytes")],
        data,
    )
        .into_response();
    no_store(out.headers_mut());
    out.headers_mut().insert(
        "content-length",
        HeaderValue::from_str(&data.len().to_string()).unwrap(),
    );
    if let Some(range) = content_range {
        out.headers_mut()
            .insert("content-range", HeaderValue::from_str(&range).unwrap());
    }
    out
}
pub fn retired() -> Response {
    api_error(
        410,
        "route_retired",
        "This retired Ticket route has been replaced by the direct Spacetime flow.",
    )
}
fn retired_path(path: &str) -> bool {
    matches!(
        path,
        "/api/v1/session"
            | "/api/v1/me"
            | "/api/v1/state"
            | "/api/v1/client-log"
            | "/api/v1/control-code/request"
            | "/api/v1/control-code/prepare"
            | "/api/v1/control-code/capture"
            | "/api/v1/control-code/close"
            | "/api/v1/control/claim"
            | "/api/v1/control/extend"
            | "/api/v1/control/release"
            | "/api/v1/admin/control/revoke"
            | "/api/v1/admin/ticket/reselect-latest"
    )
}
pub fn release_headers(headers: &mut HeaderMap) {
    for (key, value) in [
        ("x-release-commit", env!("ARBUZAS_RELEASE_SOURCE_COMMIT")),
        ("x-release-build-time", env!("ARBUZAS_RELEASE_BUILD_TIME")),
        ("x-release-dirty", env!("ARBUZAS_RELEASE_SOURCE_DIRTY")),
        ("x-release-id", env!("ARBUZAS_RELEASE_ID")),
        (
            "x-release-source-sha256",
            env!("ARBUZAS_RELEASE_SOURCE_SHA256"),
        ),
    ] {
        if let Ok(value) = HeaderValue::from_str(value) {
            headers.insert(key, value);
        }
    }
}
fn host(raw: &str) -> String {
    let raw = raw.trim();
    if let Ok(addr) = raw.parse::<SocketAddr>() {
        return addr.ip().to_string();
    }
    if raw.bytes().filter(|&b| b == b':').count() == 1
        && let Some((host, port)) = raw.rsplit_once(':')
        && port.parse::<u16>().is_ok()
    {
        return host.to_lowercase();
    }
    raw.trim_matches(['[', ']']).to_lowercase()
}
fn https_redirect(app: &App, req: &RequestContext) -> Option<Response> {
    let public = url::Url::parse(&app.cfg.public_base_url).ok()?;
    if public.scheme() != "https" || public.host_str().is_none() {
        return None;
    }
    let actual = host(req.header("host"));
    if matches!(actual.as_str(), "localhost" | "127.0.0.1" | "::1") {
        return None;
    }
    let target = public.host_str()?.trim_matches(['[', ']']).to_lowercase();
    if actual != target && host(req.header("x-forwarded-host")) != target {
        return None;
    }
    let proto = req.header("x-forwarded-proto").trim();
    let proto = if proto.is_empty() {
        req.uri.scheme_str().unwrap_or_default()
    } else {
        proto
    };
    if proto.eq_ignore_ascii_case("https") {
        return None;
    }
    Some(app::redirect(
        308,
        &format!(
            "{}{}",
            public.origin().ascii_serialization(),
            req.uri.path_and_query().map(|v| v.as_str()).unwrap_or("/")
        ),
    ))
}
