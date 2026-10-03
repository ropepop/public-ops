use crate::{
    Error, Result, activity::MutationRejected, cache::ScheduleCache, domain::*,
    schedule::local_time, state::State, time::Time,
};
use chrono::{Duration, Timelike};
use serde::Serialize;
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    sync::Arc,
};
use telegramweb::signing::random_hex;

#[derive(Clone)]
pub struct Reports {
    pub state: Arc<State>,
    pub cache: Arc<ScheduleCache>,
    pub cooldown: Duration,
}
#[derive(Debug)]
pub struct RateLimit {
    pub reason: &'static str,
    pub remaining: Duration,
}
impl std::fmt::Display for RateLimit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self.reason {
            "same_vote" => "wait before changing this vote again",
            "map_report_limit" => "too many reports",
            "vote_action_limit" => "too many votes",
            "comment_action_limit" => "too many comments",
            "incident_comment_limit" => "too many comments on this incident",
            _ => "wait before trying again",
        })
    }
}
impl std::error::Error for RateLimit {}
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SubmitResult<T> {
    pub accepted: bool,
    pub deduped: bool,
    pub cooldown_remaining: i64,
    pub incident_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub event: Option<T>,
}
#[derive(Clone, Debug, Serialize)]
pub struct TimelineEvent {
    pub at: Time,
    pub signal: String,
    pub count: i64,
}
#[derive(Clone)]
struct Bundle {
    summary: IncidentSummary,
    events: Vec<IncidentEvent>,
}
impl Reports {
    pub async fn submit_report(
        &self,
        user: i64,
        train: &str,
        signal: &str,
        now: Time,
    ) -> Result<SubmitResult<ReportEvent>> {
        let event = ReportEvent {
            id: random_hex::<12>("evt"),
            train_instance_id: train.into(),
            user_id: user,
            signal: signal.into(),
            created_at: now.utc(),
        };
        if let Err(error) = self.state.submit_report(&event, self.cooldown).await {
            return report_rejection(error);
        }
        let item = self.cache.train(train)?;
        let stops = self.cache.stops(train)?;
        let (key, _) = train_context(train, item.as_ref(), &stops, event.created_at);
        Ok(SubmitResult {
            accepted: true,
            incident_id: train_incident_id(train, &day_key(now), &key),
            event: Some(event),
            ..Default::default()
        })
    }
    pub async fn submit_sighting(
        &self,
        user: i64,
        station: &str,
        destination: Option<&str>,
        train: Option<&str>,
        now: Time,
    ) -> Result<SubmitResult<StationSighting>> {
        let event = StationSighting {
            id: random_hex::<12>("evt"),
            station_id: station.into(),
            destination_station_id: destination.and_then(nonempty),
            matched_train_instance_id: train.and_then(nonempty),
            user_id: user,
            created_at: now.utc(),
            ..Default::default()
        };
        if let Err(error) = self.state.submit_sighting(&event, self.cooldown).await {
            return report_rejection(error);
        }
        let (key, _) = station_context(&event);
        Ok(SubmitResult {
            accepted: true,
            incident_id: station_incident_id(station, &day_key(now), &key),
            event: Some(event),
            ..Default::default()
        })
    }
    pub async fn submit_station_report(
        &self,
        user: i64,
        station: &Station,
        now: Time,
    ) -> Result<SubmitResult<LocationReport>> {
        let id = station.id.trim();
        if id.is_empty() {
            return Err("station id is required".into());
        }
        self.submit_location(
            LocationReport {
                id: random_hex::<12>("evt"),
                scope: "station".into(),
                subject_id: id.into(),
                subject_name: first(&[&station.name, id]),
                latitude: station.latitude,
                longitude: station.longitude,
                description: "Inspection here".into(),
                user_id: user,
                created_at: now.utc(),
                ..Default::default()
            },
            now,
        )
        .await
    }
    pub async fn submit_area_report(
        &self,
        user: i64,
        lat: f64,
        lng: f64,
        radius: i64,
        description: &str,
        now: Time,
    ) -> Result<SubmitResult<LocationReport>> {
        if !lat.is_finite()
            || !lng.is_finite()
            || !(-90.0..=90.0).contains(&lat)
            || !(-180.0..=180.0).contains(&lng)
        {
            return Err("invalid coordinates".into());
        }
        let description = description.split_whitespace().collect::<Vec<_>>().join(" ");
        if description.is_empty() {
            return Err("description is required".into());
        }
        if description.chars().count() > 160 {
            return Err("description is too long".into());
        }
        let radius = if radius <= 0 { 100 } else { radius }.clamp(25, 1000);
        let lat = (lat * 100000.0).round() / 100000.0;
        let lng = (lng * 100000.0).round() / 100000.0;
        let subject = format!(
            "{},{},{}",
            (lat * 100000.0).round() as i64,
            (lng * 100000.0).round() as i64,
            sanitize(&description)
        );
        self.submit_location(
            LocationReport {
                id: random_hex::<12>("evt"),
                scope: "area".into(),
                subject_id: subject,
                subject_name: description.clone(),
                latitude: Some(lat),
                longitude: Some(lng),
                radius_meters: radius,
                description,
                user_id: user,
                created_at: now.utc(),
            },
            now,
        )
        .await
    }
    async fn submit_location(
        &self,
        event: LocationReport,
        now: Time,
    ) -> Result<SubmitResult<LocationReport>> {
        if let Err(error) = self.state.submit_location(&event, self.cooldown).await {
            return report_rejection(error);
        }
        Ok(SubmitResult {
            accepted: true,
            incident_id: location_incident_id(&event, &day_key(now)),
            event: Some(event),
            ..Default::default()
        })
    }
    pub async fn status(&self, train: &str, now: Time) -> Result<TrainStatus> {
        let rows = self
            .state
            .reports(train, now - Duration::hours(24), 500)
            .await?
            .unwrap_or_default();
        let Some(latest) = rows.iter().map(|r| r.created_at).max() else {
            return Ok(TrainStatus {
                state: "NO_REPORTS".into(),
                confidence: "LOW".into(),
                ..Default::default()
            });
        };
        let recent: Vec<_> = rows
            .iter()
            .filter(|r| r.created_at >= now - Duration::minutes(10))
            .collect();
        let mixed = recent.iter().any(|r| {
            matches!(
                r.signal.as_str(),
                "INSPECTION_STARTED" | "INSPECTION_IN_MY_CAR"
            )
        }) && recent.iter().any(|r| r.signal == "INSPECTION_ENDED");
        let unique = rows
            .iter()
            .filter(|r| r.created_at >= now - Duration::minutes(15))
            .map(|r| r.user_id)
            .collect::<HashSet<_>>()
            .len();
        let confidence = if now - latest > Duration::minutes(15) {
            "LOW"
        } else if unique >= 3 {
            "HIGH"
        } else if unique == 2 {
            "MEDIUM"
        } else {
            "LOW"
        };
        Ok(TrainStatus {
            state: if mixed {
                "MIXED_REPORTS"
            } else {
                "LAST_SIGHTING"
            }
            .into(),
            last_report_at: Some(latest),
            confidence: confidence.into(),
            unique_reporters: unique as i64,
        })
    }
    pub async fn timeline(&self, train: &str, limit: usize) -> Result<Option<Vec<TimelineEvent>>> {
        let reports = self
            .state
            .reports(train, Time::default(), 200)
            .await?
            .unwrap_or_default();
        if reports.is_empty() {
            return Ok(None);
        }
        let mut grouped = BTreeMap::<String, TimelineEvent>::new();
        for r in reports {
            let at: Time = r
                .created_at
                .utc()
                .with_second(0)
                .unwrap()
                .with_nanosecond(0)
                .unwrap()
                .into();
            let key = format!("{at}|{}", r.signal);
            grouped
                .entry(key)
                .and_modify(|row| row.count += 1)
                .or_insert(TimelineEvent {
                    at,
                    signal: r.signal,
                    count: 1,
                });
        }
        let mut rows: Vec<_> = grouped.into_values().collect();
        rows.sort_by(|a, b| b.at.cmp(&a.at));
        if limit > 0 {
            rows.truncate(limit);
        }
        Ok(Some(rows))
    }
    pub async fn incidents(
        &self,
        now: Time,
        viewer: i64,
        limit: usize,
    ) -> Result<Vec<IncidentSummary>> {
        let mut bundles = self.train_bundles(now).await?;
        bundles.extend(self.station_bundles(now).await?);
        bundles.extend(self.location_bundles(now).await?);
        let mut tasks = tokio::task::JoinSet::new();
        let mut results = vec![];
        for (index, bundle) in bundles.into_iter().enumerate() {
            let service = self.clone();
            tasks.spawn(async move {
                service
                    .enrich(bundle.summary, viewer, service.day_start(now))
                    .await
                    .map(|row| (index, row))
            });
            if tasks.len() >= 8 {
                results.push(tasks.join_next().await.unwrap()??);
            }
        }
        while let Some(result) = tasks.join_next().await {
            results.push(result??);
        }
        results.sort_by_key(|(index, _)| *index);
        let mut summaries: Vec<_> = results
            .into_iter()
            .map(|(_, row)| row)
            .filter(|r| !r.id.trim().is_empty())
            .collect();
        summaries.sort_by(|a, b| b.last_activity_at.cmp(&a.last_activity_at));
        if limit > 0 {
            summaries.truncate(limit);
        }
        Ok(summaries)
    }
    pub async fn detail(&self, id: &str, now: Time, viewer: i64) -> Result<IncidentDetail> {
        let id = id.trim();
        if id.is_empty() {
            return Err("incident id is required".into());
        }
        let bundle = self
            .find_bundle(id, now)
            .await?
            .ok_or("incident not found")?;
        let since = self.day_start(now);
        let summary = self.enrich(bundle.summary, viewer, since).await?;
        let mut comments = self.state.comments(id, 100).await?;
        let votes = self
            .state
            .vote_events(id, since, 100)
            .await?
            .unwrap_or_default();
        let mut events = bundle.events;
        for comment in comments.iter_mut().flatten() {
            comment.nickname = "Anonymous".into();
            if comment.created_at >= since {
                events.push(IncidentEvent {
                    id: comment.id.clone(),
                    kind: "comment".into(),
                    name: "Comment".into(),
                    detail: comment.body.clone(),
                    nickname: comment.nickname.clone(),
                    created_at: comment.created_at,
                });
            }
        }
        for vote in votes.into_iter().filter(|v| v.value == "ONGOING") {
            events.push(IncidentEvent {
                id: vote.id,
                kind: "vote".into(),
                name: "Still there".into(),
                nickname: "Anonymous".into(),
                created_at: vote.created_at,
                ..Default::default()
            });
        }
        if let Some(rows) = &mut comments {
            rows.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        }
        events.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        Ok(IncidentDetail {
            summary,
            events,
            comments,
        })
    }
    pub async fn vote(
        &self,
        id: &str,
        user: i64,
        value: &str,
        now: Time,
    ) -> Result<IncidentVoteSummary> {
        self.detail(id, now, user).await?;
        let vote = IncidentVote {
            incident_id: id.into(),
            user_id: user,
            nickname: nickname(user),
            value: value.into(),
            created_at: now.utc(),
            updated_at: now.utc(),
        };
        let event = IncidentVoteEvent {
            id: random_hex::<12>("evt"),
            incident_id: id.into(),
            user_id: user,
            nickname: vote.nickname.clone(),
            value: value.into(),
            created_at: now.utc(),
        };
        self.state
            .submit_vote(&vote, &event)
            .await
            .map_err(incident_rejection)?;
        self.vote_summary(id, user).await
    }
    pub async fn comment(
        &self,
        id: &str,
        user: i64,
        body: &str,
        now: Time,
    ) -> Result<IncidentComment> {
        self.detail(id, now, user).await?;
        let body = body.trim();
        if body.is_empty() {
            return Err("comment is required".into());
        }
        if body.chars().count() > 280 {
            return Err("comment is too long".into());
        }
        let mut comment = IncidentComment {
            id: random_hex::<12>("evt"),
            incident_id: id.into(),
            user_id: user,
            nickname: nickname(user),
            body: body.into(),
            created_at: now.utc(),
        };
        self.state
            .submit_comment(&comment)
            .await
            .map_err(incident_rejection)?;
        comment.nickname = "Anonymous".into();
        Ok(comment)
    }
    fn day_start(&self, now: Time) -> Time {
        local_time(self.state.zone, now.date_naive(), 0, 0, 0)
    }
    async fn find_bundle(&self, id: &str, now: Time) -> Result<Option<Bundle>> {
        let parts: Vec<_> = id.trim().splitn(3, ':').collect();
        if parts.len() < 2 {
            return Ok(None);
        }
        let rows = match parts[0] {
            "train" if parts.len() == 3 => self.train_bundles(now).await?,
            "station" if parts.len() == 3 => {
                if let Some(bundle) = self
                    .station_bundles(now)
                    .await?
                    .into_iter()
                    .find(|b| b.summary.id == id)
                {
                    return Ok(Some(bundle));
                }
                self.location_bundles(now).await?
            }
            "area" => self.location_bundles(now).await?,
            _ => return Ok(None),
        };
        Ok(rows.into_iter().find(|b| b.summary.id == id))
    }
    async fn train_bundles(&self, now: Time) -> Result<Vec<Bundle>> {
        let rows = self.state.recent_reports(self.day_start(now), 600).await?;
        let mut bundles = BTreeMap::new();
        let mut trains = HashMap::new();
        let mut stops = HashMap::new();
        for row in rows {
            if !trains.contains_key(&row.train_instance_id) {
                trains.insert(
                    row.train_instance_id.clone(),
                    self.cache.train(&row.train_instance_id)?,
                );
            }
            if !stops.contains_key(&row.train_instance_id) {
                stops.insert(
                    row.train_instance_id.clone(),
                    self.cache.stops(&row.train_instance_id)?,
                );
            }
            let (key, name) = train_context(
                &row.train_instance_id,
                trains[&row.train_instance_id].as_ref(),
                &stops[&row.train_instance_id],
                row.created_at,
            );
            let day = row
                .created_at
                .with_timezone(&self.state.zone)
                .format("%Y-%m-%d")
                .to_string();
            let id = train_incident_id(&row.train_instance_id, &day, &key);
            let event = IncidentEvent {
                id: row.id,
                kind: "report".into(),
                name: signal_label(&row.signal),
                nickname: "Anonymous".into(),
                created_at: row.created_at,
                ..Default::default()
            };
            let summary = IncidentSummary {
                id,
                scope: "train".into(),
                subject_id: key,
                subject_name: name,
                map_target: train_target(&row.train_instance_id),
                ..Default::default()
            };
            add_bundle(&mut bundles, summary, event, now, Duration::minutes(15));
        }
        Ok(bundle_list(bundles))
    }
    async fn station_bundles(&self, now: Time) -> Result<Vec<Bundle>> {
        let rows = self
            .state
            .sightings(self.day_start(now), "", "", 600)
            .await?;
        let mut bundles = BTreeMap::new();
        for row in rows {
            let (key, name) = station_context(&row);
            let day = row
                .created_at
                .with_timezone(&self.state.zone)
                .format("%Y-%m-%d")
                .to_string();
            let id = station_incident_id(&row.station_id, &day, &key);
            let target = row
                .matched_train_instance_id
                .as_deref()
                .and_then(train_target)
                .or_else(|| station_target(&row.station_id));
            let event = IncidentEvent {
                id: row.id,
                kind: "report".into(),
                name,
                nickname: "Anonymous".into(),
                created_at: row.created_at,
                ..Default::default()
            };
            let summary = IncidentSummary {
                id,
                scope: "station".into(),
                subject_id: row.station_id,
                subject_name: row.station_name,
                map_target: target,
                ..Default::default()
            };
            add_bundle(&mut bundles, summary, event, now, Duration::minutes(30));
        }
        Ok(bundle_list(bundles))
    }
    async fn location_bundles(&self, now: Time) -> Result<Vec<Bundle>> {
        let rows = self.state.locations(self.day_start(now), 600).await?;
        let mut bundles = BTreeMap::new();
        for row in rows {
            let day = row
                .created_at
                .with_timezone(&self.state.zone)
                .format("%Y-%m-%d")
                .to_string();
            let id = location_incident_id(&row, &day);
            let area = row.scope.trim() == "area";
            let target = if area {
                Some(IncidentMapTarget {
                    r#type: "area".into(),
                    incident_id: id.clone(),
                    ..Default::default()
                })
            } else {
                station_target(&row.subject_id)
            };
            let location = IncidentLocation {
                kind: if area { "area" } else { "station" }.into(),
                latitude: if area {
                    row.latitude.map(public_coordinate)
                } else {
                    row.latitude
                },
                longitude: if area {
                    row.longitude.map(public_coordinate)
                } else {
                    row.longitude
                },
                radius_meters: if area {
                    row.radius_meters.max(250)
                } else {
                    row.radius_meters
                },
                description: if area {
                    String::new()
                } else {
                    row.description.trim().into()
                },
            };
            let event = IncidentEvent {
                id: row.id,
                kind: "report".into(),
                name: if area {
                    "Inspection near this location"
                } else {
                    "Inspection at station"
                }
                .into(),
                nickname: "Anonymous".into(),
                created_at: row.created_at,
                ..Default::default()
            };
            let summary = IncidentSummary {
                id,
                scope: if area { "area" } else { "station" }.into(),
                subject_id: if area {
                    String::new()
                } else {
                    row.subject_id.trim().into()
                },
                subject_name: if area {
                    "Inspection near this location".into()
                } else {
                    first(&[&row.subject_name, &row.description, &row.subject_id])
                },
                location: Some(location),
                map_target: target,
                ..Default::default()
            };
            add_bundle(&mut bundles, summary, event, now, Duration::minutes(30));
        }
        Ok(bundle_list(bundles))
    }
    async fn vote_summary(&self, id: &str, viewer: i64) -> Result<IncidentVoteSummary> {
        let mut summary = IncidentVoteSummary::default();
        for vote in self.state.votes(id).await?.unwrap_or_default() {
            match vote.value.as_str() {
                "ONGOING" => summary.ongoing += 1,
                "CLEARED" => summary.cleared += 1,
                _ => {}
            }
            if viewer > 0 && viewer == vote.user_id {
                summary.user_value = vote.value;
            }
        }
        Ok(summary)
    }
    async fn enrich(
        &self,
        mut summary: IncidentSummary,
        viewer: i64,
        since: Time,
    ) -> Result<IncidentSummary> {
        let votes = self.vote_summary(&summary.id, viewer).await?;
        let comments = self
            .state
            .comments(&summary.id, 100)
            .await?
            .unwrap_or_default();
        let events = self
            .state
            .vote_events(&summary.id, since, 100)
            .await?
            .unwrap_or_default();
        summary.votes = votes;
        summary.comment_count = comments.len() as i64;
        if summary.last_activity_at.is_zero() {
            summary.last_activity_at = summary.last_report_at;
        }
        if summary.last_activity_name.trim().is_empty() {
            summary.last_activity_name = summary.last_report_name.clone();
        }
        if summary.last_activity_actor.trim().is_empty() {
            summary.last_activity_actor = summary.last_reporter.clone();
        }
        for comment in comments {
            if comment.created_at >= since && comment.created_at > summary.last_activity_at {
                summary.last_activity_at = comment.created_at;
                summary.last_activity_name = "Comment".into();
                summary.last_activity_actor = comment.nickname;
            }
        }
        for event in events {
            if event.value == "ONGOING" && event.created_at > summary.last_activity_at {
                summary.last_activity_at = event.created_at;
                summary.last_activity_name = "Still there".into();
                summary.last_activity_actor = event.nickname;
            }
        }
        if !summary.last_reporter.trim().is_empty() {
            summary.last_reporter = "Anonymous".into();
        }
        if !summary.last_activity_actor.trim().is_empty() {
            summary.last_activity_actor = "Anonymous".into();
        }
        Ok(summary)
    }
}
fn report_rejection<T: Default>(error: Error) -> Result<SubmitResult<T>> {
    if let Some(rejected) = error.downcast_ref::<MutationRejected>() {
        match rejected.reason {
            "report_duplicate" => {
                return Ok(SubmitResult {
                    deduped: true,
                    ..Default::default()
                });
            }
            "report_cooldown" => {
                return Ok(SubmitResult {
                    cooldown_remaining: rejected.remaining.num_nanoseconds().unwrap_or_default(),
                    ..Default::default()
                });
            }
            "report_action_limit" => {
                return Err(Box::new(RateLimit {
                    reason: "map_report_limit",
                    remaining: Duration::minutes(30),
                }));
            }
            _ => {}
        }
    }
    Err(error)
}
fn incident_rejection(error: Error) -> Error {
    if let Some(rejected) = error.downcast_ref::<MutationRejected>() {
        let (reason, remaining) = match rejected.reason {
            "vote_cooldown" => ("same_vote", rejected.remaining),
            "vote_action_limit" => ("vote_action_limit", Duration::hours(1)),
            "comment_action_limit" => ("comment_action_limit", Duration::hours(1)),
            "incident_comment_limit" => ("incident_comment_limit", Duration::hours(1)),
            _ => return error,
        };
        return Box::new(RateLimit { reason, remaining });
    }
    error
}
fn add_bundle(
    bundles: &mut BTreeMap<String, Bundle>,
    mut summary: IncidentSummary,
    event: IncidentEvent,
    now: Time,
    active: Duration,
) {
    if let Some(bundle) = bundles.get_mut(&summary.id) {
        if event.created_at > bundle.summary.last_report_at {
            bundle.summary.last_report_at = event.created_at;
            bundle.summary.last_report_name = event.name.clone();
            bundle.summary.last_reporter = event.nickname.clone();
            bundle.summary.active = event.created_at > now - active;
            if summary.location.is_some() {
                bundle.summary.location = summary.location;
                bundle.summary.map_target = summary.map_target;
            }
        }
        if event.created_at > bundle.summary.last_activity_at {
            bundle.summary.last_activity_at = event.created_at;
            bundle.summary.last_activity_name = event.name.clone();
            bundle.summary.last_activity_actor = event.nickname.clone();
        }
        bundle.events.push(event);
    } else {
        summary.last_report_name = event.name.clone();
        summary.last_report_at = event.created_at;
        summary.last_activity_name = event.name.clone();
        summary.last_activity_at = event.created_at;
        summary.last_activity_actor = event.nickname.clone();
        summary.last_reporter = event.nickname.clone();
        summary.active = event.created_at > now - active;
        bundles.insert(
            summary.id.clone(),
            Bundle {
                summary,
                events: vec![event],
            },
        );
    }
}
fn bundle_list(items: BTreeMap<String, Bundle>) -> Vec<Bundle> {
    let mut rows: Vec<_> = items.into_values().collect();
    rows.sort_by(|a, b| b.summary.last_activity_at.cmp(&a.summary.last_activity_at));
    rows
}
fn nonempty(raw: &str) -> Option<String> {
    (!raw.trim().is_empty()).then(|| raw.trim().into())
}
fn first(items: &[&str]) -> String {
    items
        .iter()
        .map(|v| v.trim())
        .find(|v| !v.is_empty())
        .unwrap_or_default()
        .into()
}
fn day_key(now: Time) -> String {
    now.format("%Y-%m-%d").to_string()
}
pub fn sanitize(raw: &str) -> String {
    let value = raw
        .trim()
        .to_lowercase()
        .replace([' ', '/', '\\', ':', '|', '>', '<'], "-");
    let value = value.trim_matches('-');
    if value.is_empty() {
        "unknown".into()
    } else {
        value.into()
    }
}
pub fn train_incident_id(train: &str, day: &str, key: &str) -> String {
    format!(
        "train:{}:{}",
        train.trim(),
        sanitize(&format!("{day}-{key}"))
    )
}
pub fn station_incident_id(station: &str, day: &str, key: &str) -> String {
    format!(
        "station:{}:{}",
        station.trim(),
        sanitize(&format!("{day}-{key}"))
    )
}
pub fn location_incident_id(item: &LocationReport, day: &str) -> String {
    if item.scope.trim() == "area" {
        area_incident_id(&item.subject_id, day)
    } else {
        station_incident_id(&item.subject_id, day, "report")
    }
}
fn train_context(
    id: &str,
    train: Option<&TrainInstance>,
    stops: &[TrainStop],
    at: Time,
) -> (String, String) {
    let mut best: Option<(&TrainStop, Duration, bool)> = None;
    for stop in stops {
        let Some(pass) = stop.departure_at.or(stop.arrival_at) else {
            continue;
        };
        let delta = at - pass;
        let upcoming = delta <= Duration::zero();
        let distance = delta.abs();
        if distance > Duration::minutes(20) {
            continue;
        }
        if best.is_none_or(|(_, d, u)| distance < d || (distance == d && upcoming && !u)) {
            best = Some((stop, distance, upcoming));
        }
    }
    if let Some((stop, _, _)) = best.filter(|(s, _, _)| !s.station_id.is_empty()) {
        return (stop.station_id.clone(), stop.station_name.clone());
    }
    if let Some(train) = train {
        let name = format!("{} -> {}", train.from_station, train.to_station)
            .trim()
            .to_string();
        return (format!("route:{}", sanitize(&name)), name);
    }
    let id = id.trim();
    if id.is_empty() {
        ("route:unknown".into(), "Route".into())
    } else {
        (format!("train:{}", sanitize(id)), format!("Train {id}"))
    }
}
fn station_context(item: &StationSighting) -> (String, String) {
    let name = if item.destination_station_name.is_empty() {
        "Platform sighting".into()
    } else {
        format!("Platform sighting to {}", item.destination_station_name)
    };
    if let Some(id) = item.matched_train_instance_id.as_deref().and_then(nonempty) {
        return (format!("train:{id}"), name);
    }
    if let Some(id) = item.destination_station_id.as_deref().and_then(nonempty) {
        return (format!("destination:{id}"), name);
    }
    ("station".into(), "Platform sighting".into())
}
fn public_coordinate(value: f64) -> f64 {
    (value * 1000.0).round() / 1000.0
}
fn train_target(id: &str) -> Option<IncidentMapTarget> {
    nonempty(id).map(|id| IncidentMapTarget {
        r#type: "train".into(),
        train_instance_id: id,
        ..Default::default()
    })
}
fn station_target(id: &str) -> Option<IncidentMapTarget> {
    nonempty(id).map(|id| IncidentMapTarget {
        r#type: "station".into(),
        station_id: id,
        ..Default::default()
    })
}
pub fn signal_label(raw: &str) -> String {
    match raw {
        "INSPECTION_STARTED" => "Inspection started",
        "INSPECTION_IN_MY_CAR" => "Inspection in carriage",
        "INSPECTION_ENDED" => "Inspection ended",
        _ => raw.trim(),
    }
    .into()
}
pub fn parse_signal(raw: &str) -> Option<String> {
    let clean = raw.trim().to_uppercase();
    matches!(
        clean.as_str(),
        "INSPECTION_STARTED" | "INSPECTION_IN_MY_CAR" | "INSPECTION_ENDED"
    )
    .then_some(clean)
}
