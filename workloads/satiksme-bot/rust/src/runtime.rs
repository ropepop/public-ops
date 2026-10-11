//! Observed active-runtime state. The private analyzer remains in its own Go worker.
use crate::time::Time;
use serde::{Deserialize, Serialize};

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct CatalogStatus {
    pub loaded: bool,
    pub loaded_from_fallback: bool,
    pub generated_at: Time,
    pub last_refresh_attempt: Time,
    pub last_refresh_success: Time,
    pub last_refresh_error: String,
    pub stop_count: usize,
    pub route_count: usize,
}
#[derive(Clone, Default)]
pub struct Runtime {
    pub started_at: Time,
    pub commit: Option<&'static str>,
    pub build_time: Option<&'static str>,
    pub dirty: Option<&'static str>,
    pub release_id: Option<&'static str>,
    pub source_sha256: Option<&'static str>,
    pub analyzer_dry_run: bool,
    pub web_enabled: bool,
    pub web_listening: bool,
    pub web_bind_addr: String,
    pub last_fatal_error: String,
    pub telegram_success: Time,
    pub telegram_error_at: Time,
    pub telegram_errors: usize,
    pub telegram_error: String,
    pub telegram_update_id: i64,
    pub dump_pending: i64,
    pub dump_success: Time,
    pub dump_error: String,
    pub dump_attempt: Time,
}
impl Runtime {
    pub fn telegram_success(&mut self, at: Time, update_id: i64) {
        self.telegram_success = at.utc();
        self.telegram_errors = 0;
        self.telegram_error_at = Time::default();
        self.telegram_error.clear();
        self.telegram_update_id = update_id;
    }
    pub fn telegram_error(&mut self, at: Time, error: String) {
        if !at.is_zero() {
            self.telegram_error_at = at.utc();
        }
        self.telegram_errors += 1;
        self.telegram_error = error;
    }
    pub fn dump_attempt(&mut self, at: Time, pending: i64) {
        self.dump_attempt = at.utc();
        self.dump_pending = pending;
    }
    pub fn dump_success(&mut self, at: Time, pending: i64) {
        self.dump_attempt(at, pending);
        self.dump_success = at.utc();
        self.dump_error.clear();
    }
    pub fn dump_error(&mut self, at: Time, pending: i64, error: String) {
        self.dump_attempt(at, pending);
        self.dump_error = error;
    }
}

pub fn acquire_lock(path: &std::path::Path) -> crate::Result<std::fs::File> {
    use std::{
        io::Write,
        os::unix::fs::{DirBuilderExt, OpenOptionsExt},
    };
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o755)
            .create(parent)
            .map_err(|e| format!("create lock dir: {e}"))?;
    }
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .mode(0o644)
        .open(path)
        .map_err(|e| format!("open lock file: {e}"))?;
    file.try_lock().map_err(|e| match e {
        std::fs::TryLockError::WouldBlock => {
            "another satiksme-bot instance is already running".into()
        }
        std::fs::TryLockError::Error(e) => format!("acquire lock: {e}"),
    })?;
    let _ = file.set_len(0);
    let _ = writeln!(file, "{}", std::process::id());
    Ok(file)
}

pub fn server_main(metadata: Runtime) {
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(async {
            if let Err(error) = server_run(metadata).await {
                eprintln!("satiksme bot stopped with error: {error}");
                std::process::exit(1);
            }
        });
}

