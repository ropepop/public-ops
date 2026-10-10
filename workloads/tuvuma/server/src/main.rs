mod auth;
mod database;
mod media;
mod module_bindings_rust;

use axum::{
    Router,
    body::{Body, to_bytes},
    extract::{
        ConnectInfo, State, WebSocketUpgrade,
        ws::{CloseFrame, Message},
    },
    http::{HeaderMap, HeaderValue, Method, Request, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::get,
};
use database::{Session, reducer};
use module_bindings_rust::*;
use serde_json::{Value, json};
use spacetimedb_sdk::{DbContext, SubscriptionHandle as _, Table};
use std::{
    collections::HashMap,
    net::SocketAddr,
    path::{Component, PathBuf},
    sync::{Arc, Mutex as StdMutex},
    time::{Duration, Instant},
};
use tokio::sync::{Mutex, OnceCell, Semaphore};

type Result<T> = std::result::Result<T, Error>;
#[derive(Debug)]
struct Error(String);
impl From<&str> for Error {
    fn from(s: &str) -> Self {
        Self(s.into())
    }
}
impl From<String> for Error {
    fn from(s: String) -> Self {
        Self(s)
    }
}
impl IntoResponse for Error {
    fn into_response(self) -> Response {
        static KNOWN: std::sync::LazyLock<regex::Regex> =
            std::sync::LazyLock::new(|| regex::Regex::new("^[a-z][a-z_]+$").unwrap());
        static EMBEDDED: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
            regex::Regex::new("not_authenticated|photo_consent_required|photo_pending_review|conversation_unavailable|forbidden|rate_limited|adults_only|account_suspended|invalid_[a-z_]+|photo_limit|daily_upload_limit|media_not_found|profile_not_found|listing_not_found").unwrap()
        });
        let code = if KNOWN.is_match(&self.0) {
            self.0.as_str()
        } else {
            EMBEDDED
                .find(&self.0)
                .map(|m| m.as_str())
                .unwrap_or("request_failed")
        };
        let status = if code == "not_authenticated" {
            401
        } else if code.contains("forbidden") {
            403
        } else if code == "rate_limited" {
            429
        } else if code == "request_timeout" {
            408
        } else if code.ends_with("unavailable") {
            503
        } else if code.ends_with("not_found") {
            404
        } else {
            400
        };
        let mut response = json_response(status, json!({"error":code}));
        if status == 408 {
            response
                .headers_mut()
                .insert("connection", HeaderValue::from_static("close"));
        }
        response
    }
}

struct Config {
    port: u16,
    database: String,
    db_url: String,
    static_root: PathBuf,
    client_id: String,
    issuer: String,
    public_origin: String,
    secret: String,
    upload_token: String,
}
struct App {
    config: Config,
    sessions: SessionCache,
    uploader: Mutex<Option<Arc<Session>>>,
    requests: Mutex<HashMap<String, (u64, usize, usize)>>,
    health: Mutex<Option<(Instant, bool)>>,
    discovery: Mutex<Option<Value>>,
    images: Arc<Semaphore>,
    http: reqwest::Client,
}

type SessionCell = Arc<OnceCell<Arc<Session>>>;
type SessionCache = StdMutex<HashMap<String, SessionCell>>;

struct SessionReservation<'a> {
    cache: &'a SessionCache,
    token: &'a str,
    cell: Option<SessionCell>,
}

