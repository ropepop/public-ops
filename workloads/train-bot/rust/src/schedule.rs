use crate::{
    Result, cache::ScheduleCache, config::Config, domain::*, spacetime::Database, time::Time,
};
use chrono::{Duration, NaiveDate, Offset, TimeZone};
use chrono_tz::Tz;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashSet},
    path::{Path, PathBuf},
    sync::{Arc, RwLock},
};

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccessContext {
    pub requested_service_date: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub effective_service_date: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub loaded_service_date: String,
    pub fallback_active: bool,
    pub cutoff_hour: i64,
    pub available: bool,
    pub same_day_fresh: bool,
}
#[derive(Default)]
struct Status {
    available: bool,
    error: Option<String>,
    last_loaded: Time,
    loaded_date: String,
}

pub struct Schedule {
    pub cache: Arc<ScheduleCache>,
    pub db: Arc<Database>,
    pub dir: PathBuf,
    pub zone: Tz,
    pub cutoff_hour: i64,
    status: RwLock<Status>,
}
impl Schedule {
    pub fn new(cfg: &Config, cache: Arc<ScheduleCache>, db: Arc<Database>) -> Self {
        Self {
            cache,
            db,
            dir: PathBuf::from(&cfg.schedule_dir),
            zone: cfg.timezone.parse().unwrap_or(chrono_tz::UTC),
            cutoff_hour: cfg.scraper_daily_hour,
            status: RwLock::new(Status::default()),
        }
    }
    pub async fn load_for_access(&self, now: Time) -> Result<()> {
        let date = now.with_timezone(&self.zone).date_naive();
        let result = self.load_date(&date.to_string()).await;
        if result.is_ok() || now >= local_time(self.zone, date, self.cutoff_hour as u32, 0, 0) {
            return result;
        }
        let previous = date
            .pred_opt()
            .ok_or("previous service date unavailable")?
            .to_string();
        if self.load_date(&previous).await.is_ok() {
            let mut state = self.status.write().unwrap();
            if state.available && state.loaded_date == previous {
                state.error = result.err().map(|e| e.to_string());
            }
            return Ok(());
        }
        result
    }
    pub async fn load_date(&self, date: &str) -> Result<()> {
        if self.cache.trains(date).is_ok_and(|items| usable(&items)) {
            self.set_loaded(date, None);
            return Ok(());
        }
        let result = match load_snapshot(&self.dir.join(format!("{date}.json")), date) {
            Err(error) => Err(crate::context(
                format!("load schedule {date} failed: {error}"),
                error,
            )),
            Ok((source, trains, stops)) => self
                .import(date, &source, &trains, &stops)
                .await
                .map_err(|e| crate::context(format!("persist schedule: {e}"), e)),
        };
        match result {
            Ok(()) => {
                self.set_loaded(date, None);
                Ok(())
            }
            Err(error) => {
                if self.cache.trains(date).is_ok_and(|items| usable(&items)) {
                    self.set_loaded(date, Some(error.to_string()));
                    return Ok(());
                }
                let mut state = self.status.write().unwrap();
                state.available = false;
                state.error = Some(error.to_string());
                state.loaded_date.clear();
                Err(error)
            }
        }
    }
    pub async fn import(
        &self,
        date: &str,
        source: &str,
        trains: &[TrainInstance],
        stops: &BTreeMap<String, Vec<TrainStop>>,
    ) -> Result<()> {
        self.db
            .import_schedule(date, source, &[], trains, stops)
            .await?;
        self.cache.import(date, source, trains, stops)
    }
    fn set_loaded(&self, date: &str, error: Option<String>) {
        *self.status.write().unwrap() = Status {
            available: true,
            error,
            last_loaded: Time::now().utc(),
            loaded_date: date.into(),
        };
    }
    pub fn availability(&self) -> (bool, Option<String>) {
        let s = self.status.read().unwrap();
        (s.available, s.error.clone())
    }
    pub fn last_loaded(&self) -> Time {
        self.status.read().unwrap().last_loaded
    }
    pub fn loaded_date(&self) -> String {
        self.status.read().unwrap().loaded_date.clone()
    }
    pub fn access(&self, now: Time) -> AccessContext {
        let date = now.with_timezone(&self.zone).date_naive();
        let state = self.status.read().unwrap();
        let mut result = AccessContext {
            requested_service_date: date.to_string(),
            loaded_service_date: state.loaded_date.clone(),
            cutoff_hour: self.cutoff_hour,
            ..Default::default()
        };
        if !state.available {
            return result;
        }
        if state.loaded_date == result.requested_service_date {
            result.available = true;
            result.same_day_fresh = true;
            result.effective_service_date = result.requested_service_date.clone();
        } else if now < local_time(self.zone, date, self.cutoff_hour as u32, 0, 0)
            && date
                .pred_opt()
                .is_some_and(|day| day.to_string() == state.loaded_date)
        {
            result.available = true;
            result.fallback_active = true;
            result.effective_service_date = state.loaded_date.clone();
        }
        result
    }
    pub fn require_date(&self, now: Time) -> Result<String> {
        let access = self.access(now);
        if !access.available || access.effective_service_date.is_empty() {
            return Err("schedule unavailable".into());
        }
        Ok(access.effective_service_date)
    }
    pub fn all_trains(&self, now: Time) -> Result<Vec<TrainInstance>> {
        self.cache.trains(&self.require_date(now)?)
    }
    pub fn all_stops(&self, now: Time) -> Result<Vec<TrainStop>> {
        let mut result = Vec::new();
        for train in self.all_trains(now)? {
            result.extend(self.cache.stops(&train.id)?);
        }
        Ok(result)
    }
    pub fn train(&self, id: &str) -> Result<Option<TrainInstance>> {
        self.cache.train(id)
    }
    pub fn station(&self, now: Time, id: &str) -> Result<Option<Station>> {
        self.require_date(now)?;
        self.cache.station(id)
    }
    pub fn stations(&self, now: Time) -> Result<Vec<Station>> {
        self.cache.stations(&self.require_date(now)?)
    }
    pub fn window(&self, now: Time, window: &str) -> Result<Vec<TrainInstance>> {
        let date = self.require_date(now)?;
        let (start, end) = match window {
            "now" => (now - Duration::minutes(15), now + Duration::minutes(15)),
            "next_hour" => (now, now + Duration::hours(1)),
            "today" => (
                now - Duration::minutes(30),
                local_time(
                    self.zone,
                    now.with_timezone(&self.zone).date_naive(),
                    23,
                    59,
                    59,
                ),
            ),
            _ => return Err(format!("unsupported window {window}").into()),
        };
        self.cache.trains_window(&date, start, end)
    }
    pub fn station_range(
        &self,
        now: Time,
        id: &str,
        start: Time,
        end: Time,
    ) -> Result<Vec<StationWindowTrain>> {
        let date = self.require_date(now)?;
        if end < start {
            return Ok(Vec::new());
        }
        self.cache.station_window(&date, id, start, end)
    }
    pub fn station_window(
        &self,
        now: Time,
        id: &str,
        duration: Duration,
    ) -> Result<Vec<StationWindowTrain>> {
        let duration = if duration <= Duration::zero() {
            Duration::hours(3)
        } else {
            duration
        };
        self.cache
            .station_window(&self.require_date(now)?, id, now, now + duration)
    }
    pub fn route_window(
        &self,
        now: Time,
        from: &str,
        to: &str,
        duration: Duration,
    ) -> Result<Vec<RouteWindowTrain>> {
        let duration = if duration <= Duration::zero() {
            Duration::hours(18)
        } else {
            duration
        };
        self.cache.route_window(
            &self.require_date(now)?,
            from,
            to,
            now - Duration::minutes(30),
            now + duration,
        )
    }
    pub fn destinations(&self, now: Time, from: &str) -> Result<Vec<Station>> {
        self.cache.destinations(&self.require_date(now)?, from)
    }
    pub fn terminals(&self, now: Time, from: &str) -> Result<Vec<Station>> {
        self.cache
            .terminal_destinations(&self.require_date(now)?, from)
    }
}
fn usable(trains: &[TrainInstance]) -> bool {
    !trains.is_empty()
        && !trains
            .iter()
            .any(|train| train.source_version.contains("vivi_pdf"))
}

