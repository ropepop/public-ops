//! Native private worker; the public server remains the sole sender.
use satiksme_catalog::{
    Result,
    analyzer::{
        collector::Collector,
        effects::Effects,
        transport::{Model, NetworkOptions},
        worker::{Health, Settings, Worker},
    },
    config::Config,
    dump::Dump,
    model::Catalog,
    reports::Reports,
    runtime::{Runtime, acquire_lock},
    spacetime::Database,
    time::Time,
};
use std::{
    path::Path,
    sync::{Arc, RwLock},
};
use tokio_util::sync::CancellationToken;
#[tokio::main]
async fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|arg| arg == "session") {
        std::process::exit(satiksme_catalog::analyzer::session::run(&args[1..]).await);
    }
    if let Err(error) = run().await {
        eprintln!(
            "private analyzer stopped: {}",
            satiksme_catalog::analyzer::worker::error_code(&error.to_string())
        );
        std::process::exit(1)
    }
}
async fn run() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args
        .iter()
        .any(|arg| matches!(arg.as_str(), "-h" | "--help"))
    {
        println!(
            "Private native analyzer. Uses the existing saved Telegram session and canonical database, with satiksme-mtproto on PATH (optionally override SATIKSME_MTPROTO_EXECUTABLE)."
        );
        return Ok(());
    }
    if !args.is_empty() {
        return Err("unsupported private analyzer argument".into());
    }
    let cfg = Config::load_analyzer()?;
    let path = if cfg.single_instance_lock_path.trim().is_empty() {
        "./satiksme_bot.runtime.lock"
    } else {
        &cfg.single_instance_lock_path
    };
    let _lock = acquire_lock(Path::new(path))?;
    let stop = CancellationToken::new();
    let signal = stop.clone();
    let signals = tokio::spawn(async move {
        let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .expect("SIGTERM handler");
        tokio::select! {_=tokio::signal::ctrl_c()=>{},_=term.recv()=>{}}
        signal.cancel()
    });
    let zone = cfg.location()?;
    let database = Arc::new(Database::new(&cfg, stop.clone())?);
    if database.schema_preflight().await.is_err() {
        eprintln!("private analyzer schema preflight failed")
    }
    let catalog: Catalog =
        serde_json::from_slice(&tokio::fs::read(&cfg.catalog_output_path).await?)?;
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(
            cfg.http_timeout_sec.max(1) as u64
        ))
        .build()?;
    let reports = Arc::new(Reports::new(
        database.clone(),
        chrono::Duration::seconds(cfg.report_dedupe_seconds),
        chrono::Duration::minutes(cfg.report_visibility_minutes),
    ));
    let runtime = Arc::new(RwLock::new(Runtime::default()));
    let dump = Some(Arc::new(Dump::new(database.clone(), runtime, zone)));
    let effects = Effects {
        database: database.clone(),
        reports,
        dump,
        options: cfg.analyzer.clone(),
        now: Time::now,
    };
    let adapter =
        std::env::var("SATIKSME_MTPROTO_EXECUTABLE").unwrap_or_else(|_| "satiksme-mtproto".into());
    let collector = Collector::new(cfg.analyzer.clone(), adapter);
    let analyzer = Model::new(&cfg.analyzer, client.clone(), NetworkOptions::default());
    let mut worker = Worker::new(
        Settings {
            options: cfg.analyzer,
            zone,
        },
        database,
        collector,
        analyzer,
        effects,
        cfg.catalog_output_path,
        catalog,
        cfg.live_vehicles_source_url,
        client,
    );
    let health = worker.health.clone();
    // The shared file lock excludes the retained Go owner across containers.
    // This socket also excludes a duplicate in the same network namespace.
    let listener = tokio::net::TcpListener::bind("127.0.0.1:9319").await?;
    let router = axum::Router::new().route(
        "/health",
        axum::routing::get(move || {
            let health = health.clone();
            async move { health_response(&health) }
        }),
    );
    let server_stop = stop.clone();
    let server = async move {
        axum::serve(listener, router)
            .with_graceful_shutdown(server_stop.cancelled_owned())
            .await
            .map_err(Into::into)
    };
    let service = worker.run(&stop);
    tokio::pin!(server, service);
    let (first, server_finished): (Result<()>, bool) =
        tokio::select! {result=&mut server=>(result,true),result=&mut service=>(result,false)};
    stop.cancel();
    let second = if server_finished {
        service.await
    } else {
        // The worker has joined its helper. A partial health request must not
        // keep this owner and its file lock alive after cancellation.
        tokio::time::timeout(std::time::Duration::from_secs(5), server)
            .await
            .unwrap_or(Ok(()))
    };
    signals.abort();
    first?;
    second
}
fn health_response(state: &RwLock<Health>) -> axum::response::Response {
    use axum::response::IntoResponse;
    let health = state.read().unwrap().clone();
    let status = if health.healthy() {
        axum::http::StatusCode::OK
    } else {
        axum::http::StatusCode::SERVICE_UNAVAILABLE
    };
    (status, [("Cache-Control", "no-store")], axum::Json(health)).into_response()
}
