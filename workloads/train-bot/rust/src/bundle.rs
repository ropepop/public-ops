use chrono::{DateTime, SecondsFormat, Utc};
use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;
use sha2::{Digest, Sha256};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::{
    collections::BTreeMap,
    fs,
    io::{self, Read, Write},
    path::Path,
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const TRANSFORM: &str = "static-v1";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Base {
    service_date: String,
    source_version: String,
    stations: Option<Vec<Station>>,
    trains: Option<Vec<Train>>,
    stops: Option<Vec<Stop>>,
}

// Coordinates retain the JSON numbers emitted by the Go storage adapter: changing
// their spelling (for example 56 to 56.0) would change immutable bundle versions.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Station {
    id: String,
    name: String,
    normalized_key: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    latitude: Option<Box<RawValue>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    longitude: Option<Box<RawValue>>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Train {
    id: String,
    service_date: String,
    from_station: String,
    to_station: String,
    departure_at: String,
    arrival_at: String,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Stop {
    train_instance_id: String,
    station_id: String,
    station_name: String,
    seq: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    arrival_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    departure_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    latitude: Option<Box<RawValue>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    longitude: Option<Box<RawValue>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Pass<'a> {
    train_id: &'a str,
    station_id: &'a str,
    station_name: &'a str,
    seq: i64,
    pass_at: String,
}

#[derive(Serialize)]
struct Graph<'a> {
    data: Vec<Route<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Route<'a> {
    id: &'a str,
    train: &'a str,
    sch_date: &'a str,
    name: String,
    departure: String,
    arrival: String,
    stops: Vec<GraphStop<'a>>,
}

#[derive(Serialize)]
struct GraphStop<'a> {
    id: &'a str,
    title: &'a str,
    coords: [&'a RawValue; 2],
    #[serde(skip_serializing_if = "Option::is_none")]
    departure: Option<String>,
    routes_id: &'a str,
    #[serde(skip_serializing_if = "str::is_empty")]
    gps_id: &'a str,
    i: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Manifest<'a> {
    version: &'a str,
    service_date: &'a str,
    transform_version: &'a str,
    generated_at: &'a str,
    counts: Counts,
    slices: Slices,
    freshness: Freshness<'a>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Counts {
    stations: usize,
    trains: usize,
    stops: usize,
    station_passes: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Slices {
    stations: &'static str,
    trains: &'static str,
    stops: &'static str,
    station_passes: &'static str,
    train_graph: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Freshness<'a> {
    service_date: &'a str,
    generated_at: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Active<'a> {
    version: &'a str,
    service_date: &'a str,
    transform_version: &'a str,
    generated_at: &'a str,
    manifest_path: String,
    freshness: Freshness<'a>,
}

fn utc(value: &str) -> Result<String> {
    Ok(DateTime::parse_from_rfc3339(value)?
        .with_timezone(&Utc)
        .to_rfc3339_opts(SecondsFormat::Secs, true))
}

fn json(value: &impl Serialize, pretty: bool) -> Result<Vec<u8>> {
    let body = if pretty {
        serde_json::to_string_pretty(value)?
    } else {
        serde_json::to_string(value)?
    };
    // encoding/json's public byte contract includes HTML and JS separators.
    Ok(body
        .replace('&', "\\u0026")
        .replace('<', "\\u003c")
        .replace('>', "\\u003e")
        .replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029")
        .into_bytes())
}

fn mkdir(path: &Path) -> Result<()> {
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o755)
        .create(path)?;
    Ok(())
}

fn write_json(path: &Path, body: &[u8]) -> Result<()> {
    let tmp = path.with_file_name(format!(
        "{}.tmp",
        path.file_name()
            .ok_or("missing filename")?
            .to_string_lossy()
    ));
    let mut file = fs::OpenOptions::new()
        .create(true)
        .truncate(true)
        .write(true)
        .mode(0o644)
        .open(&tmp)?;
    file.write_all(body)?;
    file.write_all(b"\n")?;
    drop(file);
    fs::rename(tmp, path)?;
    Ok(())
}

fn publication_lock(root: &Path) -> std::io::Result<std::fs::File> {
    use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
    let path = root.join(".bundle-publication.lock");
    let file = match std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create_new(true)
        .mode(0o644)
        .open(&path)
    {
        Ok(file) => {
            file.set_permissions(std::fs::Permissions::from_mode(0o644))?;
            file
        }
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
            let metadata = std::fs::symlink_metadata(&path)?;
            if !metadata.is_file() || metadata.file_type().is_symlink() {
                return Err(std::io::Error::other("unsafe bundle publication lock"));
            }
            #[cfg(target_os = "linux")]
            const FLAGS: i32 = 0x20800; // O_NOFOLLOW | O_NONBLOCK, installed fcntl headers.
            #[cfg(target_os = "macos")]
            const FLAGS: i32 = 0x104;
            let file = std::fs::OpenOptions::new()
                .read(true)
                .custom_flags(FLAGS)
                .open(&path)?;
            let opened = file.metadata()?;
            if !opened.is_file() || (metadata.dev(), metadata.ino()) != (opened.dev(), opened.ino())
            {
                return Err(std::io::Error::other("bundle publication lock changed"));
            }
            file
        }
        Err(e) => return Err(e),
    };
    file.lock()?;
    let current = std::fs::symlink_metadata(&path)?;
    let opened = file.metadata()?;
    if !current.is_file()
        || current.file_type().is_symlink()
        || (current.dev(), current.ino()) != (opened.dev(), opened.ino())
    {
        return Err(std::io::Error::other("bundle publication lock changed"));
    }
    Ok(file)
}

