use satiksme_catalog::{Result, catalog::Manager, config::Config};
use serde_json::{Value, json};
use std::{
    io::{self, Read},
    sync::Arc,
};
use tokio_util::sync::CancellationToken;
#[tokio::main(flavor = "current_thread")]
async fn main() {
    let output = match run().await {
        Ok(value) => value,
        Err(error) => json!({"error":error.to_string()}),
    };
    println!("{output}");
}
async fn run() -> Result<Value> {
    let mut body = String::new();
    io::stdin().read_to_string(&mut body)?;
    let input: Value = serde_json::from_str(&body)?;
    let cfg = Arc::new(Config::load()?);
    let manager = Manager::new(cfg)?;
    let stop = CancellationToken::new();
    if let Some(ms) = input["cancelMs"].as_u64() {
        let token = stop.clone();
        tokio::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(ms)).await;
            token.cancel()
        });
    }
    let result = manager
        .load_or_refresh(&stop, input["force"].as_bool().unwrap_or(false))
        .await;
    let error = result.err().map(|e| e.to_string());
    let snapshot = manager.snapshot();
    Ok(
        json!({"error":error,"catalog":snapshot.catalog.as_deref(),"status":snapshot.status,"bytes":String::from_utf8(snapshot.bytes.to_vec())?,"etag":snapshot.etag}),
    )
}
