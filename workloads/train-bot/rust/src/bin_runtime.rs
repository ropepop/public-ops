use std::sync::Arc;
use train_scrape::{Result, bot::Client, config::Config};
#[tokio::main]
async fn main() {
    if let Err(error) = run().await {
        eprintln!("train bot stopped with error: {error}");
        std::process::exit(1)
    }
}
async fn run() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if let Some(action) = args.first().filter(|s| {
        matches!(
            s.as_str(),
            "spacetime-sync" | "spacetime-profile" | "test-login-link"
        )
    }) {
        return train_scrape::operators::run(action, &args[1..]).await;
    }
    let cfg = Config::load()?;
    let stop = tokio_util::sync::CancellationToken::new();
    let signal_stop = stop.clone();
    tokio::spawn(async move {
        let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .expect("install SIGTERM handler");
        tokio::select! {_=tokio::signal::ctrl_c()=>{},_=term.recv()=>{}}
        signal_stop.cancel();
    });
    let client = Arc::new(Client::new(
        &cfg.bot_token,
        std::time::Duration::from_secs(cfg.http_timeout_sec.max(0) as u64),
    )?);
    train_scrape::runtime::run(cfg, stop, client).await
}
