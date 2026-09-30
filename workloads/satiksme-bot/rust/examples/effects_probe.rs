//! Disposable old/new effect-contract driver; no production endpoints are loaded.
use satiksme_catalog::{
    Result,
    analyzer::{effects::Effects, *},
    config::Config,
    model::*,
    reports::{Reports, SubmitOptions},
    spacetime::Database,
    time::Time,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    io::{self, BufRead},
    sync::{Arc, Mutex},
};
use tokio_util::sync::CancellationToken;
static CLOCK: Mutex<Option<Time>> = Mutex::new(None);
fn clock() -> Time {
    CLOCK.lock().unwrap().unwrap_or_else(Time::now)
}
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Query {
    operation: String,
    catalog: Catalog,
    incidents: Vec<IncidentSummary>,
    items: Vec<BatchItem>,
    decision: BatchDecision,
    batch_id: String,
    now: Time,
    effect_now: Time,
    dry_run: bool,
    max_age: i64,
    minimum: f64,
    user: i64,
    stop: String,
    input: Value,
    options: SubmitOptions,
    ids: Vec<String>,
    since: Time,
    incident: String,
    value: String,
    source: String,
    event_id: String,
    item: ChatAnalyzerMessage,
    outcome: store::MessageOutcome,
}
#[tokio::main(flavor = "current_thread")]
async fn main() {
    for line in io::stdin().lock().lines() {
        let result = async { run(serde_json::from_str(&line?)?).await }.await;
        println!(
            "{}",
            match result {
                Ok(v) => json!({"value":v}),
                Err(e) => json!({"error":e.to_string()}),
            }
        );
    }
}
async fn run(mut q: Query) -> Result<Value> {
    if q.now.is_zero() {
        q.now = "2026-09-29T13:00:00Z".parse()?;
    }
    *CLOCK.lock().unwrap() = Some(if q.effect_now.is_zero() {
        q.now
    } else {
        q.effect_now
    });
    let cancel = CancellationToken::new();
    let db = Arc::new(Database::new(&Config::load_analyzer()?, cancel.clone())?);
    let reports = Arc::new(Reports::new(
        db.clone(),
        chrono::Duration::seconds(90),
        chrono::Duration::minutes(30),
    ));
    match q.operation.as_str() {
        "evaluate" => {
            let effects = Effects {
                database: db,
                reports,
                dump: None,
                options: config::Options {
                    dry_run: q.dry_run,
                    max_message_age: q.max_age,
                    min_confidence: q.minimum,
                    ..Default::default()
                },
                now: clock,
            };
            let (outcomes, stats) = effects
                .evaluate(
                    &q.catalog,
                    &q.incidents,
                    &q.items,
                    &q.decision,
                    &q.batch_id,
                    q.now,
                    &cancel,
                )
                .await?;
            let outcomes: std::collections::BTreeMap<_, _> = outcomes.into_iter().map(|(id,o)| (id, json!({"status":o.status,"analysisJson":o.analysis_json,"appliedActionId":o.applied_action_id,"appliedTargetKey":o.applied_target_key,"lastError":o.last_error}))).collect();
            Ok(
                json!({"outcomes":outcomes,"stats":{"expired":stats.expired,"wouldApply":stats.would_apply,"applied":stats.applied,"errors":stats.errors}}),
            )
        }
        "submitStop" => {
            let (result, item) = reports
                .submit_stop_with_options(q.user, &q.stop, q.now, &q.options)
                .await?;
            Ok(json!({"reconciled":result.reconciled,"result":result,"item":item}))
        }
        "submitVehicle" => {
            let (result, item) = reports
                .submit_vehicle_with_options(
                    q.user,
                    &serde_json::from_value(q.input)?,
                    q.now,
                    &q.options,
                )
                .await?;
            Ok(json!({"reconciled":result.reconciled,"result":result,"item":item}))
        }
        "submitArea" => {
            let (result, item) = reports
                .submit_area_with_options(
                    q.user,
                    &serde_json::from_value(q.input)?,
                    q.now,
                    &q.options,
                )
                .await?;
            Ok(json!({"reconciled":result.reconciled,"result":result,"item":item}))
        }
        "committed" => {
            let mut ids: Vec<_> = reports
                .committed_action_ids(&q.ids, q.since)
                .await?
                .into_iter()
                .collect();
            ids.sort();
            Ok(json!(ids))
        }
        "vote" => Ok(json!(
            reports
                .vote_from_source(&q.incident, q.user, &q.value, &q.source, &q.event_id, q.now)
                .await?
        )),
        "enqueue" => Ok(json!(db.analyzer_enqueue(&q.item).await?)),
        "pending" => Ok(json!(db.analyzer_pending(100).await?)),
        "mark" => {
            db.analyzer_mark(&q.outcome).await?;
            Ok(Value::Null)
        }
        "events" => Ok(json!(db.list_vote_events("", q.since, 0).await?)),
        _ => Err("unknown operation".into()),
    }
}
