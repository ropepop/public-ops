//! Bounded operator commands sharing the runtime's database, cache and signing owners.
use crate::{
    Result,
    cache::ScheduleCache,
    config::Config,
    db_types::{Activity, ServiceDay, Trip},
    runtime::clean_path,
    schedule::{load_snapshot, local_time},
    spacetime::Database,
    time::Time,
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::{Duration, Local, NaiveDate, SecondsFormat, TimeZone};
use chrono_tz::Tz;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    env,
    io::Write,
    os::unix::fs::DirBuilderExt,
    path::Path,
    time::Instant,
};
use telegramweb::{
    auth,
    signing::{go_json, go_serialize, random_bytes},
};

fn environment(keys: &[&str], fallback: &str) -> String {
    keys.iter()
        .filter_map(|k| env::var(k).ok())
        .map(|s| s.trim().to_owned())
        .find(|s| !s.is_empty())
        .unwrap_or_else(|| fallback.into())
}
fn env_integer(key: &str, fallback: i64) -> String {
    environment(&[key], "")
        .parse::<i64>()
        .unwrap_or(fallback)
        .to_string()
}
// Go flag.Int uses ParseInt(base=0); environment Atoi stays decimal above.
fn flag_integer(value: &str) -> Option<i64> {
    let (negative, value) = if let Some(value) = value.strip_prefix('-') {
        (true, value)
    } else {
        (false, value.strip_prefix('+').unwrap_or(value))
    };
    let (radix, digits, prefixed) = match value.as_bytes() {
        [b'0', b'x' | b'X', ..] => (16, &value[2..], true),
        [b'0', b'o' | b'O', ..] => (8, &value[2..], true),
        [b'0', b'b' | b'B', ..] => (2, &value[2..], true),
        [b'0', ..] => (8, value, false),
        _ => (10, value, false),
    };
    let mut digit_before = prefixed;
    let mut magnitude = 0u64;
    let mut seen_digit = false;
    for byte in digits.bytes() {
        if byte == b'_' {
            if !digit_before {
                return None;
            }
            digit_before = false;
            continue;
        }
        let digit = (byte as char).to_digit(radix)?;
        magnitude = magnitude
            .checked_mul(radix as u64)?
            .checked_add(digit as u64)?;
        digit_before = true;
        seen_digit = true;
    }
    if !seen_digit || !digit_before {
        return None;
    }
    i64::try_from(if negative {
        -(magnitude as i128)
    } else {
        magnitude as i128
    })
    .ok()
}
fn flags(action: &str, args: &[String]) -> Result<Option<BTreeMap<String, String>>> {
    let mut options = BTreeMap::from([
        (
            "spacetime-host",
            environment(&["TRAIN_RUNTIME_SPACETIME_HOST"], ""),
        ),
        (
            "spacetime-database",
            environment(&["TRAIN_RUNTIME_SPACETIME_DATABASE"], ""),
        ),
        (
            "spacetime-issuer",
            environment(
                &[
                    "TRAIN_RUNTIME_SPACETIME_OIDC_ISSUER",
                    "TRAIN_WEB_SPACETIME_OIDC_ISSUER",
                ],
                "",
            ),
        ),
        (
            "spacetime-audience",
            environment(
                &[
                    "TRAIN_RUNTIME_SPACETIME_OIDC_AUDIENCE",
                    "TRAIN_WEB_SPACETIME_OIDC_AUDIENCE",
                ],
                "",
            ),
        ),
        (
            "spacetime-key-file",
            environment(
                &[
                    "TRAIN_RUNTIME_SPACETIME_JWT_PRIVATE_KEY_FILE",
                    "TRAIN_WEB_SPACETIME_JWT_PRIVATE_KEY_FILE",
                ],
                "",
            ),
        ),
        (
            "service-subject",
            environment(&["TRAIN_RUNTIME_SPACETIME_SERVICE_SUBJECT"], ""),
        ),
        (
            "service-roles",
            environment(&["TRAIN_RUNTIME_SPACETIME_SERVICE_ROLES"], ""),
        ),
        (
            "token-ttl-sec",
            env_integer("TRAIN_RUNTIME_SPACETIME_TOKEN_TTL_SEC", 900),
        ),
        ("http-timeout-sec", env_integer("HTTP_TIMEOUT_SEC", 45)),
        ("service-date", String::new()),
        ("timezone", environment(&["TZ"], "Europe/Riga")),
    ]);
    if action == "spacetime-sync" {
        options.extend([
            ("schedule-dir", environment(&["SCHEDULE_DIR"], "")),
            ("cache-path", environment(&["TRAIN_RUNTIME_CACHE_PATH"], "")),
            ("scraper-daily-hour", env_integer("SCRAPER_DAILY_HOUR", 3)),
            ("dry-run", "false".into()),
        ]);
    } else {
        options.insert("limits", "1,5,10,20,60".into());
    }
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        if arg == "--" || !arg.starts_with('-') || arg == "-" {
            break;
        }
        let arg = arg
            .strip_prefix("--")
            .or_else(|| arg.strip_prefix('-'))
            .unwrap();
        let (name, value) = arg
            .split_once('=')
            .map_or((arg, None), |(k, v)| (k, Some(v)));
        if matches!(name, "h" | "help") {
            eprintln!("Usage of train-bot {action}:");
            for (name, value) in &options {
                let description = match *name {
                    "spacetime-host" => "SpacetimeDB host",
                    "spacetime-database" => "SpacetimeDB database identity or name",
                    "spacetime-issuer" => "OIDC issuer used to sign runtime service tokens",
                    "spacetime-audience" => "OIDC audience for runtime service tokens",
                    "spacetime-key-file" => "RSA private key used to sign runtime service tokens",
                    "service-subject" => "service token subject",
                    "service-roles" => "comma-separated service roles",
                    "token-ttl-sec" => "service token lifetime in seconds",
                    "http-timeout-sec" => "HTTP timeout in seconds",
                    "service-date" => "service date in YYYY-MM-DD (defaults to local today)",
                    "timezone" => "timezone used to resolve service dates and the dashboard window",
                    "schedule-dir" => "schedule snapshot directory",
                    "cache-path" => "writable SQLite schedule cache path",
                    "scraper-daily-hour" => "cutoff hour used by the local schedule manager",
                    "dry-run" => "print the sync plan without replacing the Spacetime schedule",
                    "limits" => "comma-separated dashboard limits to profile",
                    _ => unreachable!(),
                };
                let kind = match *name {
                    "dry-run" => "",
                    "token-ttl-sec" | "http-timeout-sec" | "scraper-daily-hour" => " int",
                    _ => " string",
                };
                eprintln!("  -{name}{kind}\n        {description} (default {value:?})");
            }
            return Ok(None);
        }
        if !options.contains_key(name) {
            eprintln!("flag provided but not defined: -{name}");
            std::process::exit(2);
        }
        let value = if name == "dry-run" {
            value.unwrap_or("true")
        } else {
            match value.or_else(|| args.next().map(String::as_str)) {
                Some(v) => v,
                None => {
                    eprintln!("flag needs an argument: -{name}");
                    std::process::exit(2);
                }
            }
        };
        let value = if matches!(
            name,
            "token-ttl-sec" | "http-timeout-sec" | "scraper-daily-hour"
        ) {
            match flag_integer(value) {
                Some(value) => value.to_string(),
                None => {
                    eprintln!("invalid value {value:?} for flag -{name}: parse error");
                    std::process::exit(2);
                }
            }
        } else if name == "dry-run" {
            match value {
                "1" | "t" | "T" | "TRUE" | "true" | "True" => "true",
                "0" | "f" | "F" | "FALSE" | "false" | "False" => "false",
                _ => {
                    eprintln!("invalid value {value:?} for flag -{name}: parse error");
                    std::process::exit(2);
                }
            }
            .to_owned()
        } else {
            value.to_owned()
        };
        options.insert(options.get_key_value(name).unwrap().0, value.trim().into());
    }
    Ok(Some(
        options
            .into_iter()
            .map(|(k, v)| (k.into(), v.trim().to_owned()))
            .collect(),
    ))
}
fn config(options: &BTreeMap<String, String>) -> Config {
    Config {
        train_runtime_spacetime_host: options["spacetime-host"].clone(),
        train_runtime_spacetime_database: options["spacetime-database"].clone(),
        train_runtime_spacetime_oidc_issuer: options["spacetime-issuer"].clone(),
        train_runtime_spacetime_oidc_audience: options["spacetime-audience"].clone(),
        train_runtime_spacetime_jwt_private_key_file: options["spacetime-key-file"].clone(),
        train_runtime_spacetime_service_subject: options["service-subject"].clone(),
        train_runtime_spacetime_service_roles: options["service-roles"]
            .split(',')
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .map(str::to_owned)
            .collect(),
        train_runtime_spacetime_token_ttl_sec: options["token-ttl-sec"].parse().unwrap(),
        http_timeout_sec: options["http-timeout-sec"].parse().unwrap(),
        timezone: options["timezone"].clone(),
        ..Config::default()
    }
}
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct ScheduleRead {
    service_day: Option<ServiceDay>,
    #[serde(deserialize_with = "crate::bundles::null_default")]
    trips: Vec<Trip>,
}
#[derive(Default, Deserialize)]
#[serde(default)]
struct TripRead {
    trip: Option<Trip>,
}
#[derive(Default, Deserialize)]
#[serde(default)]
struct ActivitiesRead {
    #[serde(deserialize_with = "crate::bundles::null_default")]
    activities: Vec<Activity>,
}
async fn sync(options: &BTreeMap<String, String>, db: &Database) -> Result<()> {
    let date = &options["service-date"];
    let dir = &options["schedule-dir"];
    let raw = &options["cache-path"];
    let path = clean_path(if raw.is_empty() { "" } else { raw });
    let path = if raw.is_empty() {
        // filepath.Dir retains the component before a trailing separator.
        let parent = dir.rsplit_once('/').map_or(
            ".",
            |(parent, _)| if parent.is_empty() { "/" } else { parent },
        );
        Path::new(parent).join("train-runtime-cache.db")
    } else {
        path
    };
    if path == Path::new(".") {
        return Err("runtime cache path is required".into());
    }
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o750)
            .create(parent)?;
    }
    let cache = ScheduleCache::open(&path)?;
    cache.migrate()?;
    let usable = cache
        .trains(date)
        .is_ok_and(|v| !v.is_empty() && !v.iter().any(|t| t.source_version.contains("vivi_pdf")));
    if !usable {
        let (source, trains, stops) =
            load_snapshot(&Path::new(dir).join(format!("{date}.json")), date)?;
        cache.import(date, &source, &trains, &stops)?;
    }
    let hour: i64 = options["scraper-daily-hour"].parse().unwrap();
    db.reducer("service_set_runtime_config", json!([hour]))
        .await?;
    // The old command writes runtime config before validating the sync anchor,
    // including on its labelled dry-run path.
    let parsed = NaiveDate::parse_from_str(date, "%Y-%m-%d")
        .map_err(|e| format!("parse service date: {e}"))?;
    if parsed.format("%Y-%m-%d").to_string() != *date {
        return Err("parse service date: expected YYYY-MM-DD".into());
    }
    let trains = cache.trains(date)?;
    if trains.is_empty() {
        return Err(format!("local schedule snapshot for {date} is empty").into());
    }
    let stations = cache.stations(date)?;
    let mut stops = BTreeMap::new();
    for train in &trains {
        stops.insert(train.id.clone(), cache.stops(&train.id)?);
    }
    let versions: BTreeSet<_> = trains
        .iter()
        .map(|t| t.source_version.trim())
        .filter(|v| !v.is_empty())
        .collect();
    let source = if versions.is_empty() {
        "snapshot-unknown".into()
    } else {
        versions.into_iter().collect::<Vec<_>>().join(",")
    };
    let existing: ScheduleRead =
        serde_json::from_value(db.procedure("service_get_schedule", json!([date])).await?)?;
    let dry = options["dry-run"] == "true";
    if !dry {
        db.import_schedule(date, &source, &stations, &trains, &stops)
            .await?;
    }
    let stop_count: usize = stops.values().map(Vec::len).sum();
    let status = if dry { "dry-run" } else { "synced" };
    writeln!(
        std::io::stdout(),
        "status: {status}\nservice date: {date}\nsource version: {source}\nlocal snapshot: stations={} trains={} stops={stop_count}\nspacetime before: stations=0 trains={} stops=0",
        stations.len(),
        trains.len(),
        usize::from(existing.service_day.is_some())
    )?;
    Ok(())
}
fn limits(raw: &str) -> Result<Vec<i64>> {
    let mut limits = Vec::new();
    for item in raw.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        let n = item
            .parse::<i64>()
            .map_err(|_| format!("parse limits: invalid limit {item:?}"))?;
        if n <= 0 {
            return Err(format!("parse limits: limit must be positive, got {n}").into());
        }
        limits.push(n);
    }
    if limits.is_empty() {
        return Err("parse limits: at least one limit is required".into());
    }
    limits.sort();
    Ok(limits)
}
async fn profile(
    options: &BTreeMap<String, String>,
    db: &Database,
    zone: Option<Tz>,
    limits: Vec<i64>,
) -> Result<()> {
    let now = Time::now();
    let local = match zone {
        Some(zone) => now.with_timezone(&zone).fixed_offset(),
        None => now.with_timezone(&Local).fixed_offset(),
    };
    let date = &options["service-date"];
    let start = Instant::now();
    let data: ScheduleRead =
        serde_json::from_value(db.procedure("service_get_schedule", json!([date])).await?)?;
    let end = match zone {
        Some(zone) => local_time(zone, local.date_naive(), 23, 59, 59),
        None => Local
            .from_local_datetime(&local.date_naive().and_hms_opt(23, 59, 59).unwrap())
            .earliest()
            .ok_or("local end of day unavailable")?
            .into(),
    };
    let mut trips = Vec::new();
    for trip in &data.trips {
        let at: Time = trip
            .departure_at
            .trim()
            .parse()
            .map_err(|e| format!("parse departure {}: {e}", trip.id))?;
        if at >= now - Duration::minutes(30) && at <= end {
            trips.push(trip);
        }
    }
    trips.sort_by(|a, b| a.departure_at.cmp(&b.departure_at));
    let zone_name = zone.map_or_else(
        || match env::var("TZ") {
            Ok(value) if value.trim_start_matches(':') != "/etc/localtime" => {
                value.trim_start_matches(':').to_owned()
            }
            _ => "Local".into(),
        },
        |z| z.name().to_owned(),
    );
    let mut result = json!({"generatedAtUtc":Time::now().seconds(),"nowLocal":local.to_rfc3339_opts(SecondsFormat::Secs,true),"timezone":zone_name,"host":options["spacetime-host"],"database":options["spacetime-database"],"schedule":{"serviceDate":date,"durationMs":start.elapsed().as_secs_f64()*1000.,"tripsReturned":data.trips.len(),"stationsReturned":data.service_day.and_then(|d|d.stations).map_or(0,|v|v.len()),"windowTrips":trips.len()},"dashboardFanout":null,"dashboardProcedures":null});
    let mut fanout = Vec::new();
    let mut procedures = Vec::new();
    for limit in limits {
        let count = (limit as usize).min(trips.len());
        if count == 0 {
            continue;
        }
        let started = Instant::now();
        let payload = db.procedure("get_public_dashboard", json!([count])).await?;
        let size = go_json(&payload)?.len();
        let returned = payload
            .get("trains")
            .and_then(Value::as_array)
            .map_or(0, Vec::len);
        procedures.push(json!({"limit":limit,"trainCount":count,"trainsReturned":returned,"payloadBytes":size,"durationMs":started.elapsed().as_secs_f64()*1000.}));
        let started = Instant::now();
        let mut activities = 0;
        for trip in trips.iter().take(count) {
            for _ in 0..2 {
                let row: TripRead = serde_json::from_value(
                    db.procedure("service_get_trip", json!([trip.id.trim()]))
                        .await?,
                )?;
                let service = row.trip.as_ref().map_or("", |v| v.service_date.trim());
                let rows: ActivitiesRead = serde_json::from_value(
                    db.procedure(
                        "service_list_activities",
                        json!(["", "train", trip.id.trim(), service]),
                    )
                    .await?,
                )?;
                activities += rows.activities.len();
            }
        }
        let duration = started.elapsed().as_secs_f64() * 1000.;
        fanout.push(json!({"limit":limit,"trainCount":count,"tripCalls":count*2,"activityCalls":count*2,"totalCalls":count*4,"activitiesReturned":activities,"durationMs":duration,"avgCallMs":duration/(count*4) as f64}));
    }
    if !fanout.is_empty() {
        result["dashboardFanout"] = json!(fanout);
        result["dashboardProcedures"] = json!(procedures);
    }
    writeln!(
        std::io::stdout(),
        "{}",
        serde_json::to_string_pretty(&result)?
    )?;
    Ok(())
}
fn login_link() -> Result<()> {
    let cfg = Config::load().map_err(|e| format!("load config: {e}"))?;
    if !cfg.train_web_enabled {
        return Err("mint test login link: TRAIN_WEB_ENABLED must be true".into());
    }
    if !cfg.train_web_test_login_enabled {
        return Err("mint test login link: TRAIN_WEB_TEST_LOGIN_ENABLED must be true".into());
    }
    let secret = auth::load_session_secret(
        Path::new(&cfg.train_web_test_ticket_secret_file),
        "train web test ticket secret",
    )?;
    let now = Time::now().timestamp();
    let nonce = random_bytes::<16>()?
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    #[derive(serde::Serialize)]
    struct Claims {
        iat: i64,
        exp: i64,
        nonce: String,
    }
    let payload = go_serialize(&Claims {
        iat: now,
        exp: now.wrapping_add(cfg.train_web_test_ticket_ttl_sec),
        nonce,
    })?;
    let token = format!(
        "{}.{}",
        URL_SAFE_NO_PAD.encode(payload.as_bytes()),
        URL_SAFE_NO_PAD.encode(auth::hmac_sha256(&secret, payload.as_bytes()))
    );
    writeln!(
        std::io::stdout(),
        "{}/app?test_ticket={token}",
        cfg.train_web_public_base_url.trim().trim_end_matches('/')
    )?;
    Ok(())
}
pub async fn run(action: &str, args: &[String]) -> Result<()> {
    if action == "test-login-link" {
        return login_link();
    }
    let Some(mut options) = flags(action, args)? else {
        return Ok(());
    };
    if action == "spacetime-sync" && options["schedule-dir"].is_empty() {
        return Err("schedule directory is required".into());
    }
    for (key, label) in [
        ("spacetime-host", "spacetime host"),
        ("spacetime-database", "spacetime database"),
        ("spacetime-key-file", "spacetime key file"),
    ] {
        if options[key].is_empty() {
            return Err(format!("{label} is required").into());
        }
    }
    let zone = match options["timezone"].as_str() {
        "Local" => match env::var("TZ") {
            Err(_) => None,
            Ok(value) => {
                let value = value.strip_prefix(':').unwrap_or(&value);
                if value.starts_with('/')
                    && std::fs::read(value).is_ok_and(|raw| raw.starts_with(b"TZif"))
                {
                    None
                } else {
                    Some(value.parse::<Tz>().unwrap_or(chrono_tz::UTC))
                }
            }
        },
        "" => Some(chrono_tz::UTC),
        v => Some(
            v.parse::<Tz>()
                .map_err(|e| format!("invalid timezone: {e}"))?,
        ),
    };
    if options["service-date"].is_empty() {
        let now = Time::now();
        let local = match zone {
            Some(z) => now.with_timezone(&z).fixed_offset(),
            None => now.with_timezone(&Local).fixed_offset(),
        };
        options.insert("service-date".into(), local.format("%Y-%m-%d").to_string());
    }
    let limits = if action == "spacetime-profile" {
        limits(&options["limits"])?
    } else {
        Vec::new()
    };
    let db = Database::new(&config(&options))?;
    if action == "spacetime-sync" {
        sync(&options, &db).await
    } else {
        profile(&options, &db, zone, limits).await
    }
}
