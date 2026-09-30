//! Canonical Spacetime procedure boundary; mutations are sent once.
use crate::{Result, model::*, spacetime::Database, time::Time};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use telegramweb::signing::go_json;

#[derive(Debug)]
pub enum StoreError {
    DuplicateReport,
    ReportVoteIncidentMismatch(String),
}
impl std::fmt::Display for StoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::DuplicateReport => f.write_str("duplicate report"),
            Self::ReportVoteIncidentMismatch(cause) => {
                write!(f, "report and vote incident mismatch: {cause}")
            }
        }
    }
}
impl std::error::Error for StoreError {}
pub fn decode<T: DeserializeOwned + Default>(value: Value) -> Result<T> {
    serde_json::from_value::<Option<T>>(value)
        .map(Option::unwrap_or_default)
        .map_err(|e| format!("decode payload: {e}").into())
}
pub(crate) fn field<T: DeserializeOwned + Default>(value: Value, name: &str) -> Result<T> {
    if !value.is_object() && !value.is_null() {
        return Err("decode payload: expected object".into());
    }
    decode(value[name].clone())
}
fn private_payload(item: &impl Serialize, user: i64, extra: &[(&str, Value)]) -> Result<String> {
    let mut value = serde_json::to_value(item)?;
    value["stableId"] = json!(stable_id(user));
    value["userId"] = json!(user.to_string());
    if let Some(nick) = value.get_mut("nickname") {
        let clean = nick.as_str().unwrap_or_default().trim();
        *nick = json!(if clean.is_empty() {
            nickname(user)
        } else {
            clean.to_owned()
        });
    }
    for (key, field) in extra {
        value[*key] = field.clone();
    }
    go_json(&value)
}
fn stop_payload(item: &StopSighting) -> Result<String> {
    private_payload(item, item.user_id, &[("hidden", json!(item.hidden))])
}
fn vehicle_payload(item: &VehicleSighting) -> Result<String> {
    private_payload(
        item,
        item.user_id,
        &[
            ("hidden", json!(item.hidden)),
            ("scopeKey", json!(item.scope_key)),
        ],
    )
}
fn area_payload(item: &AreaReport) -> Result<String> {
    private_payload(
        item,
        item.user_id,
        &[
            ("hidden", json!(item.hidden)),
            ("scopeKey", json!(item.scope_key)),
        ],
    )
}
fn vote_payload(item: &IncidentVote) -> Result<String> {
    private_payload(item, item.user_id, &[])
}
fn event_payload(item: &IncidentVoteEvent) -> Result<String> {
    private_payload(item, item.user_id, &[])
}
fn dedupe(value: Value) -> Result<()> {
    if field::<bool>(value, "deduped")? {
        Err(StoreError::DuplicateReport.into())
    } else {
        Ok(())
    }
}
fn missing_procedure(error: &crate::Error) -> bool {
    let value = error.to_string().to_lowercase();
    value.contains("nonexistent procedure") || value.contains("unknown procedure")
}

