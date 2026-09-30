use std::{path::Path, sync::Arc};
use train_scrape::{
    Result,
    app::App,
    bundles::Store,
    cache::ScheduleCache,
    config::Config,
    reports::Reports,
    ride::Rides,
    schedule::Schedule,
    spacetime::Database,
    state::State,
    time::Time,
    web::{assets::Assets, pages::Page},
};
#[tokio::main]
async fn main() -> Result<()> {
    let cfg = Config::load()?;
    let a: Vec<_> = std::env::args().skip(1).collect();
    let cache = Arc::new(ScheduleCache::open(Path::new(&a[0]))?);
    let db = Arc::new(Database::new(&cfg)?);
    let state = Arc::new(State {
        db: db.clone(),
        zone: cfg.timezone.parse()?,
    });
    let now: Time = a[1].parse::<Time>()?.with_timezone(&state.zone).into();
    let schedules = Arc::new(Schedule::new(&cfg, cache.clone(), db));
    schedules.load_for_access(now).await?;
    let reports = Reports {
        state: state.clone(),
        cache,
        cooldown: chrono::Duration::minutes(cfg.cooldown_min),
    };
    let app = App {
        state: state.clone(),
        schedules,
        rides: Arc::new(Rides::new(state)),
        reports,
        station_checkin_enabled: cfg.feature_station_checkin,
    };
    if a[2] == "routes" {
        println!(
            "{}",
            telegramweb::signing::go_serialize(&app.route_checkin_routes(now)?)?
        );
        return Ok(());
    }
    if a[2] == "base" {
        println!("{}", telegramweb::signing::go_json(&app.bundle_base(now)?)?);
        return Ok(());
    }
    let assets = Assets::new()?;
    let bundles = Store::new(&cfg.train_web_bundle_dir);
    let mode = match a[2].as_str() {
        "/" | "/map" => "public-network-map",
        "/app" => "mini-app",
        "/stations" => "public-stations",
        "/incidents" | "/events" => "public-incidents",
        "/feed" | "/departures" => "public-dashboard",
        v => return Err(format!("unknown path {v}").into()),
    };
    let page = Page {
        cfg: &cfg,
        app: &app,
        assets: &assets,
        bundles: &bundles,
    };
    let reply = page.render("", mode, "", now, "test-nonce")?;
    use std::io::Write;
    std::io::stdout().write_all(&axum::body::to_bytes(reply.into_body(), usize::MAX).await?)?;
    Ok(())
}
