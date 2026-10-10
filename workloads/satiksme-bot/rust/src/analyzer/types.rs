//! Private analyzer input and output contracts. They are never public response DTOs.
use crate::{model::null_default, time::Time};
use serde::{Deserialize, Serialize};
fn zero<T: Default + PartialEq>(v: &T) -> bool {
    *v == T::default()
}
fn empty<T>(v: &Option<Vec<T>>) -> bool {
    v.as_ref().is_none_or(Vec::is_empty)
}

#[derive(Clone, Default, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct StopCandidate {
    #[serde(rename = "id", deserialize_with = "null_default")]
    pub id: String,
    #[serde(rename = "name", deserialize_with = "null_default")]
    pub name: String,
    #[serde(rename = "modes", skip_serializing_if = "empty")]
    pub modes: Option<Vec<String>>,
    #[serde(rename = "routeLabels", skip_serializing_if = "empty")]
    pub route_labels: Option<Vec<String>>,
    #[serde(
        rename = "latitude",
        deserialize_with = "null_default",
        skip_serializing_if = "zero"
    )]
    pub latitude: f64,
    #[serde(
        rename = "longitude",
        deserialize_with = "null_default",
        skip_serializing_if = "zero"
    )]
    pub longitude: f64,
    #[serde(
        rename = "score",
        deserialize_with = "null_default",
        skip_serializing_if = "zero"
    )]
    pub score: i64,
}

#[derive(Clone, Default, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct VehicleCandidate {
    #[serde(skip)]
    pub public_vehicle_id: String,
    #[serde(rename = "id", deserialize_with = "null_default")]
    pub id: String,
    #[serde(rename = "mode", deserialize_with = "null_default")]
    pub mode: String,
    #[serde(rename = "routeLabel", deserialize_with = "null_default")]
    pub route_label: String,
    #[serde(
        rename = "direction",
        deserialize_with = "null_default",
        skip_serializing_if = "String::is_empty"
    )]
    pub direction: String,
    #[serde(
        rename = "destination",
        deserialize_with = "null_default",
        skip_serializing_if = "String::is_empty"
    )]
    pub destination: String,
    #[serde(
        rename = "stopId",
        deserialize_with = "null_default",
        skip_serializing_if = "String::is_empty"
    )]
    pub stop_id: String,
    #[serde(
        rename = "stopName",
        deserialize_with = "null_default",
        skip_serializing_if = "String::is_empty"
    )]
    pub stop_name: String,
    #[serde(
        rename = "departureSeconds",
        deserialize_with = "null_default",
        skip_serializing_if = "zero"
    )]
    pub departure_seconds: i64,
    #[serde(
        rename = "liveRowId",
        deserialize_with = "null_default",
        skip_serializing_if = "String::is_empty"
    )]
    pub live_row_id: String,
    #[serde(
        rename = "latitude",
        deserialize_with = "null_default",
        skip_serializing_if = "zero"
    )]
    pub latitude: f64,
    #[serde(
        rename = "longitude",
        deserialize_with = "null_default",
        skip_serializing_if = "zero"
    )]
    pub longitude: f64,
    #[serde(
        rename = "matchedStopId",
        deserialize_with = "null_default",
        skip_serializing_if = "String::is_empty"
    )]
    pub matched_stop_id: String,
    #[serde(
        rename = "matchedStopName",
        deserialize_with = "null_default",
        skip_serializing_if = "String::is_empty"
    )]
    pub matched_stop_name: String,
    #[serde(
        rename = "distanceMeters",
        deserialize_with = "null_default",
        skip_serializing_if = "zero"
    )]
    pub distance_meters: i64,
    #[serde(
        rename = "score",
        deserialize_with = "null_default",
        skip_serializing_if = "zero"
    )]
    pub score: i64,
}

