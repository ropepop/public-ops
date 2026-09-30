//! Synthetic, line-oriented parity driver; never a production helper process.
use satiksme_catalog::{
    analyzer::*,
    live::Vehicle,
    model::{Catalog, IncidentSummary},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::io::{self, BufRead};
#[derive(Default, Deserialize, Clone)]
#[serde(default, rename_all = "camelCase")]
struct Query {
    operation: String,
    catalog: Option<Catalog>,
    vehicles: Vec<Vehicle>,
    incidents: Vec<IncidentSummary>,
    text: String,
    items: Vec<BatchItem>,
    initial: BatchDecision,
    recheck: Vec<i64>,
    raw: String,
    requested_model: String,
    models: Vec<GoogleModel>,
    policy: String,
    network: Value,
    store: Value,
}
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    for line in io::stdin().lock().lines() {
        let line = line?;
        let out = match serde_json::from_str::<Query>(&line) {
            Err(_) => json!({"error":"invalid query"}),
            Ok(q) => match q.operation.as_str() {
                "network" => network(&q).await,
                "store" => match store(&q.store).await {
                    Ok(value) => json!({"value":value}),
                    Err(error) => json!({"error":error.to_string()}),
                },
                "candidates" => {
                    json!({"candidates":build_candidate_context(q.catalog.as_ref(),&q.vehicles,&q.incidents,&q.text),"directory":build_stop_directory(q.catalog.as_ref())})
                }
                "prompt" => {
                    json!({"batch":format_batch(&q.items,&q.incidents).unwrap(),"location":format_location(&q.items,&q.incidents,&q.initial,&q.recheck).unwrap(),"batchSystem":BATCH_SYSTEM_PROMPT,"locationSystem":LOCATION_SYSTEM_PROMPT,"schema":decision_schema()})
                }
                "request" => {
                    let location =
                        (!q.recheck.is_empty()).then_some((&q.initial, q.recheck.as_slice()));
                    let mut request =
                        completion_request(&q.policy, &q.items, &q.incidents, location).unwrap();
                    request.model = "configured".into();
                    Value::String(telegramweb::signing::go_serialize(&request).unwrap())
                }
                "decode" => match decode_batch(&q.raw) {
                    Ok(value) => serde_json::to_value(value).unwrap(),
                    Err(error) => json!({"error":error}),
                },
                "completion" => {
                    serde_json::to_value(decode_completion(q.raw.as_bytes(), &q.requested_model))
                        .unwrap()
                }
                "models" => {
                    let model = select_google_model(&q.models, &q.policy);
                    json!({"ok":model.is_some(),"model":model.unwrap_or_default()})
                }
                _ => json!({"error":"unknown operation"}),
            },
        };
        println!(
            "{}",
            telegramweb::signing::go_serialize(&out).unwrap_or_else(|_| Value::Null.to_string())
        );
    }
    Ok(())
}

async fn network(q: &Query) -> Value {
    use satiksme_catalog::analyzer::{
        config::Options,
        transport::{Model, NetworkOptions},
    };
    use std::time::Duration;
    let v = &q.network;
    let n = |name: &str| v[name].as_u64().unwrap_or(0);
    let s = |name: &str| v[name].as_str().unwrap_or("").to_string();
    let options = Options {
        model_provider: s("provider"),
        model_base_url: s("endpoint"),
        model_name: s("model"),
        model_api_key: s("apiKey"),
        model_timeout: (n("timeoutMs") * 1_000_000) as i64,
        google_models_url: format!("{}/models", s("endpoint")),
        google_model_auto: v["auto"].as_bool().unwrap_or(false),
        google_model_policy: "gemma_parameter".into(),
        model_call_delay: (n("delayMs") * 1_000_000) as i64,
        ..Options::default()
    };
    let client = reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::limited(10))
        .build()
        .unwrap();
    let model = Model::new(
        &options,
        client,
        NetworkOptions {
            cache_ttl: Duration::from_millis(n("cacheMs")),
            stale_ttl: Duration::from_millis(n("staleMs")),
            rate_limit_ttl: Duration::from_millis(n("rateMs")),
            max_attempts: n("attempts") as usize,
            retry_base: Duration::from_millis(n("retryMs")),
            retry_max: Duration::from_millis(n("retryMaxMs")),
        },
    );
    let model = std::sync::Arc::new(model);
    let mut result = Vec::new();
    let mut tasks = Vec::new();
    for index in 0..n("calls").max(1) {
        if index > 0 {
            tokio::time::sleep(Duration::from_millis(n("betweenMs"))).await;
        }
        let model = model.clone();
        let q = q.clone();
        let call = async move { network_call(&model, &q, index).await };
        if v["concurrent"].as_bool().unwrap_or(false) {
            tasks.push(tokio::spawn(call));
        } else {
            result.push(call.await);
        }
    }
    for task in tasks {
        result.push(task.await.unwrap());
    }
    Value::Array(result)
}

