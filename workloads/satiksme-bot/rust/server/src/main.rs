//! Native public runtime; the independent native analyzer owns private collection.
use satiksme_catalog::{
    Result, bundle,
    catalog::Manager,
    config::Config,
    dump::Dump,
    jobs,
    reports::{Reports, epoch},
    runtime::{Runtime, acquire_lock},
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
#[tokio::main]
async fn main() {
    if let Err(error) = run().await {
        eprintln!("satiksme bot stopped with error: {error}");
        std::process::exit(1);
    }
}
async fn run() -> Result<()> {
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
    let commit = env!("SATIKSME_COMMIT");
    let build_time = env!("SATIKSME_BUILD_TIME");
    let dirty = env!("SATIKSME_DIRTY");
    let runtime = Arc::new(RwLock::new(Runtime {
        started_at: Time::now(),
        commit: Some(commit),
        build_time: Some(build_time),
        dirty: Some(dirty),
        release_id: Some(env!("SATIKSME_RELEASE_ID")),
        source_sha256: Some(env!("SATIKSME_SOURCE_SHA256")),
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