#[derive(Clone, Default, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct IncidentCandidate {
    #[serde(rename = "id", deserialize_with = "null_default")]
    pub id: String,
    #[serde(rename = "scope", deserialize_with = "null_default")]
    pub scope: String,
    #[serde(rename = "subjectName", deserialize_with = "null_default")]
    pub subject_name: String,
    #[serde(
        rename = "subjectId",
        deserialize_with = "null_default",
        skip_serializing_if = "String::is_empty"
    )]
    pub subject_id: String,
    #[serde(
        rename = "stopId",
        deserialize_with = "null_default",
        skip_serializing_if = "String::is_empty"
    )]
    pub stop_id: String,
    #[serde(
        rename = "score",
        deserialize_with = "null_default",
        skip_serializing_if = "zero"
    )]
    pub score: i64,
}

#[derive(Clone, Default, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct AreaCandidate {
    #[serde(rename = "id", deserialize_with = "null_default")]
    pub id: String,
    #[serde(rename = "label", deserialize_with = "null_default")]
    pub label: String,
    #[serde(rename = "latitude", deserialize_with = "null_default")]
    pub latitude: f64,
    #[serde(rename = "longitude", deserialize_with = "null_default")]
    pub longitude: f64,
    #[serde(rename = "radiusMeters", deserialize_with = "null_default")]
    pub radius_meters: i64,
    #[serde(rename = "description", deserialize_with = "null_default")]
    pub description: String,
    #[serde(rename = "anchors", skip_serializing_if = "empty")]
    pub anchors: Option<Vec<String>>,
    #[serde(
        rename = "score",
        deserialize_with = "null_default",
        skip_serializing_if = "zero"
    )]
    pub score: i64,
}

#[derive(Clone, Default, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct CandidateContext {
    #[serde(rename = "stops")]
    pub stops: Option<Vec<StopCandidate>>,
    #[serde(rename = "vehicles")]
    pub vehicles: Option<Vec<VehicleCandidate>>,
    #[serde(rename = "areas", skip_serializing_if = "empty")]
    pub areas: Option<Vec<AreaCandidate>>,
    #[serde(rename = "incidents")]
    pub incidents: Option<Vec<IncidentCandidate>>,
}

#[derive(Clone, Default, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct BatchDecision {
    #[serde(rename = "reports")]
    pub reports: Option<Vec<BatchReportDecision>>,
    #[serde(rename = "votes")]
    pub votes: Option<Vec<BatchVoteDecision>>,
    #[serde(rename = "ignored")]
    pub ignored: Option<Vec<BatchIgnoredDecision>>,
    #[serde(rename = "modelMeta", deserialize_with = "null_default")]
    pub model_meta: BatchModelMeta,
}

#[derive(Clone, Default, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct BatchReportDecision {
    #[serde(rename = "id", deserialize_with = "null_default")]
    pub id: String,
    #[serde(rename = "action", deserialize_with = "null_default")]
    pub action: String,
    #[serde(rename = "targetType", deserialize_with = "null_default")]
    pub target_type: String,
    #[serde(rename = "targetId", deserialize_with = "null_default")]
    pub target_id: String,
    #[serde(rename = "confidence", deserialize_with = "null_default")]
    pub confidence: f64,
    #[serde(rename = "reason", deserialize_with = "null_default")]
    pub reason: String,
    #[serde(
        rename = "language",
        deserialize_with = "null_default",
        skip_serializing_if = "String::is_empty"
    )]
    pub language: String,
    #[serde(rename = "sourceMessageIds")]
    pub source_message_i_ds: Option<Vec<i64>>,
}

#[derive(Clone, Default, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct BatchVoteDecision {
    #[serde(rename = "action", deserialize_with = "null_default")]
    pub action: String,
    #[serde(rename = "targetType", deserialize_with = "null_default")]
    pub target_type: String,
    #[serde(rename = "targetId", deserialize_with = "null_default")]
    pub target_id: String,
    #[serde(rename = "confidence", deserialize_with = "null_default")]
    pub confidence: f64,
    #[serde(rename = "reason", deserialize_with = "null_default")]
    pub reason: String,
    #[serde(
        rename = "language",
        deserialize_with = "null_default",
        skip_serializing_if = "String::is_empty"
    )]
    pub language: String,
    #[serde(rename = "sourceMessageIds")]
    pub source_message_i_ds: Option<Vec<i64>>,
}

