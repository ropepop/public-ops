//! Private analyzer procedure calls use the existing database identity and send once.
use super::{ChatAnalyzerBatch, ChatAnalyzerMessage};
use crate::{Result, model::null_default, spacetime::Database, store::field, time::Time};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use telegramweb::signing::go_serialize;

#[derive(Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct WireMessage {
    #[serde(deserialize_with = "null_default")]
    id: String,
    #[serde(deserialize_with = "null_default")]
    chat_id: String,
    message_id: Value,
    sender_id: Value,
    #[serde(deserialize_with = "null_default")]
    sender_stable_id: String,
    #[serde(deserialize_with = "null_default")]
    sender_nickname: String,
    #[serde(deserialize_with = "null_default")]
    text: String,
    #[serde(deserialize_with = "null_default")]
    message_date: String,
    #[serde(deserialize_with = "null_default")]
    received_at: String,
    reply_to_message_id: Value,
    #[serde(deserialize_with = "null_default")]
    status: String,
    #[serde(deserialize_with = "null_default")]
    attempts: i64,
    #[serde(deserialize_with = "null_default")]
    analysis_json: String,
    #[serde(deserialize_with = "null_default")]
    applied_action_id: String,
    #[serde(deserialize_with = "null_default")]
    applied_target_key: String,
    #[serde(
        deserialize_with = "null_default",
        skip_serializing_if = "String::is_empty"
    )]
    batch_id: String,
    #[serde(deserialize_with = "null_default")]
    last_error: String,
    #[serde(deserialize_with = "null_default")]
    processed_at: String,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct WireBatch<'a> {
    id: &'a str,
    status: &'a str,
    dry_run: bool,
    started_at: String,
    finished_at: String,
    message_count: i64,
    report_count: i64,
    vote_count: i64,
    ignored_count: i64,
    would_apply: i64,
    applied_count: i64,
    error_count: i64,
    model: &'a str,
    selected_model: &'a str,
    result_json: &'a str,
    error: &'a str,
}
impl Database {
    pub async fn analyzer_checkpoint(&self, chat: &str) -> Result<(i64, bool)> {
        let value = self
            .procedure("service_get_chat_analyzer_checkpoint", json!([chat.trim()]))
            .await?;
        let last: i64 = field(value.clone(), "lastMessageId")?;
        Ok((last, field::<bool>(value, "found")?))
    }
    pub async fn analyzer_set_checkpoint(&self, chat: &str, message: i64, at: Time) -> Result<()> {
        self.procedure(
            "service_set_chat_analyzer_checkpoint",
            json!([chat.trim(), message.to_string(), at.seconds()]),
        )
        .await
        .map(|_| ())
    }
    pub async fn analyzer_enqueue(&self, item: &ChatAnalyzerMessage) -> Result<bool> {
        let wire = WireMessage {
            id: item.id.clone(),
            chat_id: item.chat_id.clone(),
            message_id: json!(item.message_id.to_string()),
            sender_id: json!(item.sender_id.to_string()),
            sender_stable_id: item.sender_stable_id.clone(),
            sender_nickname: item.sender_nickname.clone(),
            text: item.text.clone(),
            message_date: item.message_date.seconds(),
            received_at: item.received_at.seconds(),
            reply_to_message_id: json!(item.reply_to_message_id.to_string()),
            status: if item.status.is_empty() {
                "pending".into()
            } else {
                item.status.clone()
            },
            attempts: item.attempts,
            analysis_json: item.analysis_json.clone(),
            applied_action_id: item.applied_action_id.clone(),
            applied_target_key: item.applied_target_key.clone(),
            batch_id: item.batch_id.clone(),
            last_error: item.last_error.clone(),
            processed_at: optional_time(item.processed_at),
        };
        field(
            self.procedure(
                "service_enqueue_chat_analyzer_message",
                json!([go_serialize(&wire)?]),
            )
            .await?,
            "inserted",
        )
    }
    pub async fn analyzer_pending(&self, limit: i64) -> Result<Vec<ChatAnalyzerMessage>> {
        let rows: Vec<WireMessage> = field(
            self.procedure(
                "service_list_pending_chat_analyzer_messages",
                json!([limit]),
            )
            .await?,
            "messages",
        )?;
        rows.into_iter()
            .map(|v| {
                Ok(ChatAnalyzerMessage {
                    message_id: parse_id(&v.message_id, "messageId")?,
                    sender_id: parse_id(&v.sender_id, "senderId")?,
                    reply_to_message_id: parse_id(&v.reply_to_message_id, "replyToMessageId")?,
                    message_date: parse_time(&v.message_date, "messageDate")?,
                    received_at: parse_time(&v.received_at, "receivedAt")?,
                    processed_at: if v.processed_at.trim().is_empty() {
                        Time::default()
                    } else {
                        parse_time(&v.processed_at, "processedAt")?
                    },
                    id: v.id.trim().into(),
                    chat_id: v.chat_id.trim().into(),
                    sender_stable_id: v.sender_stable_id.trim().into(),
                    sender_nickname: v.sender_nickname.trim().into(),
                    text: v.text,
                    status: v.status.trim().into(),
                    attempts: v.attempts,
                    analysis_json: v.analysis_json,
                    applied_action_id: v.applied_action_id.trim().into(),
                    applied_target_key: v.applied_target_key.trim().into(),
                    batch_id: v.batch_id.trim().into(),
                    last_error: v.last_error,
                })
            })
            .collect()
    }
    pub async fn analyzer_mark(&self, outcome: &MessageOutcome) -> Result<()> {
        self.procedure(
            "service_mark_chat_analyzer_message_processed",
            json!([
                outcome.id.trim(),
                outcome.status,
                outcome.analysis_json.trim(),
                outcome.applied_action_id.trim(),
                outcome.applied_target_key.trim(),
                outcome.batch_id.trim(),
                outcome.last_error.trim(),
                outcome.processed_at.seconds()
            ]),
        )
        .await
        .map(|_| ())
    }
    pub async fn analyzer_save_batch(&self, batch: &ChatAnalyzerBatch) -> Result<()> {
        let wire = WireBatch {
            id: batch.id.trim(),
            status: if batch.status.is_empty() {
                "running"
            } else {
                &batch.status
            },
            dry_run: batch.dry_run,
            started_at: batch.started_at.seconds(),
            finished_at: optional_time(batch.finished_at),
            message_count: batch.message_count,
            report_count: batch.report_count,
            vote_count: batch.vote_count,
            ignored_count: batch.ignored_count,
            would_apply: batch.would_apply,
            applied_count: batch.applied_count,
            error_count: batch.error_count,
            model: batch.model.trim(),
            selected_model: batch.selected_model.trim(),
            result_json: &batch.result_json,
            error: &batch.error,
        };
        self.procedure(
            "service_save_chat_analyzer_batch",
            json!([go_serialize(&wire)?]),
        )
        .await
        .map(|_| ())
    }
    pub async fn analyzer_count_sender(&self, chat: &str, sender: i64, since: Time) -> Result<i64> {
        field(
            self.procedure(
                "service_count_chat_analyzer_messages_by_sender_since",
                json!([chat.trim(), sender.to_string(), since.seconds()]),
            )
            .await?,
            "count",
        )
    }
    pub async fn analyzer_count_target(&self, target: &str, since: Time) -> Result<i64> {
        field(
            self.procedure(
                "service_count_chat_analyzer_applied_by_target_since",
                json!([target.trim(), since.seconds()]),
            )
            .await?,
            "count",
        )
    }
}
#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct MessageOutcome {
    pub id: String,
    pub status: String,
    pub analysis_json: String,
    pub applied_action_id: String,
    pub applied_target_key: String,
    pub batch_id: String,
    pub last_error: String,
    pub processed_at: Time,
}
fn optional_time(time: Time) -> String {
    if time.is_zero() {
        String::new()
    } else {
        time.seconds()
    }
}
fn parse_time(raw: &str, field: &str) -> Result<Time> {
    raw.trim()
        .parse()
        .map_err(|e| format!("parse chat analyzer {field}: {e}").into())
}
fn parse_id(value: &Value, field: &str) -> Result<i64> {
    if let Some(raw) = value.as_str() {
        return raw
            .trim()
            .parse()
            .map_err(|e| format!("parse chat analyzer {field}: {e}").into());
    }
    if let Some(value) = value.as_f64() {
        // Deployed Go's map decoder uses float64 for non-string IDs. Canonical stored IDs are strings.
        let cast = if !(-9_223_372_036_854_775_808.0..9_223_372_036_854_775_808.0).contains(&value)
        {
            i64::MIN
        } else {
            value as i64
        };
        if value == cast as f64 {
            return Ok(cast);
        }
        return Err(format!("parse chat analyzer {field}: non-integer number").into());
    }
    Err(format!("parse chat analyzer {field}: unsupported value").into())
}
