use crate::{
    auth::{self, Identity, Validator},
    config::{Config, PhoneBackend},
    protocol::{Health, Hub},
    store::{Snapshot, Store, text},
    templates::{Templates, script_json},
};
use axum::{
    body::{Body, to_bytes},
    http::{HeaderMap, HeaderValue, Method, Request, StatusCode, Uri},
    response::{IntoResponse, Response},
};
use chrono::Utc;
use rand::RngCore;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    net::SocketAddr,
    path::Path,
    sync::{Arc, Mutex, OnceLock, RwLock},
    time::{Duration, Instant},
};

pub const SERVER_VERSION: &str = "ticket-remote-2026-10-13-pwa-presentation-v236";
pub struct App {
    pub cfg: Config,
    pub auth: Validator,
    pub store: Store,
    pub templates: Templates,
    pub backend: RwLock<PhoneBackend>,
    pub relay: Arc<crate::relay::Relay>,
    pub clients: Mutex<BTreeMap<String, Arc<crate::client::Client>>>,
    pub authority: Mutex<crate::authority::Authority>,
    pub invitation_limiter: Mutex<crate::invitations::Limiter>,
    pub hub: Mutex<Hub>,
    pub stream: OnceLock<Arc<crate::stream::Runtime>>,
    pub push: Option<crate::monitoring::Push>,
    pub browser_log_rate: Mutex<crate::logging::Rate>,
    pub trial_admission: Arc<tokio::sync::Mutex<()>>,
    cache: Mutex<Option<(Instant, Snapshot)>>,
}
pub struct RequestContext {
    pub method: Method,
    pub uri: Uri,
    pub headers: HeaderMap,
    pub query: BTreeMap<String, String>,
    pub remote: SocketAddr,
    pub body: Body,
    pub cookies: Vec<String>,
}
impl RequestContext {
    pub fn new(request: Request<Body>, remote: SocketAddr) -> Self {
        let (parts, body) = request.into_parts();
        let mut query = BTreeMap::new();
        for (k, v) in url::form_urlencoded::parse(parts.uri.query().unwrap_or("").as_bytes()) {
            query
                .entry(k.into_owned())
                .or_insert_with(|| v.into_owned());
        }
        Self {
            method: parts.method,
            uri: parts.uri,
            headers: parts.headers,
            query,
            remote,
            body,
            cookies: Vec::new(),
        }
    }
    pub fn q(&self, name: &str) -> &str {
        self.query.get(name).map(String::as_str).unwrap_or("")
    }
    pub fn header(&self, name: &str) -> &str {
        self.headers
            .get(name)
            .and_then(|h| h.to_str().ok())
            .unwrap_or("")
    }
    pub fn cookie(&self, name: &str) -> String {
        auth::cookie_value(&self.headers, name).unwrap_or_default()
    }
    pub async fn bytes(&mut self, limit: usize) -> Result<Vec<u8>, String> {
        to_bytes(std::mem::replace(&mut self.body, Body::empty()), limit)
            .await
            .map(|b| b.to_vec())
            .map_err(|_| "request body exceeded limit".into())
    }
    pub async fn json_prefix(&mut self, limit: usize) -> Result<Value, String> {
        serde_json::from_slice(&self.json_prefix_bytes(limit).await?).map_err(|e| e.to_string())
    }
    pub async fn json_prefix_bytes(&mut self, limit: usize) -> Result<Vec<u8>, String> {
        use futures_util::StreamExt;
        let mut stream = std::mem::replace(&mut self.body, Body::empty()).into_data_stream();
        let mut bytes = Vec::new();
        while let Some(chunk) = stream.next().await {
            let chunk = chunk.map_err(|e| e.to_string())?;
            let remaining = limit.saturating_sub(bytes.len());
            bytes.extend_from_slice(&chunk[..remaining.min(chunk.len())]);
            let mut decoder = serde_json::Deserializer::from_slice(&bytes).into_iter::<Value>();
            match decoder.next() {
                Some(Ok(_)) => {
                    let end = decoder.byte_offset();
                    bytes.truncate(end);
                    return Ok(bytes);
                }
                Some(Err(e)) if !e.is_eof() => return Err(e.to_string()),
                _ => {}
            }
            if bytes.len() >= limit {
                return Err("http: request body too large".into());
            }
        }
        let mut decoder = serde_json::Deserializer::from_slice(&bytes).into_iter::<Value>();
        decoder
            .next()
            .ok_or_else(|| "EOF".to_owned())?
            .map_err(|e| e.to_string())?;
        let end = decoder.byte_offset();
        bytes.truncate(end);
        Ok(bytes)
    }
    pub fn finish(&self, mut response: Response) -> Response {
        for cookie in &self.cookies {
            if let Ok(value) = HeaderValue::from_str(cookie) {
                response.headers_mut().append("set-cookie", value);
            }
        }
        if self.method == Method::HEAD {
            *response.body_mut() = Body::empty();
        }
        response
    }
}
#[derive(Default, Clone, Copy)]
pub struct MemberOptions {
    pub cached_first: bool,
    pub require_fresh: bool,
    pub write_session: bool,
}
pub struct Member {
    pub identity: Identity,
    pub session_id: String,
    pub snapshot: Snapshot,
    pub fresh: bool,
}
impl App {
    pub fn new(cfg: Config) -> Result<Self, String> {
        let store = Store::new(
            &cfg.state.spacetime_client_url,
            Path::new(&cfg.state.spacetime_sidecar_write_token_file),
            &cfg.ticket_id,
            cfg.state.http_timeout,
        )
        .map_err(|e| e.to_string())?;
        let backend = PhoneBackend {
            id: cfg.phone.backend_id.clone(),
            attach_name: cfg.phone.attach_name.clone(),
            base_url: cfg.phone.base_url.clone(),
        };
        let relay = crate::relay::Relay::new(cfg.phone.clone());
        let push = crate::monitoring::Push::load(&cfg.web_push_key_file)?;
        Ok(Self {
            auth: Validator::new(cfg.access.clone()),
            cfg,
            store,
            templates: Templates::new()?,
            backend: RwLock::new(backend),
            relay,
            clients: Mutex::new(BTreeMap::new()),
            authority: Mutex::new(Default::default()),
            invitation_limiter: Mutex::new(Default::default()),
            hub: Mutex::new(Hub::default()),
            stream: OnceLock::new(),
            push,
            browser_log_rate: Mutex::new(Default::default()),
            trial_admission: Arc::new(tokio::sync::Mutex::new(())),
            cache: Mutex::new(None),
        })
    }
    pub async fn bootstrap(&self) -> Result<(), String> {
        let backend = self.active_backend();
        self.store.reducer("service-bootstrap",json!({"ticketId":self.cfg.ticket_id,"displayName":self.cfg.ticket_display_name,"adminEmail":self.cfg.bootstrap_admin_email,"phoneBackendId":backend.id,"phoneBaseUrl":backend.base_url,"phoneAttachName":backend.attach_name,"authIssuer":self.cfg.access.oidc_issuer,"authAudience":self.cfg.access.oidc_client_id})).await.map(|_|()).map_err(|e|e.to_string())
    }
    pub fn active_backend(&self) -> PhoneBackend {
        self.backend.read().unwrap().clone()
    }
    pub fn phone_health(&self) -> Health {
        self.relay.snapshot()
    }
    pub fn with_active_backend(&self, mut snapshot: Snapshot) -> Snapshot {
        let backend = self.active_backend();
        let health = self.phone_health();
        if backend.id.is_empty() {
            return snapshot;
        }
        if snapshot.0["phone"]["id"] != backend.id {
            snapshot.0["phone"] = json!({"id":backend.id});
        }
        let desired = if health.stream_state.is_empty() {
            "idle"
        } else {
            &health.stream_state
        };
        for (key, value) in [
            ("attachName", backend.attach_name.as_str()),
            ("baseUrl", backend.base_url.as_str()),
            ("desiredState", desired),
            ("lastError", health.last_error.as_str()),
            ("lastSeenAt", health.last_seen_at.as_str()),
        ] {
            if text(&snapshot.0["phone"], key).is_empty() && !value.is_empty() {
                snapshot.0["phone"][key] = json!(value);
            }
        }
        snapshot
    }
    pub fn cache_snapshot(&self, snapshot: Snapshot) {
        if !text(&snapshot.0["ticket"], "id").is_empty() {
            for client in self.clients.lock().unwrap().values() {
                if client.trial.is_none() && snapshot.member(&client.email).is_none() {
                    client.close("access_removed");
                }
            }
            *self.cache.lock().unwrap() = Some((Instant::now(), snapshot));
        }
    }
    pub fn cached_snapshot(&self) -> Option<Snapshot> {
        self.cache
            .lock()
            .unwrap()
            .as_ref()
            .filter(|(at, _)| at.elapsed() <= Duration::from_secs(30))
            .map(|(_, s)| s.clone())
    }
    pub async fn fresh_snapshot(&self) -> Result<Snapshot, String> {
        let snapshot =
            self.with_active_backend(self.store.snapshot().await.map_err(|e| e.to_string())?);
        self.cache_snapshot(snapshot.clone());
        Ok(snapshot)
    }
    pub async fn member(
        &self,
        req: &mut RequestContext,
        opts: MemberOptions,
    ) -> Result<Member, Response> {
        let id = self
            .auth
            .identity_from_headers(&req.headers)
            .await
            .map_err(|_| error_page(401, "SpacetimeAuth login is required."))?;
        let session_id = if opts.write_session {
            self.session_id(req)
        } else {
            req.cookie(&self.cfg.cookie_name).trim().to_owned()
        };
        if opts.cached_first
            && let Some(snapshot) = self
                .cached_snapshot()
                .filter(|s| s.member(&id.email).is_some())
        {
            self.refresh_cookie(req, &id, opts);
            return Ok(Member {
                identity: id,
                session_id,
                snapshot,
                fresh: false,
            });
        }
        let mut fresh = true;
        let snapshot =
            match tokio::time::timeout(Duration::from_millis(1200), self.fresh_snapshot()).await {
                Ok(Ok(value)) => value,
                error => {
                    let error = match error {
                        Ok(Err(error)) => error.to_string(),
                        Err(_) => "context deadline exceeded".into(),
                        Ok(Ok(_)) => unreachable!(),
                    };
                    self.log_error(
                        "ticket_state_lookup_failed",
                        &session_id,
                        &error,
                        Value::Null,
                    );
                    if opts.require_fresh {
                        return Err(error_page(503, "Ticket state is unavailable."));
                    }
                    fresh = false;
                    self.cached_snapshot()
                        .ok_or_else(|| error_page(503, "Ticket state is unavailable."))?
                }
            };
        if snapshot.member(&id.email).is_none() {
            return Err(error_page(
                403,
                &format!(
                    "No ticket has been assigned to your account ({}). Ask the ticket owner or an administrator to give you access.",
                    id.email
                ),
            ));
        }
        self.refresh_cookie(req, &id, opts);
        Ok(Member {
            identity: id,
            session_id,
            snapshot,
            fresh,
        })
    }
    pub async fn require_member(&self, req: &mut RequestContext) -> Result<Member, Response> {
        self.member(
            req,
            MemberOptions {
                require_fresh: true,
                write_session: true,
                ..Default::default()
            },
        )
        .await
    }
    pub async fn require_admin(&self, req: &mut RequestContext) -> Result<Member, Response> {
        let member = self.require_member(req).await?;
        if !member.snapshot.admin(&member.identity.email) {
            return Err(error_page(403, "Admin access is required."));
        }
        Ok(member)
    }
    pub async fn require_owner(&self, req: &mut RequestContext) -> Result<Member, Response> {
        let member = self.require_member(req).await?;
        if !member.snapshot.owner(&member.identity.email) {
            return Err(not_found());
        }
        Ok(member)
    }
    fn refresh_cookie(&self, req: &mut RequestContext, id: &Identity, opts: MemberOptions) {
        if !opts.write_session {
            return;
        }
        let token = req
            .cookie(if self.cfg.access.auth_cookie_name.trim().is_empty() {
                "ticket_remote_auth"
            } else {
                self.cfg.access.auth_cookie_name.trim()
            })
            .trim()
            .to_owned();
        let now = Utc::now();
        if !token.starts_with("trsess1.") {
            return;
        }
        let Ok((_, info)) = self.auth.validate_server_session_with_info(&token, now) else {
            return;
        };
        let ttl = self.cookie_ttl();
        if !info.legacy && info.expires_at.is_some_and(|expiry| now < expiry - ttl / 2) {
            return;
        }
        if let Ok((token, _)) = self.auth.issue_server_session(id, ttl, now) {
            self.set_auth_cookie(req, &token, self.cookie_max_age());
        }
    }
    pub fn cookie_ttl(&self) -> chrono::Duration {
        if self.cfg.cookie_ttl <= chrono::Duration::zero() {
            auth::DEFAULT_SERVER_SESSION_TTL
        } else {
            self.cfg.cookie_ttl
        }
    }
    pub fn cookie_max_age(&self) -> i64 {
        self.cookie_ttl().num_seconds()
    }
    pub fn session_id(&self, req: &mut RequestContext) -> String {
        let value = req.cookie(&self.cfg.cookie_name).trim().to_owned();
        if !value.is_empty() {
            return value;
        }
        let value = random_id();
        self.set_cookie(req, &self.cfg.cookie_name, &value, self.cookie_max_age());
        value
    }
    pub fn set_auth_cookie(&self, req: &mut RequestContext, value: &str, max_age: i64) {
        let name = if self.cfg.access.auth_cookie_name.trim().is_empty() {
            "ticket_remote_auth"
        } else {
            self.cfg.access.auth_cookie_name.trim()
        };
        self.set_cookie(req, name, value, max_age);
    }
    pub fn set_cookie(&self, req: &mut RequestContext, name: &str, value: &str, max_age: i64) {
        if name.trim().is_empty() {
            return;
        }
        // Go net/http strips invalid cookie octets and quotes spaces/commas.
        let value: String = value
            .chars()
            .filter(|&c| (' '..='~').contains(&c) && !matches!(c, '"' | ';' | '\\'))
            .collect();
        let value = if value.contains([' ', ',']) {
            format!("\"{value}\"")
        } else {
            value
        };
        let mut cookie = format!("{}={value}; Path=/", name.trim());
        if max_age != 0 {
            cookie.push_str(&format!("; Max-Age={}", max_age.max(0)));
        }
        cookie.push_str("; HttpOnly");
        if self.cfg.public_base_url.starts_with("https://") {
            cookie.push_str("; Secure");
        }
        cookie.push_str("; SameSite=Lax");
        req.cookies.push(cookie);
    }
    pub fn uses_spacetime_auth(&self) -> bool {
        matches!(
            self.cfg.access.mode.trim().to_lowercase().as_str(),
            "" | "spacetime" | "spacetimeauth" | "oidc"
        )
    }
    pub fn public_auth_mode(&self) -> &str {
        match self.cfg.access.mode.trim().to_lowercase().as_str() {
            "cloudflare" | "cloudflare-access" | "cf-access" => "cloudflare",
            "dev" => "dev",
            "development" => "development",
            "none" => "none",
            _ => "spacetime",
        }
    }
    pub fn browser_config(
        &self,
        id: &Identity,
        session: &str,
        snapshot: &Snapshot,
        authenticated: bool,
    ) -> Value {
        let issuer = self.cfg.access.oidc_issuer.trim_end_matches('/');
        json!({"publicBaseUrl":self.cfg.public_base_url,"authenticated":authenticated,"email":id.email,"accountScopeId":if authenticated&&!id.email.trim().is_empty(){account_scope(&id.email)}else{String::new()},"sessionId":session,"stateBackend":text(&snapshot.0,"stateBackend"),"ticketId":self.cfg.ticket_id,"backendId":self.active_backend().id,"pageVersion":SERVER_VERSION,"serverTime":Utc::now().to_rfc3339_opts(chrono::SecondsFormat::AutoSi,true),"assetVersion":asset_version(),"auth":{"mode":self.public_auth_mode(),"issuer":issuer,"clientId":self.cfg.access.oidc_client_id,"scope":self.cfg.access.oidc_scope.trim(),"redirectUrl":self.cfg.access.oidc_redirect,"authorizeUrl":format!("{issuer}/auth"),"tokenUrl":format!("{issuer}/token"),"logoutUrl":format!("{issuer}/session/end"),"authCookieName":self.cfg.access.auth_cookie_name},"spacetime":{"host":self.cfg.state.spacetime_host,"database":self.cfg.state.spacetime_database}})
    }
    pub async fn direct_session(&self, email: &str) -> Value {
        let mut out = json!({"host":self.cfg.state.spacetime_host,"database":self.cfg.state.spacetime_database});
        if self.cfg.state.spacetime_database.trim().is_empty() {
            return out;
        }
        if let Ok(value) = self
            .store
            .post(
                "/internal/v1/member-token",
                json!({"ticketId":self.cfg.ticket_id,"email":email.trim().to_lowercase()}),
            )
            .await
            && !text(&value, "token").trim().is_empty()
        {
            out["token"] = json!(text(&value, "token").trim());
            out["expiresAt"] = json!(text(&value, "expiresAt").trim());
        }
        out
    }
    pub fn html(&self, name: &str, mut value: Value) -> Response {
        let nonce = random_id();
        value["Nonce"] = json!(nonce);
        value["AssetVersion"] = json!(asset_version());
        match self.templates.render(name, value) {
            Ok(body) => {
                let mut response = (
                    StatusCode::OK,
                    [("content-type", "text/html; charset=utf-8")],
                    body,
                )
                    .into_response();
                no_store(response.headers_mut());
                security(response.headers_mut(), &nonce, &self.connect_sources());
                response
            }
            Err(_) => error_page(500, "Ticket page could not be rendered."),
        }
    }
    pub fn connect_sources(&self) -> Vec<String> {
        let mut out = Vec::new();
        for (raw, ws) in [
            (&self.cfg.state.spacetime_host, true),
            (&self.cfg.access.oidc_issuer, false),
        ] {
            if let Ok(url) = url::Url::parse(raw.trim())
                && matches!(url.scheme(), "http" | "https")
                && url.host().is_some()
            {
                let origin = url.origin().ascii_serialization();
                if !out.contains(&origin) {
                    out.push(origin.clone());
                }
                if ws {
                    let value = format!(
                        "{}{}",
                        if url.scheme() == "https" { "wss" } else { "ws" },
                        &origin[url.scheme().len()..]
                    );
                    if !out.contains(&value) {
                        out.push(value);
                    }
                }
            }
        }
        out
    }
}
pub fn asset_version() -> String {
    std::env::var("ARBUZAS_RELEASE_ID")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .map(|s| s.trim().to_owned())
        .unwrap_or_else(|| SERVER_VERSION.into())
}
pub fn random_id() -> String {
    let mut bytes = [0; 16];
    rand::thread_rng().fill_bytes(&mut bytes);
    hex::encode(bytes)
}
pub fn account_scope(email: &str) -> String {
    hex::encode(Sha256::digest(
        email
            .trim()
            .as_bytes()
            .iter()
            .map(u8::to_ascii_lowercase)
            .collect::<Vec<_>>(),
    ))
}
pub fn response(status: u16, value: Value) -> Response {
    let mut out = (
        StatusCode::from_u16(status).unwrap(),
        [("content-type", "application/json; charset=utf-8")],
        format!("{}\n", script_json(&value)),
    )
        .into_response();
    no_store(out.headers_mut());
    out
}
pub fn api_error(status: u16, code: &str, message: &str) -> Response {
    let mut value = api_response(false, None, None);
    if !code.is_empty() {
        value["error"] = json!(code);
    }
    if !message.is_empty() {
        value["message"] = json!(message);
    }
    response(status, value)
}
pub fn api_response(ok: bool, state: Option<Value>, phone: Option<Health>) -> Value {
    json!({"ok":ok,"state":state.unwrap_or_else(||json!({"coldRestart":{"operationId":"","phase":"","startedAt":"","updatedAt":"","error":""},"ticket":{"id":"","displayName":"","updatedAt":""},"members":null,"viewers":null,"serverTime":"","stateBackend":""})),"phone":phone.unwrap_or_default()})
}

