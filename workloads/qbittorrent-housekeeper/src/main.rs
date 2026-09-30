mod config;
mod engine;
mod qbit;

use anyhow::Result;
use axum::{Json, Router, http::StatusCode, routing::get};
use chrono::Utc;
use engine::Snapshot;
use hyper::server::conn::http1;
use hyper_util::{
    rt::{TokioIo, TokioTimer},
    service::TowerToHyperService,
};
use serde_json::json;
use std::{
    sync::{Arc, RwLock},
    time::Duration,
};
use tokio::{
    net::TcpListener,
    signal::unix::{SignalKind, signal},
    time::{Instant, MissedTickBehavior, interval_at, timeout},
};
use tokio_io_timeout::TimeoutStream;

#[tokio::main(flavor = "current_thread")]
async fn main() {
    if let Err(error) = run().await {
        eprintln!(
            "{}",
            json!({"level":"ERROR", "msg":"housekeeper stopped", "error":format!("{error:#}")})
        );
        std::process::exit(1);
    }
}

async fn run() -> Result<()> {
    let cfg = config::Config::load()?;
    let api = qbit::Api::new(
        &cfg.url,
        cfg.username.clone(),
        cfg.password.clone(),
        cfg.request_timeout,
    )?;
    let status = Arc::new(RwLock::new(Snapshot::default()));
    let health_status = status.clone();
    let max_age = cfg.health_max_age;
    let status_state = status.clone();
    let app = Router::new().route("/status", get(move || {
        let status = status_state.read().unwrap().clone();
        async move { Json(status) }
    })).route("/healthz", get(move || {
        let status = health_status.read().unwrap().clone();
        async move {
            let age = Utc::now().signed_duration_since(status.last_success);
            let healthy = status.healthy && age.to_std().map_or(true, |age| age <= max_age);
            (if healthy { StatusCode::OK } else { StatusCode::SERVICE_UNAVAILABLE },
                Json(json!({"healthy": healthy, "last_success": status.last_success, "message": status.message})))
        }
    }));
    let addr = if cfg.health_addr.starts_with(':') {
        format!("0.0.0.0{}", cfg.health_addr)
    } else {
        cfg.health_addr.clone()
    };
    let listener = TcpListener::bind(&addr).await?;
    println!(
        "{}",
        json!({"level":"INFO", "msg":"health listener started", "address":cfg.health_addr})
    );
    let mut term = signal(SignalKind::terminate())?;
    let mut interrupt = signal(SignalKind::interrupt())?;
    let shutdown = async {
        tokio::select! { _ = term.recv() => {}, _ = interrupt.recv() => {} }
    };
    tokio::pin!(shutdown);
    let server = async move {
        loop {
            let (stream, _) = listener.accept().await?;
            let mut stream = TimeoutStream::new(stream);
            stream.set_read_timeout(Some(Duration::from_secs(10)));
            stream.set_write_timeout(Some(Duration::from_secs(10)));
            let service = TowerToHyperService::new(app.clone());
            tokio::spawn(async move {
                // Hyper's header deadline also bounds idle keepalive connections;
                // 5s is stricter than the old server's separate 30s idle ceiling.
                let _ = http1::Builder::new()
                    .timer(TokioTimer::new())
                    .header_read_timeout(Duration::from_secs(5))
                    .max_buf_size(1024 * 1024 + 4096)
                    .serve_connection(TokioIo::new(Box::pin(stream)), service)
                    .await;
            });
        }
        #[allow(unreachable_code)]
        Ok::<(), std::io::Error>(())
    };
    tokio::pin!(server);
    let worker = async {
        poll(&api, &cfg, &status).await;
        let mut ticker = interval_at(Instant::now() + cfg.poll_interval, cfg.poll_interval);
        ticker.set_missed_tick_behavior(MissedTickBehavior::Skip);
        loop {
            ticker.tick().await;
            poll(&api, &cfg, &status).await;
        }
    };
    tokio::select! {
        result = &mut server => { result?; },
        _ = shutdown => {},
        _ = worker => {},
    }
    Ok(())
}

async fn poll(api: &qbit::Api, cfg: &config::Config, status: &Arc<RwLock<Snapshot>>) {
    let now = Utc::now();
    let result = timeout(cfg.request_timeout * 8, engine::reconcile(api, cfg, now)).await;
    match result.unwrap_or_else(|error| Err(error.into())) {
        Ok(snapshot) => {
            println!(
                "{}",
                json!({"level":"INFO", "msg":"reconciliation complete",
                "torrents":snapshot.torrent_count, "admitted":snapshot.admitted, "waiting":snapshot.waiting,
                "rejected":snapshot.rejected, "deletions_requested":snapshot.deletions_requested,
                "used_bytes":snapshot.used_bytes, "reserved_bytes":snapshot.reserved_bytes, "committed_bytes":snapshot.committed_bytes})
            );
            *status.write().unwrap() = snapshot;
        }
        Err(error) => {
            let error = format!("{error:#}");
            eprintln!(
                "{}",
                json!({"level":"ERROR", "msg":"reconciliation failed closed", "error":error})
            );
            let mut snapshot = status.write().unwrap();
            snapshot.healthy = false;
            snapshot.last_attempt = now;
            snapshot.last_error = error;
            snapshot.message = "reconciliation failed closed".to_owned();
        }
    }
}