impl Drop for SessionReservation<'_> {
    fn drop(&mut self) {
        let mut cache = self.cache.lock().unwrap();
        let cell = self.cell.take().unwrap();
        let current = cache
            .get(self.token)
            .is_some_and(|saved| Arc::ptr_eq(saved, &cell));
        // Drop this waiter under the map lock so simultaneous cancellations agree on the last owner.
        drop(cell);
        if current
            && cache
                .get(self.token)
                .is_some_and(|saved| saved.get().is_none() && Arc::strong_count(saved) == 1)
        {
            cache.remove(self.token);
        }
    }
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
fn env(name: &str, default: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| default.into())
}
fn header<'a>(headers: &'a HeaderMap, name: &str) -> &'a str {
    headers
        .get(name)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
}
fn cookie<'a>(headers: &'a HeaderMap, name: &str) -> &'a str {
    header(headers, "cookie")
        .split(';')
        .filter_map(|v| v.trim().split_once('='))
        .filter(|(key, _)| *key == name)
        .map(|(_, value)| value)
        .next_back()
        .unwrap_or("")
}
fn json_response(status: u16, value: Value) -> Response {
    (
        StatusCode::from_u16(status).unwrap(),
        [
            ("content-type", "application/json; charset=utf-8"),
            ("cache-control", "no-store"),
        ],
        value.to_string(),
    )
        .into_response()
}
fn redirect(location: &str) -> Result<Response> {
    Ok((
        StatusCode::FOUND,
        [(
            "location",
            HeaderValue::from_str(location).map_err(|_| Error::from("invalid_login"))?,
        )],
    )
        .into_response())
}
fn param(url: &url::Url, name: &str) -> String {
    url.query_pairs()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value.into_owned())
        .unwrap_or_default()
}
impl App {
    fn origin(&self, headers: &HeaderMap) -> Result<String> {
        if !self.config.public_origin.is_empty() {
            return Ok(self.config.public_origin.clone());
        }
        let host = header(headers, "host");
        static LOCAL: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
            regex::Regex::new(r"^(localhost|127\.0\.0\.1)(:\d+)?$").unwrap()
        });
        if host.is_empty() {
            return Ok(format!("http://localhost:{}", self.config.port));
        }
        if !LOCAL.is_match(host) {
            return Err("public_origin_required".into());
        }
        Ok(format!("http://{host}"))
    }
    fn same_origin(&self, headers: &HeaderMap) -> Result<()> {
        let expected = self.origin(headers)?;
        let supplied = header(headers, "origin");
        if (!supplied.is_empty() && supplied != expected)
            || (supplied.is_empty() && header(headers, "sec-fetch-site") == "cross-site")
        {
            return Err("origin_forbidden".into());
        }
        Ok(())
    }
    fn set_cookie(
        &self,
        headers: &HeaderMap,
        response: &mut Response,
        name: &str,
        value: &str,
        age: u64,
    ) -> Result<()> {
        let secure = if self.origin(headers)?.starts_with("https:") {
            "; Secure"
        } else {
            ""
        };
        let value =
            format!("{name}={value}; Path=/; HttpOnly; SameSite=Lax; Max-Age={age}{secure}");
        response.headers_mut().append(
            "set-cookie",
            HeaderValue::from_str(&value).map_err(|_| Error::from("invalid_login"))?,
        );
        Ok(())
    }
    async fn rate(&self, headers: &HeaderMap, address: SocketAddr, guest: bool) -> Result<()> {
        let key = if !self.config.public_origin.is_empty()
            && !header(headers, "cf-connecting-ip").is_empty()
        {
            header(headers, "cf-connecting-ip").to_owned()
        } else {
            address.ip().to_string()
        };
        let minute = now_ms() / 60000;
        let mut requests = self.requests.lock().await;
        let row = requests.entry(key).or_insert((minute, 0, 0));
        if row.0 != minute {
            *row = (minute, 0, 0);
        }
        row.1 += 1;
        if guest {
            row.2 += 1;
        }
        if row.1 > 240 || (guest && row.2 > 10) {
            return Err("rate_limited".into());
        }
        Ok(())
    }
    async fn get_session(&self, headers: &HeaderMap) -> Result<Arc<Session>> {
        let token = cookie(headers, "tuvuma_session");
        if token.is_empty() {
            return Err("not_authenticated".into());
        }
        let cell = {
            let mut sessions = self.sessions.lock().unwrap();
            if sessions
                .get(token)
                .and_then(|cell| cell.get())
                .is_some_and(|s| !s.active())
            {
                sessions.remove(token);
            }
            if !sessions.contains_key(token) && sessions.len() >= 256 {
                return Err("capacity_unavailable".into());
            }
            sessions.entry(token.into()).or_default().clone()
        };
        let reservation = SessionReservation {
            cache: &self.sessions,
            token,
            cell: Some(cell),
        };
        let session = reservation
            .cell
            .as_ref()
            .unwrap()
            .get_or_try_init(|| database::connect(&self.config, Some(token.to_owned())))
            .await?;
        session.touch();
        Ok(session.clone())
    }
    fn retain(&self, s: Arc<Session>) {
        self.sessions
            .lock()
            .unwrap()
            .insert(s.token.clone(), Arc::new(OnceCell::new_with(Some(s))));
    }
    async fn upload_session(&self) -> Result<Arc<Session>> {
        if self.config.upload_token.is_empty() {
            return Err("upload_service_unavailable".into());
        }
        let mut saved = self.uploader.lock().await;
        if saved.as_ref().is_none_or(|s| !s.active()) {
            *saved = Some(
                database::connect(&self.config, Some(self.config.upload_token.clone())).await?,
            );
        }
        Ok(saved.as_ref().unwrap().clone())
    }
}

