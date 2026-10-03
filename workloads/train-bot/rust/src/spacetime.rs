use crate::{
    Result,
    config::Config,
    domain::{Station, TrainInstance, TrainStop, normalize_station, station_id},
    time::Time,
};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    path::Path,
    sync::{Arc, Mutex},
    time::Duration,
};
use telegramweb::signing::{SigningKey, go_json, random_id};

#[derive(Debug)]
pub struct SchemaOutdated {
    kind: String,
    name: String,
}
impl std::fmt::Display for SchemaOutdated {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "spacetime live schema outdated: live SpacetimeDB module is missing required {} {}; publish the train-bot Spacetime schema before running the runtime",
            self.kind, self.name
        )
    }
}
impl std::error::Error for SchemaOutdated {}

#[derive(Clone)]
pub struct Database {
    pub host: String,
    pub name: String,
    client: reqwest::Client,
    pub key: Arc<SigningKey>,
    issuer: String,
    audience: String,
    subject: String,
    roles: Vec<String>,
    token_ttl: i64,
    missing: Arc<Mutex<HashSet<String>>>,
    cancel: tokio_util::sync::CancellationToken,
}
impl Database {
    pub fn new(cfg: &Config) -> Result<Self> {
        let host = cfg
            .train_runtime_spacetime_host
            .trim()
            .trim_end_matches('/')
            .to_string();
        let name = cfg.train_runtime_spacetime_database.trim().to_string();
        if host.is_empty() {
            return Err("spacetime host is required".into());
        }
        if name.is_empty() {
            return Err("spacetime database is required".into());
        }
        if cfg
            .train_runtime_spacetime_jwt_private_key_file
            .trim()
            .is_empty()
        {
            return Err("spacetime jwt private key file is required".into());
        }
        let key = SigningKey::load(
            Path::new(&cfg.train_runtime_spacetime_jwt_private_key_file),
            "spacetime private key",
        )?;
        let http_timeout = if cfg.http_timeout_sec > 0 {
            cfg.http_timeout_sec as u64
        } else {
            10
        };
        Ok(Self {
            host,
            name,
            key: Arc::new(key),
            client: reqwest::Client::builder()
                .timeout(Duration::from_secs(http_timeout))
                .build()?,
            issuer: first(&[
                &cfg.train_runtime_spacetime_oidc_issuer,
                "train-bot-runtime",
            ])
            .into(),
            audience: first(&[&cfg.train_runtime_spacetime_oidc_audience, "spacetimedb"]).into(),
            subject: first(&[
                &cfg.train_runtime_spacetime_service_subject,
                "service:train-bot",
            ])
            .into(),
            roles: if cfg.train_runtime_spacetime_service_roles.is_empty() {
                vec!["train_service".into()]
            } else {
                cfg.train_runtime_spacetime_service_roles.clone()
            },
            token_ttl: if cfg.train_runtime_spacetime_token_ttl_sec > 0 {
                cfg.train_runtime_spacetime_token_ttl_sec
            } else {
                300
            },
            missing: Arc::new(Mutex::new(HashSet::new())),
            cancel: tokio_util::sync::CancellationToken::new(),
        })
    }
    pub fn with_cancellation(mut self, cancel: tokio_util::sync::CancellationToken) -> Self {
        self.cancel = cancel;
        self
    }
    pub fn token(
        &self,
        now: Time,
        subject: &str,
        roles: &[String],
        extra: Option<&serde_json::Map<String, Value>>,
    ) -> Result<String> {
        let mut claims = json!({"iss":self.issuer,"sub":first(&[subject,&self.subject]),"aud":[self.audience],"iat":now.timestamp(),"nbf":now.timestamp(),"exp":now.timestamp().wrapping_add(self.token_ttl),"jti":random_id("train"),"roles":if roles.is_empty(){&self.roles}else{roles}});
        if let Some(extra) = extra {
            claims.as_object_mut().unwrap().extend(extra.clone());
        }
        self.key.sign(&claims)
    }
    pub async fn procedure(&self, name: &str, args: Value) -> Result<Value> {
        self.call(
            "procedure",
            name,
            args,
            &self.token(Time::now(), "", &[], None)?,
        )
        .await
    }
    pub async fn reducer(&self, name: &str, args: Value) -> Result<Value> {
        self.call(
            "reducer",
            name,
            args,
            &self.token(Time::now(), "", &[], None)?,
        )
        .await
    }
    pub async fn view(&self, user: i64, name: &str, args: Value) -> Result<Value> {
        let token = if user > 0 {
            self.token(
                Time::now(),
                &format!("telegram:{user}"),
                &["train_user".into()],
                None,
            )?
        } else {
            self.token(Time::now(), "", &[], None)?
        };
        let value = self.call("procedure", name, args, &token).await?;
        if !value.is_object() {
            return Err(format!("invalid spacetime view {name}").into());
        }
        Ok(value)
    }
    pub async fn call(&self, kind: &str, name: &str, args: Value, token: &str) -> Result<Value> {
        let clean = name.trim();
        if clean.is_empty() {
            return Err(format!("spacetime {kind} name is required").into());
        }
        let name = if clean.starts_with("trainbot_") {
            clean.into()
        } else {
            format!("trainbot_{clean}")
        };
        let clean = name.strip_prefix("trainbot_").unwrap_or(&name);
        let required = clean.starts_with("service_")
            || matches!(
                clean,
                "cleanup_expired_state" | "upsert_rider_batch" | "upsert_activity_batch"
            )
            || (kind == "procedure"
                && matches!(
                    clean,
                    "begin_service_day_import"
                        | "append_service_day_chunk"
                        | "commit_service_day_import"
                        | "abort_service_day_import"
                ));
        let cache_key = format!("{kind}:{name}");
        if required && self.missing.lock().unwrap().contains(&cache_key) {
            return Err(Box::new(SchemaOutdated {
                kind: kind.into(),
                name,
            }));
        }
        let url = format!(
            "{}/v1/database/{}/call/{}",
            self.host,
            path_escape(&self.name),
            path_escape(&name)
        );
        let request = async {
            let response = self
                .client
                .post(url)
                .header("Content-Type", "application/json")
                .bearer_auth(token)
                .body(go_json(&args)?)
                .send()
                .await
                .map_err(|e| format!("call spacetime {kind} {name}: {e}"))?;
            let status = response.status();
            let body = response
                .bytes()
                .await
                .map_err(|e| format!("read spacetime {kind} response {name}: {e}"))?;
            Ok::<_, crate::Error>((status, body))
        };
        let (status, body) = tokio::select! {
            biased;
            _ = self.cancel.cancelled() => return Err(std::io::Error::new(std::io::ErrorKind::Interrupted,"context canceled").into()),
            result = request => result?,
        };
        if !status.is_success() {
            let message = String::from_utf8_lossy(&body).trim().to_string();
            let lower = message.to_lowercase();
            let missing = status.as_u16() == 404
                || [
                    "nonexistent reducer",
                    "nonexistent procedure",
                    "unknown reducer",
                    "unknown procedure",
                ]
                .iter()
                .any(|value| lower.contains(value));
            if required && missing {
                self.missing.lock().unwrap().insert(cache_key);
                return Err(Box::new(SchemaOutdated {
                    kind: kind.into(),
                    name,
                }));
            }
            return Err(format!("spacetime {kind} {name} failed: {message}").into());
        }
        // The Go transport accepts an empty/malformed outer success body and
        // decodes only its first JSON value; a JSON-string inner body is strict.
        let value = match serde_json::Deserializer::from_slice(&body)
            .into_iter::<Value>()
            .next()
        {
            Some(Ok(value)) => value,
            _ => return Ok(Value::Null),
        };
        if let Value::String(inner) = &value {
            if inner.trim().is_empty() {
                return Ok(value);
            }
            return Ok(serde_json::from_str(inner)?);
        }
        Ok(value)
    }
    pub async fn import_schedule(
        &self,
        date: &str,
        source: &str,
        stations: &[Station],
        trains: &[TrainInstance],
        stops: &BTreeMap<String, Vec<TrainStop>>,
    ) -> Result<()> {
        let (stations, trips, stops) = schedule_rows(stations, trains, stops, source);
        let import_id = format!("schedule-{}", random_id("train"));
        self.procedure(
            "begin_service_day_import",
            json!([import_id, date.trim(), source.trim()]),
        )
        .await?;
        let publish = async {
            for (kind, items, size) in [
                ("stations", stations, 250),
                ("trips", trips, 250),
                ("stops", stops, 1000),
            ] {
                for chunk in items.chunks(size) {
                    self.procedure(
                        "append_service_day_chunk",
                        json!([import_id, kind, go_json(&json!(chunk))?]),
                    )
                    .await?;
                }
            }
            self.procedure("commit_service_day_import", json!([import_id]))
                .await?;
            Ok::<_, crate::Error>(())
        }
        .await;
        if let Err(error) = publish {
            if let Err(abort) = self
                .procedure("abort_service_day_import", json!([import_id]))
                .await
            {
                return Err(crate::context(
                    format!("{error} (abort failed: {abort})"),
                    error,
                ));
            }
            return Err(error);
        }
        Ok(())
    }
}

