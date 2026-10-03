use serde_json::json;
use train_scrape::{Result, cache::ScheduleCache, schedule::load_snapshot, time::Time};
fn main() -> Result<()> {
    let a: Vec<_> = std::env::args().skip(1).collect();
    let cache = ScheduleCache::open(std::path::Path::new(&a[0]))?;
    cache.migrate()?;
    if a[1] != "-" {
        let (source, trains, stops) = load_snapshot(std::path::Path::new(&a[1]), &a[2])?;
        cache.import(&a[2], &source, &trains, &stops)?;
    }
    let trains = cache.trains(&a[2])?;
    let stations = cache.stations(&a[2])?;
    let mut stop_map = serde_json::Map::new();
    let mut station_map = serde_json::Map::new();
    let start: Time = format!("{}T00:00:00Z", a[2]).parse()?;
    let end = start + chrono::Duration::hours(48);
    for train in &trains {
        stop_map.insert(
            train.id.clone(),
            serde_json::to_value(cache.stops(&train.id)?)?,
        );
    }
    for station in &stations {
        station_map.insert(station.id.clone(),json!({"departures":cache.station_window(&a[2],&station.id,start,end)?,"destinations":cache.destinations(&a[2],&station.id)?,"terminals":cache.terminal_destinations(&a[2],&station.id)?}));
    }
    println!(
        "{}",
        json!({"trains":trains,"stations":stations,"stops":stop_map,"stationViews":station_map})
    );
    Ok(())
}