async fn body_json(body: Body) -> Result<Value> {
    serde_json::from_slice(&read_body(body, 16384).await?).map_err(|_| "request_failed".into())
}
async fn read_body(body: Body, limit: usize) -> Result<Vec<u8>> {
    tokio::time::timeout(Duration::from_secs(15), to_bytes(body, limit))
        .await
        .map_err(|_| Error::from("request_timeout"))?
        .map(|b| b.to_vec())
        .map_err(|_| "request_too_large".into())
}

async fn handle(
    State(app): State<Arc<App>>,
    ConnectInfo(address): ConnectInfo<SocketAddr>,
    request: Request<Body>,
) -> Result<Response> {
    let (parts, body) = request.into_parts();
    let headers = &parts.headers;
    let method = parts.method;
    let url = url::Url::parse(&format!(
        "http://localhost:{}{}",
        app.config.port, parts.uri
    ))
    .map_err(|_| Error::from("request_failed"))?;
    let path = url.path();
    if method != Method::GET && method != Method::HEAD {
        app.same_origin(headers)?;
    }
    if path == "/healthz" {
        let mut cached = app.health.lock().await;
        if cached.is_none_or(|(when, _)| when.elapsed() > Duration::from_secs(5)) {
            let ok = match database::connect(&app.config, None).await {
                Ok(s) => {
                    s.disconnect();
                    true
                }
                Err(_) => false,
            };
            *cached = Some((Instant::now(), ok));
        }
        let ok = cached.unwrap().1;
        return Ok(json_response(
            if ok { 200 } else { 503 },
            json!({"ok":ok,"database":if ok {"available"} else {"unavailable"}}),
        ));
    }
    if path.starts_with("/api/") || path.starts_with("/auth/") {
        app.rate(
            headers,
            address,
            path == "/api/session" && method == Method::POST,
        )
        .await?;
    }
    if path == "/api/session" && method == Method::GET {
        if cookie(headers, "tuvuma_session").is_empty() {
            return Ok(json_response(
                200,
                json!({"authenticated":false,"authEnabled":!app.config.client_id.is_empty(),"admin":false}),
            ));
        }
        let result = async {
            let s = app.get_session(headers).await?;
            let _serial = s.serial.lock().await;
            s.snapshot().await
        }
        .await;
        return match result {
            Ok(data) => Ok(session_response(&app, data)),
            Err(e) if e.0 == "not_authenticated" => {
                let mut response = json_response(
                    200,
                    json!({"authenticated":false,"authEnabled":!app.config.client_id.is_empty(),"admin":false}),
                );
                app.set_cookie(headers, &mut response, "tuvuma_session", "", 0)?;
                Ok(response)
            }
            Err(e) => Err(e),
        };
    }
    if path == "/api/session" && method == Method::POST {
        let data = body_json(body).await?;
        if data["adult"] != true {
            return Err("adults_only".into());
        }
        let token = cookie(headers, "tuvuma_session");
        if token.is_empty() && app.sessions.lock().unwrap().len() >= 256 {
            return Err("capacity_unavailable".into());
        }
        let s = if token.is_empty() {
            database::connect(&app.config, None).await?
        } else {
            app.get_session(headers).await?
        };
        reducer(&s, |done| {
            s.conn.reducers.enter_then(
                true,
                data["language"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .unwrap_or("lv")
                    .into(),
                done,
            )
        })
        .await?;
        app.retain(s.clone());
        let data = s.snapshot().await?;
        let mut response = session_response(&app, data);
        app.set_cookie(
            headers,
            &mut response,
            "tuvuma_session",
            &s.token,
            30 * 86400,
        )?;
        return Ok(response);
    }
    if path == "/api/snapshot" && method == Method::GET {
        let s = app.get_session(headers).await?;
        let _serial = s.serial.lock().await;
        let number = |name: &str, fallback: f64| -> Result<f64> {
            let raw = url
                .query_pairs()
                .find(|(k, _)| k == name)
                .map(|(_, v)| v.into_owned());
            let n = match raw {
                None => fallback,
                Some(s) if s.trim().is_empty() => 0.,
                Some(s) => s.parse().map_err(|_| Error::from("invalid_selection"))?,
            };
            if !n.is_finite() {
                Err("invalid_selection".into())
            } else {
                Ok(n)
            }
        };
        let (west, south, east, north, before) = (
            number("west", 23.8)?,
            number("south", 56.8)?,
            number("east", 24.4)?,
            number("north", 57.1)?,
            number("before", 0.)?,
        );
        if before < i64::MIN as f64 || before >= -(i64::MIN as f64) {
            return Err("invalid_selection".into());
        }
        reducer(&s, |done| {
            s.conn.reducers.select_then(
                west,
                south,
                east,
                north,
                param(&url, "conversation"),
                before as i64,
                String::new(),
                false,
                done,
            )
        })
        .await?;
        return Ok(json_response(200, s.snapshot().await?));
    }
    if path == "/api/action" && method == Method::POST {
        let data = body_json(body).await?;
        let s = app.get_session(headers).await?;
        let _serial = s.serial.lock().await;
        reducer(&s, |done| {
            s.conn.reducers.action_then(data.to_string(), done)
        })
        .await?;
        let mut response = json_response(200, json!({"ok":true}));
        if data["type"] == "deleteAccount" {
            app.set_cookie(headers, &mut response, "tuvuma_session", "", 0)?;
        }
        return Ok(response);
    }
    if path == "/api/media" && method == Method::POST {
        let s = app.get_session(headers).await?;
        s.snapshot().await?;
        if !["image/jpeg", "image/png", "image/webp"].contains(&header(headers, "content-type")) {
            return Err("unsupported_image".into());
        }
        let permit = app
            .images
            .clone()
            .try_acquire_owned()
            .map_err(|_| Error::from("upload_busy"))?;
        let input = read_body(body, 10 * 1024 * 1024).await.map_err(|error| {
            if error.0 == "request_timeout" {
                error
            } else {
                Error::from("invalid_image")
            }
        })?;
        let (bytes, thumbnail) = tokio::task::spawn_blocking(move || {
            let _permit = permit;
            media::process(&input)
        })
        .await
        .map_err(|_| Error::from("invalid_image"))??;
        if bytes.len() > 1048576 || thumbnail.len() > 32768 {
            return Err("image_too_large".into());
        }
        let id = uuid::Uuid::new_v4().to_string();
        let upload = app.upload_session().await?;
        let _serial = s.serial.lock().await;
        reducer(&upload, |done| {
            upload.conn.reducers.upload_then(
                s.conn.identity(),
                id.clone(),
                param(&url, "private") == "1",
                bytes,
                thumbnail,
                done,
            )
        })
        .await?;
        return Ok(json_response(
            200,
            json!({"id":id,"url":format!("/api/media/{id}"),"thumb":format!("/api/media/{id}?thumb=1")}),
        ));
    }
    if path.starts_with("/api/media/") && method == Method::GET {
        let id = &path["/api/media/".len()..];
        if id.len() != 36
            || !id
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b) || b == b'-')
        {
            return Err("media_not_found".into());
        }
        let s = app.get_session(headers).await?;
        let _serial = s.serial.lock().await;
        reducer(&s, |done| {
            s.conn
                .reducers
                .select_media_then(id.into(), param(&url, "thumb") == "1", done)
        })
        .await?;
        let handle = database::subscription(&s, "SELECT * FROM authorized_media").await?;
        let bytes = s
            .conn
            .db
            .authorized_media()
            .iter()
            .find(|m| m.id == id)
            .map(|m| m.bytes);
        let (tx, rx) = tokio::sync::oneshot::channel();
        handle
            .unsubscribe_then(Box::new(move |_| {
                let _ = tx.send(());
            }))
            .map_err(|_| Error::from("database_unavailable"))?;
        database::timeout(rx)
            .await?
            .map_err(|_| Error::from("database_unavailable"))?;
        return Ok((
            [
                ("content-type", "image/webp"),
                ("cache-control", "private, no-store"),
            ],
            bytes.ok_or_else(|| Error::from("media_not_found"))?,
        )
            .into_response());
    }
    if path == "/auth/login" && method == Method::GET {
        return auth::login(&app, headers).await;
    }
    if path == "/auth/callback" && method == Method::GET {
        return auth::callback(&app, headers, &url).await;
    }
    if path == "/auth/logout" && method == Method::POST {
        let token = cookie(headers, "tuvuma_session");
        if !token.is_empty() {
            let s = app.get_session(headers).await?;
            let _serial = s.serial.lock().await;
            let result = reducer(&s, |done| s.conn.reducers.leave_then(done)).await;
            let _ = s.events.send(database::Change::Closed);
            s.disconnect();
            app.sessions.lock().unwrap().remove(token);
            result?;
        }
        let mut response = json_response(200, json!({"ok":true}));
        app.set_cookie(headers, &mut response, "tuvuma_session", "", 0)?;
        return Ok(response);
    }
    if path.starts_with("/api/") || path.starts_with("/auth/") {
        return Ok(json_response(404, json!({"error":"not_found"})));
    }
    if method != Method::GET && method != Method::HEAD {
        return Ok(json_response(405, json!({"error":"method_not_allowed"})));
    }
    let decoded = percent_encoding::percent_decode_str(path)
        .decode_utf8()
        .map_err(|_| Error::from("request_failed"))?;
    let mut relative = PathBuf::new();
    for component in std::path::Path::new(decoded.as_ref()).components() {
        match component {
            Component::Normal(c) => relative.push(c),
            Component::ParentDir => {
                if !relative.pop() {
                    return Err("not_found".into());
                }
            }
            _ => {}
        }
    }
    let mut file = app.config.static_root.join(relative);
    if !tokio::fs::metadata(&file).await.is_ok_and(|m| m.is_file()) {
        file = app.config.static_root.join("index.html");
    }
    let bytes = tokio::fs::read(&file)
        .await
        .map_err(|_| Error::from("request_failed"))?;
    let ext = file.extension().and_then(|s| s.to_str()).unwrap_or("");
    let kind = match ext {
        "html" => "text/html; charset=utf-8",
        "js" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "webp" => "image/webp",
        "ico" => "image/x-icon",
        "woff2" => "font/woff2",
        "json" => "application/json",
        "webmanifest" => "application/manifest+json",
        _ => "application/octet-stream",
    };
    Ok((
        [
            ("content-type", kind),
            (
                "cache-control",
                if ext == "html" {
                    "no-store"
                } else {
                    "public, max-age=3600"
                },
            ),
        ],
        if method == Method::HEAD {
            Vec::new()
        } else {
            bytes
        },
    )
        .into_response())
}
fn session_response(app: &App, data: Value) -> Response {
    json_response(
        200,
        json!({"authenticated":true,"authEnabled":!app.config.client_id.is_empty(),"admin":data["admin"],"profile":data["me"]}),
    )
}

