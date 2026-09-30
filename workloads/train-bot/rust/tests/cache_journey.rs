use serde_json::json;
use train_scrape::{cache::ScheduleCache, schedule::Snapshot, time::Time};

#[test]
fn snapshot_import_search_departure_restart_and_old_cache_repair() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("train-runtime-cache.db");
    let snapshot:Snapshot=serde_json::from_value(json!({"source_version":"fixture-gtfs","trains":[{
        "id":"2026-09-29-train-6230","service_date":"2026-09-29","from_station":"Rīga","to_station":"Rēzekne II",
        "departure_at":"2026-09-29T12:00:00+03:00","arrival_at":"2026-09-29T15:00:00+03:00",
        "stops":[
            {"station_name":"Rīga","seq":1,"departure_at":"2026-09-29T12:00:00+03:00","latitude":56.948649,"longitude":24.120261},
            {"station_name":"Rēzekne II","seq":2,"arrival_at":"2026-09-29T15:00:00+03:00","latitude":56.524077,"longitude":27.353079}
        ]}]})).unwrap();
    let (version, trains, stops) = snapshot.into_domain().unwrap();
    let cache = ScheduleCache::open(&path).unwrap();
    cache.migrate().unwrap();
    cache
        .import("2026-09-29", &version, &trains, &stops)
        .unwrap();
    let stations = cache.stations("2026-09-29").unwrap();
    let station = stations.iter().find(|s| s.name == "Rīga").unwrap();
    assert_eq!(station.id, "riga");
    let from: Time = "2026-09-29T08:00:00Z".parse().unwrap();
    let until: Time = "2026-09-29T13:00:00Z".parse().unwrap();
    let departures = cache
        .station_window("2026-09-29", &station.id, from, until)
        .unwrap();
    assert_eq!(departures.len(), 1);
    assert_eq!(departures[0].train.id, "2026-09-29-train-6230");
    assert_eq!(departures[0].pass_at.to_string(), "2026-09-29T09:00:00Z");
    assert_eq!(
        cache
            .terminal_destinations("2026-09-29", &station.id)
            .unwrap()[0]
            .id,
        "rezekne-ii"
    );
    let previous = serde_json::to_value(cache.trains("2026-09-29").unwrap()).unwrap();
    // A failing replacement retains the committed train transaction.
    let duplicate = vec![trains[0].clone(), trains[0].clone()];
    assert!(
        cache
            .import("2026-09-29", "broken", &duplicate, &stops)
            .is_err()
    );
    assert_eq!(
        serde_json::to_value(cache.trains("2026-09-29").unwrap()).unwrap(),
        previous
    );
    drop(cache);
    // Recreate the legacy cache's diacritic/underscore IDs on imported rows.
    let connection = rusqlite::Connection::open(&path).unwrap();
    connection.execute_batch("PRAGMA foreign_keys=OFF; UPDATE stations SET id='rīga',normalized_key='rīga' WHERE id='riga'; UPDATE train_stops SET station_id='rīga' WHERE station_id='riga'; UPDATE stations SET id='rēzekne_ii',normalized_key='rēzekne ii' WHERE id='rezekne-ii'; UPDATE train_stops SET station_id='rēzekne_ii' WHERE station_id='rezekne-ii';").unwrap();
    drop(connection);
    let cache = ScheduleCache::open(&path).unwrap();
    cache.migrate().unwrap();
    let restored = cache.stations("2026-09-29").unwrap();
    assert!(restored.iter().any(|s| s.id == "riga" && s.name == "Rīga"));
    assert_eq!(
        serde_json::to_value(
            cache
                .station_window("2026-09-29", "riga", from, until)
                .unwrap()
        )
        .unwrap(),
        serde_json::to_value(departures).unwrap()
    );
    assert_eq!(
        cache.stops(&trains[0].id).unwrap()[1].station_id,
        "rezekne-ii"
    );
    assert_eq!(cache.delete_date("2026-09-29").unwrap(), (1, 2));
    assert!(cache.trains("2026-09-29").unwrap().is_empty());
}
