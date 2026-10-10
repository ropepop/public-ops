use chrono::{DateTime, Datelike, Duration, NaiveDate, TimeZone, Utc};
use chrono_tz::Tz;
use serde::Serialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    env,
    error::Error,
    fs,
    io::{Cursor, Read, Write},
    os::unix::fs::PermissionsExt,
    path::{Component, Path, PathBuf},
    process,
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

#[derive(Clone, Serialize)]
struct Stop {
    station_name: String,
    seq: i64,
    arrival_at: String,
    departure_at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    latitude: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    longitude: Option<f64>,
}

#[derive(Serialize)]
struct Train {
    id: String,
    service_date: String,
    from_station: String,
    to_station: String,
    departure_at: String,
    arrival_at: String,
    stops: Vec<Stop>,
}

#[derive(Serialize)]
struct Snapshot {
    source_version: String,
    trains: Vec<Train>,
}

#[derive(Serialize)]
#[serde(rename_all = "PascalCase")]
struct Stats {
    providers_tried: usize,
    providers_succeeded: usize,
    trains_merged: usize,
    trains_dropped: usize,
    conflicts_resolved: usize,
    stops_filled_from_b: usize,
}

struct Table {
    columns: BTreeMap<String, usize>,
    rows: Vec<csv::StringRecord>,
}

impl Table {
    fn value<'a>(&self, row: &'a csv::StringRecord, column: &str) -> &'a str {
        self.columns
            .get(column)
            .and_then(|&i| row.get(i))
            .unwrap_or("")
            .trim()
    }
}

fn read_table(
    archive: &mut zip::ZipArchive<Cursor<&[u8]>>,
    files: &BTreeMap<String, usize>,
    name: &str,
) -> Result<Table> {
    let index = files
        .get(name)
        .ok_or_else(|| format!("missing file {name}"))?;
    let mut body = String::new();
    archive.by_index(*index)?.read_to_string(&mut body)?;
    // Go's CSV reader rejects malformed quoting and normalizes embedded CRLF.
    let body = body.replace("\r\n", "\n");
    let mut state = 0;
    for byte in body.bytes() {
        state = match (state, byte) {
            (0, b'"') => 2,
            (0 | 1, b',' | b'\n') => 0,
            (1, b'"') => return Err(format!("invalid CSV quote in {name}").into()),
            (0 | 1, _) => 1,
            (2, b'"') => 3,
            (2, _) => 2,
            (3, b'"') => 2,
            (3, b',' | b'\n') => 0,
            (3, _) => return Err(format!("invalid CSV quote in {name}").into()),
            _ => unreachable!(),
        };
    }
    if state == 2 {
        return Err(format!("unterminated CSV quote in {name}").into());
    }
    let mut reader = csv::ReaderBuilder::new()
        .has_headers(false)
        .flexible(true)
        .from_reader(body.as_bytes());
    let mut records = reader.records();
    let columns = match records.next() {
        Some(header) => header?
            .iter()
            .enumerate()
            .map(|(index, name)| (name.trim().to_lowercase(), index))
            .collect(),
        None => BTreeMap::new(),
    };
    Ok(Table {
        columns,
        rows: records.collect::<std::result::Result<Vec<_>, _>>()?,
    })
}

fn gtfs_time(raw: &str, date: NaiveDate, zone: Tz) -> Option<DateTime<Tz>> {
    let parts: Vec<_> = raw.trim().split(':').collect();
    if parts.len() < 2 {
        return None;
    }
    let hour: i64 = parts[0].parse().ok()?;
    let minute: i64 = parts[1].parse().ok()?;
    let second: i64 = parts.get(2).and_then(|s| s.parse().ok()).unwrap_or(0);
    // GTFS counts elapsed time from service-day noon minus twelve hours, including >24h trips.
    let origin = zone
        .from_local_datetime(&date.and_hms_opt(12, 0, 0)?)
        .earliest()?
        .checked_sub_signed(Duration::hours(12))?;
    let seconds = hour
        .checked_mul(3600)?
        .checked_add(minute.checked_mul(60)?)?
        .checked_add(second)?;
    origin.checked_add_signed(Duration::try_seconds(seconds)?)
}

