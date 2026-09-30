use axum::body::Body;
use hyper::{server::conn::http1, service::service_fn};
use hyper_util::rt::{TokioIo, TokioTimer};
use std::{convert::Infallible, sync::Arc, time::Duration};
use ticket_remote::{app::App, config::Config, http, monitoring, stream::Runtime};
use tokio::{net::TcpListener, sync::watch, task::JoinSet};
#[tokio::main]
async fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if let Some(action) = args
        .first()
        .filter(|s| matches!(s.as_str(), "activation-report" | "trace-spacetime"))
    {
        std::process::exit(ticket_remote::operator_reports::run(action, &args[1..]).await);
    }
    if let Err(error) = run().await {
        eprintln!("ticket-remote: {error}");
        std::process::exit(1);
    }
}
async fn run() -> Result<(), String> {
    let config = Config::load().map_err(|e| format!("load config: {e}"))?;
    let address = (config.bind_addr.clone(), config.port);
    let app = Arc::new(App::new(config)?);
    app.bootstrap()
        .await
        .map_err(|e| format!("bootstrap state: {e}"))?;
    let runtime = Runtime::start(&app).await?;
    app.stream
        .set(runtime.clone())
        .map_err(|_| "stream owner already started")?;
    let (stop, rx) = watch::channel(false);
    let push = tokio::spawn(monitoring::run(app.clone(), rx));
    let listener = TcpListener::bind(address)
        .await
        .map_err(|e| e.to_string())?;
    eprintln!(
        "ticket-remote listening on {}",
        listener.local_addr().map_err(|e| e.to_string())?
    );
    let mut tasks = JoinSet::new();
    let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        .map_err(|e| e.to_string())?;
    loop {
        tokio::select! {
            _ = tokio::signal::ctrl_c() => break,
            _ = term.recv() => break,
            Some(_) = tasks.join_next(), if !tasks.is_empty() => {},
            accepted = listener.accept() => {
                let (socket, remote) = accepted.map_err(|e| e.to_string())?;
                // Match Go's accepted TCP sockets for short HTTP/WebSocket messages.
                let _ = socket.set_nodelay(true);
                let app = app.clone();
                let mut stop = stop.subscribe();
                tasks.spawn(async move {
                    let mut builder = http1::Builder::new();
                    builder.timer(TokioTimer::new())
                        .header_read_timeout(Duration::from_secs(10))
                        .max_buf_size(1024 * 1024 + 4096);
                    let service = service_fn(move |request| {
                        let app = app.clone();
                        async move {
                            Ok::<_, Infallible>(http::serve(app, request.map(Body::new), remote).await)
                        }
                    });
                    let connection = builder.serve_connection(TokioIo::new(socket), service).with_upgrades();
                    tokio::pin!(connection);
                    tokio::select! {
                        _ = connection.as_mut() => {},
                        _ = stop.changed() => {
                            connection.as_mut().graceful_shutdown();
                            let _ = connection.await;
                        }
                    }
                });
            }
        }
    }
    drop(listener);
    stop.send_replace(true);
    let shutdown = async {
        runtime.close().await;
        let _ = push.await;
        while tasks.join_next().await.is_some() {}
    };
    let _ = tokio::time::timeout(Duration::from_secs(5), shutdown).await;
    tasks.abort_all();
    Ok(())
}