pub fn first<'a>(values: &[&'a str]) -> &'a str {
    values
        .iter()
        .map(|v| v.trim())
        .find(|v| !v.is_empty())
        .unwrap_or("")
}
fn path_escape(value: &str) -> String {
    value
        .bytes()
        .map(|byte| {
            if byte.is_ascii_alphanumeric() || b"-_.~$&+:=@".contains(&byte) {
                (byte as char).to_string()
            } else {
                format!("%{byte:02X}")
            }
        })
        .collect()
}
fn schedule_rows(
    stations: &[Station],
    trains: &[TrainInstance],
    stops: &BTreeMap<String, Vec<TrainStop>>,
    source: &str,
) -> (Vec<Value>, Vec<Value>, Vec<Value>) {
    let mut by_id: HashMap<String, Station> = HashMap::new();
    for station in stations {
        let name = station.name.trim();
        if name.is_empty() {
            continue;
        }
        let id = if station.id.trim().is_empty() {
            station_id(name)
        } else {
            station.id.trim().into()
        };
        let existing = by_id.entry(id.clone()).or_default();
        existing.id = id;
        existing.name = first(&[name, &existing.name]).into();
        existing.normalized_key = first(&[
            &station.normalized_key,
            &existing.normalized_key,
            &normalize_station(name),
        ])
        .into();
        if station.latitude.is_some() {
            existing.latitude = station.latitude;
        }
        if station.longitude.is_some() {
            existing.longitude = station.longitude;
        }
    }
    let mut trips = Vec::new();
    for train in trains {
        let mut train_stops = stops.get(&train.id).cloned().unwrap_or_default();
        train_stops.sort_by(|a, b| a.seq.cmp(&b.seq).then(a.station_name.cmp(&b.station_name)));
        let mut rows = Vec::new();
        for stop in train_stops {
            let name = stop.station_name.trim();
            if name.is_empty() {
                continue;
            }
            let id = if stop.station_id.trim().is_empty() {
                station_id(name)
            } else {
                stop.station_id.trim().into()
            };
            let existing = by_id.entry(id.clone()).or_default();
            existing.id = id.clone();
            existing.name = first(&[name, &existing.name]).into();
            existing.normalized_key =
                first(&[&existing.normalized_key, &normalize_station(name)]).into();
            if stop.latitude.is_some() {
                existing.latitude = stop.latitude;
            }
            if stop.longitude.is_some() {
                existing.longitude = stop.longitude;
            }
            let mut row = json!({"trainInstanceId":train.id,"stationId":id,"stationName":name,"seq":stop.seq});
            if let Some(value) = stop.latitude {
                row["latitude"] = json!(value);
            }
            if let Some(value) = stop.longitude {
                row["longitude"] = json!(value);
            }
            if let Some(value) = stop.arrival_at {
                row["arrivalAt"] = json!(value.seconds());
            }
            if let Some(value) = stop.departure_at {
                row["departureAt"] = json!(value.seconds());
            }
            rows.push(row);
        }
        trips.push((json!({"id":train.id,"serviceDate":train.service_date,"fromStation":train.from_station,"toStation":train.to_station,"departureAt":train.departure_at.seconds(),"arrivalAt":train.arrival_at.seconds(),"sourceVersion":first(&[&train.source_version,source])}),rows));
    }
    let mut stations: Vec<_> = by_id.into_values().collect();
    stations.sort_by(|a, b| a.name.cmp(&b.name).then(a.id.cmp(&b.id)));
    trips.sort_by(|(a, _), (b, _)| {
        a["departureAt"]
            .as_str()
            .cmp(&b["departureAt"].as_str())
            .then(a["id"].as_str().cmp(&b["id"].as_str()))
    });
    let mut train_rows = Vec::new();
    let mut stop_rows = Vec::new();
    for (row, stops) in trips {
        train_rows.push(row);
        stop_rows.extend(stops);
    }
    (
        stations
            .into_iter()
            .map(|v| serde_json::to_value(v).unwrap())
            .collect(),
        train_rows,
        stop_rows,
    )
}