fn timestamp(at: DateTime<Tz>) -> String {
    at.to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

fn decode(bytes: &[u8], date: NaiveDate, zone: Tz) -> Result<(Snapshot, Stats)> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes))?;
    let mut files = BTreeMap::new();
    for index in 0..archive.len() {
        files.insert(archive.by_index(index)?.name().trim().to_lowercase(), index);
    }
    let calendar = read_table(&mut archive, &files, "calendar.txt")?;
    let exceptions = read_table(&mut archive, &files, "calendar_dates.txt")?;
    let trips = read_table(&mut archive, &files, "trips.txt")?;
    let times = read_table(&mut archive, &files, "stop_times.txt")?;
    let stops = read_table(&mut archive, &files, "stops.txt")?;
    for (name, table) in [
        ("calendar.txt", &calendar),
        ("trips.txt", &trips),
        ("stop_times.txt", &times),
        ("stops.txt", &stops),
    ] {
        if table.columns.is_empty() {
            return Err(format!("{name} is empty").into());
        }
    }
    let day = date.format("%Y%m%d").to_string();
    let weekday = [
        "monday",
        "tuesday",
        "wednesday",
        "thursday",
        "friday",
        "saturday",
        "sunday",
    ][date.weekday().num_days_from_monday() as usize];
    let mut active = BTreeSet::new();
    for row in &calendar.rows {
        let id = calendar.value(row, "service_id");
        let start = calendar.value(row, "start_date");
        let end = calendar.value(row, "end_date");
        if !id.is_empty()
            && !start.is_empty()
            && !end.is_empty()
            && start <= day.as_str()
            && day.as_str() <= end
            && calendar.value(row, weekday) == "1"
        {
            active.insert(id);
        }
    }
    for row in &exceptions.rows {
        if exceptions.value(row, "date") == day {
            let id = exceptions.value(row, "service_id");
            match exceptions.value(row, "exception_type") {
                "1" => {
                    active.insert(id);
                }
                "2" => {
                    active.remove(id);
                }
                _ => {}
            }
        }
    }
    let mut details = BTreeMap::new();
    for row in &stops.rows {
        let id = stops.value(row, "stop_id");
        let name = stops.value(row, "stop_name");
        if !id.is_empty() && !name.is_empty() {
            details.insert(
                id,
                (
                    name,
                    stops.value(row, "stop_lat").parse::<f64>().ok(),
                    stops.value(row, "stop_lon").parse::<f64>().ok(),
                ),
            );
        }
    }
    let mut active_trips = BTreeSet::new();
    for row in &trips.rows {
        let id = trips.value(row, "trip_id");
        if !id.is_empty() && active.contains(trips.value(row, "service_id")) {
            active_trips.insert(id);
        }
    }
    let mut stop_times = BTreeMap::<&str, Vec<_>>::new();
    for row in &times.rows {
        let trip = times.value(row, "trip_id");
        let station = times.value(row, "stop_id");
        if !active_trips.contains(trip) || station.is_empty() {
            continue;
        }
        let Ok(seq) = times.value(row, "stop_sequence").parse::<i64>() else {
            continue;
        };
        let Some(arrival) = gtfs_time(times.value(row, "arrival_time"), date, zone) else {
            continue;
        };
        let Some(departure) = gtfs_time(times.value(row, "departure_time"), date, zone) else {
            continue;
        };
        stop_times
            .entry(trip)
            .or_default()
            .push((seq, station, arrival, departure));
    }
    let service_date = date.format("%Y-%m-%d").to_string();
    let mut merged = BTreeMap::<String, Train>::new();
    let mut conflicts = 0;
    let mut raw_trains = 0;
    for (trip, mut times) in stop_times {
        if times.len() < 2 {
            continue;
        }
        times.sort_by_key(|stop| stop.0);
        let first = times.first().unwrap();
        let last = times.last().unwrap();
        let (Some(from), Some(to)) = (details.get(first.1), details.get(last.1)) else {
            continue;
        };
        let departure_at = timestamp(first.3);
        let arrival_at = timestamp(last.2);
        let mut itinerary = BTreeMap::new();
        let mut sequences = BTreeSet::new();
        let slug = trip
            .to_lowercase()
            .replace('-', " ")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join("-");
        let id = format!(
            "{service_date}-train-{}",
            if slug.is_empty() { "x" } else { &slug }
        );
        for (seq, station, arrival, departure) in &times {
            let Some((name, latitude, longitude)) = details.get(station) else {
                continue;
            };
            if !sequences.insert(*seq) {
                return Err(format!("train {id} has duplicate stop sequence {seq}").into());
            }
            if latitude.is_some_and(|v| !v.is_finite()) || longitude.is_some_and(|v| !v.is_finite())
            {
                return Err("unsupported non-finite coordinate".into());
            }
            insert_stop(
                &mut itinerary,
                Stop {
                    station_name: name.to_string(),
                    seq: *seq,
                    arrival_at: timestamp(*arrival),
                    departure_at: timestamp(*departure),
                    latitude: *latitude,
                    longitude: *longitude,
                },
            );
        }
        let key = format!("{service_date}|{}", trip.to_lowercase());
        let train = Train {
            id,
            service_date: service_date.clone(),
            from_station: from.0.to_string(),
            to_station: to.0.to_string(),
            departure_at,
            arrival_at,
            stops: itinerary.into_values().collect(),
        };
        raw_trains += 1;
        if let Some(old) = merged.get_mut(&key) {
            if old.departure_at != train.departure_at || old.arrival_at != train.arrival_at {
                conflicts += 1;
            }
            let old_stops = std::mem::take(&mut old.stops);
            *old = train;
            let mut stops: BTreeMap<_, _> = old_stops
                .into_iter()
                .map(|stop| (stop_key(&stop), stop))
                .collect();
            for stop in old.stops.drain(..) {
                insert_stop(&mut stops, stop);
            }
            old.stops = stops.into_values().collect();
        } else {
            merged.insert(key, train);
        }
    }
    if raw_trains == 0 {
        return Err("decode vivi_gtfs gtfs: no trains".into());
    }
    let stats = Stats {
        providers_tried: 1,
        providers_succeeded: 1,
        trains_merged: merged.len(),
        trains_dropped: 0,
        conflicts_resolved: conflicts,
        stops_filled_from_b: 0,
    };
    Ok((
        Snapshot {
            source_version: format!("agg-{service_date}-vivi_gtfs"),
            trains: merged.into_values().collect(),
        },
        stats,
    ))
}