fn publish(base: Base, dir: &Path, now: &str) -> Result<Vec<u8>> {
    mkdir(dir)?;
    let _publication = publication_lock(dir)?;
    let service_date = base.service_date.trim();
    // This date comes from the schedule owner, never an output path supplied by a feed.
    chrono::NaiveDate::parse_from_str(service_date, "%Y-%m-%d")?;
    let trains = base.trains.as_deref().unwrap_or_default();
    let stops = base.stops.as_deref().unwrap_or_default();
    let mut passes = Vec::with_capacity(stops.len());
    let mut by_train: BTreeMap<&str, Vec<&Stop>> = BTreeMap::new();
    for stop in stops {
        if let Some(time) = stop.departure_at.as_ref().or(stop.arrival_at.as_ref()) {
            passes.push(Pass {
                train_id: stop.train_instance_id.trim(),
                station_id: stop.station_id.trim(),
                station_name: &stop.station_name,
                seq: stop.seq,
                pass_at: utc(time)?,
            });
        }
        by_train
            .entry(stop.train_instance_id.trim())
            .or_default()
            .push(stop);
    }
    passes.sort_by(|a, b| {
        (&a.pass_at, a.station_id, a.train_id).cmp(&(&b.pass_at, b.station_id, b.train_id))
    });
    for stops in by_train.values_mut() {
        stops.sort_by_key(|stop| stop.seq);
    }
    let mut graph = Graph {
        data: Vec::with_capacity(trains.len()),
    };
    for train in trains {
        let id = train.id.trim();
        let mut route_stops = Vec::new();
        for stop in by_train.get(id).into_iter().flatten() {
            if let (Some(lat), Some(lon)) = (&stop.latitude, &stop.longitude) {
                route_stops.push(GraphStop {
                    id: stop.station_id.trim(),
                    title: &stop.station_name,
                    coords: [lat, lon],
                    departure: stop.departure_at.as_deref().map(utc).transpose()?,
                    routes_id: id,
                    gps_id: stop.station_id.trim(),
                    i: stop.seq,
                });
            }
        }
        let prefix = id.trim_end_matches(|ch: char| ch.is_ascii_digit());
        let number = if prefix.len() == id.len() {
            id
        } else {
            &id[prefix.len()..]
        };
        graph.data.push(Route {
            id,
            train: number,
            sch_date: train.service_date.trim(),
            name: format!(
                "{} → {}",
                train.from_station.trim(),
                train.to_station.trim()
            ),
            departure: utc(&train.departure_at)?,
            arrival: utc(&train.arrival_at)?,
            stops: route_stops,
        });
    }
    let slices = BTreeMap::from([
        ("stations.json", json(&base.stations, false)?),
        ("trains.json", json(&trains, false)?),
        ("stops.json", json(&base.stops, false)?),
        ("station-passes.json", json(&passes, false)?),
        ("train-graph.json", json(&graph, false)?),
    ]);
    let mut hash = Sha256::new();
    hash.update(TRANSFORM);
    hash.update([0]);
    hash.update(service_date);
    hash.update([0]);
    hash.update(base.source_version.trim());
    for (name, body) in &slices {
        hash.update([0]);
        hash.update(name);
        hash.update([0]);
        hash.update(body);
    }
    let version = format!(
        "{}-{}",
        service_date,
        &format!("{:x}", hash.finalize())[..12]
    );
    let version_dir = dir.join(&version);
    let mut generated_at = utc(now)?;
    // Re-publishing identical data must retain its immutable first publication time.
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Existing {
        version: String,
        generated_at: String,
    }
    if let Ok(body) = fs::read(version_dir.join("manifest.json"))
        && let Ok(existing) = serde_json::from_slice::<Existing>(&body)
        && existing.version.trim() == version
        && !existing.generated_at.trim().is_empty()
    {
        generated_at = existing.generated_at.trim().into();
    }
    let manifest = Manifest {
        version: &version,
        service_date,
        transform_version: TRANSFORM,
        generated_at: &generated_at,
        counts: Counts {
            stations: base.stations.as_deref().unwrap_or_default().len(),
            trains: trains.len(),
            stops: stops.len(),
            station_passes: passes.len(),
        },
        slices: Slices {
            stations: "stations.json",
            trains: "trains.json",
            stops: "stops.json",
            station_passes: "station-passes.json",
            train_graph: "train-graph.json",
        },
        freshness: Freshness {
            service_date,
            generated_at: &generated_at,
        },
    };
    let manifest_body = json(&manifest, true)?;
    let active = Active {
        version: &version,
        service_date,
        transform_version: TRANSFORM,
        generated_at: &generated_at,
        manifest_path: format!("bundles/{version}/manifest.json"),
        freshness: Freshness {
            service_date,
            generated_at: &generated_at,
        },
    };
    mkdir(&version_dir)?;
    for (name, body) in &slices {
        write_json(&version_dir.join(name), body)?;
    }
    write_json(&version_dir.join("manifest.json"), &manifest_body)?;
    write_json(&dir.join("active.json"), &json(&active, true)?)?;
    let mut entries = fs::read_dir(dir)?.collect::<std::io::Result<Vec<_>>>()?;
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        // file_type does not follow symlinks, matching the existing cleanup owner.
        if entry.file_name() != version.as_str() && entry.file_type()?.is_dir() {
            fs::remove_dir_all(entry.path())?;
        }
    }
    Ok(manifest_body)
}

fn run() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() != 2 {
        return Err(
            "usage: train-bundle OUTPUT_DIR RFC3339_NOW (schedule base JSON on stdin)".into(),
        );
    }
    let mut input = Vec::new();
    io::stdin().read_to_end(&mut input)?;
    let base = serde_json::from_slice(&input)?;
    let body = publish(base, Path::new(&args[0]), &args[1])?;
    io::stdout().write_all(&body)?;
    io::stdout().write_all(b"\n")?;
    Ok(())
}

fn main() {
    if let Err(error) = run() {
        eprintln!("train-bundle: {error}");
        std::process::exit(1);
    }
}
