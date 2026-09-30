use chrono::Duration;
use serde_json::json;
use std::{path::Path, sync::Arc};
use train_scrape::{
    Result, cache::ScheduleCache, config::Config, reports::Reports, spacetime::Database,
    state::State, time::Time,
};
#[tokio::main]
async fn main() {
    if let Err(error) = run().await {
        println!("{}", json!({"error":error.to_string()}));
        std::process::exit(1);
    }
}
async fn run() -> Result<()> {
    let cfg = Config::load()?;
    let db = Arc::new(Database::new(&cfg)?);
    let state = Arc::new(State {
        db,
        zone: chrono_tz::Europe::Riga,
    });
    let args: Vec<_> = std::env::args().skip(1).collect();
    let cache = Arc::new(ScheduleCache::open(Path::new(&args[1]))?);
    let now: Time = args[2].parse::<Time>()?.with_timezone(&state.zone).into();
    let r = Reports {
        state: state.clone(),
        cache,
        cooldown: Duration::minutes(10),
    };
    let result = match args[0].as_str() {
        "settings" => json!(state.settings(77).await?),
        "set-alerts" => {
            state.set_alerts(77, false).await?;
            json!(null)
        }
        "checkin" => {
            state
                .check_in(
                    77,
                    " train-1 ",
                    Some(" riga "),
                    now,
                    now + Duration::hours(1),
                )
                .await?;
            json!(null)
        }
        "active-checkin" => json!(state.active_check_in(77, now).await?),
        "mute" => {
            state
                .set_mute(77, "train-1", now + Duration::hours(1))
                .await?;
            json!(null)
        }
        "favorite" => {
            state.put_favorite(77, "riga", "ogre").await?;
            json!(null)
        }
        "favorites" => json!(state.favorites(77).await?),
        "route" => json!(state.route_check_in(77, now).await?),
        "routes" => json!(state.route_check_ins(now).await?),
        "active-users" => json!(state.active_check_in_users("train-1", now).await?),
        "status" => json!(r.status("train-1", now).await?),
        "timeline" => json!(r.timeline("train-1", 100).await?),
        "sightings" => json!(
            state
                .sightings(now - Duration::hours(1), "", "", 100)
                .await?
        ),
        "locations" => json!(state.locations(now - Duration::hours(1), 100).await?),
        "incidents" => json!(r.incidents(now, 77, 100).await?),
        "detail" => json!(r.detail(&args[3], now, 77).await?),
        "vote" => json!(r.vote(&args[3], 77, "ONGOING", now).await?),
        "comment" => json!(r.comment(&args[3], 77, " <test & message> ", now).await?),
        "report" => json!(
            r.submit_report(77, "train-1", "INSPECTION_STARTED", now)
                .await?
        ),
        "sighting" => json!(
            r.submit_sighting(77, "riga", Some("ogre"), None, now)
                .await?
        ),
        "area" => json!(
            r.submit_area_report(77, 56.941234, 24.100567, 90, "A place", now)
                .await?
        ),
        _ => return Err("unknown mode".into()),
    };
    println!("{}", json!({"result":result}));
    Ok(())
}