fn stop_key(stop: &Stop) -> String {
    if stop.seq > 0 {
        format!(
            "{:04}:{}",
            stop.seq,
            stop.station_name.trim().to_lowercase()
        )
    } else {
        stop.station_name.trim().to_lowercase()
    }
}

fn insert_stop(stops: &mut BTreeMap<String, Stop>, stop: Stop) {
    stops
        .entry(stop_key(&stop))
        .and_modify(|old| {
            old.latitude = old.latitude.or(stop.latitude);
            old.longitude = old.longitude.or(stop.longitude);
            if old.seq == 0 && stop.seq > 0 {
                old.seq = stop.seq;
            }
        })
        .or_insert(stop);
}

fn env_or(key: &str, fallback: &str) -> String {
    env::var(key)
        .ok()
        .filter(|v| !v.trim().is_empty())
        .unwrap_or_else(|| fallback.into())
}

fn clean_path(path: &Path) -> PathBuf {
    let mut result = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir
                if matches!(result.components().next_back(), Some(Component::Normal(_))) =>
            {
                result.pop();
            }
            Component::ParentDir if result == Path::new("/") => {}
            _ => result.push(part.as_os_str()),
        }
    }
    result
}

fn main() {
    if let Err(error) = run() {
        eprintln!("scrape run failed: {error}");
        process::exit(1);
    }
}

