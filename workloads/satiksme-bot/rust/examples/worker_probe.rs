//! Executable worker contract probe; synthetic loopback inputs only.
use satiksme_catalog::{
    Result,
    analyzer::{
        collector::{
            Collector, Message, collect_forward, filter_messages, peer_checkpoint_key,
            peer_descriptor,
        },
        config::Options,
        effects::Effects,
        transport::{Model, NetworkOptions},
        worker::{Health, Settings, Worker},
    },
    config::Config,
    model::{Catalog, IncidentSummary},
    reports::Reports,
    spacetime::Database,
    time::Time,
};
use serde_json::{Value, json};
use std::{
    io::{BufRead, Write},
    sync::{Arc, Mutex},
};
use tokio_util::sync::CancellationToken;
static CLOCK: Mutex<Option<Time>> = Mutex::new(None);
fn now() -> Time {
    CLOCK.lock().unwrap().unwrap_or_else(Time::now)
}
fn settings(q: &Value) -> Settings {
    Settings {
        zone: q["zone"].as_str().unwrap_or("UTC").parse().unwrap(),
        options: Options {
            process_start_minute: q["start"].as_i64().unwrap_or(480),
            process_end_minute: q["end"].as_i64().unwrap_or(1200),
            process_interval: q["interval"].as_i64().unwrap_or(300_000_000_000),
            poll_interval: q["poll"].as_i64().unwrap_or(30_000_000_000),
            retry_base_delay: q["retryBase"].as_i64().unwrap_or(60_000_000_000),
            retry_max_delay: q["retryMax"].as_i64().unwrap_or(1_800_000_000_000),
            ..Default::default()
        },
    }
}
fn time(q: &Value, key: &str) -> Time {
    q.get(key)
        .and_then(Value::as_str)
        .map(|raw| raw.parse().unwrap())
        .unwrap_or_default()
}
async fn run(q: Value) -> Result<Value> {
    let at = time(&q, "now");
    match q["operation"].as_str().unwrap_or_default() {
        "peer" => peer_descriptor(q["descriptor"].as_str().unwrap_or_default()),
        "peer-key" => Ok(json!(peer_checkpoint_key(&q["response"])?)),
        "filter" => {
            let messages: Vec<Option<Message>> = serde_json::from_value(q["messages"].clone())?;
            Ok(serde_json::to_value(filter_messages(
                q["chat"].as_str().unwrap_or("channel:55"),
                &messages.into_iter().flatten().collect::<Vec<_>>(),
                q["last"].as_i64().unwrap_or_default(),
                at,
                chrono::Duration::nanoseconds(q["age"].as_i64().unwrap_or(1_800_000_000_000)),
            ))?)
        }
        "forward" => {
            let stop = CancellationToken::new();
            let signal = stop.clone();
            if let Some(ms) = q["cancelMs"].as_u64() {
                tokio::spawn(async move {
                    tokio::time::sleep(std::time::Duration::from_millis(ms)).await;
                    signal.cancel()
                });
            }
            let mut page = 0;
            let mut calls = Vec::new();
            let result = collect_forward(
                q["chat"].as_str().unwrap_or("channel:55"),
                q["last"].as_i64().unwrap_or_default(),
                at,
                chrono::Duration::nanoseconds(q["age"].as_i64().unwrap_or(1_800_000_000_000)),
                q["limit"].as_i64().unwrap_or(25),
                q["maxPages"].as_i64().unwrap_or(4),
                std::time::Duration::from_millis(q["delayMs"].as_u64().unwrap_or_default()),
                &stop,
                async |min, limit| {
                    calls.push(json!([min, limit]));
                    let value = q["pages"].get(page).cloned().unwrap_or(json!([]));
                    page += 1;
                    if value.get("error").is_some() {
                        return Err("history failed".into());
                    }
                    let messages: Vec<Option<Message>> = serde_json::from_value(value)?;
                    Ok(messages.into_iter().flatten().collect())
                },
            )
            .await;
            Ok(match result {
                Ok(value) => json!({"result":value,"calls":calls}),
                Err(error) => json!({"error":error.to_string(),"calls":calls}),
            })
        }
        "schedule" => {
            let settings = settings(&q);
            let item = serde_json::from_value(q.get("item").cloned().unwrap_or(json!({})))?;
            Ok(
                json!({"scheduled":settings.scheduled(at),"after":settings.scheduled(at+chrono::Duration::seconds(1)),"window":settings.window_open(at),"throttled":settings.throttled(time(&q,"candidate"),time(&q,"lastProcess")),"retryDelay":settings.retry_delay(q["attempts"].as_i64().unwrap_or(0)).num_nanoseconds().unwrap(),"ready":settings.ready(&item,at),"delay":settings.delay(at,time(&q,"nextCollect"),time(&q,"nextProcess"),time(&q,"nextRetry")).num_nanoseconds().unwrap()}),
            )
        }
        "health" => {
            let mut health = Health {
                enabled: true,
                dry_run: q["dryRun"].as_bool().unwrap_or(false),
                session_state: "unchecked".into(),
                ..Default::default()
            };
            for event in q["events"].as_array().unwrap() {
                let at = time(event, "now");
                match event["operation"].as_str().unwrap_or_default() {
                    "collect" => health.collection(
                        at,
                        event["count"].as_i64().unwrap_or_default(),
                        event["stale"].as_i64().unwrap_or_default(),
                        event["session"].as_str().unwrap_or_default(),
                        event["error"].as_str().unwrap_or_default(),
                    ),
                    "maintenance" => {
                        health.maintenance(at, event["error"].as_str().unwrap_or_default())
                    }
                    "process" => health.process(
                        at,
                        &serde_json::from_value(event["batch"].clone())?,
                        event["error"].as_str().unwrap_or_default(),
                        time(event, "circuit"),
                    ),
                    _ => {}
                }
            }
            Ok(serde_json::to_value(health)?)
        }
        "pending" | "batch" | "collect" | "once" => {
            *CLOCK.lock().unwrap() = Some(at);
            let cfg = Config::load_analyzer()?;
            let stop = CancellationToken::new();
            let signal = stop.clone();
            if let Some(delay) = q["cancelMs"].as_u64() {
                tokio::spawn(async move {
                    tokio::time::sleep(std::time::Duration::from_millis(delay)).await;
                    signal.cancel()
                });
            }
            let database = Arc::new(Database::new(&cfg, stop.clone())?);
            let client = reqwest::Client::new();
            let reports = Arc::new(Reports::new(
                database.clone(),
                chrono::Duration::seconds(cfg.report_dedupe_seconds),
                chrono::Duration::minutes(cfg.report_visibility_minutes),
            ));
            let effects = Effects {
                database: database.clone(),
                reports,
                dump: None,
                options: cfg.analyzer.clone(),
                now,
            };
            let collector = Collector::new(
                cfg.analyzer.clone(),
                std::env::var("SATIKSME_MTPROTO_EXECUTABLE").unwrap_or_default(),
            );
            let model = Model::new(&cfg.analyzer, client.clone(), NetworkOptions::default());
            let catalog: Catalog =
                serde_json::from_value(q.get("catalog").cloned().unwrap_or(json!({})))?;
            let incidents: Vec<IncidentSummary> =
                serde_json::from_value(q.get("incidents").cloned().unwrap_or(json!([])))?;
            let zone = cfg.location()?;
            let mut worker = Worker::new(
                Settings {
                    options: cfg.analyzer,
                    zone,
                },
                database,
                collector,
                model,
                effects,
                String::new(),
                catalog.clone(),
                cfg.live_vehicles_source_url,
                client,
            );
            worker.now = now;
            let value = match q["operation"].as_str().unwrap() {
                "pending" => serde_json::to_value(worker.process_pending(&stop).await?)?,
                "once" => serde_json::to_value(worker.once(&stop).await?)?,
                "collect" => json!({"collected":worker.collect(&stop).await?}),
                _ => serde_json::to_value(
                    worker
                        .process_batch(
                            &catalog,
                            &serde_json::from_value::<Vec<satiksme_catalog::live::Vehicle>>(
                                q.get("vehicles").cloned().unwrap_or(json!([])),
                            )?,
                            &incidents,
                            &serde_json::from_value::<
                                Vec<satiksme_catalog::analyzer::ChatAnalyzerMessage>,
                            >(q["messages"].clone())?,
                            at,
                            &stop,
                        )
                        .await?,
                )?,
            };
            worker.collector.shutdown().await;
            Ok(value)
        }
        _ => Err("unsupported probe operation".into()),
    }
}
#[tokio::main]
async fn main() {
    for line in std::io::stdin().lock().lines() {
        let value = match run(serde_json::from_str(&line.unwrap()).unwrap()).await {
            Ok(value) => value,
            Err(error) => json!({"error":error.to_string()}),
        };
        println!("{}", value);
        std::io::stdout().flush().unwrap();
    }
}
