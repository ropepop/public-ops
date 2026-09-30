use super::*;
use crate::{
    cache::ScheduleCache,
    config::Config,
    domain::StationSighting,
    reports::Reports,
    ride::Rides,
    schedule::{Schedule, Snapshot},
    spacetime::Database,
    state::State,
    time::Time,
};
use chrono::Duration;
use std::{path::Path, sync::Arc};

#[tokio::test]
async fn probe() {
    let Ok(input) = std::env::var("TRAIN_BOT_PROBE_INPUT") else {
        return;
    };
    let input: Value = serde_json::from_slice(&std::fs::read(input).unwrap()).unwrap();
    let result = run(input).await;
    let value = match result {
        Ok(value) => value,
        Err(e) => json!({"error":e.to_string()}),
    };
    std::fs::write(
        std::env::var("TRAIN_BOT_PROBE_OUTPUT").unwrap(),
        serde_json::to_vec(&value).unwrap(),
    )
    .unwrap();
}
async fn run(input: Value) -> crate::Result<Value> {
    let cfg = Config::load()?;
    assert!(
        cfg.train_runtime_spacetime_host
            .starts_with("http://127.0.0.1:")
    );
    let zone = chrono_tz::Europe::Riga;
    let db = Arc::new(Database::new(&cfg)?);
    let state = Arc::new(State {
        db: db.clone(),
        zone,
    });
    let cache = Arc::new(ScheduleCache::open(Path::new(
        input["cache"].as_str().unwrap(),
    ))?);
    cache.migrate()?;
    let snapshot: Snapshot =
        serde_json::from_slice(&std::fs::read(input["snapshot"].as_str().unwrap())?)?;
    let (version, trains, stops) = snapshot.into_domain()?;
    let date = trains[0].service_date.clone();
    cache.import(&date, &version, &trains, &stops)?;
    let schedule = Arc::new(Schedule::new(&cfg, cache.clone(), db));
    if input["available"] != false {
        schedule.load_date(&date).await?;
    }
    let client = Arc::new(Client::test_client(input["base"].as_str().unwrap().into()));
    let notifier = Arc::new(Notifier::new(
        client.clone(),
        state.clone(),
        cache.clone(),
        zone,
        input["web"].as_str().unwrap_or_default().into(),
        input["dump_chat"].as_i64().unwrap_or(0),
    ));
    let bot = Bot::new(
        client,
        notifier.clone(),
        state.clone(),
        schedule,
        Arc::new(Rides::new(state.clone())),
        Arc::new(Reports {
            state,
            cache,
            cooldown: Duration::minutes(10),
        }),
        zone,
        1,
        input["station_enabled"] != false,
        input["web"].as_str().unwrap_or_default().into(),
        "fixture".into(),
    );
    let mut results = Vec::new();
    for op in input["operations"].as_array().unwrap() {
        if op["kind"] == "split" {
            let items: Vec<String> = serde_json::from_value(op["items"].clone())?;
            results.push(json!(notifier::split_dump(
                &items,
                op["limit"].as_u64().unwrap_or(3500) as usize
            )));
            continue;
        }
        if op["kind"] == "client" {
            let result = bot.client.updates(17, 1).await;
            results.push(match result { Ok(updates)=>json!({"ok":true,"count":updates.len()}), Err(error)=>json!({"ok":false,"bounded":error.to_string().len()<2200,"redacted":!error.to_string().contains("botfixture")}) });
            continue;
        }
        let result = if op["kind"] == "dump_run" {
            let stop = tokio_util::sync::CancellationToken::new();
            let done = stop.clone();
            tokio::spawn(async move {
                tokio::time::sleep(std::time::Duration::from_millis(2200)).await;
                done.cancel();
            });
            notifier.run(stop).await
        } else if let Some(update) = op.get("update") {
            bot.handle_update(serde_json::from_value(update.clone())?)
                .await
        } else if op["kind"] == "configure" {
            bot.configure().await;
            Ok(())
        } else if op["kind"] == "ride" {
            let now: Time = op["now"].as_str().unwrap().parse()?;
            notifier
                .dispatch_ride_alert(
                    RideAlertPayload {
                        train_id: op["train"].as_str().unwrap_or_default().into(),
                        signal: op["signal"].as_str().unwrap_or_default().into(),
                        reported_at: now,
                        reporter_id: op["reporter"].as_i64().unwrap_or(999),
                        ..Default::default()
                    },
                    now,
                )
                .await
        } else if op["kind"] == "sighting" {
            let now: Time = op["now"].as_str().unwrap().parse()?;
            let mut event: StationSighting = serde_json::from_value(op["event"].clone())?;
            event.user_id = op["reporter"].as_i64().unwrap_or(0);
            notifier.dispatch_station_sighting(event, now).await
        } else if op["kind"] == "poll" {
            let stop = tokio_util::sync::CancellationToken::new();
            let done = stop.clone();
            tokio::spawn(async move {
                tokio::time::sleep(std::time::Duration::from_millis(300)).await;
                done.cancel();
            });
            bot.run(stop).await
        } else {
            Err("unknown operation".into())
        };
        results.push(json!(
            result.err().map(|e| e.to_string()).unwrap_or_default()
        ));
    }
    Ok(
        json!({"results":results,"catalog":{"EN":i18n::Catalog.messages("EN"),"LV":i18n::Catalog.messages("LV")}}),
    )
}
