//! Active public runtime jobs. Each loop retains its existing effect order.
use crate::{
    Result, bundle, catalog::Manager, config::Config, live, live_fetch, spacetime::Database,
    time::Time, web::server::read_live_active,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{sync::Arc, time::Duration};
use tokio_util::sync::CancellationToken;
async fn wait(stop: &CancellationToken, delay: Duration) -> bool {
    tokio::select! {biased;_=stop.cancelled()=>false,_=tokio::time::sleep(delay)=>true}
}
pub async fn catalog(
    cfg: Arc<Config>,
    manager: Arc<Manager>,
    db: Arc<Database>,
    mut retry: bool,
    stop: CancellationToken,
) -> Result<()> {
    let normal = manager.refresh_after();
    let short = Duration::from_secs(15);
    while wait(&stop, if retry { short } else { normal }).await {
        let catalog = if retry {
            manager.snapshot().catalog
        } else {
            match manager.refresh(&stop, false).await {
                Ok(catalog) => Some(catalog),
                Err(error) => {
                    eprintln!("catalog refresh failed: {error}");
                    None
                }
            }
        };
        if let Some(catalog) = catalog {
            retry = match bundle::publish(&cfg.satiksme_web_bundle_dir, &catalog, Some(&db)).await {
                Ok(_) => false,
                Err(error) => {
                    eprintln!("bundle publish failed: {error}");
                    true
                }
            };
        }
    }
    Ok(())
}
pub async fn cleanup(cfg: Arc<Config>, db: Arc<Database>, stop: CancellationToken) -> Result<()> {
    let interval = Duration::from_secs(if cfg.cleanup_interval_minutes <= 0 {
        600
    } else {
        cfg.cleanup_interval_minutes as u64 * 60
    });
    let retention = chrono::Duration::hours(if cfg.data_retention_hours <= 0 {
        24
    } else {
        cfg.data_retention_hours
    });
    let mut ticks = tokio::time::interval_at(tokio::time::Instant::now() + interval, interval);
    ticks.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        tokio::select! {biased;_=stop.cancelled()=>return Ok(()),_=ticks.tick()=>{let _=db.cleanup_expired(Time::now()-retention).await;}}
    }
}
pub async fn viewer_cleanup(db: Arc<Database>, stop: CancellationToken) -> Result<()> {
    let period = Duration::from_secs(300);
    let mut ticks = tokio::time::interval_at(tokio::time::Instant::now() + period, period);
    ticks.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        tokio::select! {biased;_=stop.cancelled()=>return Ok(()),_=ticks.tick()=>{if let Err(error)=db.cleanup_live_viewers(Time::now()-chrono::Duration::hours(1)).await{eprintln!("cleanup live transport viewers: {error}");}}}
    }
}
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct LiveState {
    feed: String,
    version: String,
    path: String,
    hash: String,
    published_at: Time,
    last_success_at: Time,
    last_attempt_at: Time,
    status: String,
    consecutive_failures: i64,
    vehicle_count: i64,
}
impl LiveState {
    fn material(&self) -> Value {
        let mut value = serde_json::to_value(self).unwrap();
        value.as_object_mut().unwrap().remove("lastSuccessAt");
        value.as_object_mut().unwrap().remove("lastAttemptAt");
        value
    }
}
async fn persist(db: &Database, state: &LiveState, stored: &mut Option<Value>) -> Result<()> {
    let material = state.material();
    if stored.as_ref() != Some(&material) {
        db.upsert_live_state(serde_json::to_value(state)?).await?;
        *stored = Some(material);
    }
    Ok(())
}
pub async fn transport(
    cfg: Arc<Config>,
    catalog: Arc<Manager>,
    db: Arc<Database>,
    client: reqwest::Client,
    stop: CancellationToken,
) -> Result<()> {
    let dir = &cfg.satiksme_web_live_snapshot_dir;
    if dir.trim().is_empty() {
        return Ok(());
    }
    let base = Duration::from_secs(if cfg.satiksme_live_transport_poll_base_sec <= 0 {
        5
    } else {
        cfg.satiksme_live_transport_poll_base_sec as u64
    });
    let max = Duration::from_secs(cfg.satiksme_live_transport_poll_max_unchanged_sec.max(0) as u64)
        .max(base);
    let viewer_window = chrono::Duration::seconds(if cfg.satiksme_live_viewer_window_sec <= 0 {
        45
    } else {
        cfg.satiksme_live_viewer_window_sec
    });
    let mut state = LiveState {
        feed: "transport".into(),
        ..Default::default()
    };
    match read_live_active(dir) {
        Ok(Some(active)) => {
            state.version = active["version"].as_str().unwrap_or_default().into();
            state.path = active["path"].as_str().unwrap_or_default().into();
            state.hash = active["hash"].as_str().unwrap_or_default().into();
            state.vehicle_count = active["vehicleCount"].as_i64().unwrap_or_default();
            state.published_at = serde_json::from_value(active["publishedAt"].clone())?;
        }
        Err(error) => eprintln!("read live transport active snapshot: {error}"),
        _ => {}
    }
    let mut stored = None;
    let mut had_viewers = false;
    let mut next_poll = base;
    let mut delay = Duration::ZERO;
    while wait(&stop, delay).await {
        let now = Time::now();
        let viewers = match db.count_live_viewers(now - viewer_window).await {
            Ok(count) => count,
            Err(error) => {
                eprintln!("count live transport viewers: {error}");
                delay = Duration::from_secs(
                    ((state.consecutive_failures + 1) * 10).clamp(0, 20) as u64
                );
                continue;
            }
        };
        if viewers > 0 && !had_viewers {
            next_poll = base;
        }
        had_viewers = viewers > 0;
        // File snapshots stay warm for anonymous viewers; heartbeat activity only resets the polling delay.
        state.last_attempt_at = now;
        state.status = "idle".into();
        let snapshot = catalog.snapshot();
        let result:Result<Value>=async {if snapshot.catalog.is_none(){return Err("catalog unavailable".into());}let vehicles=tokio::select!{biased;_=stop.cancelled()=>return Err("context canceled".into()),result=live_fetch::fetch(&client,&cfg.live_vehicles_source_url,&snapshot.value,now)=>result?};
            live::publish(dir,2,vehicles,now.0).map_err(|e|e.to_string().into())
        }.await;
        let result: Value = match result {
            Ok(value) => value,
            Err(error) => {
                eprintln!("live transport snapshot: {error}");
                state.consecutive_failures += 1;
                state.status = "error".into();
                if let Err(error) = persist(&db, &state, &mut stored).await {
                    eprintln!("update live transport error state: {error}");
                }
                delay = Duration::from_secs((state.consecutive_failures * 10).min(20) as u64);
                continue;
            }
        };
        let recovered = state.consecutive_failures > 0;
        state.consecutive_failures = 0;
        state.last_success_at = now;
        state.status = "live".into();
        if !result.is_null() {
            state.version = result["Version"].as_str().unwrap_or_default().into();
            state.path = result["Path"].as_str().unwrap_or_default().into();
            state.hash = result["Hash"].as_str().unwrap_or_default().into();
            state.vehicle_count = result["VehicleCount"].as_i64().unwrap_or_default();
            let published: Time = serde_json::from_value(result["PublishedAt"].clone())?;
            if state.published_at.is_zero() || published > state.published_at {
                state.published_at = published;
            }
        }
        if let Err(error) = persist(&db, &state, &mut stored).await {
            eprintln!("update live transport state: {error}");
            delay = Duration::from_secs(10);
            continue;
        }
        next_poll = if recovered || result["Changed"].as_bool().unwrap_or(false) {
            base
        } else {
            next_poll.max(base).saturating_mul(2).min(max)
        };
        delay = next_poll;
    }
    Ok(())
}