async fn events(
    State(app): State<Arc<App>>,
    ConnectInfo(address): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    uri: axum::http::Uri,
    ws: std::result::Result<
        WebSocketUpgrade,
        axum::extract::ws::rejection::WebSocketUpgradeRejection,
    >,
) -> Result<Response> {
    if !header(&headers, "upgrade").eq_ignore_ascii_case("websocket") {
        app.rate(&headers, address, false).await?;
        return Ok(json_response(404, json!({"error":"not_found"})));
    }
    let ws = ws.map_err(|_| Error::from("not_authenticated"))?;
    let s = async {
        if uri != "/api/events" {
            return Err(Error::from("not_found"));
        }
        app.same_origin(&headers)?;
        app.rate(&headers, address, false).await?;
        let s = app.get_session(&headers).await?;
        s.snapshot().await?;
        Ok(s)
    }
    .await
    .map_err(|_| Error::from("not_authenticated"))?;
    let mut changes = s.events.subscribe();
    Ok(ws.max_message_size(1024).max_frame_size(1024).on_upgrade(move |mut socket| async move {
        s.clients.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let _client = database::Client(s.clone());
        loop {
            tokio::select! {
                event = changes.recv() => {
                    let message = match event { Ok(database::Change::Changed) => Message::Text("{\"type\":\"changed\"}".into()), Ok(database::Change::Ended) => Message::Text("{\"type\":\"sessionEnded\"}".into()), Ok(database::Change::Closed) => {let _=socket.send(Message::Close(None)).await;break;}, _ => { let _ = socket.send(Message::Close(Some(CloseFrame {code:1013,reason:"Database connection interrupted".into()}))).await; break; } };
                    if !matches!(tokio::time::timeout(Duration::from_secs(10),socket.send(message)).await,Ok(Ok(()))) { break; }
                },
                received = socket.recv() => if matches!(received,None|Some(Err(_))|Some(Ok(Message::Close(_)))) { break; }
            }
        }
    }))
}