#[derive(Clone, Default, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct BatchIgnoredDecision {
    #[serde(rename = "messageId", deserialize_with = "null_default")]
    pub message_id: i64,
    #[serde(rename = "reason", deserialize_with = "null_default")]
    pub reason: String,
}

#[derive(Clone, Default, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct BatchModelMeta {
    #[serde(
        rename = "selectedModel",
        deserialize_with = "null_default",
        skip_serializing_if = "String::is_empty"
    )]
    pub selected_model: String,
    #[serde(
        rename = "provider",
        deserialize_with = "null_default",
        skip_serializing_if = "String::is_empty"
    )]
    pub provider: String,
}

#[derive(Clone, Default, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct ChatAnalyzerMessage {
    #[serde(rename = "id", deserialize_with = "null_default")]
    pub id: String,
    #[serde(rename = "chatId", deserialize_with = "null_default")]
    pub chat_id: String,
    #[serde(rename = "messageId", deserialize_with = "null_default")]
    pub message_id: i64,
    #[serde(rename = "senderId", deserialize_with = "null_default")]
    pub sender_id: i64,
    #[serde(rename = "senderStableId", deserialize_with = "null_default")]
    pub sender_stable_id: String,
    #[serde(rename = "senderNickname", deserialize_with = "null_default")]
    pub sender_nickname: String,
    #[serde(rename = "text", deserialize_with = "null_default")]
    pub text: String,
    #[serde(rename = "messageDate", deserialize_with = "null_default")]
    pub message_date: Time,
    #[serde(rename = "receivedAt", deserialize_with = "null_default")]
    pub received_at: Time,
    #[serde(
        rename = "replyToMessageId",
        deserialize_with = "null_default",
        skip_serializing_if = "zero"
    )]
    pub reply_to_message_id: i64,
    #[serde(rename = "status", deserialize_with = "null_default")]
    pub status: String,
    #[serde(rename = "attempts", deserialize_with = "null_default")]
    pub attempts: i64,
    #[serde(
        rename = "analysisJson",
        deserialize_with = "null_default",
        skip_serializing_if = "String::is_empty"
    )]
    pub analysis_json: String,
    #[serde(
        rename = "appliedActionId",
        deserialize_with = "null_default",
        skip_serializing_if = "String::is_empty"
    )]
    pub applied_action_id: String,
    #[serde(
        rename = "appliedTargetKey",
        deserialize_with = "null_default",
        skip_serializing_if = "String::is_empty"
    )]
    pub applied_target_key: String,
    #[serde(
        rename = "batchId",
        deserialize_with = "null_default",
        skip_serializing_if = "String::is_empty"
    )]
    pub batch_id: String,
    #[serde(
        rename = "lastError",
        deserialize_with = "null_default",
        skip_serializing_if = "String::is_empty"
    )]
    pub last_error: String,
    #[serde(rename = "processedAt", deserialize_with = "null_default")]
    pub processed_at: Time,
}

#[derive(Clone, Default, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
pub struct BatchItem {
    pub message: ChatAnalyzerMessage,
    pub candidates: CandidateContext,
    pub stop_directory: Option<Vec<StopCandidate>>,
}

#[derive(Clone, Default, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ChatAnalyzerBatch {
    pub id: String,
    pub status: String,
    pub dry_run: bool,
    pub started_at: Time,
    pub finished_at: Time,
    pub message_count: i64,
    pub report_count: i64,
    pub vote_count: i64,
    pub ignored_count: i64,
    pub would_apply: i64,
    pub applied_count: i64,
    pub error_count: i64,
    pub model: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub selected_model: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub result_json: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub error: String,
}
