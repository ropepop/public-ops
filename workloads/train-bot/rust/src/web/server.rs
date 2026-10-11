use super::{
    assets::Assets,
    edge::{EdgeCache, Route},
    pages::{Page, secure},
    request::{RequestData, encode_query},
    *,
};
use crate::{Result, app::App, bot::Notifier, bundles::Store, config::Config, time::Time};
use axum::{
    body::{Body, HttpBody},
    http::Request,
};
use base64::{Engine, engine::general_purpose::STANDARD_NO_PAD};
use serde_json::{Value, json};
use std::{net::SocketAddr, sync::Arc};
use tokio_util::sync::CancellationToken;

pub struct Server {
    pub cfg: Arc<Config>,
    pub app: Arc<App>,
    pub assets: Assets,
    pub bundles: Store,
    pub edge: Option<EdgeCache>,
    pub base: String,
    pub auth: super::auth::AuthState,
    pub notifier: Option<Arc<Notifier>>,
}
impl Server {
    pub fn new(cfg: Arc<Config>, app: Arc<App>, notifier: Option<Arc<Notifier>>) -> Result<Self> {
        let assets = Assets::new()?;
        let mut base = "/pixel-stack/train".to_string();
        if !cfg.train_web_public_base_url.trim().is_empty() {
            let url = reqwest::Url::parse(&cfg.train_web_public_base_url)
                .map_err(|e| format!("parse TRAIN_WEB_PUBLIC_BASE_URL: {e}"))?;
            base = url.path().trim_end_matches('/').into();
        }
        let edge = if cfg.train_web_public_edge_cache_enabled {
            Some(EdgeCache::new(
                &cfg.train_web_public_edge_cache_state_file,
                cfg.train_web_public_edge_cache_ttl_sec,
                assets.hash("app.js"),
            )?)
        } else {
            None
        };
        let bundles = Store::new(&cfg.train_web_bundle_dir);
        let auth = super::auth::AuthState::new(&cfg)?;
        Ok(Self {
            cfg,
            app,
            assets,
            bundles,
            edge,
            base,
            auth,
            notifier,
        })
    }
    pub async fn run(self: Arc<Self>, stop: CancellationToken) -> Result<()> {
        let host = &self.cfg.train_web_bind_addr;
        let address = if host.contains(':') {
            format!("[{host}]:{}", self.cfg.train_web_port)
        } else {
            format!("{host}:{}", self.cfg.train_web_port)
        };
        let listener = tokio::net::TcpListener::bind(address).await?;
        let mut connections = tokio::task::JoinSet::new();
        loop {
            tokio::select! {biased;_=stop.cancelled()=>break,Some(_)=connections.join_next(),if !connections.is_empty()=>{},accepted=listener.accept()=>{let(stream,peer)=accepted?;let server=self.clone();let stop=stop.clone();connections.spawn(async move{let service=hyper::service::service_fn(move|request:Request<hyper::body::Incoming>|{let server=server.clone();async move{Ok::<_,std::convert::Infallible>(server.serve(request.map(Body::new),peer).await)}});let mut builder=hyper::server::conn::http1::Builder::new();builder.timer(hyper_util::rt::TokioTimer::new()).header_read_timeout(std::time::Duration::from_secs(10));let connection=builder.serve_connection(hyper_util::rt::TokioIo::new(stream),service);tokio::pin!(connection);tokio::select!{result=&mut connection=>{if let Err(e)=result&& !e.is_incomplete_message(){eprintln!("train web connection: {e}")}},_=stop.cancelled()=>{connection.as_mut().graceful_shutdown();let _=tokio::time::timeout(std::time::Duration::from_secs(5),&mut connection).await;}}});}}
        }
        let _ = tokio::time::timeout(std::time::Duration::from_secs(5), async {
            while connections.join_next().await.is_some() {}
        })
        .await;
        connections.abort_all();
        while connections.join_next().await.is_some() {}
        Ok(())
    }
    pub async fn serve(&self, request: Request<Body>, peer: SocketAddr) -> Reply {
        let head = request.method() == axum::http::Method::HEAD;
        let mut response = match RequestData::new(request, peer) {
            Err(reply) => reply,
            Ok(mut req) => match self.dispatch(&mut req).await {
                Ok(reply) => reply,
                Err(error) => app_error(error),
            },
        };
        secure(&mut response, &self.cfg);
        if head {
            if !response.headers().contains_key("content-length")
                && let Some(size) = response.body().size_hint().exact()
            {
                header(response.headers_mut(), "content-length", &size.to_string());
            }
            *response.body_mut() = Body::empty();
        }
        response
    }
    async fn dispatch(&self, req: &mut RequestData) -> Result<Reply> {
        let path = req.path.clone();
        if path != "/" && path != format!("{}/", self.base) && path.ends_with('/') {
            return Ok(not_found());
        }
        let path = path.trim_end_matches('/');
        let mut bases = vec![self.base.as_str()];
        if !self.base.is_empty() && self.base != "/pixel-stack/train" {
            bases.push("/pixel-stack/train")
        }
        for base in bases {
            let Some(relative) = path.strip_prefix(base) else {
                continue;
            };
            let now = example.invalid(Time::now());
            match relative {
                "/robots.txt" => {
                    if let Some(reply) = methods(&req.method, &["GET", "HEAD"]) {
                        return Ok(reply);
                    }
                    let mut reply = response(
                        200,
                        "text/plain; charset=utf-8",
                        "User-agent: *\nDisallow: /\n",
                    );
                    no_store(reply.headers_mut());
                    no_index(reply.headers_mut());
                    return Ok(reply);
                }
                "/oidc/.well-known/openid-configuration" | "/oidc/jwks.json" => {
                    if let Some(reply) = methods(&req.method, &["GET", "HEAD"]) {
                        return Ok(reply);
                    }
                    return Ok(json_reply(
                        200,
                        if relative.ends_with("jwks.json") {
                            self.auth.issuer.key.jwks()
                        } else {
                            self.auth.issuer.metadata()
                        },
                    ));
                }
                "" | "/app" | "/stations" | "/incidents" | "/events" | "/map" | "/feed"
                | "/departures" => {
                    if let Some(reply) = methods(&req.method, &["GET", "HEAD"]) {
                        return Ok(reply);
                    }
                    let mode = match relative {
                        "/app" => "mini-app",
                        "/stations" => "public-stations",
                        "/incidents" | "/events" => "public-incidents",
                        "/feed" | "/departures" => "public-dashboard",
                        _ => "public-network-map",
                    };
                    return self.page(base, mode, "", now);
                }
                p if p.starts_with("/t/") => {
                    if let Some(reply) = methods(&req.method, &["GET", "HEAD"]) {
                        return Ok(reply);
                    }
                    let raw = &p[3..];
                    let (mode, id) = if let Some(id) = raw.strip_suffix("/map") {
                        ("public-map", id.trim_matches('/'))
                    } else {
                        ("public-train", raw)
                    };
                    if id.is_empty() || id.contains('/') {
                        return Ok(not_found());
                    }
                    let exists = if let Some(data) = self.bundles.data()? {
                        data.trains.contains_key(id.trim())
                    } else if !self.app.schedules.access(now).available {
                        true
                    } else {
                        self.app
                            .schedules
                            .train(id.trim())
                            .map(|v| v.is_some())
                            .unwrap_or(true)
                    };
                    if !exists {
                        return Ok(not_found());
                    }
                    return self.page(base, mode, id, now);
                }
                p if p.starts_with("/assets/") => {
                    return Ok(assets::serve(&self.assets, &self.bundles, req, &p[8..]));
                }
                p if p.starts_with("/api/v1/") => {
                    if !self.safe_request(req) {
                        return Ok(error(403, "cross-site request forbidden"));
                    }
                    if p == "/api/v1/auth/logout" && req.query("all") == "1" {
                        return self.auth_logout_both(req, now);
                    }
                    return self.api(req, &p[7..], now).await;
                }
                p if p.starts_with("/auth/sso/") => return self.auth_sso(req, &p[9..], now).await,
                _ => {}
            }
        }
        Ok(not_found())
    }
    fn page(&self, base: &str, mode: &str, train: &str, now: Time) -> Result<Reply> {
        let nonce = STANDARD_NO_PAD.encode(telegramweb::signing::random_bytes::<16>()?);
        Page {
            cfg: &self.cfg,
            app: &self.app,
            assets: &self.assets,
            bundles: &self.bundles,
        }
        .render(base, mode, train, now, &nonce)
    }
    fn safe_request(&self, req: &RequestData) -> bool {
        if !matches!(req.method.as_str(), "POST" | "PUT" | "PATCH" | "DELETE") {
            return true;
        }
        if matches!(
            req.header("sec-fetch-site").trim().to_lowercase().as_str(),
            "cross-site" | "same-site"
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
        let Some(origin) = origin(raw) else {
            return false;
        };
        let forwarded = req
            .header("x-forwarded-proto")
            .split(',')
            .next()
            .unwrap_or_default()
            .trim()
            .to_lowercase();
        let scheme = if forwarded == "https" {
            "https"
        } else {
            "http"
        };
        let host = req.header("host").trim().to_lowercase();
        Some(origin.clone()) == origin_fn(&self.cfg.train_web_public_base_url)
            || (!host.is_empty() && origin == format!("{scheme}://{host}"))
    }
    pub fn with_schedule(&self, mut payload: Value, now: Time) -> Value {
        if !payload.is_object() {
            payload = json!({})
        }
        payload["schedule"] = json!(self.app.schedules.access(now));
        payload
    }
    pub fn begin_cache(
        &self,
        req: &RequestData,
        route: &Route,
        now: Time,
    ) -> std::result::Result<Option<i64>, Reply> {
        if req
            .query
            .iter()
            .any(|(key, values)| !route.allowed(key) || values.len() != 1)
        {
            return Err(error(400, "invalid query"));
        }
        let Some(cache) = &self.edge else {
            return Ok(None);
        };
        let mut date = self.app.schedules.loaded_date().trim().to_owned();
        let mut id = edge::hash(&["app", &date]);
        if let Some(meta) = self.bundles.active().ok().flatten() {
            let bundle_date = meta.service_date.trim();
            if !bundle_date.is_empty() {
                date = bundle_date.into()
            }
            id = edge::hash(&[
                "bundle",
                meta.version.trim(),
                bundle_date,
                "",
                meta.transform_version.trim(),
            ]);
        }
        cache.sync_schedule(&date, &id);
        if route.private() && self.optional_session(req, now).is_some() {
            return Ok(None);
        }
        let version = cache.version(route);
        if req.query("cv").trim() != version {
            let mut query = req.query.clone();
            query.insert("cv".into(), vec![version]);
            let location = format!("{}?{}", req.uri.path(), encode_query(&query));
            let mut reply = response(307, "", Body::empty());
            reply.headers_mut().remove("content-type");
            no_store(reply.headers_mut());
            no_index(reply.headers_mut());
            header(reply.headers_mut(), "location", &location);
            return Err(reply);
        }
        Ok(Some(cache.ttl))
    }
    pub fn readiness(&self, now: Time) -> (bool, String) {
        let schedule = self.app.schedules.access(now);
        let date = self.app.schedules.loaded_date();
        if schedule.same_day_fresh {
            (true, "same-day schedule loaded".into())
        } else if schedule.fallback_active {
            (true, "previous-day fallback active before cutoff".into())
        } else if schedule.available {
            (false, "schedule state is degraded".into())
        } else if !date.trim().is_empty() {
            (
                false,
                format!(
                    "loaded schedule {} is outside the active service window",
                    date.trim()
                ),
            )
        } else {
            (
                false,
                self.app
                    .schedules
                    .availability()
                    .1
                    .unwrap_or("schedule unavailable".into()),
            )
        }
    }
    pub fn health(&self, now: Time) -> Value {
        let (ready, reason) = self.readiness(now);
        let schedule = self.app.schedules.access(now);
        let date = self.app.schedules.loaded_date();
        let (available, error) = self.app.schedules.availability();
        let mut payload = json!({"ok":true,"ready":ready,"readinessReason":reason,"now":now.seconds(),"scheduleAvailable":schedule.available,"loadedServiceDate":date,"schedule":schedule,"scheduleFallbackActive":schedule.fallback_active,"scheduleSameDayFresh":schedule.same_day_fresh,"version":{"commit":self.cfg.commit.unwrap_or("dev"),"buildTime":self.cfg.build_time.unwrap_or("unknown"),"dirty":self.cfg.dirty.unwrap_or("unknown"),"releaseId":self.cfg.release_id.unwrap_or("unknown"),"sourceSha256":self.cfg.source_sha256.unwrap_or("unknown")},"runtime":{"instanceId":self.assets.instance},"assets":{"appJsSha256":self.assets.hash("app.js"),"appCssSha256":self.assets.hash("app.css")}});
        if let Some(metadata) = self.bundles.active().ok().flatten() {
            payload["bundle"] = json!(metadata)
        }
        if let Some(error) = error {
            payload["scheduleError"] = json!(error)
        }
        if !schedule.available && available && !date.trim().is_empty() {
            payload["staleLoadedServiceDate"] = json!(date)
        }
        payload
    }
    pub async fn view(&self, user: i64, name: &str, args: Value) -> Result<Value> {
        self.app
            .state
            .db
            .view(user, name, args)
            .await
            .map_err(crate::app::map_not_found)
    }
}
fn origin(raw: &str) -> Option<String> {
    let url = reqwest::Url::parse(raw.trim()).ok()?;
    url.host_str()?;
    Some(format!(
        "{}://{}",
        url.scheme().to_lowercase(),
        url[url::Position::BeforeHost..url::Position::AfterPort].to_lowercase()
    ))
}
fn origin_fn(raw: &str) -> Option<String> {
    origin(raw)
}