async fn security(request: Request<Body>, next: Next) -> Response {
    let mut response = next.run(request).await;
    for (name, value) in [
        ("x-content-type-options", "nosniff"),
        ("referrer-policy", "strict-origin-when-cross-origin"),
        (
            "permissions-policy",
            "geolocation=(self), camera=(), microphone=()",
        ),
        (
            "content-security-policy",
            "default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob: https://tile.openstreetmap.org https://*.tile.openstreetmap.org; connect-src 'self'; font-src 'self'; object-src 'none'; base-uri 'none'; frame-ancestors 'none'; form-action 'self'",
        ),
    ] {
        response
            .headers_mut()
            .insert(name, HeaderValue::from_static(value));
    }
    response
}

async fn provision_uploader(uri: &str, database: &str, target: &str) -> Result<()> {
    use std::{fs, io::Write, os::unix::fs::OpenOptionsExt, path::Path};
    let session = database::connect_uploader(uri, database).await?;
    let target = Path::new(target);
    let temporary = target.with_file_name(format!(".tuvuma-uploader-{}.tmp", uuid::Uuid::new_v4()));
    let result = (|| -> std::io::Result<()> {
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&temporary)?;
        file.write_all(session.token.as_bytes())?;
        file.sync_all()?;
        // Publish the complete secret without replacing an existing path,
        // including a symlink. No partially written final token is exposed.
        fs::hard_link(&temporary, target)?;
        Ok(())
    })();
    let _ = fs::remove_file(&temporary);
    result.map_err(|_| Error::from("uploader_file_failed"))?;
    println!(
        "{}",
        json!({"uploaderIdentity":session.conn.identity().to_hex().to_string()})
    );
    Ok(())
}