pub fn empty(status: u16) -> Response {
    StatusCode::from_u16(status).unwrap().into_response()
}
pub fn not_found() -> Response {
    (
        StatusCode::NOT_FOUND,
        [
            ("content-type", "text/plain; charset=utf-8"),
            ("x-content-type-options", "nosniff"),
        ],
        "404 page not found\n",
    )
        .into_response()
}
pub fn redirect(status: u16, target: &str) -> Response {
    let mut out = empty(status);
    if let Ok(value) = HeaderValue::from_str(target) {
        out.headers_mut().insert("location", value);
    }
    out
}
pub fn no_store(headers: &mut HeaderMap) {
    security(headers, "", &[]);
    for (key, value) in [
        (
            "cache-control",
            "no-store, no-cache, must-revalidate, max-age=0",
        ),
        ("pragma", "no-cache"),
        ("expires", "0"),
        ("surrogate-control", "no-store"),
        ("cdn-cache-control", "no-store"),
        ("cloudflare-cdn-cache-control", "no-store"),
    ] {
        headers.insert(key, HeaderValue::from_static(value));
    }
}
pub fn security(headers: &mut HeaderMap, nonce: &str, sources: &[String]) {
    for (key, value) in [
        (
            "strict-transport-security",
            "max-age=31536000; includeSubDomains; preload",
        ),
        ("x-content-type-options", "nosniff"),
        ("x-frame-options", "DENY"),
        ("referrer-policy", "same-origin"),
        (
            "permissions-policy",
            "camera=(), microphone=(), geolocation=(), payment=(), usb=(), serial=()",
        ),
    ] {
        headers.insert(key, HeaderValue::from_static(value));
    }
    let nonce = if nonce.trim().is_empty() {
        String::new()
    } else {
        format!(" 'nonce-{}'", nonce.trim())
    };
    let connects = if sources.is_empty() {
        String::new()
    } else {
        format!(" {}", sources.join(" "))
    };
    let csp = format!(
        "default-src 'self'; script-src 'self'{nonce}; worker-src 'self'; style-src 'self'{nonce}; img-src 'self' data: blob:; font-src 'self'; connect-src 'self'{connects}; media-src 'self' blob:; object-src 'none'; base-uri 'none'; frame-ancestors 'none'; form-action 'self'"
    );
    headers.insert(
        "content-security-policy",
        HeaderValue::from_str(&csp).unwrap(),
    );
}
pub fn error_page(status: u16, message: &str) -> Response {
    let (title, action) = match status {
        401 => (
            "Sign-in needs to restart",
            "<a href=\"/api/v1/auth/start\">Start sign-in again</a>",
        ),
        403 if message == "Admin access is required." => {
            ("Admin access required", "<a href=\"/\">Back to Ticket</a>")
        }
        403 => ("Ticket access required", ""),
        503 => (
            "Ticket is temporarily unavailable",
            "<a href=\"/\">Try Ticket again</a>",
        ),
        500 => (
            "Ticket could not finish signing in",
            "<a href=\"/api/v1/auth/start\">Start sign-in again</a>",
        ),
        _ => ("Ticket could not complete this request", ""),
    };
    let nonce = random_id();
    let source = include_str!("error.html");
    let body = source
        .replace("{{NONCE}}", &nonce)
        .replace("{{STATUS}}", &status.to_string())
        .replace("{{TITLE}}", &escape_html(title))
        .replace("{{MESSAGE}}", &escape_html(message))
        .replace("{{ACTION}}", action);
    let mut out = (
        StatusCode::from_u16(status).unwrap(),
        [("content-type", "text/html; charset=utf-8")],
        body,
    )
        .into_response();
    no_store(out.headers_mut());
    security(out.headers_mut(), &nonce, &[]);
    out
}
fn escape_html(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('\'', "&#39;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&#34;")
}
