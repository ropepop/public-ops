//! Public report decisions; durable writes remain atomic in the canonical database.
use crate::{Result, model::*, privacy::*, spacetime::Database, store::StoreError, time::Time};
use chrono::{Duration, TimeZone, Utc};
use sha2::{Digest, Sha256};
use std::{collections::HashSet, sync::Arc};
use tokio::sync::Mutex;

pub struct Reports {
    pub db: Arc<Database>,
    dedupe: Duration,
    visibility: Duration,
    vehicle: Mutex<()>,
    area: Mutex<()>,
}
#[derive(Clone, Default, serde::Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SubmitOptions {
    pub hidden: bool,
    pub source: String,
    pub idempotency_id: String,
    pub idempotency_key: String,
    pub idempotency_since: Time,
}
impl SubmitOptions {
    fn report_id(&self, kind: &str, user: i64) -> (String, bool) {
        if !self.idempotency_id.trim().is_empty() {
            return (self.idempotency_id.trim().into(), true);
        }
        if self.idempotency_key.trim().is_empty() {
            return (generate_id(), false);
        }
        let sum = Sha256::digest(format!(
            "satiksme-report-idempotency-v1\0{}\0{}\0{}",
            kind.trim(),
            user,
            self.idempotency_key.trim()
        ));
        (sum[..12].iter().map(|b| format!("{b:02x}")).collect(), true)
    }
    fn lookup_since(&self, now: Time) -> Time {
        if self.idempotency_since.is_zero() || self.idempotency_since > now {
            epoch()
        } else {
            self.idempotency_since.utc()
        }
    }
    fn source(&self) -> &str {
        if self.source.is_empty() {
            "map_report"
        } else {
            &self.source
        }
    }
}
fn reconciled(incident: String) -> ReportResult {
    ReportResult {
        accepted: true,
        reconciled: true,
        incident_id: incident,
        ..Default::default()
    }
}
#[derive(Debug)]
pub struct RateLimit {
    pub reason: &'static str,
    pub remaining: Duration,
}
impl std::fmt::Display for RateLimit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self.reason {
            "same_vote" => "Šāds balsojums jau ir iesniegts. Jānogaida.",
            "map_report_limit" => "Pārāk daudz kartes ziņojumu. Jānogaida.",
            "vote_action_limit" => "Pārāk daudz balsojumu. Jānogaida.",
            "comment_action_limit" => "Pārāk daudz komentāru. Jānogaida.",
            "incident_comment_limit" => "Pārāk daudz komentāru šajā ziņojumā. Jānogaida.",
            _ => "Jānogaida pirms nākamās darbības.",
        })
    }
}
impl std::error::Error for RateLimit {}
impl RateLimit {
    fn report(self, incident: String) -> ReportResult {
        ReportResult {
            rate_limited: true,
            reason: self.reason.into(),
            cooldown_seconds: self.remaining.num_seconds().max(1),
            cooldown_remaining: self.remaining,
            incident_id: incident,
            ..Default::default()
        }
    }
}
pub fn epoch() -> Time {
    Utc.timestamp_opt(0, 0).unwrap().into()
}
fn generate_id() -> String {
    telegramweb::signing::random_hex::<12>("evt")
}
impl Reports {
    pub fn new(db: Arc<Database>, dedupe: Duration, visibility: Duration) -> Self {
        Self {
            db,
            dedupe,
            visibility,
            vehicle: Mutex::new(()),
            area: Mutex::new(()),
        }
    }
    pub async fn committed_action_ids(
        &self,
        ids: &[String],
        since: Time,
    ) -> Result<HashSet<String>> {
        let wanted: HashSet<_> = ids
            .iter()
            .map(|id| id.trim())
            .filter(|id| !id.is_empty())
            .collect();
        if wanted.is_empty() {
            return Ok(HashSet::new());
        }
        Ok(self
            .db
            .list_vote_events(
                "",
                if since.is_zero() {
                    epoch()
                } else {
                    since.utc()
                },
                0,
            )
            .await?
            .into_iter()
            .map(|event| event.id.trim().to_owned())
            .filter(|id| wanted.contains(id.as_str()))
            .collect())
    }
    async fn find_stop(&self, id: &str, since: Time) -> Result<Option<StopSighting>> {
        Ok(self
            .db
            .list_stops(since, "", 0)
            .await?
            .into_iter()
            .find(|item| item.id == id))
    }
    async fn find_vehicle(&self, id: &str, since: Time) -> Result<Option<VehicleSighting>> {
        Ok(self
            .db
            .list_vehicles(since, "", 0)
            .await?
            .into_iter()
            .find(|item| item.id == id))
    }
    async fn find_area(&self, id: &str, since: Time) -> Result<Option<AreaReport>> {
        Ok(self
            .db
            .list_areas(since, 0)
            .await?
            .into_iter()
            .find(|item| item.id == id))
    }
    async fn current_vote(&self, incident: &str, user: i64) -> Result<Option<IncidentVote>> {
        Ok(self
            .db
            .list_votes(incident)
            .await?
            .into_iter()
            .find(|v| v.user_id == user))
    }
    async fn map_limit(
        &self,
        user: i64,
        incident: &str,
        now: Time,
    ) -> Result<Option<ReportResult>> {
        if let Some(current) = self.current_vote(incident, user).await?
            && current.value == "ONGOING"
        {
            let elapsed = now - current.updated_at;
            if elapsed < self.dedupe {
                return Ok(None);
            }
            if elapsed < Duration::minutes(30) {
                return Ok(Some(
                    RateLimit {
                        reason: "same_vote",
                        remaining: Duration::minutes(30) - elapsed,
                    }
                    .report(incident.into()),
                ));
            }
        }
        if self
            .db
            .count_reports(user, now - Duration::minutes(30))
            .await?
            >= 5
        {
            return Ok(Some(
                RateLimit {
                    reason: "map_report_limit",
                    remaining: Duration::minutes(30),
                }
                .report(incident.into()),
            ));
        }
        Ok(None)
    }
    async fn vote_action(
        &self,
        incident: &str,
        user: i64,
        value: &str,
        source: &str,
        event_id: &str,
        now: Time,
    ) -> Result<(IncidentVote, IncidentVoteEvent)> {
        let current = self.current_vote(incident, user).await?;
        let created = current
            .filter(|v| !v.created_at.is_zero())
            .map(|v| v.created_at)
            .unwrap_or(now.utc());
        Ok((
            IncidentVote {
                incident_id: incident.into(),
                user_id: user,
                nickname: nickname(user),
                value: value.into(),
                created_at: created,
                updated_at: now.utc(),
            },
            IncidentVoteEvent {
                id: event_id.into(),
                incident_id: incident.into(),
                user_id: user,
                nickname: nickname(user),
                value: value.into(),
                source: source.into(),
                created_at: now.utc(),
            },
        ))
    }
    pub async fn submit_stop(
        &self,
        user: i64,
        stop: &str,
        now: Time,
    ) -> Result<(ReportResult, Option<StopSighting>)> {
        self.submit_stop_with_options(user, stop, now, &SubmitOptions::default())
            .await
    }
    pub async fn submit_stop_with_options(
        &self,
        user: i64,
        stop: &str,
        now: Time,
        options: &SubmitOptions,
    ) -> Result<(ReportResult, Option<StopSighting>)> {
        let stop = stop.trim();
        let incident = stop_id(stop);
        let (id, idempotent) = options.report_id("stop", user);
        let since = options.lookup_since(now);
        if idempotent
            && let Some(item) = self
                .find_stop(&id, since)
                .await
                .map_err(|e| format!("look up idempotent stop report: {e}"))?
        {
            return Ok((reconciled(stop_id(&item.stop_id)), Some(item)));
        }
        if !options.hidden
            && let Some(limit) = self.map_limit(user, &incident, now).await?
        {
            return Ok((limit, None));
        }
        let item = StopSighting {
            id,
            stop_id: stop.into(),
            user_id: user,
            created_at: now.utc(),
            hidden: options.hidden,
        };
        let result = if item.hidden {
            self.db.insert_stop(&item).await
        } else {
            let (vote, event) = self
                .vote_action(&incident, user, "ONGOING", options.source(), &item.id, now)
                .await?;
            self.db
                .insert_stop_with_vote(&item, &vote, &event, self.dedupe)
                .await
        };
        if result.is_err()
            && idempotent
            && let Ok(Some(existing)) = self.find_stop(&item.id, since).await
        {
            return Ok((reconciled(stop_id(&existing.stop_id)), Some(existing)));
        }
        match result {
            Err(error)
                if matches!(
                    error.downcast_ref::<StoreError>(),
                    Some(StoreError::DuplicateReport)
                ) =>
            {
                Ok((
                    ReportResult {
                        deduped: true,
                        incident_id: incident,
                        ..Default::default()
                    },
                    None,
                ))
            }
            Err(error) => Err(error),
            Ok(()) => Ok((
                ReportResult {
                    accepted: true,
                    incident_id: incident,
                    ..Default::default()
                },
                Some(item),
            )),
        }
    }
    pub async fn submit_vehicle(
        &self,
        user: i64,
        input: &VehicleReportInput,
        now: Time,
    ) -> Result<(ReportResult, Option<VehicleSighting>)> {
        self.submit_vehicle_with_options(user, input, now, &SubmitOptions::default())
            .await
    }
    pub async fn submit_vehicle_with_options(
        &self,
        user: i64,
        input: &VehicleReportInput,
        now: Time,
        options: &SubmitOptions,
    ) -> Result<(ReportResult, Option<VehicleSighting>)> {
        let _owner = self.vehicle.lock().await;
        let sighting_location = vehicle_report_location(input, now)?;
        let scope = vehicle_scope(input);
        let incident = vehicle_id(&scope);
        let (id, idempotent) = options.report_id("vehicle", user);
        let since = options.lookup_since(now);
        if idempotent
            && let Some(item) = self
                .find_vehicle(&id, since)
                .await
                .map_err(|e| format!("look up idempotent vehicle report: {e}"))?
        {
            return Ok((
                reconciled(vehicle_id(&existing_vehicle_scope(&item))),
                Some(item),
            ));
        }
        for old in self
            .db
            .list_vehicles(epoch(), "", 0)
            .await
            .map_err(|e| format!("check vehicle incident privacy: {e}"))?
        {
            let old_scope = existing_vehicle_scope(&old);
            if vehicle_id(&old_scope) == incident && old_scope != scope {
                return Err("opaque vehicle incident collision".into());
            }
        }
        if !options.hidden
            && let Some(limit) = self.map_limit(user, &incident, now).await?
        {
            return Ok((limit, None));
        }
        let item = VehicleSighting {
            public_vehicle_id: input.public_vehicle_id.clone(),
            id,
            user_id: user,
            mode: input.mode.trim().into(),
            route_label: input.route_label.trim().into(),
            direction: input.direction.trim().into(),
            destination: input.destination.trim().into(),
            departure_seconds: input.departure_seconds,
            live_row_id: input.live_row_id.trim().into(),
            scope_key: incident
                .strip_prefix("vehicle:")
                .unwrap_or(&incident)
                .into(),
            created_at: now.utc(),
            hidden: options.hidden,
            sighting_location,
            ..Default::default()
        };
        let result = if item.hidden {
            self.db.insert_vehicle(&item).await
        } else {
            let (vote, event) = self
                .vote_action(&incident, user, "ONGOING", options.source(), &item.id, now)
                .await?;
            self.db
                .insert_vehicle_with_vote(&item, &vote, &event, self.dedupe)
                .await
        };
        if result.is_err()
            && idempotent
            && let Ok(Some(existing)) = self.find_vehicle(&item.id, since).await
        {
            return Ok((
                reconciled(if item.hidden {
                    vehicle_id(&existing_vehicle_scope(&existing))
                } else {
                    incident
                }),
                Some(existing),
            ));
        }
        match result {
            Err(error)
                if matches!(
                    error.downcast_ref::<StoreError>(),
                    Some(StoreError::DuplicateReport)
                ) =>
            {
                Ok((
                    ReportResult {
                        deduped: true,
                        incident_id: incident,
                        ..Default::default()
                    },
                    None,
                ))
            }
            Err(error) => Err(error),
            Ok(()) => Ok((
                ReportResult {
                    accepted: true,
                    incident_id: incident,
                    ..Default::default()
                },
                Some(item),
            )),
        }
    }
    pub async fn submit_area(
        &self,
        user: i64,
        input: &AreaReportInput,
        now: Time,
    ) -> Result<(ReportResult, Option<AreaReport>)> {
        self.submit_area_with_options(user, input, now, &SubmitOptions::default())
            .await
    }
    pub async fn submit_area_with_options(
        &self,
        user: i64,
        input: &AreaReportInput,
        now: Time,
        options: &SubmitOptions,
    ) -> Result<(ReportResult, Option<AreaReport>)> {
        let _owner = self.area.lock().await;
        let input = normalize_area(input)?;
        let scope = area_scope(&input);
        let incident = area_id(&scope);
        let (id, idempotent) = options.report_id("area", user);
        let since = options.lookup_since(now);
        if idempotent
            && let Some(item) = self
                .find_area(&id, since)
                .await
                .map_err(|e| format!("look up idempotent area report: {e}"))?
        {
            return Ok((reconciled(area_id(&existing_area_scope(&item))), Some(item)));
        }
        for old in self
            .db
            .list_areas(epoch(), 0)
            .await
            .map_err(|e| format!("check area incident privacy: {e}"))?
        {
            let old_scope = area_scope(&area_input(&old));
            if area_id(&old_scope) == incident && old_scope != scope {
                return Err("opaque area incident collision".into());
            }
        }
        if !options.hidden
            && let Some(limit) = self.map_limit(user, &incident, now).await?
        {
            return Ok((limit, None));
        }
        let mut item = AreaReport {
            id,
            user_id: user,
            latitude: input.latitude,
            longitude: input.longitude,
            radius_meters: input.radius_meters,
            description: input.description,
            scope_key: scope.clone(),
            created_at: now.utc(),
            hidden: options.hidden,
        };
        if item.hidden {
            let result = self.db.insert_area(&item).await;
            if result.is_err()
                && idempotent
                && let Ok(Some(existing)) = self.find_area(&item.id, since).await
            {
                return Ok((
                    reconciled(area_id(&existing_area_scope(&existing))),
                    Some(existing),
                ));
            }
            result?;
            return Ok((
                ReportResult {
                    accepted: true,
                    incident_id: incident,
                    ..Default::default()
                },
                Some(item),
            ));
        }
        let (vote, event) = self
            .vote_action(&incident, user, "ONGOING", options.source(), &item.id, now)
            .await?;
        let mut result = self
            .db
            .insert_area_with_vote(&item, &vote, &event, self.dedupe)
            .await;
        if result.as_ref().is_err_and(|e| {
            matches!(
                e.downcast_ref::<StoreError>(),
                Some(StoreError::ReportVoteIncidentMismatch(_))
            )
        }) {
            let compatibility = incident.strip_prefix("area:").unwrap_or(&incident);
            if compatibility != scope {
                let mut compatible = item.clone();
                compatible.scope_key = compatibility.into();
                result = self
                    .db
                    .insert_area_with_vote(&compatible, &vote, &event, self.dedupe)
                    .await;
                if result.is_ok() {
                    item = compatible;
                }
            }
        }
        if result.is_err()
            && idempotent
            && let Ok(Some(existing)) = self.find_area(&item.id, since).await
        {
            return Ok((reconciled(incident), Some(existing)));
        }
        match result {
            Err(error)
                if matches!(
                    error.downcast_ref::<StoreError>(),
                    Some(StoreError::DuplicateReport)
                ) =>
            {
                Ok((
                    ReportResult {
                        deduped: true,
                        incident_id: incident,
                        ..Default::default()
                    },
                    None,
                ))
            }
            Err(error) => Err(error),
            Ok(()) => Ok((
                ReportResult {
                    accepted: true,
                    incident_id: incident,
                    ..Default::default()
                },
                Some(item),
            )),
        }
    }
    pub async fn visible(&self, stop: &str, limit: i64) -> Result<VisibleSightings> {
        Ok(redact_sightings(
            self.db.public_sightings(stop.trim(), limit).await?,
        ))
    }
    pub async fn mine(
        &self,
        catalog: &Catalog,
        user: i64,
        stop: &str,
        now: Time,
        limit: i64,
    ) -> Result<VisibleSightings> {
        let since = now - self.visibility;
        let stops = self.db.list_stops(since, stop, 0).await?;
        let vehicles = self.db.list_vehicles(since, stop, 0).await?;
        let areas = self.db.list_areas(since, 0).await?;
        Ok(user_sightings(
            catalog, stops, vehicles, areas, user, stop, limit,
        ))
    }
    pub async fn incidents(&self, user: i64, limit: i64) -> Result<Vec<IncidentSummary>> {
        Ok(self
            .db
            .public_incidents(user, limit)
            .await?
            .into_iter()
            .map(redact_summary)
            .collect())
    }
    pub async fn map_incidents(&self, user: i64) -> Result<Vec<IncidentSummary>> {
        Ok(self
            .db
            .public_incidents(user, 0)
            .await?
            .into_iter()
            .map(redact_summary)
            .collect())
    }
    pub async fn canonical_incident(&self, incident: &str, since: Time) -> Result<String> {
        let clean = incident.trim();
        let lowercase = lower(clean);
        if let Some(suffix) = lowercase.strip_prefix("area:") {
            let suffix = suffix.trim();
            if opaque_area(suffix) {
                return Ok(format!("area:{suffix}"));
            }
            let old_id = format!("area:{suffix}");
            let mut resolved = String::new();
            for item in self
                .db
                .list_areas(since.utc(), 0)
                .await
                .map_err(|e| format!("resolve area incident alias: {e}"))?
            {
                let logical = area_scope(&area_input(&item));
                let stored = existing_area_scope(&item);
                if format!("area:{}", sanitize_key(&logical)) != old_id
                    && format!("area:{}", sanitize_key(&stored)) != old_id
                {
                    continue;
                }
                let candidate = area_id(&logical);
                if !resolved.is_empty() && resolved != candidate {
                    return Err("ambiguous area incident alias".into());
                }
                resolved = candidate;
            }
            return Ok(if resolved.is_empty() {
                clean.into()
            } else {
                resolved
            });
        }
        if lowercase.starts_with("vehicle:") {
            if hashed(&lowercase, "vehicle:pub") {
                return Ok(lowercase);
            }
            let mut resolved = String::new();
            for item in self
                .db
                .list_vehicles(since.utc(), "", 0)
                .await
                .map_err(|e| format!("resolve vehicle incident alias: {e}"))?
            {
                let logical = existing_vehicle_scope(&item);
                if format!("vehicle:{}", sanitize_key(&logical)) != lowercase
                    && format!("vehicle:{}", sanitize_key(&item.scope_key)) != lowercase
                {
                    continue;
                }
                let candidate = vehicle_id(&logical);
                if !resolved.is_empty() && resolved != candidate {
                    return Err("ambiguous vehicle incident alias".into());
                }
                resolved = candidate;
            }
            return Ok(if resolved.is_empty() {
                clean.into()
            } else {
                resolved
            });
        }
        Ok(clean.into())
    }
    pub async fn detail(&self, incident: &str, user: i64, now: Time) -> Result<IncidentDetail> {
        if incident.trim().is_empty() {
            return Err("incident id is required".into());
        }
        let incident = self
            .canonical_incident(incident, now - Duration::hours(24))
            .await?;
        Ok(redact_detail(self.db.public_detail(&incident, user).await?))
    }
    pub async fn vote(
        &self,
        incident: &str,
        user: i64,
        value: &str,
        now: Time,
    ) -> Result<IncidentVoteSummary> {
        self.vote_from_source(incident, user, value, "vote", &generate_id(), now)
            .await
    }
    pub async fn vote_from_source(
        &self,
        incident: &str,
        user: i64,
        value: &str,
        source: &str,
        event_id: &str,
        now: Time,
    ) -> Result<IncidentVoteSummary> {
        let source = if source.is_empty() { "vote" } else { source };
        let incident = self
            .canonical_incident(incident, now - Duration::hours(24))
            .await?;
        self.detail(&incident, user, now).await?;
        if let Some(vote) = self.current_vote(&incident, user).await?
            && vote.value == value
            && now - vote.updated_at < Duration::minutes(30)
        {
            return Err(RateLimit {
                reason: "same_vote",
                remaining: Duration::minutes(30) - (now - vote.updated_at),
            }
            .into());
        }
        if matches!(source, "vote" | "telegram_chat") {
            let since = now - Duration::hours(1);
            let total = self
                .db
                .count_votes(user, "vote", since)
                .await?
                .wrapping_add(self.db.count_votes(user, "telegram_chat", since).await?);
            if total >= 20 {
                return Err(RateLimit {
                    reason: "vote_action_limit",
                    remaining: Duration::hours(1),
                }
                .into());
            }
        }
        let (vote, event) = self
            .vote_action(&incident, user, value, source, event_id, now)
            .await?;
        self.db.record_vote(&vote, &event).await?;
        let mut result = IncidentVoteSummary::default();
        for vote in self.db.list_votes(&incident).await? {
            if vote.updated_at < now - Duration::hours(24) {
                continue;
            }
            match vote.value.as_str() {
                "ONGOING" => result.ongoing += 1,
                "CLEARED" => result.cleared += 1,
                _ => {}
            }
            if user > 0 && vote.user_id == user {
                result.user_value = vote.value;
            }
        }
        Ok(result)
    }
    pub async fn comment(
        &self,
        incident: &str,
        user: i64,
        body: &str,
        now: Time,
    ) -> Result<IncidentComment> {
        let incident = self
            .canonical_incident(incident, now - Duration::hours(24))
            .await?;
        self.detail(&incident, user, now).await?;
        let body = body.trim();
        if body.is_empty() {
            return Err("comment is required".into());
        }
        if body.chars().count() > 280 {
            return Err("comment is too long".into());
        }
        let since = now - Duration::hours(1);
        if self.db.count_comments_user(user, since).await? >= 10 {
            return Err(RateLimit {
                reason: "comment_action_limit",
                remaining: Duration::hours(1),
            }
            .into());
        }
        if self.db.count_comments_incident(&incident, since).await? >= 50 {
            return Err(RateLimit {
                reason: "incident_comment_limit",
                remaining: Duration::hours(1),
            }
            .into());
        }
        let item = IncidentComment {
            id: generate_id(),
            incident_id: incident,
            user_id: user,
            nickname: nickname(user),
            body: body.into(),
            created_at: now.utc(),
        };
        self.db.insert_comment(&item).await?;
        Ok(redact_comment(item))
    }
}