#[cfg(test)]
mod session_reservation_tests {
    use super::*;

    fn reserve<'a>(cache: &'a SessionCache, token: &'a str) -> SessionReservation<'a> {
        let cell = cache
            .lock()
            .unwrap()
            .entry(token.into())
            .or_default()
            .clone();
        SessionReservation {
            cache,
            token,
            cell: Some(cell),
        }
    }

    #[test]
    fn only_the_last_waiter_releases_an_empty_reservation() {
        let cache = SessionCache::default();
        let first = reserve(&cache, "same-session");
        let second = reserve(&cache, "same-session");
        assert!(Arc::ptr_eq(
            first.cell.as_ref().unwrap(),
            second.cell.as_ref().unwrap()
        ));
        drop(first);
        assert_eq!(cache.lock().unwrap().len(), 1);
        drop(second);
        assert!(cache.lock().unwrap().is_empty());
    }

    #[test]
    fn an_old_waiter_cannot_remove_its_replacement() {
        let cache = SessionCache::default();
        let old = reserve(&cache, "same-session");
        cache.lock().unwrap().remove("same-session");
        let replacement = reserve(&cache, "same-session");
        drop(old);
        assert_eq!(cache.lock().unwrap().len(), 1);
        drop(replacement);
        assert!(cache.lock().unwrap().is_empty());
    }
}

