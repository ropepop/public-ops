use serde::Deserialize;
use serde_json::json;
use std::{
    io::{BufRead, Write},
    path::Path,
    sync::Arc,
};
use train_scrape::{
    Result, app::App, cache::ScheduleCache, config::Config, reports::Reports, ride::Rides,
    schedule::Schedule, spacetime::Database, state::State, time::Time, web::server::Server,
};
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Input {
    method: String,
    #[serde(rename = "URL")]
    url: String,
    #[serde(default)]
    body: String,
    #[serde(default)]
    body_bytes: Option<Vec<u8>>,
    #[serde(default)]
    remote: String,
    #[serde(default)]
    headers: std::collections::BTreeMap<String, String>,
}
#[tokio::main]
async fn main() -> Result<()> {
    let cfg = Arc::new(Config::load()?);
    let a: Vec<_> = std::env::args().skip(1).collect();
    let cache = Arc::new(ScheduleCache::open(Path::new(&a[0]))?);
    let stop = tokio_util::sync::CancellationToken::new();
    let db = Arc::new(Database::new(&cfg)?.with_cancellation(stop.clone()));
    let state = Arc::new(State {
        db: db.clone(),
        zone: cfg.timezone.parse()?,
    });
    let schedules = Arc::new(Schedule::new(&cfg, cache.clone(), db));
    schedules.load_for_access(Time::now()).await?;
    let reports = Reports {
        state: state.clone(),
        cache,
        cooldown: chrono::Duration::minutes(cfg.cooldown_min),
    };
    let app = Arc::new(App {
        state: state.clone(),
        schedules,
        rides: Arc::new(Rides::new(state)),
        reports,
        station_checkin_enabled: cfg.feature_station_checkin,
    });
    let mut server = Server::new(cfg, app, None)?;
    if let (Ok(origin), Ok(peer)) = (
        std::env::var("SSO_TEST_ORIGIN"),
        std::env::var("SSO_TEST_PEER"),
    ) {
        for endpoint in [&origin, &peer] {
            let url = reqwest::Url::parse(endpoint)?;
            assert_eq!(url.scheme(), "http");
            assert_eq!(url.host_str(), Some("127.0.0.1"));
        }
        server.auth.sso = Some(telegramweb::sso::Sso::new(
            telegramweb::sso::SsoConfig {
                origin,
                issuer: server.auth.issuer.issuer.clone(),
                client_id: "vilciens-web-sso".into(),
                peer_origin: peer.clone(),
                peer_issuer: "https://kontrole.info/oidc".into(),
                peer_client_id: "kontrole-web-sso".into(),
                peer_jwks_url: format!("{peer}/oidc/jwks.json"),
            },
            server.auth.issuer.key.clone(),
            server.auth.secret.clone(),
        )?);
    }
    // Probe-only upstream. Production AuthState keeps Telegram's fixed JWKS URL.
    if let Ok(url) = std::env::var("TRAIN_HTTP_TEST_JWKS") {
        assert!(url.starts_with("http://127.0.0.1:"));
        server.auth.login = Some(telegramweb::login::LoginVerifier::new(
            &server.auth.client_id,
            &url,
            reqwest::Client::new(),
            chrono::Duration::seconds(30),
        )?);
    }
    let server = Arc::new(server);
    if a.get(1).map(String::as_str) == Some("serve") {
        let cancel = stop.clone();
        tokio::spawn(async move {
            tokio::signal::ctrl_c().await.unwrap();
            cancel.cancel();
        });
        return server.run(stop).await;
    }
    let stdin = std::io::stdin();
    for line in stdin.lock().lines() {
        let value: Input = serde_json::from_str(&line?)?;
        let mut request = axum::http::Request::builder()
            .method(value.method.as_str())
            .uri(&value.url);
        for (k, v) in value.headers {
            request = request.header(k, v)
        }
        let request = request.body(axum::body::Body::from(
            value.body_bytes.unwrap_or_else(|| value.body.into_bytes()),
        ))?;
        let peer = if value.remote.is_empty() {
            "192.0.2.1:1234"
        } else {
            &value.remote
        }
        .parse()?;
        let response = server.serve(request, peer).await;
        let status = response.status().as_u16();
        let mut headers: std::collections::BTreeMap<String, Vec<String>> =
            std::collections::BTreeMap::new();
        for (key, value) in response.headers() {
            headers
                .entry(key.to_string())
                .or_default()
                .push(value.to_str()?.into());
        }
        let body = axum::body::to_bytes(response.into_body(), usize::MAX).await?;
        println!(
            "{}",
            json!({"status":status,"headers":headers,"body":String::from_utf8_lossy(&body)})
        );
        std::io::stdout().flush()?;
    }
    Ok(())
}
