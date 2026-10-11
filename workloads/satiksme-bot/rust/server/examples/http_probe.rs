use base64::{Engine, engine::general_purpose::STANDARD};
use satiksme_catalog::{
    Result, catalog::Manager, config::Config, dump::Dump, reports::Reports, runtime::Runtime,
    spacetime::Database, time::Time, web::server::Server,
};
use serde::Deserialize;
use serde_json::json;
use std::{
    io::{BufRead, Write},
    sync::{Arc, RwLock},
};
use tokio_util::sync::CancellationToken;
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
#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let cfg = Arc::new(Config::load()?);
    let stop = CancellationToken::new();
    let catalog = Arc::new(Manager::new(cfg.clone())?);
    let _ = catalog.load_or_refresh(&stop, false).await;
    let db = Arc::new(Database::new(&cfg, stop.clone())?);
    let reports = Arc::new(Reports::new(
        db.clone(),
        chrono::Duration::seconds(cfg.report_dedupe_seconds),
        chrono::Duration::minutes(cfg.report_visibility_minutes),
    ));
    let runtime = Arc::new(RwLock::new(Runtime {
        started_at: Time::now(),
        commit: Some(env!("SATIKSME_COMMIT")),
        build_time: Some(env!("SATIKSME_BUILD_TIME")),
        dirty: Some(env!("SATIKSME_DIRTY")),
        release_id: Some(env!("SATIKSME_RELEASE_ID")),
        source_sha256: Some(env!("SATIKSME_SOURCE_SHA256")),
        web_enabled: cfg.satiksme_web_enabled,
        web_listening: true,
        web_bind_addr: format!("{}:{}", cfg.satiksme_web_bind_addr, cfg.satiksme_web_port),
        analyzer_dry_run: true,
        ..Default::default()
    }));
    let dump = Arc::new(Dump::new(db.clone(), runtime.clone(), cfg.location()?));
    let mut server = Server::new(cfg.clone(), catalog.clone(), reports, runtime, Some(dump))?;
    if let (Ok(origin), Ok(peer)) = (
        std::env::var("SSO_TEST_ORIGIN"),
        std::env::var("SSO_TEST_PEER"),
    ) {
        for endpoint in [&origin, &peer] {
            let url = reqwest::Url::parse(endpoint)?;
            assert_eq!(url.scheme(), "http");
            assert_eq!(url.host_str(), Some("127.0.0.1"));
        }
        let issuer = server
            .auth
            .issuer
            .as_ref()
            .ok_or("fixture requires existing OIDC owner")?;
        server.auth.sso = Some(telegramweb::sso::Sso::new(
            telegramweb::sso::SsoConfig {
                origin,
                issuer: issuer.issuer.clone(),
                client_id: "kontrole-web-sso".into(),
                peer_origin: peer.clone(),
                peer_issuer: "https://vilciens.kontrole.info/oidc".into(),
                peer_client_id: "vilciens-web-sso".into(),
                peer_jwks_url: format!("{peer}/oidc/jwks.json"),
            },
            issuer.key.clone(),
            server.auth.secret.clone(),
        )?);
    }
    let server = Arc::new(server);
    if std::env::args().nth(1).as_deref() == Some("serve") {
        let cancel = stop.clone();
        tokio::spawn(async move {
            tokio::signal::ctrl_c().await.unwrap();
            cancel.cancel();
        });
        return server.run(stop).await;
    }
    for line in std::io::stdin().lock().lines() {
        let line = line?;
        let value: serde_json::Value = serde_json::from_str(&line)?;
        if value["Operation"] == "publish" {
            let catalog = serde_json::from_value(value["Catalog"].clone())?;
            let database = value["Sync"]
                .as_bool()
                .unwrap_or_default()
                .then_some(db.as_ref());
            let result = match satiksme_catalog::bundle::publish(
                &cfg.satiksme_web_bundle_dir,
                &catalog,
                database,
            )
            .await
            {
                Ok(value) => json!({"value":value}),
                Err(error) => json!({"error":error.to_string()}),
            };
            println!("{result}");
            std::io::stdout().flush()?;
            continue;
        }
        let q: Input = serde_json::from_value(value)?;
        let mut request = axum::http::Request::builder()
            .method(q.method.as_str())
            .uri(q.url);
        for (k, v) in q.headers {
            request = request.header(k, v);
        }
        let peer = if q.remote.is_empty() {
            "192.0.2.1:1234"
        } else {
            &q.remote
        }
        .parse()?;
        let reply = server
            .serve(
                request.body(axum::body::Body::from(
                    q.body_bytes.unwrap_or_else(|| q.body.into_bytes()),
                ))?,
                peer,
            )
            .await;
        let status = reply.status().as_u16();
        let mut headers = std::collections::BTreeMap::<String, Vec<String>>::new();
        for (k, v) in reply.headers() {
            headers
                .entry(k.to_string())
                .or_default()
                .push(v.to_str()?.to_owned());
        }
        let body = axum::body::to_bytes(reply.into_body(), usize::MAX).await?;
        println!(
            "{}",
            json!({"status":status,"headers":headers,"body":STANDARD.encode(body)})
        );
        std::io::stdout().flush()?;
    }
    Ok(())
}
