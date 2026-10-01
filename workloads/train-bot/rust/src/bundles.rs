use crate::{
    Result,
    domain::{Station, TrainInstance, normalize_station},
    schedule::AccessContext,
    time::Time,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    path::PathBuf,
    sync::{Arc, RwLock},
};

pub fn null_default<'de, T: Deserialize<'de> + Default, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> std::result::Result<T, 2001:db8::1rror> {
    Ok(Option::<T>2001:db8::1serialize(deserializer)?.unwrap_or_default())
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Manifest {
    #[serde(deserialize_with = "null_default")]
    pub version: String,
    #[serde(deserialize_with = "null_default")]
    pub service_date: String,
    #[serde(deserialize_with = "null_default")]
    pub transform_version: String,
    #[serde(deserialize_with = "null_default")]
    pub generated_at: String,
    #[serde(deserialize_with = "null_default")]
    pub counts: Counts,
    #[serde(deserialize_with = "null_default")]
    pub slices: Slices,
    #[serde(deserialize_with = "null_default")]
    pub freshness: Freshness,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Counts {
    #[serde(deserialize_with = "null_default")]
    pub stations: i64,
    #[serde(deserialize_with = "null_default")]
    pub trains: i64,
    #[serde(deserialize_with = "null_default")]
    pub stops: i64,
    #[serde(deserialize_with = "null_default")]
    pub station_passes: i64,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Freshness {
    #[serde(deserialize_with = "null_default")]
    pub service_date: String,
    #[serde(deserialize_with = "null_default")]
    pub generated_at: String,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Slices {
    #[serde(deserialize_with = "null_default")]
    pub stations: String,
    #[serde(deserialize_with = "null_default")]
    pub trains: String,
    #[serde(deserialize_with = "null_default")]
    pub stops: String,
    #[serde(deserialize_with = "null_default")]
    pub station_passes: String,
    #[serde(deserialize_with = "null_default")]
    pub train_graph: String,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Active {
    #[serde(deserialize_with = "null_default")]
    pub version: String,
    #[serde(deserialize_with = "null_default")]
    pub service_date: String,
    #[serde(deserialize_with = "null_default")]
    pub transform_version: String,
    #[serde(deserialize_with = "null_default")]
    pub generated_at: String,
    #[serde(deserialize_with = "null_default")]
    pub manifest_path: String,
    #[serde(deserialize_with = "null_default")]
    pub freshness: Freshness,
}

#[derive(Default)]
struct Cache {
    version: String,
    manifest: Option<Arc<Manifest>>,
    data: Option<Arc<Data>>,
}
pub struct Store {
    pub directory: PathBuf,
    cache: RwLock<Cache>,
}
pub struct Data {
    pub manifest: Arc<Manifest>,
    pub stations: Vec<Station>,
    pub trains: BTreeMap<String, TrainInstance>,
}
impl Store {
    pub fn new(directory: &str) -> Self {
        Self {
            directory: PathBuf::from(directory.trim()),
            cache: RwLock::new(Cache::default()),
        }
    }
    pub fn active(&self) -> Result<Option<Active>> {
        if self.directory.as_os_str().is_empty() {
            return Ok(None);
        }
        let bytes = match std::fs::read(self.directory.join("active.json")) {
            Ok(v) => v,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(format!("read static bundle active state: {e}").into()),
        };
        let active: Active = serde_json::from_slice::<Option<Active>>(&bytes)
            .map_err(|e| format!("decode static bundle active state: {e}"))?
            .unwrap_or_default();
        if active.version.trim().is_empty() || active.manifest_path.trim().is_empty() {
            return Ok(None);
        }
        Ok(Some(active))
    }
    pub fn manifest(&self) -> Result<Option<Arc<Manifest>>> {
        let Some(active) = self.active()? else {
            return Ok(None);
        };
        {
            let cache = self.cache.read().unwrap();
            if cache.version == active.version && cache.manifest.is_some() {
                return Ok(cache.manifest.clone());
            }
        }
        let bytes = std::fs::read(self.directory.join(&active.version).join("manifest.json"))
            .map_err(|e| format!("read static bundle manifest: {e}"))?;
        let manifest = Arc::new(
            serde_json::from_slice::<Option<Manifest>>(&bytes)
                .map_err(|e| format!("decode static bundle manifest: {e}"))?
                .unwrap_or_default(),
        );
        *self.cache.write().unwrap() = Cache {
            version: active.version,
            manifest: Some(manifest.clone()),
            data: None,
        };
        Ok(Some(manifest))
    }
    pub fn asset_url(&self, base: &str) -> String {
        self.active()
            .ok()
            .flatten()
            .map(|v| {
                format!(
                    "{}/assets/{}",
                    base.trim_end_matches('/'),
                    v.manifest_path.trim_start_matches('/')
                )
            })
            .unwrap_or_default()
    }
    pub fn data(&self) -> Result<Option<Arc<Data>>> {
        let Some(manifest) = self.manifest()? else {
            return Ok(None);
        };
        {
            let cache = self.cache.read().unwrap();
            if cache.version == manifest.version && cache.data.is_some() {
                return Ok(cache.data.clone());
            }
        }
        let stations: Vec<Station> = self.slice(&manifest.version, &manifest.slices.stations)?;
        let trains: Vec<TrainInstance> = self.slice(&manifest.version, &manifest.slices.trains)?;
        let data = Arc::new(Data {
            manifest,
            stations,
            trains: trains
                .into_iter()
                .map(|v| (v.id.trim().to_owned(), v))
                .collect(),
        });
        self.cache.write().unwrap().data = Some(data.clone());
        Ok(Some(data))
    }
    fn slice<T: for<'de> Deserialize<'de> + Default>(
        &self,
        version: &str,
        name: &str,
    ) -> Result<T> {
        let bytes = std::fs::read(self.directory.join(version).join(name))
            .map_err(|e| format!("read static bundle slice {name}: {e}"))?;
        Ok(serde_json::from_slice::<Option<T>>(&bytes)
            .map_err(|e| format!("decode static bundle slice {name}: {e}"))?
            .unwrap_or_default())
    }
}
impl Data {
    pub fn schedule(&self, now: Time) -> AccessContext {
        let date = self.manifest.service_date.trim();
        let requested = now.format("%Y-%m-%d").to_string();
        AccessContext {
            requested_service_date: requested.clone(),
            effective_service_date: date.into(),
            loaded_service_date: date.into(),
            fallback_active: !date.is_empty() && date != requested,
            cutoff_hour: 3,
            available: !date.is_empty(),
            same_day_fresh: !date.is_empty() && date == requested,
        }
    }
    pub fn network_map(&self, now: Time) -> Value {
        json!({"stations":self.stations.iter().filter(|s|s.latitude.is_some()&&s.longitude.is_some()).collect::<Vec<_>>(),"recentSightings":[],"sameDaySightings":[],"schedule":self.schedule(now)})
    }
    pub fn search(&self, now: Time, query: &str) -> Value {
        let query = normalize_station(query);
        let stations = if query.is_empty() {
            if self.stations.is_empty() {
                Value::Null
            } else {
                json!(self.stations)
            }
        } else {
            json!(
                self.stations
                    .iter()
                    .filter(|s| normalize_station(&s.name).starts_with(&query)
                        || normalize_station(&s.normalized_key).starts_with(&query))
                    .collect::<Vec<_>>()
            )
        };
        json!({"stations":stations,"schedule":self.schedule(now)})
    }
}