#[tokio::main(flavor = "multi_thread", worker_threads = 2)]
async fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    match std::env::args().nth(1).as_deref() {
        Some("provision-uploader") => {
            let args: Vec<String> = std::env::args().skip(2).take(3).collect();
            if args.len() != 3 || args.iter().any(String::is_empty) {
                return Err(
                    "Usage: tsx provision-uploader.ts <server-url> <database> <new-token-file>"
                        .into(),
                );
            }
            let mut terminated =
                tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
            // A file-size limit must return EFBIG through the atomic-write
            // cleanup path instead of terminating with a partial staging file.
            let _file_limit =
                tokio::signal::unix::signal(tokio::signal::unix::SignalKind::from_raw(25))?;
            let task =
                tokio::spawn(async move { provision_uploader(&args[0], &args[1], &args[2]).await });
            // The SDK also performs blocking connection setup. The command owns
            // its complete deadline, including that setup, as the Node timer did.
            tokio::select! {
                result = task => if result.is_ok_and(|result| result.is_ok()) { return Ok(()); },
                _ = tokio::time::sleep(Duration::from_secs(15)) => {
                    eprintln!("Uploader provisioning timed out");
                    std::process::exit(1);
                },
                _ = terminated.recv() => std::process::exit(143),
                _ = tokio::signal::ctrl_c() => std::process::exit(130),
            }
            eprintln!("Uploader provisioning failed");
            std::process::exit(1);
        }
        Some("--public-origin") => {
            print!("{}", env("PUBLIC_ORIGIN", ""));
            return Ok(());
        }
        Some("--healthcheck") => {
            let ok = reqwest::Client::builder()
                .timeout(Duration::from_secs(14))
                .build()?
                .get(format!("http://127.0.0.1:{}/healthz", env("PORT", "9340")))
                .send()
                .await
                .is_ok_and(|reply| reply.status().is_success());
            std::process::exit(if ok { 0 } else { 1 });
        }
        Some(_) => return Err("Unknown argument".into()),
        None => {}
    }
    let config = Config {
        port: env("PORT", "9340").parse()?,
        database: env("SPACETIME_DATABASE", "tuvuma-local"),
        db_url: env("SPACETIME_URL", "http://127.0.0.1:9350"),
        static_root: PathBuf::from(env(
            "WEB_DIST_DIR",
            concat!(env!("CARGO_MANIFEST_DIR"), "/../web-client/dist"),
        )),
        client_id: env("OIDC_CLIENT_ID", ""),
        issuer: env("OIDC_ISSUER", "https://auth.spacetimedb.com/oidc"),
        public_origin: env("PUBLIC_ORIGIN", ""),
        secret: env("COOKIE_SECRET", ""),
        upload_token: env("MEDIA_UPLOAD_TOKEN", ""),
    };
    if !config.client_id.is_empty()
        && (config.secret.encode_utf16().count() < 32 || config.public_origin.is_empty())
    {
        return Err(
            "OIDC requires PUBLIC_ORIGIN and COOKIE_SECRET with at least 32 characters".into(),
        );
    }
    let _vips = media::initialize()?;
    let listener =
        tokio::net::TcpListener::bind(format!("{}:{}", env("HOST", "0.0.0.0"), config.port))
            .await?;
    let app = Arc::new(App {
        config,
        sessions: StdMutex::new(HashMap::new()),
        uploader: Mutex::new(None),
        requests: Mutex::new(HashMap::new()),
        health: Mutex::new(None),
        discovery: Mutex::new(None),
        images: Arc::new(Semaphore::new(1)),
        http: reqwest::Client::builder()
            .timeout(Duration::from_secs(10))
            .build()?,
    });
    let reap_app = app.clone();
    let reap = tokio::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(30)).await;
            reap_app.sessions.lock().unwrap().retain(|_, cell| {
                cell.get().map_or_else(
                    || Arc::strong_count(cell) > 1,
                    |s| {
                        if !s.active()
                            || (s.clients.load(std::sync::atomic::Ordering::Relaxed) == 0
                                && s.idle_ms() > 120000)
                        {
                            s.disconnect();
                            false
                        } else {
                            true
                        }
                    },
                )
            });
            reap_app
                .requests
                .lock()
                .await
                .retain(|_, r| r.0 >= (now_ms() / 60000).saturating_sub(2));
        }
    });
    println!("Tuvuma listening on {}", app.config.port);
    let router = Router::new()
        .route("/api/events", get(events))
        .fallback(handle)
        .layer(middleware::from_fn(security))
        .with_state(app.clone());
    let (shutdown_tx, shutdown_rx) = tokio::sync::watch::channel(false);
    let mut connections = tokio::task::JoinSet::new();
    let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
    loop {
        tokio::select! {
            _=tokio::signal::ctrl_c()=>break,
            _=term.recv()=>break,
            Some(_)=connections.join_next(),if !connections.is_empty()=>{},
            accepted=listener.accept()=>{
                let (socket,address)=accepted?;
                let service=hyper_util::service::TowerToHyperService::new(router.clone().layer(axum::Extension(ConnectInfo(address))));
                let mut shutdown=shutdown_rx.clone();
                connections.spawn(async move {
                    let mut http=hyper::server::conn::http1::Builder::new();
                    http.timer(hyper_util::rt::TokioTimer::new()).header_read_timeout(Duration::from_secs(15)).max_buf_size(16384);
                    let connection=http.serve_connection(hyper_util::rt::TokioIo::new(socket),service).with_upgrades();
                    tokio::pin!(connection);
                    tokio::select! { _=&mut connection=>{}, _=shutdown.changed()=>{connection.as_mut().graceful_shutdown();let _=connection.await;} }
                });
            }
        }
    }
    // Preserve the existing forced three-second stop even if a native decoder is still busy.
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_secs(3));
        std::process::exit(0);
    });
    reap.abort();
    let _ = shutdown_tx.send(true);
    for cell in app.sessions.lock().unwrap().values() {
        if let Some(s) = cell.get() {
            s.disconnect();
        }
    }
    if let Some(s) = app.uploader.lock().await.as_ref() {
        s.disconnect();
    }
    while connections.join_next().await.is_some() {}
    Ok(())
}
