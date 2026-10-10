use super::{assets::Assets, auth::AuthState, request::RequestData, *};
use crate::{
    Result, catalog::Manager, config::Config, reports::Reports, runtime::Runtime, time::Time,
};
use axum::{
    body::{Body, HttpBody},
    http::Request,
};
use base64::{Engine, engine::general_purpose::STANDARD_NO_PAD};
use serde_json::{Value, json};
use std::{
    net::SocketAddr,
    path::Path,
    sync::{Arc, RwLock},
};
use tokio_util::sync::CancellationToken;

pub struct Server {
    pub cfg: Arc<Config>,
    pub catalog: Arc<Manager>,
    pub reports: Arc<Reports>,
    pub runtime: Arc<RwLock<Runtime>>,
    pub dump: Option<Arc<crate::dump::Dump>>,
    pub assets: Assets,
    pub base: String,
    pub auth: AuthState,
    pub live_client: reqwest::Client,
}
impl Server {
    pub fn new(
        cfg: Arc<Config>,
        catalog: Arc<Manager>,
        reports: Arc<Reports>,
        runtime: Arc<RwLock<Runtime>>,
        dump: Option<Arc<crate::dump::Dump>>,
    ) -> Result<Self> {
        let base = if cfg.satiksme_web_public_base_url.is_empty() {
            String::new()
        } else {
            let parsed = url::Url::parse(&cfg.satiksme_web_public_base_url)
                .map_err(|e| format!("parse SATIKSME_WEB_PUBLIC_BASE_URL: {e}"))?;
            parsed.path().trim_end_matches('/').into()
        };
        let auth = AuthState::new(&cfg)?;
        let assets = Assets::new()?;
        let live_client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(
                cfg.http_timeout_sec.max(1) as u64
            ))
            .pool_max_idle_per_host(0)
            .build()?;
        Ok(Self {
            cfg,
            catalog,
            reports,
            runtime,
            dump,
            assets,
            base,
            auth,
            live_client,
        })
    }
    pub async fn run(self: Arc<Self>, stop: CancellationToken) -> Result<()> {
        let host = &self.cfg.satiksme_web_bind_addr;
        let address = if host.contains(':') {
            format!("[{host}]:{}", self.cfg.satiksme_web_port)
        } else {
            format!("{host}:{}", self.cfg.satiksme_web_port)
        };
        let listener = tokio::net::TcpListener::bind(address).await?;
        self.runtime.write().unwrap().web_listening = true;
        let mut connections = tokio::task::JoinSet::new();
        loop {
            tokio::select! {biased;_=stop.cancelled()=>break,Some(_)=connections.join_next(),if !connections.is_empty()=>{},accepted=listener.accept()=>{
                let(stream,peer)=accepted?;let server=self.clone();let stop=stop.clone();
                connections.spawn(async move {
                    let service=hyper::service::service_fn(move|request:Request<hyper::body::Incoming>|{let server=server.clone();async move{Ok::<_,std::convert::Infallible>(server.serve(request.map(Body::new),peer).await)}});
                    let mut builder=hyper::server::conn::http1::Builder::new();builder.timer(hyper_util::rt::TokioTimer::new()).header_read_timeout(std::time::Duration::from_secs(10));
                    let connection=builder.serve_connection(hyper_util::rt::TokioIo::new(stream),service);tokio::pin!(connection);
                    tokio::select! {result=&mut connection=>{if let Err(error)=result && !error.is_incomplete_message(){eprintln!("satiksme web connection: {error}");}},_=stop.cancelled()=>{
                        connection.as_mut().graceful_shutdown();let _=tokio::time::timeout(std::time::Duration::from_secs(5),&mut connection).await;
                    }}
                });
            }}
        }
        let _ = tokio::time::timeout(std::time::Duration::from_secs(5), async {
            while connections.join_next().await.is_some() {}
        })
        .await;
        connections.abort_all();
        while connections.join_next().await.is_some() {}
        self.runtime.write().unwrap().web_listening = false;
        Ok(())
    }
    pub async fn serve(&self, request: Request<Body>, peer: SocketAddr) -> Reply {
        let head = request.method() == axum::http::Method::HEAD;
        let mut reply = match RequestData::new(request, peer) {
            Err(reply) => reply,
            Ok(mut req) => match self.dispatch(&mut req).await {
                Ok(reply) => reply,
                Err(failure) => error(500, &failure.to_string()),
            },
        };
        self.security(&mut reply);
        if head {
            if !reply.headers().contains_key("content-length")
                && let Some(size) = reply.body().size_hint().exact()
            {
                header(reply.headers_mut(), "content-length", &size.to_string());
            }
            *reply.body_mut() = Body::empty();
        }
        reply
    }
    async fn dispatch(&self, req: &mut RequestData) -> Result<Reply> {
        if req.path != "/" && req.path != format!("{}/", self.base) && req.path.ends_with('/') {
            return Ok(not_found());
        }
        let path = req.path.trim_end_matches('/').to_owned();
        if path.is_empty() || path == self.base {
            return self.page(req, "public", false);
        }
        let Some(relative) = path.strip_prefix(&self.base) else {
            return Ok(not_found());
        };
        match relative {
            "/robots.txt" => {
                if let Some(reply) = methods(&req.method, &["GET", "HEAD"]) {
                    return Ok(reply);
                }
                let mut reply = response(
                    200,
                    "text/plain; charset=utf-8",
                    if req.method == "HEAD" {
                        ""
                    } else {
                        "User-agent: *\nDisallow: /\n"
                    },
                );
                no_store(reply.headers_mut());
                no_index(reply.headers_mut());
                Ok(reply)
            }
            "/oidc/.well-known/openid-configuration" | "/oidc/jwks.json" => {
                if let Some(reply) = methods(&req.method, &["GET", "HEAD"]) {
                    return Ok(reply);
                }
                let mut reply = match &self.auth.issuer {
                    Some(issuer) => json_reply(
                        200,
                        if relative.ends_with("jwks.json") {
                            issuer.key.jwks()
                        } else {
                            issuer.metadata()
                        },
                    ),
                    None => not_found(),
                };
                no_store(reply.headers_mut());
                Ok(reply)
            }
            "/incidents" | "/-incidents" => self.page(req, "public-incidents", false),
            "/app" => self.page(
                req,
                if req.query("view").trim().eq_ignore_ascii_case("incidents") {
                    "public-incidents"
                } else {
                    "public"
                },
                true,
            ),
            p if p.starts_with("/assets/") => Ok(self.asset(req, &p[8..])),
            p if p.starts_with("/bundles/") => Ok(self.file_asset(req, &p[9..], false)),
            p if p.starts_with("/transport/live/") => Ok(self.file_asset(req, &p[16..], true)),
            p if p.starts_with("/api/v1/") => {
                if !self.safe_request(req) {
                    return Ok(error(403, "cross-site request forbidden"));
                }
                if p == "/api/v1/auth/logout" && req.query("all") == "1" {
                    return self.auth_logout_both(req, Time::now());
                }
                self.api(req, &p[7..], Time::now()).await
            }
            p if p.starts_with("/auth/sso/") => self.auth_sso(req, &p[9..], Time::now()).await,
            _ => Ok(not_found()),
        }
    }
    pub fn direct(&self) -> bool {
        self.cfg.satiksme_web_spacetime_enabled
            && !self.cfg.satiksme_web_spacetime_host.trim().is_empty()
            && !self.cfg.satiksme_web_spacetime_database.trim().is_empty()
            && self.cfg.satiksme_web_spacetime_direct_only
    }
    pub fn snapshot_lookup(&self) -> bool {
        !self.cfg.satiksme_web_live_snapshot_dir.trim().is_empty()
            || self.direct() && !self.assets.hash("live-client.js").is_empty()
    }
    fn csp(&self, nonce: &str, mini: bool) -> String {
        let mut connects = vec!["'self'".to_string()];
        if self.direct()
            && let Some(origin) = origin(&self.cfg.satiksme_web_spacetime_host)
        {
            connects.push(origin.clone());
            if let Some(rest) = origin.strip_prefix("https://") {
                connects.push(format!("wss://{rest}"));
            } else if let Some(rest) = origin.strip_prefix("http://") {
                connects.push(format!("ws://{rest}"));
            }
        }
        let mut scripts = vec!["'self'".to_string()];
        if !nonce.is_empty() {
            scripts.push(format!("'nonce-{nonce}'"));
        }
        scripts.push("https://oauth.telegram.org".into());
        if mini {
            scripts.push("https://telegram.org".into());
        }
        format!(
            "default-src 'self'; base-uri 'self'; object-src 'none'; frame-ancestors {}; form-action 'self' https://oauth.telegram.org; script-src {}; style-src 'self'; img-src 'self' data: blob: https://*.tile.openstreetmap.org; font-src 'self' data:; connect-src {}; frame-src https://oauth.telegram.org https://telegram.org; worker-src 'self' blob:",
            if mini {
                "https://web.telegram.org"
            } else {
                "'none'"
            },
            scripts.join(" "),
            connects.join(" ")
        )
    }
    fn security(&self, reply: &mut Reply) {
        let h = reply.headers_mut();
        header(h, "strict-transport-security", "max-age=31536000");
        header(h, "x-content-type-options", "nosniff");
        if !h.contains_key("referrer-policy") {
            header(h, "referrer-policy", "strict-origin-when-cross-origin");
        }
        header(
            h,
            "permissions-policy",
            "geolocation=(self), camera=(), microphone=(), payment=(), usb=(), fullscreen=(self)",
        );
        if !h.contains_key("content-security-policy") {
            header(h, "x-frame-options", "DENY");
            header(h, "content-security-policy", &self.csp("", false));
        }
    }
    fn page(&self, req: &RequestData, mode: &str, mini: bool) -> Result<Reply> {
        if let Some(reply) = methods(&req.method, &["GET", "HEAD"]) {
            return Ok(reply);
        }
        let nonce = STANDARD_NO_PAD.encode(telegramweb::signing::random_bytes::<16>()?);
        let mut cfg = json!({"basePath":self.base,"publicBaseURL":self.cfg.satiksme_web_public_base_url,"language":"lv","mode":mode,"reportsChannelURL":self.cfg.reports_channel_url,"bundleActiveURL":if self.cfg.satiksme_web_bundle_dir.trim().is_empty(){String::new()}else{format!("{}/bundles/active.json",self.base)},"liveVehiclesURL":format!("{}/api/v1/public/live-vehicles",self.base)});
        if self.direct() {
            cfg["spacetimeEnabled"] = json!(true);
            cfg["spacetimeDirectOnly"] = json!(self.cfg.satiksme_web_spacetime_direct_only);
            cfg["spacetimeHost"] = json!(self.cfg.satiksme_web_spacetime_host);
            cfg["spacetimeDatabase"] = json!(self.cfg.satiksme_web_spacetime_database);
            cfg["liveTransportRealtimeEnabled"] = json!(true);
        }
        cfg["ssoEnabled"] = json!(self.auth.sso.is_some());
        if self.snapshot_lookup() {
            cfg["liveTransportSnapshotLookupEnabled"] = json!(true);
        }
        if mini {
            cfg["telegramMiniApp"] = json!(true);
        }
        if self.cfg.satiksme_web_live_viewer_heartbeat_enabled {
            cfg["liveTransportViewerHeartbeatEnabled"] = json!(true);
            cfg["liveTransportViewerHeartbeatURL"] =
                json!(format!("{}/api/v1/public/live-viewer", self.base));
        }
        let asset = |name| html(&self.assets.url(&self.base, name));
        let leafcss = if mode == "public-incidents" {
            String::new()
        } else {
            format!(
                "<link rel=\"stylesheet\" href=\"{}\">",
                asset("leaflet/leaflet.css")
            )
        };
        let leafjs = if mode == "public-incidents" {
            String::new()
        } else {
            format!(
                "<script data-cfasync=\"false\" defer src=\"{}\"></script>",
                asset("leaflet/leaflet.js")
            )
        };
        let livejs = if self.direct() && !self.assets.hash("live-client.js").is_empty() {
            format!(
                "<script data-cfasync=\"false\" defer src=\"{}\"></script>",
                asset("live-client.js")
            )
        } else {
            String::new()
        };
        let telegram = if mini {
            "<script data-cfasync=\"false\" src=\"https://telegram.org/js/telegram-web-app.js\"></script>"
        } else {
            ""
        };
        let body = format!(
            r#"<!doctype html>
<html lang="lv">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover">
  <meta name="darkreader-lock">
  <meta name="color-scheme" content="light dark">
  <meta name="robots" content="noindex, noarchive">
  <title>Kontrole</title>
  <script data-cfasync="false" src="{}"></script>
  <link rel="stylesheet" href="{}">
  <link rel="stylesheet" href="{}">
  {leafcss}
  <script data-cfasync="false" nonce="{nonce}">window.SATIKSME_APP_CONFIG = {};</script>
  {leafjs}
  {livejs}
  {telegram}
  <script data-cfasync="false" defer src="{}"></script>
  <script data-cfasync="false" defer src="{}"></script>
</head>
<body>
  <div id="app"></div>
</body>
</html>"#,
            asset("transit.js"),
            asset("transit.css"),
            asset("app.css"),
            telegramweb::signing::go_json(&cfg)?,
            asset("arrow-core.js"),
            asset("app.js")
        );
        let mut reply = response(200, "text/html; charset=utf-8", body);
        no_store(reply.headers_mut());
        no_index(reply.headers_mut());
        header(
            reply.headers_mut(),
            "content-security-policy",
            &self.csp(&nonce, mini),
        );
        if !mini {
            header(reply.headers_mut(), "x-frame-options", "DENY");
        }
        Ok(reply)
    }
    fn asset(&self, req: &RequestData, name: &str) -> Reply {
        if let Some(reply) = methods(&req.method, &["GET", "HEAD"]) {
            return reply;
        }
        let query = req.uri.query().unwrap_or_default().is_empty()
            || req.query.len() == 1
                && req.query.get("v").is_some_and(|v| {
                    v.len() == 1 && !v[0].trim().is_empty() && v[0].trim() == self.assets.hash(name)
                });
        if assets::excluded(name) || name == "live-client.js" && !self.direct() || !query {
            return not_found();
        }
        let Some(bytes) = self.assets.files.get(name) else {
            return not_found();
        };
        let immutable =
            !req.query("v").trim().is_empty() && req.query("v").trim() == self.assets.hash(name);
        assets::serve_bytes(req, name, bytes.clone(), None, immutable, immutable, false)
    }
    fn file_asset(&self, req: &RequestData, name: &str, live: bool) -> Reply {
        if let Some(reply) = methods(&req.method, &["GET", "HEAD"]) {
            return reply;
        }
        let dir = if live {
            &self.cfg.satiksme_web_live_snapshot_dir
        } else {
            &self.cfg.satiksme_web_bundle_dir
        };
        if dir.trim().is_empty()
            || !req.uri.query().unwrap_or_default().is_empty()
            || name == "."
            || name.starts_with("..")
            || assets::excluded(name)
            || live && name.contains("/.")
        {
            return not_found();
        }
        if live && name == "active.json" {
            let mut reply = match read_live_active(dir) {
                Ok(Some(active)) => json_reply(
                    200,
                    json!({"version":active["version"],"path":active["path"]}),
                ),
                Ok(None) => not_found(),
                Err(_) => error(500, "live snapshot active unavailable"),
            };
            no_store(reply.headers_mut());
            return reply;
        }
        let path = if live || name == "active.json" {
            Path::new(dir).join(name)
        } else {
            Path::new(dir).join("bundles").join(name)
        };
        let Ok(info) = std::fs::metadata(&path) else {
            let mut reply = not_found();
            if !live && name == "active.json" {
                reply.headers_mut().remove("cache-control");
                header(reply.headers_mut(), "vary", "Accept-Encoding");
            }
            return reply;
        };
        if !info.is_file() {
            return not_found();
        }
        let Ok(bytes) = std::fs::read(path) else {
            return not_found();
        };
        assets::serve_bytes(
            req,
            name,
            bytes,
            info.modified().ok(),
            !live && name != "active.json",
            !live,
            live,
        )
    }
    fn safe_request(&self, req: &RequestData) -> bool {
        if !matches!(req.method.as_str(), "POST" | "PUT" | "PATCH" | "DELETE") {
            return true;
        }
        if matches!(
            req.header("sec-fetch-site")
                .trim()
                .to_ascii_lowercase()
                .as_str(),
            "same-site" | "cross-site"
        ) {
            return false;
        }
        let raw = if req.header("origin").trim().is_empty() {
            req.header("referer").trim()
        } else {
            req.header("origin").trim()
        };
        if raw.is_empty() {
            return true;
        }
        let Some(value) = origin(raw) else {
            return false;
        };
        if origin(&self.cfg.satiksme_web_public_base_url)
            .is_some_and(|v| v.eq_ignore_ascii_case(&value))
        {
            return true;
        }
        let forwarded = req
            .header("x-forwarded-proto")
            .split(',')
            .next()
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase();
        let scheme = if matches!(forwarded.as_str(), "http" | "https") {
            &forwarded
        } else {
            "http"
        };
        let host = if req.header("host").is_empty() {
            req.uri.host().unwrap_or_default()
        } else {
            req.header("host")
        };
        origin(&format!("{scheme}://{host}")).is_some_and(|v| v.eq_ignore_ascii_case(&value))
    }
}
fn html(raw: &str) -> String {
    raw.replace('&', "&amp;")
        .replace('\'', "&#39;")
        .replace('"', "&#34;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('+', "&#43;")
}
fn origin(raw: &str) -> Option<String> {
    let raw = raw.trim();
    let url = url::Url::parse(raw).ok()?;
    url.host_str()?;
    let (_, tail) = raw.split_once("://")?;
    let authority = tail.split(['/', '?', '#']).next()?.rsplit('@').next()?;
    if authority.is_empty() || authority.chars().any(|c| c.is_whitespace() || c == '\\') {
        return None;
    }
    Some(format!(
        "{}://{}",
        url.scheme(),
        crate::privacy::lower(authority)
    ))
}
pub fn read_live_active(dir: &str) -> Result<Option<Value>> {
    if dir.trim().is_empty() {
        return Ok(None);
    }
    let bytes = match std::fs::read(Path::new(dir.trim()).join("active.json")) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    #[derive(Default, serde::Serialize, serde::Deserialize)]
    #[serde(default, rename_all = "camelCase")]
    struct Active {
        #[serde(deserialize_with = "crate::model::null_default")]
        version: String,
        #[serde(deserialize_with = "crate::model::null_default")]
        path: String,
        #[serde(deserialize_with = "crate::model::null_default")]
        hash: String,
        published_at: Time,
        #[serde(deserialize_with = "crate::model::null_default")]
        vehicle_count: i64,
    }
    Ok(Some(serde_json::to_value(
        serde_json::from_slice::<Option<Active>>(&bytes)?.unwrap_or_default(),
    )?))
}
