//! Exercise the existing public client/dispatcher through a real TLS provider.
use satiksme_catalog::{
    Result, config::Config, dump::Dump, runtime::Runtime, spacetime::Database, telegram::Client,
};
use serde_json::{Value, json};
use std::{
    io::{self, Read},
    sync::{Arc, RwLock},
    time::Duration,
};
use tokio_util::sync::CancellationToken;
#[tokio::main(flavor = "current_thread")]
async fn main() {
    let out = match run().await {
        Ok(value) => json!({"value":value}),
        Err(error) => json!({"error":error.to_string()}),
    };
    println!("{out}");
}
async fn run() -> Result<Value> {
    let mut raw = String::new();
    io::stdin().read_to_string(&mut raw)?;
    let q: Value = serde_json::from_str(&raw)?;
    let http = reqwest::Client::builder()
        .proxy(reqwest::Proxy::all(q["proxy"].as_str().unwrap())?)
        .add_root_certificate(reqwest::Certificate::from_pem(&std::fs::read(
            q["certificate"].as_str().unwrap(),
        )?)?)
        .timeout(Duration::from_millis(
            q["timeoutMs"].as_u64().unwrap_or(1000),
        ))
        .build()?;
    let client = Arc::new(Client::new("123:disposable-secret", http.clone()));
    let stop = CancellationToken::new();
    if let Some(ms) = q["cancelMs"].as_u64() {
        let stop = stop.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(ms)).await;
            stop.cancel();
        });
    }
    let runtime = Arc::new(RwLock::new(Runtime::default()));
    match q["operation"].as_str().unwrap(){
        "live"=>Ok(serde_json::to_value(satiksme_catalog::live_fetch::fetch(&http,"",&q["catalog"],"2026-09-29T12:00:00Z".parse()?).await?)?),
        "updates"=>Ok(json!(client.updates(q["offset"].as_i64().unwrap_or(0),17,&stop).await?.iter().map(|v|json!({"id":v.update_id,"message":v.message.as_ref().map(|m|json!({"id":m.message_id,"user":m.from.as_ref().map(|u|u.id),"chat":m.chat.id}))})).collect::<Vec<_>>())),
        "send"=>{client.send(json!("@fixture"),"Synthetic <&> 雪",Some(json!({"inline_keyboard":[]})),&stop).await?;Ok(Value::Null)},
        "bot"=>{client.run(q["url"].as_str().unwrap_or_default(),17,runtime.clone(),stop).await?;Ok(json!({"update":runtime.read().unwrap().telegram_update_id}))},
        "dump"=>{let db=Arc::new(Database::new(&Config::load()?,stop.clone())?);let dump=Dump::new(db,runtime.clone(),chrono_tz::Europe::Riga);dump.run(Some(client)," @fixture ",stop).await?;Ok(json!({"pending":runtime.read().unwrap().dump_pending}))},
        _=>Err("unknown operation".into())
    }
}
