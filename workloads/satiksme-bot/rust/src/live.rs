//! Live feed identity, privacy, incident matching and atomic snapshot ownership.
//! Both the retained CLI and the native server use these owners.
use anyhow::{Context, Result, bail, ensure};
use chrono::{DateTime, FixedOffset, Timelike, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, HashSet},
    fs,
    io::{self, Read, Write},
    os::unix::fs::OpenOptionsExt,
    path::Path,
};

const ZERO_TIME: &str = "0001-01-01T00:00:00Z";
fn zero_time() -> String {
    ZERO_TIME.into()
}
fn zero(n: &i64) -> bool {
    *n == 0
}
fn no(b: &bool) -> bool {
    !*b
}
fn trim(s: &str) -> &str {
    s.trim_matches(|c: char| c.is_whitespace() && !matches!(c, '\u{001c}'..='\u{001f}'))
}
fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}
fn integer(v: &Value, k: &str) -> i64 {
    v[k].as_i64().unwrap_or(0)
}
fn normalize_direction(s: &str) -> String {
    trim(&s.replace('>', "-")).to_owned()
}
fn alias(s: &str) -> &str {
    let s = trim(s);
    let n = s.trim_start_matches('0');
    if n.is_empty() && !s.is_empty() {
        "0"
    } else {
        n
    }
}
fn alias_equal(a: &str, b: &str) -> bool {
    !trim(a).is_empty() && !trim(b).is_empty() && alias(a) == alias(b)
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Vehicle {
    pub(crate) id: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub(crate) vehicle_code: String,
    pub(crate) mode: String,
    pub(crate) route_label: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub(crate) direction: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub(crate) destination: String,
    pub(crate) latitude: f64,
    pub(crate) longitude: f64,
    #[serde(default = "zero_time")]
    pub(crate) updated_at: String,
    #[serde(skip_serializing_if = "zero")]
    pub(crate) heading: i64,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub(crate) stop_id: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub(crate) stop_name: String,
    #[serde(skip_serializing_if = "zero")]
    pub(crate) arrival_seconds: i64,
    #[serde(skip_serializing_if = "no")]
    pub(crate) low_floor: bool,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub(crate) live_row_id: String,
    #[serde(skip_serializing_if = "zero")]
    pub(crate) sighting_count: i64,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) incidents: Vec<Value>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Input {
    operation: String,
    #[serde(default)]
    raw: String,
    #[serde(default)]
    catalog: Value,
    #[serde(default = "zero_time")]
    now: String,
    #[serde(default)]
    vehicles: Option<Vec<Vehicle>>,
    #[serde(default)]
    sightings: Option<Vec<Value>>,
    #[serde(default)]
    incidents: Option<Vec<Value>>,
    #[serde(default)]
    directory: String,
    #[serde(default)]
    max_files: i64,
    #[serde(default)]
    index: usize,
}
fn timestamp(raw: &str) -> Result<DateTime<FixedOffset>> {
    if raw.is_empty() || raw == ZERO_TIME {
        Ok(Utc::now().fixed_offset())
    } else {
        DateTime::parse_from_rfc3339(raw).context("invalid live timestamp")
    }
}
fn instant(raw: &str) -> DateTime<FixedOffset> {
    DateTime::parse_from_rfc3339(raw)
        .unwrap_or_else(|_| DateTime::parse_from_rfc3339(ZERO_TIME).unwrap())
}
fn time_json(now: DateTime<FixedOffset>) -> String {
    now.to_rfc3339_opts(chrono::SecondsFormat::AutoSi, true)
}

pub fn parse(raw: &str, catalog: &Value, now: DateTime<FixedOffset>) -> Result<Vec<Vehicle>> {
    let mut names = HashMap::new();
    for stop in catalog["stops"].as_array().into_iter().flatten() {
        let name = trim(text(stop, "name"));
        if name.is_empty() {
            continue;
        }
        for key in [
            trim(text(stop, "id")),
            trim(text(stop, "liveId")),
            alias(text(stop, "id")),
            alias(text(stop, "liveId")),
        ] {
            if !key.is_empty() {
                names
                    .entry(key.to_owned())
                    .or_insert_with(|| name.to_owned());
            }
        }
    }
    let current = i64::from(now.num_seconds_from_midnight());
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for line in raw.replace('\r', "").split('\n') {
        let line = trim(line);
        if line.is_empty() {
            continue;
        }
        let mut p: Vec<_> = line.split(',').collect();
        while p.last().is_some_and(|v| trim(v).is_empty()) {
            p.pop();
        }
        if p.len() < 9 || trim(p[1]).is_empty() {
            continue;
        }
        let (Ok(lng), Ok(lat)) = (go_float(p[2]), go_float(p[3])) else {
            continue;
        };
        let mode = match trim(p[0]) {
            "1" => "trol",
            "3" => "tram",
            "4" => "minibus",
            "5" => "seasonalbus",
            "6" => "suburbanbus",
            _ => "bus",
        };
        let code = [p[7], p[6], p[1]]
            .into_iter()
            .map(trim)
            .find(|v| !v.is_empty())
            .unwrap();
        let route = trim(p[1]);
        let id = format!("{mode}:{route}:{code}");
        if !seen.insert(id.clone()) {
            continue;
        }
        let stop = p.get(9).map(|s| trim(s)).unwrap_or("");
        out.push(Vehicle {
            id,
            vehicle_code: code.into(),
            mode: mode.into(),
            route_label: route.into(),
            direction: trim(p[8]).into(),
            latitude: lat / 1e6,
            longitude: lng / 1e6,
            updated_at: time_json(now),
            heading: p[5].trim().parse().unwrap_or(0),
            stop_id: stop.into(),
            stop_name: names.get(stop).cloned().unwrap_or_default(),
            arrival_seconds: p
                .get(10)
                .and_then(|v| trim(v).parse::<i64>().ok())
                .map(|v| current.wrapping_add(v).rem_euclid(86400))
                .unwrap_or(0),
            low_floor: trim(p[6]).to_uppercase().contains('L'),
            live_row_id: code.into(),
            ..Default::default()
        });
    }
    out.sort_by(|a, b| {
        (&a.mode, &a.route_label, &a.vehicle_code, &a.id).cmp(&(
            &b.mode,
            &b.route_label,
            &b.vehicle_code,
            &b.id,
        ))
    });
    ensure!(
        out.iter()
            .all(|v| v.latitude.is_finite() && v.longitude.is_finite()),
        "live vehicles contain a non-finite coordinate"
    );
    Ok(out)
}
fn go_float(raw: &str) -> Result<f64> {
    let raw = trim(raw);
    ensure!(
        !matches!(raw.to_ascii_lowercase().as_str(), "+nan" | "-nan"),
        "invalid coordinate"
    );
    let unsigned = raw.trim_start_matches(['+', '-']);
    let hexadecimal = unsigned.starts_with("0x") || unsigned.starts_with("0X");
    if raw.contains('_') {
        let bytes = unsigned.as_bytes();
        let exponent = unsigned.find(['p', 'P']).unwrap_or(bytes.len());
        for (index, byte) in bytes.iter().enumerate() {
            if *byte != b'_' {
                continue;
            }
            let digit = |b: u8| {
                if hexadecimal && index < exponent {
                    b.is_ascii_hexdigit()
                } else {
                    b.is_ascii_digit()
                }
            };
            let left = index > 0 && (digit(bytes[index - 1]) || (hexadecimal && index == 2));
            ensure!(
                left && bytes.get(index + 1).is_some_and(|b| digit(*b)),
                "invalid coordinate separator"
            );
        }
    }
    let clean = raw.replace('_', "");
    let value: f64 = if hexadecimal {
        ensure!(
            unsigned.contains(['p', 'P']),
            "missing hexadecimal coordinate exponent"
        );
        // The C runtime provides correctly rounded hexadecimal conversion on the
        // supported Linux/macOS targets. This process never changes the C locale.
        unsafe extern "C" {
            fn strtod(input: *const std::ffi::c_char, end: *mut *mut std::ffi::c_char) -> f64;
        }
        let input = std::ffi::CString::new(clean.as_bytes())?;
        let mut end = std::ptr::null_mut();
        // SAFETY: input is terminated and alive, end is writable; strtod does not retain either.
        let value = unsafe { strtod(input.as_ptr(), &mut end) };
        ensure!(
            end.cast_const() == input.as_ptr().wrapping_add(clean.len()),
            "invalid hexadecimal coordinate"
        );
        value
    } else {
        clean.parse()?
    };
    if value.is_infinite() && !matches!(unsigned.to_ascii_lowercase().as_str(), "inf" | "infinity")
    {
        bail!("coordinate overflow");
    }
    Ok(value)
}

pub fn public_vehicle_id(v: &Vehicle, index: usize) -> String {
    let mode = trim(&v.mode).to_lowercase();
    let route = trim(&v.route_label);
    let seed = if !trim(&v.id).is_empty() {
        format!("id\0{mode}\0{route}\0{}", trim(&v.id).to_lowercase())
    } else if !trim(&v.live_row_id).is_empty() {
        format!("live-row\0{mode}\0{route}\0{}", trim(&v.live_row_id))
    } else if !trim(&v.vehicle_code).is_empty() {
        format!("vehicle-code\0{mode}\0{route}\0{}", trim(&v.vehicle_code))
    } else {
        format!(
            "fallback\0{mode}\0{route}\0{}\0{}\0{}\0{}\0{index}",
            normalize_direction(&v.direction),
            trim(&v.destination).to_lowercase(),
            trim(&v.stop_id),
            v.arrival_seconds
        )
    };
    let hash = seed.as_bytes().iter().fold(2166136261u32, |n, b| {
        (n ^ u32::from(*b)).wrapping_mul(16777619)
    });
    format!("vehicle:pub-{hash:08x}")
}
pub fn is_public_vehicle_id(value: &str) -> bool {
    value.strip_prefix("vehicle:pub-").is_some_and(|suffix| {
        suffix.len() == 8
            && suffix
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    })
}
pub fn public(mut v: Vehicle, index: usize) -> Vehicle {
    v.id = public_vehicle_id(&v, index);
    v.vehicle_code.clear();
    v.live_row_id.clear();
    v.latitude = (v.latitude * 100000.0).round() / 100000.0;
    v.longitude = (v.longitude * 100000.0).round() / 100000.0;
    if !v.updated_at.is_empty() && v.updated_at != ZERO_TIME {
        v.updated_at = time_json(
            instant(&v.updated_at)
                .with_timezone(&Utc)
                .fixed_offset()
                .with_nanosecond(0)
                .unwrap(),
        );
    }
    for item in &mut v.incidents {
        if let Some(obj) = item.as_object_mut() {
            if obj.get("scope").and_then(Value::as_str) == Some("vehicle")
                && !is_public_vehicle_id(
                    obj.get("subjectId")
                        .and_then(Value::as_str)
                        .unwrap_or_default(),
                )
            {
                obj.remove("subjectId");
            }
            if let Some(vehicle) = obj.get_mut("vehicle").and_then(Value::as_object_mut) {
                vehicle.remove("scopeKey");
                vehicle.remove("liveRowId");
            }
        }
    }
    v
}
fn best_match(vehicles: &[Vehicle], s: &Value) -> Option<usize> {
    let public_id = text(s, "publicVehicleId");
    if !public_id.is_empty() {
        return vehicles
            .iter()
            .enumerate()
            .position(|(index, vehicle)| public_vehicle_id(vehicle, index) == public_id);
    }
    let mode = trim(text(s, "mode")).to_lowercase();
    let route = trim(text(s, "routeLabel"));
    let direction = normalize_direction(text(s, "direction"));
    let mut best = None;
    let mut best_score = i64::MAX;
    for (index, v) in vehicles.iter().enumerate() {
        if trim(&v.mode).to_lowercase() != mode || trim(&v.route_label) != route {
            continue;
        }
        let mut score = 0i64;
        let stop = trim(text(s, "stopId"));
        if !stop.is_empty() && !alias_equal(&v.stop_id, stop) {
            if v.stop_id.is_empty() {
                score += 40;
            } else {
                continue;
            }
        }
        let vd = normalize_direction(&v.direction);
        if direction.is_empty() || vd.is_empty() {
            score += 10;
        } else if direction != vd {
            continue;
        }
        let departure = integer(s, "departureSeconds");
        if v.arrival_seconds > 0 && departure > 0 {
            let mut d = v.arrival_seconds.wrapping_sub(departure).wrapping_abs();
            if d > 43200 {
                d = 86400i64.wrapping_sub(d);
            }
            score = score.wrapping_add(d);
        } else {
            score += 300;
        }
        if best.is_none() || score < best_score {
            best = Some(index);
            best_score = score;
        }
    }
    best
}
pub fn enrich(vehicles: &mut [Vehicle], sightings: &[Value], incidents: &[Value]) {
    for s in sightings {
        if let Some(index) = best_match(vehicles, s) {
            vehicles[index].sighting_count = vehicles[index].sighting_count.wrapping_add(1);
        }
    }
    for v in vehicles.iter_mut() {
        v.incidents.clear();
    }
    for item in incidents {
        if text(item, "scope") != "vehicle" || !item["vehicle"].is_object() {
            continue;
        }
        if let Some(index) = best_match(vehicles, &item["vehicle"]) {
            vehicles[index].incidents.push(item.clone());
        }
    }
    for v in vehicles {
        v.incidents.sort_by(|a, b| {
            instant(text(b, "lastReportAt")).cmp(&instant(text(a, "lastReportAt")))
        });
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Canonical<'a> {
    id: &'a str,
    #[serde(skip_serializing_if = "str::is_empty")]
    vehicle_code: &'a str,
    mode: &'a str,
    route_label: &'a str,
    #[serde(skip_serializing_if = "str::is_empty")]
    direction: &'a str,
    #[serde(skip_serializing_if = "str::is_empty")]
    destination: &'a str,
    latitude: f64,
    longitude: f64,
    #[serde(skip_serializing_if = "zero")]
    heading: i64,
    #[serde(skip_serializing_if = "str::is_empty")]
    stop_id: &'a str,
    #[serde(skip_serializing_if = "str::is_empty")]
    stop_name: &'a str,
    #[serde(skip_serializing_if = "zero")]
    arrival_seconds: i64,
    #[serde(skip_serializing_if = "no")]
    low_floor: bool,
    #[serde(skip_serializing_if = "str::is_empty")]
    live_row_id: &'a str,
}
#[derive(Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Active {
    version: String,
    path: String,
    hash: String,
    #[serde(default = "zero_time")]
    published_at: String,
    vehicle_count: usize,
}
fn atomic(path: &Path, body: &[u8]) -> Result<()> {
    fs::create_dir_all(path.parent().unwrap()).context("create live snapshot parent dir")?;
    let tmp = path.with_file_name(format!(
        "{}.tmp",
        path.file_name().unwrap().to_string_lossy()
    ));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o644)
        .open(&tmp)
        .context("write live snapshot")?;
    file.write_all(body).context("write live snapshot")?;
    drop(file);
    fs::rename(tmp, path).context("commit live snapshot")?;
    Ok(())
}
pub fn publish(
    dir: &str,
    max_files: i64,
    mut vehicles: Vec<Vehicle>,
    now: DateTime<FixedOffset>,
) -> Result<Value> {
    let dir = trim(dir);
    if dir.is_empty() {
        return Ok(Value::Null);
    }
    let canonical: Vec<_> = vehicles
        .iter()
        .map(|v| Canonical {
            id: trim(&v.id),
            vehicle_code: trim(&v.vehicle_code),
            mode: trim(&v.mode),
            route_label: trim(&v.route_label),
            direction: trim(&v.direction),
            destination: trim(&v.destination),
            latitude: v.latitude,
            longitude: v.longitude,
            heading: v.heading,
            stop_id: trim(&v.stop_id),
            stop_name: trim(&v.stop_name),
            arrival_seconds: v.arrival_seconds,
            low_floor: v.low_floor,
            live_row_id: trim(&v.live_row_id),
        })
        .collect();
    let bytes = go_json(&canonical)?;
    let mut hasher = Sha256::new();
    hasher.update(b"satiksme-live-snapshot-v2\0");
    hasher.update(bytes);
    let hash = format!("{:x}", hasher.finalize());
    let path = Path::new(dir);
    let active_path = path.join("active.json");
    let previous: Option<Active> = match fs::read(&active_path) {
        Ok(bytes) => {
            Some(serde_json::from_slice(&bytes).context("decode live snapshot active state")?)
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => None,
        Err(e) => return Err(e).context("read live snapshot active state"),
    };
    let count = vehicles.len();
    if let Some(active) = previous
        && trim(&active.hash).eq_ignore_ascii_case(&hash)
    {
        return Ok(result(active, count, false));
    }
    let now = now.with_timezone(&Utc).fixed_offset();
    let version = format!("{}-{}", now.format("%Y%m%dT%H%M%SZ"), &hash[..12]);
    let public_now = time_json(now.with_nanosecond(0).unwrap());
    for v in &mut vehicles {
        v.updated_at = public_now.clone();
        v.sighting_count = 0;
        v.incidents.clear();
    }
    let vehicles: Vec<_> = vehicles
        .into_iter()
        .enumerate()
        .map(|(i, v)| public(v, i))
        .collect();
    let file = format!("{version}.json.js");
    let payload = json!({"version":version,"generatedAt":public_now,"vehicles":vehicles});
    let mut body = serde_json::to_vec_pretty(&payload)?;
    body.push(b'\n');
    atomic(&path.join(&file), &body)?;
    let active = Active {
        version,
        path: format!("transport/live/{file}"),
        hash,
        published_at: time_json(now),
        vehicle_count: count,
    };
    let mut body = serde_json::to_vec_pretty(&active)?;
    body.push(b'\n');
    atomic(&active_path, &body)?;
    if max_files > 0 {
        let mut files = Vec::new();
        for entry in fs::read_dir(path).context("list live snapshot dir")? {
            let entry = entry?;
            if entry.file_type()?.is_dir() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            let clean = trim(&name);
            if clean != "active.json" && (clean.ends_with(".json.js") || clean.ends_with(".json")) {
                files.push(clean.to_owned());
            }
        }
        files.sort();
        let excess = files.len().saturating_sub(max_files as usize);
        for name in &files[..excess] {
            if let Err(e) = fs::remove_file(path.join(name))
                && e.kind() != io::ErrorKind::NotFound
            {
                return Err(e).context("remove old live snapshot");
            }
        }
    }
    Ok(result(active, count, true))
}
fn result(a: Active, count: usize, changed: bool) -> Value {
    json!({"Version":a.version,"Path":a.path,"Hash":a.hash,"PublishedAt":a.published_at,"VehicleCount":count,"Changed":changed})
}

fn go_json<T: Serialize>(value: &T) -> Result<Vec<u8>> {
    telegramweb::signing::go_serialize(value)
        .map(String::into_bytes)
        .map_err(|e| anyhow::anyhow!("serialize live snapshot: {e}"))
}

pub fn run() -> Result<()> {
    let mut bytes = Vec::new();
    io::stdin()
        .take(16 * 1024 * 1024 + 1)
        .read_to_end(&mut bytes)?;
    ensure!(bytes.len() <= 16 * 1024 * 1024, "live request too large");
    let input: Input = serde_json::from_slice(&bytes).context("decode live request")?;
    let value = match input.operation.as_str() {
        "parse" => {
            serde_json::to_value(parse(&input.raw, &input.catalog, timestamp(&input.now)?)?)?
        }
        "public" => {
            let mut v = input.vehicles.unwrap_or_default();
            if input.sightings.is_some() || input.incidents.is_some() {
                enrich(
                    &mut v,
                    &input.sightings.unwrap_or_default(),
                    &input.incidents.unwrap_or_default(),
                );
            }
            serde_json::to_value(
                v.into_iter()
                    .enumerate()
                    .map(|(i, v)| public(v, i + input.index))
                    .collect::<Vec<_>>(),
            )?
        }
        "publish" => publish(
            &input.directory,
            input.max_files,
            input.vehicles.unwrap_or_default(),
            timestamp(&input.now)?,
        )?,
        _ => bail!("unknown live operation"),
    };
    let mut out = io::stdout().lock();
    serde_json::to_writer(&mut out, &value)?;
    out.write_all(b"\n")?;
    Ok(())
}