async fn network_call(
    model: &satiksme_catalog::analyzer::transport::Model,
    q: &Query,
    index: u64,
) -> Value {
    let stop = tokio_util::sync::CancellationToken::new();
    let cancel = q.network["cancelMs"].as_u64().unwrap_or(0);
    if cancel > 0 && (index == 0 || !q.network["cancelOnlyFirst"].as_bool().unwrap_or(false)) {
        let token = stop.clone();
        tokio::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(cancel)).await;
            token.cancel();
        });
    }
    let location = (!q.recheck.is_empty()).then_some((&q.initial, q.recheck.as_slice()));
    match model.analyze(&q.items, &q.incidents, location, &stop).await {
        Ok(out) => serde_json::to_value(out).unwrap(),
        Err(fail) => {
            json!({"decision":BatchDecision::default(),"content":fail.content,"selected":fail.selected,"error":fail.error.message,"code":fail.error.code()})
        }
    }
}

async fn store(q: &Value) -> satiksme_catalog::Result<Value> {
    use satiksme_catalog::{config::Config, spacetime::Database, time::Time};
    let cfg = Config::load_analyzer()?;
    let stop = tokio_util::sync::CancellationToken::new();
    if let Some(ms) = q["cancelMs"].as_u64() {
        let token = stop.clone();
        tokio::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(ms)).await;
            token.cancel();
        });
    }
    let db = Database::new(&cfg, stop)?;
    let text = |name: &str| q[name].as_str().unwrap_or_default();
    let now = text("now")
        .parse::<Time>()
        .unwrap_or("2026-09-29T01:02:03Z".parse()?);
    match text("operation") {
        "checkpoint" => {
            let v = db.analyzer_checkpoint(text("chat")).await?;
            Ok(json!({"lastMessageId":v.0,"found":v.1}))
        }
        "setCheckpoint" => {
            db.analyzer_set_checkpoint(
                text("chat"),
                q["messageId"].as_i64().unwrap_or_default(),
                now,
            )
            .await?;
            Ok(Value::Null)
        }
        "enqueue" => Ok(json!(
            db.analyzer_enqueue(&serde_json::from_value(q["item"].clone())?)
                .await?
        )),
        "pending" => Ok(serde_json::to_value(
            db.analyzer_pending(q["limit"].as_i64().unwrap_or_default())
                .await?,
        )?),
        "mark" => {
            db.analyzer_mark(&serde_json::from_value(q["outcome"].clone())?)
                .await?;
            Ok(Value::Null)
        }
        "batch" => {
            db.analyzer_save_batch(&serde_json::from_value(q["batch"].clone())?)
                .await?;
            Ok(Value::Null)
        }
        "countSender" => Ok(json!(
            db.analyzer_count_sender(text("chat"), q["sender"].as_i64().unwrap_or_default(), now)
                .await?
        )),
        "countTarget" => Ok(json!(db.analyzer_count_target(text("target"), now).await?)),
        _ => Err("unknown store operation".into()),
    }
}
