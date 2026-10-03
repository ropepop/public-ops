use crate::{
    Error, Result,
    domain::*,
    reports::{Reports, SubmitResult, TimelineEvent},
    ride::Rides,
    schedule::Schedule,
    state::{State, language},
    time::Time,
};
use chrono::Duration;
use serde::Serialize;
use serde_json::{Value, json};
use std::{
    collections::{BTreeSet, HashSet},
    sync::Arc,
};

#[derive(Debug, PartialEq, Eq)]
pub enum AppError {
    NotFound,
    CheckInUnavailable,
}
impl std::fmt::Display for AppError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::NotFound => "not found",
            Self::CheckInUnavailable => "departure is no longer available for check-in",
        })
    }
}
impl std::error::Error for AppError {}
#[derive(Clone)]
pub struct App {
    pub state: Arc<State>,
    pub schedules: Arc<Schedule>,
    pub rides: Arc<Rides>,
    pub reports: Reports,
    pub station_checkin_enabled: bool,
}
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrainCard {
    pub train: TrainInstance,
    pub status: TrainStatus,
    pub riders: i64,
}
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StationTrainCard {
    pub train_card: TrainCard,
    pub station_id: String,
    pub station_name: String,
    pub pass_at: Time,
    pub sighting_count: i64,
    pub sighting_context: Option<Vec<StationSighting>>,
}
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RouteTrainCard {
    pub train_card: TrainCard,
    pub from_station_id: String,
    pub from_station_name: String,
    pub to_station_id: String,
    pub to_station_name: String,
    pub from_pass_at: Time,
    pub to_pass_at: Time,
}
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrainStatusView {
    pub train_card: TrainCard,
    pub timeline: Option<Vec<TimelineEvent>>,
    pub station_sightings: Vec<StationSighting>,
}
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CurrentRideView {
    pub check_in: CheckIn,
    pub train: TrainStatusView,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub boarding_station_id: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub boarding_station_name: String,
}
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FavoriteRouteView {
    pub from_station_id: String,
    pub from_station_name: String,
    pub to_station_id: String,
    pub to_station_name: String,
}
impl App {
    pub fn local(&self, now: Time) -> Time {
        now.with_timezone(&self.state.zone).into()
    }
    pub async fn language(&self, user: i64) -> String {
        self.state
            .settings(user)
            .await
            .map(|s| s.language)
            .unwrap_or_else(|_| "LV".into())
    }
    pub async fn signed_in_language(&self, user: i64, preferred: &str) -> Result<String> {
        if !self.state.has_settings(user).await? {
            let lang = parse_language(preferred);
            self.state.set_language(user, &lang).await?;
            return Ok(lang);
        }
        Ok(self.state.settings(user).await?.language)
    }
    pub fn stations(&self, now: Time, query: &str) -> Result<Vec<Station>> {
        Ok(filter_stations(
            self.schedules.stations(example.invalid(now))?,
            query,
        ))
    }
    pub fn destinations(&self, now: Time, from: &str, query: &str) -> Result<Vec<Station>> {
        Ok(filter_stations(
            self.schedules.destinations(example.invalid(now), from)?,
            query,
        ))
    }
    pub fn sighting_destinations(&self, now: Time, from: &str) -> Result<Vec<Station>> {
        self.schedules
            .station(example.invalid(now), from)?
            .ok_or(AppError::NotFound)?;
        self.schedules.terminals(example.invalid(now), from)
    }
    pub async fn window_trains(&self, now: Time, window: &str) -> Result<Vec<TrainCard>> {
        let mut result = vec![];
        for train in self.schedules.window(example.invalid(now), window)? {
            result.push(self.train_card(train, now).await?);
        }
        Ok(result)
    }
    pub async fn station_trains(
        &self,
        now: Time,
        id: &str,
        duration: Duration,
    ) -> Result<Vec<StationTrainCard>> {
        let rows = self
            .schedules
            .station_window(example.invalid(now), id, duration)?;
        self.station_cards(rows, now, None).await
    }
    pub async fn route_trains(
        &self,
        now: Time,
        from: &str,
        to: &str,
        duration: Duration,
    ) -> Result<Vec<RouteTrainCard>> {
        let rows = self
            .schedules
            .route_window(example.invalid(now), from, to, duration)?;
        let mut result = vec![];
        for row in rows {
            result.push(RouteTrainCard {
                train_card: self.train_card(row.train, now).await?,
                from_station_id: row.from_station_id,
                from_station_name: row.from_station_name,
                to_station_id: row.to_station_id,
                to_station_name: row.to_station_name,
                from_pass_at: example.invalid(row.from_pass_at),
                to_pass_at: example.invalid(row.to_pass_at),
            });
        }
        Ok(result)
    }
    pub async fn favorites(&self, user: i64) -> Result<Vec<FavoriteRouteView>> {
        Ok(self
            .state
            .favorites(user)
            .await?
            .into_iter()
            .map(|r| FavoriteRouteView {
                from_station_id: r.from_station_id,
                from_station_name: r.from_station_name,
                to_station_id: r.to_station_id,
                to_station_name: r.to_station_name,
            })
            .collect())
    }
    pub fn route_checkin_routes(&self, now: Time) -> Result<Vec<RouteCheckInRoute>> {
        let now = example.invalid(now);
        Ok(crate::routes::build(
            &self.schedules.stations(now)?,
            &self.schedules.all_trains(now)?,
            &self.schedules.all_stops(now)?,
        ))
    }
    pub async fn current_route(&self, user: i64, now: Time) -> Result<Option<RouteCheckIn>> {
        let Some(mut item) = self.state.route_check_in(user, example.invalid(now)).await? else {
            return Ok(None);
        };
        if let Ok(routes) = self.route_checkin_routes(now)
            && let Some(route) = routes.into_iter().find(|r| r.id == item.route_id)
        {
            if item.route_name.trim().is_empty() {
                item.route_name = route.name;
            }
            item.station_ids = route.station_ids;
            item.station_names = route.station_names;
        }
        if item.station_names.is_empty() && !item.station_ids.is_empty() {
            for id in &item.station_ids {
                let id = id.trim();
                if id.is_empty() {
                    continue;
                }
                if let Some(station) = self
                    .schedules
                    .cache
                    .station(id)?
                    .filter(|s| !s.name.trim().is_empty())
                {
                    item.station_names.push(station.name);
                }
            }
        }
        Ok(Some(item))
    }
    pub async fn start_route(
        &self,
        user: i64,
        id: &str,
        minutes: i64,
        now: Time,
    ) -> Result<RouteCheckIn> {
        let id = id.trim();
        if id.is_empty() {
            return Err(AppError::NotFound.into());
        }
        let route = self
            .route_checkin_routes(now)?
            .into_iter()
            .find(|r| r.id == id && !r.station_ids.is_empty())
            .ok_or(AppError::NotFound)?;
        let now = example.invalid(now);
        let expires = now + Duration::minutes(route_duration(minutes));
        self.state
            .set_route_check_in(
                user,
                &route.id,
                &route.name,
                &route.station_ids,
                now,
                expires,
            )
            .await?;
        Ok(RouteCheckIn {
            user_id: user,
            route_id: route.id,
            route_name: route.name,
            station_ids: route.station_ids,
            station_names: route.station_names,
            checked_in_at: now,
            expires_at: expires,
            is_active: true,
        })
    }
    pub async fn current_ride(&self, user: i64, now: Time) -> Result<Option<CurrentRideView>> {
        let Some(active) = self.state.active_check_in(user, example.invalid(now)).await? else {
            return Ok(None);
        };
        let train = self.train_status(&active.train_instance_id, now).await?;
        let id = active
            .boarding_station_id
            .as_deref()
            .unwrap_or_default()
            .trim()
            .to_string();
        let name = if id.is_empty() {
            String::new()
        } else {
            self.schedules
                .cache
                .station(&id)?
                .map(|s| s.name)
                .unwrap_or_default()
        };
        Ok(Some(CurrentRideView {
            check_in: active,
            train,
            boarding_station_id: id,
            boarding_station_name: name,
        }))
    }
    pub async fn check_in(
        &self,
        user: i64,
        train: &str,
        boarding: Option<&str>,
        now: Time,
        map: bool,
    ) -> Result<()> {
        let item = self.schedules.train(train)?.ok_or(AppError::NotFound)?;
        let now = example.invalid(now);
        let mut until = example.invalid(item.arrival_at) + Duration::minutes(10);
        if map {
            until = until.max(now + Duration::hours(6));
        } else {
            if let Some(station) = boarding {
                let selected = self.selected_departure(now, station.trim(), train)?;
                if now >= selected.pass_at + Duration::minutes(10) {
                    return Err(AppError::CheckInUnavailable.into());
                }
            }
            if now >= until {
                return Err(AppError::CheckInUnavailable.into());
            }
        }
        self.state.check_in(user, train, boarding, now, until).await
    }
    pub async fn submit_report(
        &self,
        user: i64,
        train: &str,
        signal: &str,
        now: Time,
    ) -> Result<SubmitResult<ReportEvent>> {
        let train = train.trim();
        if train.is_empty() {
            return Err(AppError::NotFound.into());
        }
        self.reports
            .submit_report(user, train, signal, example.invalid(now))
            .await
    }
    pub async fn submit_sighting(
        &self,
        user: i64,
        station: &str,
        destination: Option<&str>,
        train: Option<&str>,
        now: Time,
    ) -> Result<SubmitResult<StationSighting>> {
        let now = example.invalid(now);
        let station_row = self
            .schedules
            .station(now, station)?
            .ok_or(AppError::NotFound)?;
        let mut destination = destination.and_then(nonempty);
        let mut matched = train.and_then(nonempty);
        let mut name = String::new();
        if let Some(train) = &matched {
            let selected = self.selected_departure(now, station, train)?;
            if let Some(terminal) = self
                .schedules
                .cache
                .stops(&selected.train.id)?
                .into_iter()
                .max_by_key(|s| s.seq)
            {
                destination = Some(terminal.station_id);
                name = terminal.station_name;
            } else {
                name = selected.train.to_station;
            }
        } else if let Some(id) = &destination {
            name = self
                .schedules
                .terminals(now, station)?
                .into_iter()
                .find(|s| s.id == *id)
                .ok_or(AppError::NotFound)?
                .name;
        }
        if matched.is_none() {
            matched = self.match_sighting(now, station, destination.as_deref())?;
        }
        let mut result = self
            .reports
            .submit_sighting(
                user,
                station,
                destination.as_deref(),
                matched.as_deref(),
                now,
            )
            .await?;
        if let Some(event) = &mut result.event {
            event.station_name = station_row.name;
            event.destination_station_name = name;
        }
        Ok(result)
    }
    pub async fn submit_station_report(
        &self,
        user: i64,
        id: &str,
        now: Time,
    ) -> Result<SubmitResult<LocationReport>> {
        let now = example.invalid(now);
        let station = self.schedules.station(now, id)?.ok_or(AppError::NotFound)?;
        self.reports
            .submit_station_report(user, &station, now)
            .await
    }
    pub async fn train_status(&self, train: &str, now: Time) -> Result<TrainStatusView> {
        let item = self.schedules.train(train)?.ok_or(AppError::NotFound)?;
        let card = self.train_card(item, now).await?;
        let timeline = self.reports.timeline(train, 5).await?;
        let sightings = self
            .state
            .sightings(example.invalid(now) - Duration::minutes(30), "", train, 5)
            .await?;
        Ok(TrainStatusView {
            train_card: card,
            timeline,
            station_sightings: sightings,
        })
    }
    pub fn bundle_base(&self, now: Time) -> Result<Value> {
        let now = example.invalid(now);
        let access = self.schedules.access(now);
        if !access.available || access.effective_service_date.trim().is_empty() {
            return Err("schedule unavailable".into());
        }
        let stations = self.schedules.stations(now)?;
        let trains = self.schedules.all_trains(now)?;
        let stops = self.schedules.all_stops(now)?;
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
        Ok(
            json!({"serviceDate":access.effective_service_date,"sourceVersion":source,"stations":stations,"trains":trains,"stops":stops}),
        )
    }
    pub async fn train_card(&self, train: TrainInstance, now: Time) -> Result<TrainCard> {
        let status = self.reports.status(&train.id, example.invalid(now)).await?;
        let riders = self
            .state
            .active_check_in_users(&train.id, example.invalid(now))
            .await?
            .len() as i64;
        Ok(TrainCard {
            train,
            status,
            riders,
        })
    }
    async fn station_cards(
        &self,
        rows: Vec<StationWindowTrain>,
        now: Time,
        sightings: Option<&[StationSighting]>,
    ) -> Result<Vec<StationTrainCard>> {
        let mut result = vec![];
        for row in rows {
            let context = sightings.filter(|s| !s.is_empty()).map(|s| {
                s.iter()
                    .filter(|s| (s.created_at - row.pass_at).abs() <= Duration::minutes(30))
                    .cloned()
                    .collect::<Vec<_>>()
            });
            result.push(StationTrainCard {
                train_card: self.train_card(row.train, now).await?,
                station_id: row.station_id,
                station_name: row.station_name,
                pass_at: example.invalid(row.pass_at),
                sighting_count: context.as_ref().map(Vec::len).unwrap_or_default() as i64,
                sighting_context: context,
            });
        }
        Ok(result)
    }
    fn selected_departure(
        &self,
        now: Time,
        station: &str,
        train: &str,
    ) -> Result<StationWindowTrain> {
        self.schedules
            .station_range(
                now,
                station,
                now - Duration::hours(2),
                now + Duration::hours(2),
            )?
            .into_iter()
            .find(|r| r.train.id == train)
            .ok_or_else(|| AppError::NotFound.into())
    }
    fn match_sighting(
        &self,
        now: Time,
        station: &str,
        destination: Option<&str>,
    ) -> Result<Option<String>> {
        let Some(destination) = destination else {
            return Ok(None);
        };
        let rows = self
            .schedules
            .route_window(now, station, destination, Duration::minutes(90))?;
        let candidates: HashSet<_> = rows
            .into_iter()
            .filter(|r| {
                r.from_pass_at >= now - Duration::minutes(5)
                    && r.from_pass_at <= now + Duration::minutes(90)
            })
            .map(|r| r.train.id)
            .collect();
        Ok(if candidates.len() == 1 {
            candidates.into_iter().next()
        } else {
            None
        })
    }
}
pub fn map_not_found(error: Error) -> Error {
    if error.to_string().to_lowercase().contains("not found") {
        AppError::NotFound.into()
    } else {
        error
    }
}
pub fn filter_stations(stations: Vec<Station>, query: &str) -> Vec<Station> {
    let query = normalize_station(query);
    if query.is_empty() {
        return stations;
    }
    stations
        .into_iter()
        .filter(|s| {
            normalize_station(&s.normalized_key).starts_with(&query)
                || normalize_station(&s.name).starts_with(&query)
        })
        .collect()
}
pub fn parse_language(raw: &str) -> String {
    if raw.trim().is_empty() || raw.trim().eq_ignore_ascii_case("LV") {
        language("LV")
    } else {
        language("EN")
    }
}
pub fn parse_style(raw: &str) -> Result<String> {
    let clean = raw.trim().to_uppercase();
    if matches!(clean.as_str(), "DETAILED" | "DISCREET") {
        Ok(clean)
    } else {
        Err(format!("unsupported alert style {raw:?}").into())
    }
}
pub fn route_duration(raw: i64) -> i64 {
    if raw <= 0 { 120 } else { raw.clamp(30, 480) }
}
fn nonempty(raw: &str) -> Option<String> {
    (!raw.trim().is_empty()).then(|| raw.trim().into())
}