async fn server_run(metadata: Runtime) -> crate::Result<()> {
    use crate::{
        bundle,
        catalog::Manager,
        config::Config,
        dump::Dump,
        jobs,
        reports::{Reports, epoch},
        spacetime::Database,
        telegram::Client,
        time::Time,
        web::server::Server,
    };
    use std::{
        path::Path,
        sync::{Arc, RwLock},
    };
    use tokio_util::sync::CancellationToken;
    if let Some(argument) = std::env::args().nth(1) {
        if matches!(argument.as_str(), "-h" | "--help") {
            println!(
                "Native public Satiksme runtime. The private analyzer uses the separate satiksme-analyzer command."
            );
            return Ok(());
        }
        return Err(format!("unsupported native argument: {argument}").into());
    }
    let cfg = Arc::new(Config::load()?);
    if !cfg.satiksme_runtime_spacetime_enabled {
        return Err("native public runtime requires the canonical Spacetime database".into());
    }
    if cfg.analyzer.enabled {
        return Err(
            "the private analyzer requires its separate satiksme-analyzer entrypoint".into(),
        );
    }
    let analyzer_dry_run = cfg.analyzer.dry_run;
    let path = if cfg.single_instance_lock_path.trim().is_empty() {
        "./satiksme_bot.runtime.lock"
    } else {
        &cfg.single_instance_lock_path
    };
    let _lock = acquire_lock(Path::new(path))?;
    let stop = CancellationToken::new();
    let signal = stop.clone();
    let signal_task = tokio::spawn(async move {
        let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .expect("SIGTERM handler");
        tokio::select! {_=tokio::signal::ctrl_c()=>{},_=term.recv()=>{}}
        signal.cancel();
    });
    let zone = cfg.location()?;
    let commit = metadata.commit.unwrap_or("dev");
    let build_time = metadata.build_time.unwrap_or("unknown");
    let dirty = metadata.dirty.unwrap_or("unknown");
    let runtime = Arc::new(RwLock::new(Runtime {
        started_at: Time::now(),
        commit: metadata.commit,
        build_time: metadata.build_time,
        dirty: metadata.dirty,
        release_id: metadata.release_id,
        source_sha256: metadata.source_sha256,
        web_enabled: cfg.satiksme_web_enabled,
        web_bind_addr: if cfg.satiksme_web_bind_addr.contains(':') {
            format!("[{}]:{}", cfg.satiksme_web_bind_addr, cfg.satiksme_web_port)
        } else {
            format!("{}:{}", cfg.satiksme_web_bind_addr, cfg.satiksme_web_port)
        },
        analyzer_dry_run,
        ..Default::default()
    }));
    // HTTP writes retain their own completion window during graceful shutdown.
    let requests = Arc::new(Database::new(&cfg, CancellationToken::new())?);
    let db = Arc::new(requests.with_cancellation(stop.clone()));
    if let Err(error) = db.schema_preflight().await {
        eprintln!("spacetime schema preflight warning: {error}");
    }
    let catalog = Arc::new(Manager::new(cfg.clone())?);
    let initial = catalog
        .load_or_refresh(&stop, false)
        .await
        .map_err(|e| format!("catalog load: {e}"))?;
    let retry_bundle =
        match bundle::publish(&cfg.satiksme_web_bundle_dir, &initial, Some(&db)).await {
            Ok(_) => false,
            Err(error) => {
                eprintln!("initial bundle publish failed: {error}");
                true
            }
        };
    let startup_reports = Reports::new(
        db.clone(),
        chrono::Duration::seconds(cfg.report_dedupe_seconds),
        chrono::Duration::minutes(cfg.report_visibility_minutes),
    );
    startup_reports
        .repair_vehicle_privacy(epoch())
        .await
        .map_err(|e| format!("repair legacy vehicle privacy: {e}"))?;
    startup_reports
        .repair_area_privacy(epoch())
        .await
        .map_err(|e| format!("repair legacy area privacy: {e}"))?;
    let reports = Arc::new(Reports::new(
        requests.clone(),
        chrono::Duration::seconds(cfg.report_dedupe_seconds),
        chrono::Duration::minutes(cfg.report_visibility_minutes),
    ));
    let http = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(
            cfg.http_timeout_sec.max(1) as u64
        ))
        .build()?;
    let telegram = Arc::new(Client::new(&cfg.bot_token, http.clone()));
    let dump = Arc::new(Dump::new(requests, runtime.clone(), zone));
    let server = if cfg.satiksme_web_enabled {
        Some(Arc::new(Server::new(
            cfg.clone(),
            catalog.clone(),
            reports,
            runtime.clone(),
            Some(dump.clone()),
        )?))
    } else {
        None
    };
    let app_url = if server.is_some() {
        format!(
            "{}/app",
            cfg.satiksme_web_public_base_url.trim_end_matches('/')
        )
    } else {
        String::new()
    };
    let mut tasks = tokio::task::JoinSet::new();
    tasks.spawn(jobs::catalog(
        cfg.clone(),
        catalog.clone(),
        db.clone(),
        retry_bundle,
        stop.clone(),
    ));
    tasks.spawn(jobs::cleanup(cfg.clone(), db.clone(), stop.clone()));
    {
        let client = telegram.clone();
        let runtime = runtime.clone();
        let stop = stop.clone();
        let timeout = cfg.long_poll_timeout;
        tasks.spawn(async move { client.run(&app_url, timeout, runtime, stop).await });
    }
    {
        let stop = stop.clone();
        let chat = cfg.report_dump_chat.clone();
        tasks.spawn(async move { dump.run(Some(telegram), &chat, stop).await });
    }
    if let Some(server) = server {
        tasks.spawn(server.run(stop.clone()));
    }
    if !cfg.satiksme_web_live_snapshot_dir.trim().is_empty() {
        tasks.spawn(jobs::transport(
            cfg.clone(),
            catalog,
            db.clone(),
            http,
            stop.clone(),
        ));
        tasks.spawn(jobs::viewer_cleanup(db, stop.clone()));
    }
    eprintln!("satiksme bot started ({commit} ({build_time}, {dirty}))");
    let mut first_error = None;
    while let Some(result) = tasks.join_next().await {
        let error = match result {
            Ok(Ok(())) => None,
            Ok(Err(error)) => Some(error),
            Err(error) => Some(error.to_string().into()),
        };
        if first_error.is_none()
            && let Some(error) = error
        {
            runtime.write().unwrap().last_fatal_error = error.to_string();
            first_error = Some(error);
            stop.cancel();
        }
    }
    signal_task.abort();
    if let Some(error) = first_error {
        Err(error)
    } else {
        Ok(())
    }
}

pub fn probe_main(metadata: Runtime) -> crate::Result<()> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(probe_run(metadata))
}

async fn probe_run(metadata: Runtime) -> crate::Result<()> {
    use crate::{
        catalog::Manager, config::Config, dump::Dump, reports::Reports, spacetime::Database,
        time::Time, web::server::Server,
    };
    use base64::{Engine, engine::general_purpose::STANDARD};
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
        commit: metadata.commit,
        build_time: metadata.build_time,
        dirty: metadata.dirty,
        release_id: metadata.release_id,
        source_sha256: metadata.source_sha256,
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
            let result = match crate::bundle::publish(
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
