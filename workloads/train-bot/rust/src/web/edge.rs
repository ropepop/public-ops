use crate::{Result, bundles::null_default, time::Time};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, path::PathBuf, sync::Mutex};
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct State {
    #[serde(deserialize_with = "null_default")]
    catalog_version: u64,
    #[serde(
        deserialize_with = "null_default",
        skip_serializing_if = "String::is_empty"
    )]
    loaded_service_date: String,
    #[serde(
        deserialize_with = "null_default",
        skip_serializing_if = "String::is_empty"
    )]
    #[serde(rename = "loadedScheduleId")]
    loaded_schedule_id: String,
    #[serde(deserialize_with = "null_default")]
    schedule_root: u64,
    #[serde(deserialize_with = "null_default")]
    dashboard_reports_root: u64,
    #[serde(deserialize_with = "null_default")]
    network_sightings_root: u64,
    #[serde(deserialize_with = "null_default")]
    incidents_list_root: u64,
    #[serde(
        deserialize_with = "null_default",
        skip_serializing_if = "BTreeMap::is_empty"
    )]
    train_version: BTreeMap<String, u64>,
    #[serde(
        deserialize_with = "null_default",
        skip_serializing_if = "BTreeMap::is_empty"
    )]
    station_version: BTreeMap<String, u64>,
    #[serde(
        deserialize_with = "null_default",
        skip_serializing_if = "BTreeMap::is_empty"
    )]
    incident_version: BTreeMap<String, u64>,
}
impl State {
    fn normalize(&mut self) {
        for v in [
            &mut self.catalog_version,
            &mut self.schedule_root,
            &mut self.dashboard_reports_root,
            &mut self.network_sightings_root,
            &mut self.incidents_list_root,
        ] {
            if *v == 0 {
                *v = 1
            }
        }
    }
}
pub struct EdgeCache {
    state: Mutex<State>,
    path: PathBuf,
    pub ttl: i64,
    seed: String,
}
#[derive(Default, Clone)]
pub struct Route {
    pub kind: &'static str,
    pub key: String,
    pub limit: i64,
}
impl Route {
    pub fn new(kind: &'static str, key: &str) -> Self {
        Self {
            kind,
            key: key.trim().into(),
            limit: 0,
        }
    }
    pub fn private(&self) -> bool {
        matches!(self.kind, "public_incidents" | "public_incident_detail")
    }
    pub fn allowed(&self, key: &str) -> bool {
        key == "cv"
            || match self.kind {
                "messages" => key == "lang",
                "public_dashboard" | "public_incidents" => key == "limit",
                "public_station_search" => key == "q",
                _ => false,
            }
    }
}
impl EdgeCache {
    pub fn new(path: &str, ttl: i64, seed: &str) -> Result<Self> {
        let path = PathBuf::from(path.trim());
        let mut state = State::default();
        if !path.as_os_str().is_empty() {
            match std::fs::read(&path) {
                Ok(bytes) if !bytes.is_empty() => {
                    state = serde_json::from_slice::<Option<State>>(&bytes)
                        .map_err(|e| format!("decode public edge cache state: {e}"))?
                        .unwrap_or_default()
                }
                Ok(_) => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => return Err(format!("read public edge cache state: {e}").into()),
            }
        }
        state.normalize();
        Ok(Self {
            state: Mutex::new(state),
            path,
            ttl: if ttl <= 0 || ttl > 60 { 60 } else { ttl },
            seed: seed.trim().into(),
        })
    }
    fn save(&self, state: &State) -> Result<()> {
        if self.path.as_os_str().is_empty() {
            return Ok(());
        }
        if let Some(parent) = self.path.parent().filter(|p| !p.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent)?
        }
        let temp = PathBuf::from(format!("{}.tmp", self.path.display()));
        let body = telegramweb::signing::go_serialize(state)?;
        std::fs::write(&temp, body)?;
        std::fs::rename(temp, &self.path)?;
        Ok(())
    }
    pub fn sync_schedule(&self, date: &str, id: &str) {
        let date = date.trim();
        if date.is_empty() {
            return;
        }
        let id = if id.trim().is_empty() {
            date
        } else {
            id.trim()
        };
        let mut s = self.state.lock().unwrap();
        s.normalize();
        if s.loaded_service_date == date && s.loaded_schedule_id == id {
            return;
        }
        s.loaded_service_date = date.into();
        s.loaded_schedule_id = id.into();
        bump(&mut s.schedule_root);
        bump(&mut s.incidents_list_root);
        s.train_version.clear();
        s.station_version.clear();
        s.incident_version.clear();
        let _ = self.save(&s);
    }
    pub fn report(&self, train: &str, incident: &str) {
        let mut s = self.state.lock().unwrap();
        s.normalize();
        bump(&mut s.dashboard_reports_root);
        bump_key(&mut s.train_version, train);
        bump_key(&mut s.incident_version, incident);
        bump(&mut s.incidents_list_root);
        let _ = self.save(&s);
    }
    pub fn sighting(&self, station: &str, train: &str, incident: &str) {
        let mut s = self.state.lock().unwrap();
        s.normalize();
        bump(&mut s.network_sightings_root);
        bump_key(&mut s.station_version, station);
        bump_key(&mut s.train_version, train);
        bump_key(&mut s.incident_version, incident);
        bump(&mut s.incidents_list_root);
        let _ = self.save(&s);
    }
    pub fn incident(&self, incident: &str) {
        let mut s = self.state.lock().unwrap();
        s.normalize();
        bump_key(&mut s.incident_version, incident);
        bump(&mut s.incidents_list_root);
        let _ = self.save(&s);
    }
    pub fn version(&self, route: &Route) -> String {
        let mut s = self.state.lock().unwrap();
        s.normalize();
        let root = s.schedule_root.to_string();
        let parts = match route.kind {
            "messages" => vec![
                s.catalog_version.to_string(),
                self.seed.clone(),
                route.key.to_uppercase(),
            ],
            "public_dashboard" => vec![
                root,
                s.dashboard_reports_root.to_string(),
                route.limit.max(0).to_string(),
            ],
            "public_service_day_trains" => vec![root, s.dashboard_reports_root.to_string()],
            "public_network_map" => vec![root, s.network_sightings_root.to_string()],
            "public_station_search" => vec![root, route.key.to_lowercase()],
            "public_station_departures" => vec![
                root,
                route.key.clone(),
                s.station_version
                    .get(&route.key)
                    .copied()
                    .unwrap_or(0)
                    .to_string(),
            ],
            "public_train" | "public_train_stops" => vec![
                root,
                route.key.clone(),
                s.train_version
                    .get(&route.key)
                    .copied()
                    .unwrap_or(0)
                    .to_string(),
            ],
            "public_incidents" => vec![
                s.incidents_list_root.to_string(),
                route.limit.max(0).to_string(),
            ],
            "public_incident_detail" => vec![
                root,
                route.key.clone(),
                s.incident_version
                    .get(&route.key)
                    .copied()
                    .unwrap_or(0)
                    .to_string(),
            ],
            _ => return hash(&["public"]),
        };
        let mut all = vec![route.kind];
        all.extend(parts.iter().map(String::as_str));
        hash(&all)
    }
}
fn bump(n: &mut u64) {
    *n = if *n == 0 { 1 } else { n.wrapping_add(1) }
}
fn bump_key(items: &mut BTreeMap<String, u64>, key: &str) {
    let key = key.trim();
    if !key.is_empty() {
        bump(items.entry(key.into()).or_default())
    }
}
pub fn hash(parts: &[&str]) -> String {
    Sha256::digest(parts.join("\0").as_bytes())[..8]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
pub fn redact(value: &mut Value) {
    match value {
        Value::Object(item) => {
            item.remove("sourceVersion");
            if let Some(Value::Object(schedule)) = item.get_mut("schedule") {
                let mut out = serde_json::Map::new();
                if let Some(Value::Bool(available)) = schedule.get("available") {
                    out.insert("available".into(), json!(available));
                }
                if let Some(date) = schedule
                    .get("effectiveServiceDate")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    out.insert("effectiveServiceDate".into(), json!(date));
                }
                *schedule = out;
            }
            if let Some(date) = item
                .get("generatedAt")
                .and_then(Value::as_str)
                .and_then(|s| s.trim().parse::<Time>().ok())
            {
                item.insert("generatedAt".into(), json!(date.seconds()));
            }
            for key in ["latitude", "longitude"] {
                if let Some(coordinate) = item.get(key).and_then(Value::as_f64) {
                    item.insert(
                        key.into(),
                        json!((coordinate * 100000.0).round() / 100000.0),
                    );
                }
            }
            if let Some(signal) = item.remove("signal")
                && item.contains_key("at")
                && item.contains_key("count")
                && !item.contains_key("eventLabel")
            {
                let label = match signal.as_str().unwrap_or_default() {
                    "INSPECTION_STARTED" => "Inspection started",
                    "INSPECTION_IN_MY_CAR" => "Inspection in carriage",
                    "INSPECTION_ENDED" => "Inspection ended",
                    s => s,
                };
                item.insert("eventLabel".into(), json!(label));
            }
            for child in item.values_mut() {
                redact(child)
            }
        }
        Value::Array(items) => {
            for child in items {
                redact(child)
            }
        }
        Value::Number(number) => {
            if let Some(value_float) = number.as_f64() {
                *value = json!(value_float);
            }
        }
        _ => {}
    }
}