fn run() -> Result<()> {
    let mut options = BTreeMap::from([
        ("date", String::new()),
        ("out-dir", env_or("SCRAPER_OUTPUT_DIR", "./data/schedules")),
        (
            "min-trains",
            env_or("SCRAPER_MIN_TRAINS", "1")
                .trim()
                .parse::<i64>()
                .unwrap_or(1)
                .to_string(),
        ),
        ("timeout-sec", "20".into()),
        (
            "vivi-gtfs-url",
            env_or(
                "SCRAPER_VIVI_GTFS_URL",
                "https://www.vivi.lv/uploads/GTFS.zip",
            ),
        ),
    ]);
    let mut snapshot_stdout = false;
    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--" || !arg.starts_with('-') {
            break;
        }
        let key = arg.strip_prefix("--").unwrap_or_else(|| &arg[1..]);
        if key == "h" || key == "help" {
            println!(
                "Usage: train-scrape [-date YYYY-MM-DD] [-out-dir PATH] [-min-trains N] [-timeout-sec N] [-vivi-gtfs-url URL]\nImport the official ViVi GTFS feed; TZ defaults to Europe/Riga."
            );
            return Ok(());
        }
        if key == "snapshot-stdout" {
            snapshot_stdout = true;
            continue;
        }
        let (key, value) = key
            .split_once('=')
            .map_or((key, None), |(k, v)| (k, Some(v.to_string())));
        let Some(slot) = options.get_mut(key) else {
            eprintln!("flag provided but not defined: -{key}");
            process::exit(2);
        };
        *slot = value.or_else(|| args.next()).unwrap_or_else(|| {
            eprintln!("flag needs an argument: -{key}");
            process::exit(2);
        });
    }
    let integer = |key: &str| {
        options[key].parse::<i64>().unwrap_or_else(|_| {
            eprintln!("invalid value for -{key}");
            process::exit(2);
        })
    };
    let min_trains = integer("min-trains").max(1) as usize;
    let timeout = integer("timeout-sec");
    let zone: Tz = env_or("TZ", "Europe/Riga").parse()?;
    let date = if options["date"].trim().is_empty() {
        Utc::now().with_timezone(&zone).date_naive()
    } else {
        let raw = options["date"].trim();
        let parsed = NaiveDate::parse_from_str(raw, "%Y-%m-%d")?;
        if parsed.to_string() != raw {
            return Err("invalid date: expected YYYY-MM-DD".into());
        }
        parsed
    };
    let url = options["vivi-gtfs-url"].trim();
    if url.is_empty() {
        return Err("SCRAPER_VIVI_GTFS_URL is required".into());
    }
    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(if timeout <= 0 {
            20
        } else {
            timeout as u64
        }))
        .user_agent(env_or(
            "SCRAPER_USER_AGENT",
            "telegram-train-bot-scraper/1.0",
        ))
        .build()?;
    let response = client.get(url).send()?;
    if !response.status().is_success() {
        return Err(format!("provider vivi_gtfs status {}", response.status().as_u16()).into());
    }
    let (snapshot, stats) = decode(&response.bytes()?, date, zone)?;
    if stats.trains_merged < min_trains {
        return Err(format!(
            "merged {} trains below minimum {min_trains}",
            stats.trains_merged
        )
        .into());
    }
    let mut output_path = String::new();
    if !options["out-dir"].trim().is_empty() {
        let directory = Path::new(&options["out-dir"]);
        fs::create_dir_all(directory)?;
        let path = clean_path(&directory.join(format!("{date}.json")));
        let temporary = path.with_extension("json.tmp");
        let mut body = serde_json::to_string_pretty(&snapshot)?;
        // Go encoding/json escapes these characters in persisted snapshots.
        body = body
            .replace('&', "\\u0026")
            .replace('<', "\\u003c")
            .replace('>', "\\u003e")
            .replace('\u{2028}', "\\u2028")
            .replace('\u{2029}', "\\u2029");
        body.push('\n');
        let result = (|| -> Result<()> {
            fs::write(&temporary, body)?;
            fs::set_permissions(&temporary, fs::Permissions::from_mode(0o644))?;
            fs::rename(&temporary, &path)?;
            Ok(())
        })();
        if result.is_err() {
            let _ = fs::remove_file(&temporary);
        }
        result?;
        output_path = path.to_string_lossy().into_owned();
    }
    let mut output = serde_json::json!({"service_date": date.to_string(), "output_path": output_path, "stats": stats});
    if snapshot_stdout {
        output["snapshot"] = serde_json::to_value(snapshot)?;
    }
    writeln!(
        std::io::stdout(),
        "{}",
        serde_json::to_string_pretty(&output)?
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gtfs_service_clock_crosses_both_riga_clock_changes() {
        for (date, time, expected) in [
            ("2026-10-10", "10:00:00", "2026-10-10T10:00:00+03:00"),
            ("2026-03-29", "10:00:00", "2026-03-29T10:00:00+03:00"),
            ("2026-10-25", "10:00:00", "2026-10-25T10:00:00+02:00"),
            ("2026-03-28", "28:00:00", "2026-03-29T05:00:00+03:00"),
            ("2026-10-24", "28:00:00", "2026-10-25T03:00:00+02:00"),
            ("2026-03-29", "25:00:00", "2026-03-30T01:00:00+03:00"),
            ("2026-10-25", "25:00:00", "2026-10-26T01:00:00+02:00"),
        ] {
            assert_eq!(
                timestamp(gtfs_time(time, date.parse().unwrap(), chrono_tz::Europe::Riga).unwrap()),
                expected,
                "service {date} at {time}"
            );
        }
    }
}
