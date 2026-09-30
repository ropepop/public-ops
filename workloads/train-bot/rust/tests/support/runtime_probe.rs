use super::*;

// The executable fixture supplies only disposable endpoints. The normal binary
// never accepts an override for Telegram's production API.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "driven by tests/runtime_journey.py with an isolated database"]
async fn probe() {
    let cfg = Config::load().unwrap();
    assert!(
        cfg.train_runtime_spacetime_host
            .starts_with("http://127.0.0.1:")
    );
    let client = Arc::new(Client::test_client(
        std::env::var("TRAIN_RUNTIME_TEST_TELEGRAM").unwrap(),
    ));
    let stop = CancellationToken::new();
    let signal_stop = stop.clone();
    tokio::spawn(async move {
        let mut signal =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()).unwrap();
        tokio::select! { _ = signal.recv() => {}, _ = tokio::signal::ctrl_c() => {} }
        signal_stop.cancel();
    });
    run(cfg, stop, client).await.unwrap();
}