// Go time.Date selects the offset by looking up the wall clock as UTC first,
// then correcting it once. This also preserves its daylight-saving gap/fold choice.
pub fn local_time(zone: Tz, date: NaiveDate, hour: u32, minute: u32, second: u32) -> Time {
    let wall = date.and_hms_opt(hour, minute, second).unwrap();
    let initial = zone.offset_from_utc_datetime(&wall).fix().local_minus_utc();
    let candidate = wall - Duration::seconds(i64::from(initial));
    let corrected = zone
        .offset_from_utc_datetime(&candidate)
        .fix()
        .local_minus_utc();
    zone.from_utc_datetime(&(wall - Duration::seconds(i64::from(corrected))))
        .into()
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Snapshot {
    #[serde(deserialize_with = "crate::bundles::null_default")]
    pub source_version: String,
    #[serde(deserialize_with = "crate::bundles::null_default")]
    pub trains: Vec<SnapshotTrain>,
}
#[derive(Default, Deserialize)]
#[serde(default)]
pub struct SnapshotTrain {
    #[serde(deserialize_with = "crate::bundles::null_default")]
    pub id: String,
    #[serde(deserialize_with = "crate::bundles::null_default")]
    pub service_date: String,
    #[serde(deserialize_with = "crate::bundles::null_default")]
    pub from_station: String,
    #[serde(deserialize_with = "crate::bundles::null_default")]
    pub to_station: String,
    #[serde(deserialize_with = "crate::bundles::null_default")]
    pub departure_at: String,
    #[serde(deserialize_with = "crate::bundles::null_default")]
    pub arrival_at: String,
    #[serde(deserialize_with = "crate::bundles::null_default")]
    pub stops: Vec<SnapshotStop>,
}
#[derive(Default, Deserialize)]
#[serde(default)]
pub struct SnapshotStop {
    #[serde(deserialize_with = "crate::bundles::null_default")]
    pub station_name: String,
    #[serde(deserialize_with = "crate::bundles::null_default")]
    pub seq: i64,
    #[serde(deserialize_with = "crate::bundles::null_default")]
    pub arrival_at: String,
    #[serde(deserialize_with = "crate::bundles::null_default")]
    pub departure_at: String,
    #[serde(deserialize_with = "crate::bundles::null_default")]
    pub latitude: Option<f64>,
    #[serde(deserialize_with = "crate::bundles::null_default")]
    pub longitude: Option<f64>,
}
pub type ImportedSchedule = (String, Vec<TrainInstance>, BTreeMap<String, Vec<TrainStop>>);
pub fn load_snapshot(path: &Path, expected: &str) -> Result<ImportedSchedule> {
    let raw = std::fs::read(path).map_err(|e| format!("read snapshot: {e}"))?;
    let mut snapshot: Snapshot =
        serde_json::from_slice(&raw).map_err(|e| format!("decode snapshot: {e}"))?;
    if snapshot.source_version.contains("vivi_pdf") {
        return Err("schedule uses retired PDF source".into());
    }
    if snapshot.source_version.is_empty() {
        snapshot.source_version = "snapshot-unknown".into();
    }
    for train in &snapshot.trains {
        if !expected.is_empty() && train.service_date != expected {
            return Err(format!(
                "train {} has service_date {} (expected {expected})",
                train.id, train.service_date
            )
            .into());
        }
    }
    snapshot.into_domain()
}
impl Snapshot {
    pub fn into_domain(self) -> Result<ImportedSchedule> {
        let mut trains = Vec::new();
        let mut stops = BTreeMap::new();
        for train in self.trains {
            let dep = train
                .departure_at
                .parse::<Time>()
                .map_err(|e| format!("parse departure for {}: {e}", train.id))?;
            let arr = train
                .arrival_at
                .parse::<Time>()
                .map_err(|e| format!("parse arrival for {}: {e}", train.id))?;
            if train.id.trim().is_empty() || train.service_date.trim().is_empty() {
                return Err("invalid train with empty id/service_date".into());
            }
            trains.push(TrainInstance {
                id: train.id.trim().into(),
                service_date: train.service_date.trim().into(),
                from_station: train.from_station.trim().into(),
                to_station: train.to_station.trim().into(),
                departure_at: dep,
                arrival_at: arr,
                source_version: self.source_version.trim().into(),
            });
            let mut items = Vec::new();
            let mut sequences = HashSet::new();
            for stop in train.stops {
                if stop.station_name.trim().is_empty() {
                    continue;
                }
                if !sequences.insert(stop.seq) {
                    return Err(format!(
                        "train {} has duplicate stop sequence {}",
                        train.id, stop.seq
                    )
                    .into());
                }
                let mut item = TrainStop {
                    train_instance_id: train.id.trim().into(),
                    station_name: stop.station_name.trim().into(),
                    seq: stop.seq,
                    latitude: stop.latitude,
                    longitude: stop.longitude,
                    ..Default::default()
                };
                if !stop.arrival_at.is_empty() {
                    item.arrival_at = Some(
                        stop.arrival_at
                            .parse()
                            .map_err(|e| format!("parse stop arrival for {}: {e}", train.id))?,
                    );
                }
                if !stop.departure_at.is_empty() {
                    item.departure_at = Some(
                        stop.departure_at
                            .parse()
                            .map_err(|e| format!("parse stop departure for {}: {e}", train.id))?,
                    );
                }
                items.push(item);
            }
            stops.insert(train.id.trim().to_string(), items);
        }
        Ok((self.source_version, trains, stops))
    }
}
