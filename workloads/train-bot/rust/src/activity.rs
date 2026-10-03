use crate::{
    Error, Result,
    db_types::*,
    domain::{self, *},
    state::{State, field, stable_id, telegram_user},
    time::Time,
};
use chrono::Duration;
use serde_json::json;
use std::collections::BTreeMap;
use telegramweb::signing::go_json;

#[derive(Debug)]
pub struct MutationRejected {
    pub reason: &'static str,
    pub remaining: Duration,
}
impl std::fmt::Display for MutationRejected {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "mutation rejected: {}", self.reason)
    }
}
impl std::error::Error for MutationRejected {}
pub fn mutation_error(error: Error, cooldown: Duration, window: Duration) -> Error {
    let message = error.to_string().to_lowercase();
    let (reason, remaining) = if message.contains("duplicate report ignored")
        || message.contains("duplicate station sighting ignored")
    {
        ("report_duplicate", cooldown)
    } else if message.contains("report cooldown active")
        || message.contains("station sighting cooldown active")
    {
        ("report_cooldown", cooldown)
    } else if message.contains("too many reports") {
        ("report_action_limit", window)
    } else if message.contains("vote cooldown active") {
        ("vote_cooldown", cooldown)
    } else if message.contains("too many votes") {
        ("vote_action_limit", window)
    } else if message.contains("too many comments on this incident") {
        ("incident_comment_limit", window)
    } else if message.contains("too many comments") {
        ("comment_action_limit", window)
    } else {
        return error;
    };
    Box::new(MutationRejected { reason, remaining })
}
impl State {
    pub async fn activities(
        &self,
        since: Option<Time>,
        scope: &str,
        subject: &str,
        date: &str,
    ) -> Result<Vec<Activity>> {
        let mut rows: Vec<Activity> = field(
            self.db
                .procedure(
                    "service_list_activities",
                    json!([
                        since.map(Time::seconds).unwrap_or_default(),
                        scope.trim(),
                        subject.trim(),
                        date.trim()
                    ]),
                )
                .await?,
            "activities",
        )?;
        for row in &mut rows {
            normalize_activity(row);
        }
        Ok(rows)
    }
    pub async fn train_activity(&self, train: &str) -> Result<Option<Activity>> {
        let trip: Option<Trip> = field(
            self.db
                .procedure("service_get_trip", json!([train.trim()]))
                .await?,
            "trip",
        )?;
        match trip {
            Some(trip) => Ok(self
                .activities(None, "train", train, &trip.service_date)
                .await?
                .into_iter()
                .next()),
            None => Ok(None),
        }
    }
    pub async fn incident_activity(&self, id: &str) -> Result<Option<Activity>> {
        let mut parts = id.trim().split(':');
        let kind = parts.next().unwrap_or_default();
        let Some(subject) = parts.next() else {
            return Ok(None);
        };
        match kind {
            "train" => self.train_activity(subject).await,
            "station" => Ok(self
                .activities(None, kind, subject, "")
                .await?
                .into_iter()
                .next()),
            "area" if subject.starts_with("pub-") => {
                for activity in self.activities(None, "area", "", "").await? {
                    for event in activity.timeline.as_deref().unwrap_or_default() {
                        if event.kind != "location_report" {
                            continue;
                        }
                        let at: Time = event.created_at.parse()?;
                        if domain::area_incident_id(
                            &activity.subject_id,
                            &at.with_timezone(&self.zone).format("%Y-%m-%d").to_string(),
                        ) == id.trim()
                        {
                            return Ok(Some(activity));
                        }
                    }
                }
                Ok(None)
            }
            "area" => Ok(self
                .activities(None, kind, subject, "")
                .await?
                .into_iter()
                .next()),
            _ => Ok(None),
        }
    }
    pub async fn submit_report(&self, event: &ReportEvent, cooldown: Duration) -> Result<()> {
        self.db
            .reducer(
                "service_submit_report",
                json!([
                    event.id.trim(),
                    event.train_instance_id.trim(),
                    stable_id(event.user_id),
                    domain::nickname(event.user_id),
                    event.signal.trim()
                ]),
            )
            .await
            .map_err(|e| mutation_error(e, cooldown, Duration::minutes(30)))?;
        Ok(())
    }
    pub async fn reports(
        &self,
        train: &str,
        since: Time,
        limit: usize,
    ) -> Result<Option<Vec<ReportEvent>>> {
        self.train_activity(train)
            .await?
            .map(|row| reports_from(&row, since, limit))
            .transpose()
    }
    pub async fn recent_reports(&self, since: Time, limit: usize) -> Result<Vec<ReportEvent>> {
        let mut result = vec![];
        for row in self.activities(Some(since), "train", "", "").await? {
            result.extend(reports_from(&row, since, 0)?);
        }
        result.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        truncate(&mut result, limit);
        Ok(result)
    }
    pub async fn submit_sighting(&self, event: &StationSighting, cooldown: Duration) -> Result<()> {
        let destination = event
            .destination_station_id
            .as_deref()
            .unwrap_or_default()
            .trim();
        let station_name = first(&[
            &event.station_name,
            &self.station_name(&event.station_id).await,
            &event.station_id,
        ]);
        let destination_name = first(&[
            &event.destination_station_name,
            &self.station_name(destination).await,
        ]);
        self.db
            .reducer(
                "service_submit_station_sighting",
                json!([
                    event.id.trim(),
                    event.station_id.trim(),
                    station_name,
                    destination,
                    destination_name,
                    event
                        .matched_train_instance_id
                        .as_deref()
                        .unwrap_or_default()
                        .trim(),
                    stable_id(event.user_id),
                    domain::nickname(event.user_id)
                ]),
            )
            .await
            .map_err(|e| mutation_error(e, cooldown, Duration::minutes(30)))?;
        Ok(())
    }
    pub async fn sightings(
        &self,
        since: Time,
        station: &str,
        train: &str,
        limit: usize,
    ) -> Result<Vec<StationSighting>> {
        let mut result = vec![];
        for activity in self.activities(Some(since), "station", station, "").await? {
            for event in timeline(&activity) {
                if event.kind != "station_sighting" {
                    continue;
                }
                let item = sighting_from(event)?;
                if !station.trim().is_empty() && item.station_id != station.trim() {
                    continue;
                }
                if !train.trim().is_empty()
                    && item.matched_train_instance_id.as_deref() != Some(train.trim())
                {
                    continue;
                }
                result.push(item);
            }
        }
        result.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        truncate(&mut result, limit);
        Ok(result)
    }
    pub async fn submit_location(&self, event: &LocationReport, cooldown: Duration) -> Result<()> {
        let payload = json!({"id":event.id.trim(), "scope":event.scope.trim(), "subjectId":event.subject_id.trim(), "subjectName":event.subject_name.trim(),
            "latitude":event.latitude, "longitude":event.longitude, "radiusMeters":event.radius_meters, "description":event.description.trim(),
            "stableId":stable_id(event.user_id), "nickname":domain::nickname(event.user_id)});
        self.db
            .reducer(
                "service_submit_location_report",
                json!([go_json(&payload)?]),
            )
            .await
            .map_err(|e| mutation_error(e, cooldown, Duration::minutes(30)))?;
        Ok(())
    }
    pub async fn locations(&self, since: Time, limit: usize) -> Result<Vec<LocationReport>> {
        let mut result = vec![];
        for scope in ["station", "area"] {
            for activity in self.activities(Some(since), scope, "", "").await? {
                for event in timeline(&activity) {
                    if event.kind != "location_report" {
                        continue;
                    }
                    let item = location_from(&activity, event)?;
                    if !since.is_zero() && item.created_at < since.utc() {
                        continue;
                    }
                    result.push(item);
                }
            }
        }
        result.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        truncate(&mut result, limit);
        Ok(result)
    }
    pub async fn submit_vote(&self, vote: &IncidentVote, event: &IncidentVoteEvent) -> Result<()> {
        let activity = self
            .incident_activity(&vote.incident_id)
            .await?
            .ok_or("incident not found")?;
        self.db
            .reducer(
                "service_submit_incident_vote",
                json!([
                    event.id.trim(),
                    activity.id.trim(),
                    stable_id(vote.user_id),
                    first(&[&vote.nickname, &domain::nickname(vote.user_id)]),
                    vote.value.trim()
                ]),
            )
            .await
            .map_err(|e| mutation_error(e, Duration::minutes(30), Duration::hours(1)))?;
        Ok(())
    }
    pub async fn votes(&self, id: &str) -> Result<Option<Vec<IncidentVote>>> {
        let Some(activity) = self.incident_activity(id).await? else {
            return Ok(None);
        };
        let mut rows = activity.votes.unwrap_or_default();
        rows.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
        Ok(Some(
            rows.into_iter()
                .map(|row| {
                    Ok(IncidentVote {
                        incident_id: id.into(),
                        user_id: telegram_user(&row.stable_id).unwrap_or_default(),
                        nickname: row.nickname.trim().into(),
                        value: row.value.trim().into(),
                        created_at: row.created_at.trim().parse()?,
                        updated_at: row.updated_at.trim().parse()?,
                    })
                })
                .collect::<Result<_>>()?,
        ))
    }
    pub async fn vote_events(
        &self,
        id: &str,
        since: Time,
        limit: usize,
    ) -> Result<Option<Vec<IncidentVoteEvent>>> {
        let Some(activity) = self.incident_activity(id).await? else {
            return Ok(None);
        };
        let mut rows = activity.votes.unwrap_or_default();
        rows.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
        let mut result = vec![];
        for row in rows {
            let Ok(at) = row.updated_at.parse::<Time>() else {
                continue;
            };
            if at < since.utc() {
                continue;
            }
            result.push(IncidentVoteEvent {
                id: format!("{id}|{}", row.stable_id.trim()),
                incident_id: id.into(),
                user_id: telegram_user(&row.stable_id).unwrap_or_default(),
                nickname: row.nickname.trim().into(),
                value: row.value.trim().into(),
                created_at: row.updated_at.trim().parse()?,
            });
        }
        result.sort_by(|a, b| b.created_at.cmp(&a.created_at).then(b.id.cmp(&a.id)));
        truncate(&mut result, limit);
        Ok(Some(result))
    }
    pub async fn submit_comment(&self, comment: &IncidentComment) -> Result<()> {
        let activity = self
            .incident_activity(&comment.incident_id)
            .await?
            .ok_or("incident not found")?;
        self.db
            .reducer(
                "service_submit_incident_comment",
                json!([
                    comment.id.trim(),
                    activity.id.trim(),
                    stable_id(comment.user_id),
                    first(&[&comment.nickname, &domain::nickname(comment.user_id)]),
                    comment.body.trim()
                ]),
            )
            .await
            .map_err(|e| mutation_error(e, Duration::hours(1), Duration::hours(1)))?;
        Ok(())
    }
    pub async fn comments(&self, id: &str, limit: usize) -> Result<Option<Vec<IncidentComment>>> {
        let Some(activity) = self.incident_activity(id).await? else {
            return Ok(None);
        };
        let mut rows = activity.comments.unwrap_or_default();
        rows.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        let mut result = rows
            .into_iter()
            .map(|row| {
                Ok(IncidentComment {
                    id: row.id.trim().into(),
                    incident_id: id.into(),
                    user_id: telegram_user(&row.stable_id).unwrap_or_default(),
                    nickname: row.nickname.trim().into(),
                    body: row.body.trim().into(),
                    created_at: row.created_at.trim().parse()?,
                })
            })
            .collect::<Result<Vec<_>>>()?;
        truncate(&mut result, limit);
        Ok(Some(result))
    }
}
fn first(items: &[&str]) -> String {
    items
        .iter()
        .map(|v| v.trim())
        .find(|v| !v.is_empty())
        .unwrap_or_default()
        .into()
}
fn truncate<T>(items: &mut Vec<T>, limit: usize) {
    if limit > 0 {
        items.truncate(limit);
    }
}
fn timeline(activity: &Activity) -> Vec<&ActivityEvent> {
    let mut rows: Vec<_> = activity.timeline.iter().flatten().collect();
    rows.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    rows
}
fn reports_from(activity: &Activity, since: Time, limit: usize) -> Result<Vec<ReportEvent>> {
    let mut rows = vec![];
    for event in timeline(activity) {
        if event.kind != "report" {
            continue;
        }
        let at: Time = event.created_at.trim().parse()?;
        if !since.is_zero() && at < since.utc() {
            continue;
        }
        rows.push(ReportEvent {
            id: event.id.trim().into(),
            train_instance_id: event.train_instance_id.trim().into(),
            user_id: telegram_user(&event.stable_id).unwrap_or_default(),
            signal: event.signal.trim().into(),
            created_at: at,
        });
    }
    truncate(&mut rows, limit);
    Ok(rows)
}
fn sighting_from(event: &ActivityEvent) -> Result<StationSighting> {
    Ok(StationSighting {
        id: event.id.trim().into(),
        station_id: event.station_id.trim().into(),
        station_name: event.station_name.trim().into(),
        destination_station_id: nonempty(&event.destination_station_id),
        destination_station_name: event.destination_station_name.trim().into(),
        matched_train_instance_id: nonempty(&event.matched_train_instance_id),
        created_at: event.created_at.trim().parse()?,
        ..Default::default()
    })
}
fn nonempty(raw: &str) -> Option<String> {
    (!raw.trim().is_empty()).then(|| raw.trim().into())
}
fn location_from(activity: &Activity, event: &ActivityEvent) -> Result<LocationReport> {
    let scope = if activity.scope_type.trim() == "area" {
        "area"
    } else {
        "station"
    };
    let subject = if scope == "station" {
        first(&[&event.station_id, &activity.subject_id])
    } else {
        activity.subject_id.trim().into()
    };
    let name = if scope == "station" {
        first(&[&event.station_name, &activity.subject_name])
    } else {
        activity.subject_name.trim().into()
    };
    let description = first(&[&event.location_description, &event.detail]);
    let (mut latitude, mut longitude, mut radius) =
        (event.latitude, event.longitude, event.radius_meters);
    if let Some((lat, lng, rad)) = location_signal(&event.signal) {
        latitude = latitude.or(Some(lat));
        longitude = longitude.or(Some(lng));
        if radius <= 0 {
            radius = rad;
        }
    }
    Ok(LocationReport {
        id: event.id.trim().into(),
        scope: scope.into(),
        subject_id: subject.clone(),
        subject_name: first(&[&name, &description, &subject]),
        latitude,
        longitude,
        radius_meters: radius,
        description,
        user_id: telegram_user(&event.stable_id).unwrap_or_default(),
        created_at: event.created_at.trim().parse()?,
    })
}
fn location_signal(raw: &str) -> Option<(f64, f64, i64)> {
    let raw = raw.trim();
    if !raw.get(..4)?.eq_ignore_ascii_case("LOC:") {
        return None;
    }
    let mut parts = raw[4..].split(',');
    let lat = parts.next()?.trim().parse().ok()?;
    let lng = parts.next()?.trim().parse().ok()?;
    let radius = parts
        .next()
        .and_then(|v| v.trim().parse::<i64>().ok())
        .unwrap_or_default()
        .max(0);
    Some((lat, lng, radius))
}
fn parsed(raw: &str) -> Time {
    raw.trim().parse().unwrap_or_default()
}
fn normalize_activity(activity: &mut Activity) {
    if let Some(rows) = &mut activity.timeline {
        rows.sort_by_key(|row| std::cmp::Reverse(parsed(&row.created_at)));
    }
    if let Some(rows) = &mut activity.comments {
        rows.sort_by_key(|row| std::cmp::Reverse(parsed(&row.created_at)));
    }
    if let Some(votes) = &mut activity.votes {
        let mut unique: BTreeMap<String, ActivityVote> = BTreeMap::new();
        for row in votes.drain(..) {
            if row.stable_id.is_empty() {
                continue;
            }
            match unique.get(&row.stable_id) {
                Some(old) if parsed(&old.updated_at) >= parsed(&row.updated_at) => {}
                _ => {
                    unique.insert(row.stable_id.clone(), row);
                }
            }
        }
        votes.extend(unique.into_values());
        votes.sort_by_key(|row| std::cmp::Reverse(parsed(&row.updated_at)));
    }
    let mut name = String::new();
    let mut at = String::new();
    let mut actor = String::new();
    if let Some(event) = activity.timeline.iter().flatten().find(|event| {
        matches!(
            event.kind.as_str(),
            "report" | "station_sighting" | "location_report"
        )
    }) {
        activity.summary.last_report_name = event.name.clone();
        activity.summary.last_report_at = event.created_at.clone();
        activity.summary.last_reporter = event.nickname.clone();
        name = event.name.clone();
        at = event.created_at.clone();
        actor = event.nickname.clone();
    }
    if let Some(comment) = activity
        .comments
        .iter()
        .flatten()
        .next()
        .filter(|row| parsed(&row.created_at) > parsed(&at))
    {
        name = "Comment".into();
        at = comment.created_at.clone();
        actor = comment.nickname.clone();
    }
    if let Some(vote) = activity
        .votes
        .iter()
        .flatten()
        .find(|row| row.value.trim().eq_ignore_ascii_case("ONGOING"))
        .filter(|row| parsed(&row.updated_at) > parsed(&at))
    {
        name = "Still there".into();
        at = vote.updated_at.clone();
        actor = vote.nickname.clone();
    }
    activity.summary.last_activity_name = name;
    activity.summary.last_activity_at = at.clone();
    activity.summary.last_activity_actor = actor;
    activity.last_activity_at = at;
    let duration = Duration::minutes(if activity.scope_type == "station" {
        30
    } else {
        15
    });
    activity.active = activity
        .summary
        .last_report_at
        .parse::<Time>()
        .is_ok_and(|at| Time::now() - at <= duration);
}