impl Database {
    pub async fn health_check(&self) -> Result<()> {
        self.sql("SELECT feed FROM satiksmebot_public_live_snapshot_state LIMIT 1")
            .await
            .map(|_| ())
    }
    pub async fn insert_stop(&self, item: &StopSighting) -> Result<()> {
        self.procedure("service_put_stop_sighting", json!([stop_payload(item)?]))
            .await
            .map(|_| ())
    }
    pub async fn insert_stop_with_vote(
        &self,
        item: &StopSighting,
        vote: &IncidentVote,
        event: &IncidentVoteEvent,
        window: chrono::Duration,
    ) -> Result<()> {
        dedupe(
            self.procedure(
                "service_record_stop_sighting_with_vote",
                json!([
                    stop_payload(item)?,
                    vote_payload(vote)?,
                    event_payload(event)?,
                    window.num_seconds() as u32
                ]),
            )
            .await?,
        )
    }
    pub async fn list_stops(
        &self,
        since: Time,
        stop: &str,
        limit: i64,
    ) -> Result<Vec<StopSighting>> {
        field(
            self.procedure(
                "service_list_stop_sightings_since",
                json!([since.seconds(), stop, limit]),
            )
            .await?,
            "sightings",
        )
    }
    pub async fn last_stop(&self, user: i64, stop: &str) -> Result<Option<StopSighting>> {
        field(
            self.procedure(
                "service_get_last_stop_sighting",
                json!([user.to_string(), stop]),
            )
            .await?,
            "sighting",
        )
    }
    pub async fn insert_vehicle(&self, item: &VehicleSighting) -> Result<()> {
        self.procedure(
            "service_put_vehicle_sighting",
            json!([vehicle_payload(item)?]),
        )
        .await
        .map(|_| ())
    }
    pub async fn insert_vehicle_with_vote(
        &self,
        item: &VehicleSighting,
        vote: &IncidentVote,
        event: &IncidentVoteEvent,
        window: chrono::Duration,
    ) -> Result<()> {
        dedupe(
            self.procedure(
                "service_record_vehicle_sighting_with_vote",
                json!([
                    vehicle_payload(item)?,
                    vote_payload(vote)?,
                    event_payload(event)?,
                    window.num_seconds() as u32
                ]),
            )
            .await?,
        )
    }
    pub async fn list_vehicles(
        &self,
        since: Time,
        stop: &str,
        limit: i64,
    ) -> Result<Vec<VehicleSighting>> {
        field(
            self.procedure(
                "service_list_vehicle_sightings_since",
                json!([since.seconds(), stop, limit]),
            )
            .await?,
            "sightings",
        )
    }
    pub async fn last_vehicle(&self, user: i64, scope: &str) -> Result<Option<VehicleSighting>> {
        field(
            self.procedure(
                "service_get_last_vehicle_sighting",
                json!([user.to_string(), scope]),
            )
            .await?,
            "sighting",
        )
    }
    pub async fn insert_area(&self, item: &AreaReport) -> Result<()> {
        self.procedure("service_put_area_report", json!([area_payload(item)?]))
            .await
            .map(|_| ())
    }
    pub async fn insert_area_with_vote(
        &self,
        item: &AreaReport,
        vote: &IncidentVote,
        event: &IncidentVoteEvent,
        window: chrono::Duration,
    ) -> Result<()> {
        let payload = self
            .procedure(
                "service_record_area_report_with_vote",
                json!([
                    area_payload(item)?,
                    vote_payload(vote)?,
                    event_payload(event)?,
                    window.num_seconds() as u32
                ]),
            )
            .await;
        match payload {
            Err(error)
                if error
                    .to_string()
                    .to_lowercase()
                    .contains("report and vote incident mismatch") =>
            {
                Err(StoreError::ReportVoteIncidentMismatch(error.to_string()).into())
            }
            Err(error) => Err(error),
            Ok(value) => dedupe(value),
        }
    }
    pub async fn list_areas(&self, since: Time, limit: i64) -> Result<Vec<AreaReport>> {
        field(
            self.procedure(
                "service_list_area_reports_since",
                json!([since.seconds(), limit]),
            )
            .await?,
            "reports",
        )
    }
    pub async fn last_area(&self, user: i64, scope: &str) -> Result<Option<AreaReport>> {
        field(
            self.procedure(
                "service_get_last_area_report",
                json!([user.to_string(), scope]),
            )
            .await?,
            "report",
        )
    }
    pub async fn public_sightings(&self, stop: &str, limit: i64) -> Result<VisibleSightings> {
        decode(
            self.procedure("list_public_sightings", json!([stop.trim(), limit.max(0)]))
                .await?,
        )
    }
    pub async fn set_live_viewer(&self, session: &str, page: &str, visible: bool) -> Result<()> {
        self.procedure(
            "set_live_viewer_state",
            json!([session.trim(), page.trim(), visible]),
        )
        .await
        .map(|_| ())
    }
    pub async fn upsert_vote(&self, vote: &IncidentVote) -> Result<()> {
        self.procedure("service_upsert_incident_vote", json!([vote_payload(vote)?]))
            .await
            .map(|_| ())
    }
    pub async fn record_vote(&self, vote: &IncidentVote, event: &IncidentVoteEvent) -> Result<()> {
        self.procedure(
            "service_record_incident_vote",
            json!([vote_payload(vote)?, event_payload(event)?]),
        )
        .await
        .map(|_| ())
    }
    pub async fn list_votes(&self, incident: &str) -> Result<Vec<IncidentVote>> {
        field(
            self.procedure("service_list_incident_votes", json!([incident]))
                .await?,
            "votes",
        )
    }
    async fn viewer_procedure(&self, viewer: i64, name: &str, args: Value) -> Result<Value> {
        let subject = if viewer > 0 {
            stable_id(viewer)
        } else {
            "anonymous:satiksme-public".into()
        };
        let token = self.token(Time::now(), &subject, &["satiksme_viewer".into()], None)?;
        self.procedure_with_token(name, args, &token).await
    }
    pub async fn public_incidents(&self, viewer: i64, limit: i64) -> Result<Vec<IncidentSummary>> {
        field(
            self.viewer_procedure(viewer, "list_public_incidents", json!([limit.max(0)]))
                .await?,
            "incidents",
        )
    }
    pub async fn public_detail(&self, incident: &str, viewer: i64) -> Result<IncidentDetail> {
        decode(
            self.viewer_procedure(
                viewer,
                "get_public_incident_detail",
                json!([incident.trim()]),
            )
            .await?,
        )
    }
    pub async fn list_vote_events(
        &self,
        incident: &str,
        since: Time,
        limit: i64,
    ) -> Result<Vec<IncidentVoteEvent>> {
        field(
            self.procedure(
                "service_list_incident_vote_events",
                json!([incident, since.seconds(), limit]),
            )
            .await?,
            "events",
        )
    }
    pub async fn count_reports(&self, user: i64, since: Time) -> Result<i64> {
        field(
            self.procedure(
                "service_count_map_reports_by_user_since",
                json!([user.to_string(), since.seconds()]),
            )
            .await?,
            "count",
        )
    }
    pub async fn count_votes(&self, user: i64, source: &str, since: Time) -> Result<i64> {
        field(
            self.procedure(
                "service_count_incident_vote_events_by_user_since",
                json!([user.to_string(), source, since.seconds()]),
            )
            .await?,
            "count",
        )
    }
    pub async fn count_comments_user(&self, user: i64, since: Time) -> Result<i64> {
        match self
            .procedure(
                "service_count_incident_comments_by_user_since",
                json!([user.to_string(), since.seconds()]),
            )
            .await
        {
            Ok(value) => field(value, "count"),
            Err(error) if missing_procedure(&error) => Ok(0),
            Err(error) => Err(error),
        }
    }
    pub async fn count_comments_incident(&self, incident: &str, since: Time) -> Result<i64> {
        match self
            .procedure(
                "service_count_incident_comments_by_incident_since",
                json!([incident.trim(), since.seconds()]),
            )
            .await
        {
            Ok(value) => field(value, "count"),
            Err(error) if missing_procedure(&error) => Ok(self
                .list_comments(incident, 100)
                .await?
                .iter()
                .filter(|c| c.created_at >= since.utc())
                .count() as i64),
            Err(error) => Err(error),
        }
    }
    pub async fn insert_comment(&self, item: &IncidentComment) -> Result<()> {
        self.procedure(
            "service_put_incident_comment",
            json!([private_payload(item, item.user_id, &[])?]),
        )
        .await
        .map(|_| ())
    }
    pub async fn list_comments(&self, incident: &str, limit: i64) -> Result<Vec<IncidentComment>> {
        field(
            self.procedure("service_list_incident_comments", json!([incident, limit]))
                .await?,
            "comments",
        )
    }
    pub async fn count_live_viewers(&self, since: Time) -> Result<i64> {
        field(
            self.procedure("service_count_live_viewers", json!([since.seconds()]))
                .await?,
            "count",
        )
    }
    pub async fn cleanup_live_viewers(&self, cutoff: Time) -> Result<()> {
        self.procedure("service_cleanup_live_viewers", json!([cutoff.seconds()]))
            .await
            .map(|_| ())
    }
    pub async fn upsert_live_state(&self, state: Value) -> Result<()> {
        self.procedure(
            "service_upsert_live_snapshot_state",
            json!([go_json(&state)?]),
        )
        .await
        .map(|_| ())
    }
    pub async fn cleanup_expired(&self, cutoff: Time) -> Result<Value> {
        self.procedure(
            "service_cleanup_expired_state",
            json!([Time::now().seconds(), cutoff.seconds()]),
        )
        .await
    }
}
