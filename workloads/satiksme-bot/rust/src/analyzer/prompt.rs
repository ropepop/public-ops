use super::{
    candidates::{fuzzy_score, normalize_text, stop_location_aliases, stop_name_token_boost},
    types::*,
};
use crate::model::IncidentSummary;
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};

pub const BATCH_SYSTEM_PROMPT: &str = include_str!("prompt_batch.txt");
pub const LOCATION_SYSTEM_PROMPT: &str = include_str!("prompt_location.txt");
const ACTIONS: [&str; 6] = [
    "sighting",
    "notice",
    "confirmation",
    "denial",
    "cleared",
    "ignore",
];
const TARGETS: [&str; 5] = ["stop", "vehicle", "area", "incident", "report"];
fn zero(v: &i64) -> bool {
    *v == 0
}
fn no(v: &bool) -> bool {
    !*v
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Message<'a> {
    message_id: i64,
    #[serde(skip_serializing_if = "zero")]
    reply_to_message_id: i64,
    #[serde(skip_serializing_if = "String::is_empty")]
    message_date: String,
    text: &'a str,
    candidates: &'a CandidateContext,
    #[serde(skip_serializing_if = "no")]
    recheck: bool,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Payload<'a> {
    task: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    recheck_message_ids: Option<Option<&'a [i64]>>,
    allowed_actions: [&'static str; 6],
    allowed_targets: [&'static str; 5],
    #[serde(skip_serializing_if = "Vec::is_empty")]
    stop_directory: Vec<StopCandidate>,
    messages: Vec<Message<'a>>,
    active_incidents: Option<Vec<&'a IncidentSummary>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    initial_decision: Option<&'a BatchDecision>,
}
pub fn format_batch(items: &[BatchItem], incidents: &[IncidentSummary]) -> crate::Result<String> {
    format(items, incidents, None, None)
}
pub fn format_location(
    items: &[BatchItem],
    incidents: &[IncidentSummary],
    initial: &BatchDecision,
    recheck: &[i64],
) -> crate::Result<String> {
    format(items, incidents, Some(initial), Some(recheck))
}
fn format<'a>(
    items: &'a [BatchItem],
    incidents: &'a [IncidentSummary],
    initial: Option<&'a BatchDecision>,
    recheck: Option<&'a [i64]>,
) -> crate::Result<String> {
    let location = recheck.is_some();
    let recheck_set: HashSet<_> = recheck.unwrap_or_default().iter().copied().collect();
    let payload = Payload {
        task: if location {
            include_str!("task_location.txt")
        } else {
            include_str!("task_batch.txt")
        },
        recheck_message_ids: recheck.map(|v| (!v.is_empty()).then_some(v)),
        allowed_actions: ACTIONS,
        allowed_targets: TARGETS,
        stop_directory: stop_directory(items),
        messages: items
            .iter()
            .map(|i| Message {
                message_id: i.message.message_id,
                reply_to_message_id: i.message.reply_to_message_id,
                message_date: if location && !i.message.message_date.is_zero() {
                    i.message.message_date.seconds()
                } else {
                    String::new()
                },
                text: &i.message.text,
                candidates: &i.candidates,
                recheck: recheck_set.contains(&i.message.message_id),
            })
            .collect(),
        active_incidents: active_incidents(items, incidents),
        initial_decision: initial,
    };
    telegramweb::signing::go_serialize(&payload)
}
fn stop_directory(items: &[BatchItem]) -> Vec<StopCandidate> {
    let mut by_id = HashMap::<String, (i64, StopCandidate)>::new();
    let mut remember = |stop: &StopCandidate, score: i64| {
        let (id, name) = (stop.id.trim(), stop.name.trim());
        if id.is_empty() || name.is_empty() || by_id.get(id).is_some_and(|v| v.0 >= score) {
            return;
        }
        by_id.insert(
            id.into(),
            (
                score,
                StopCandidate {
                    id: id.into(),
                    name: name.into(),
                    ..Default::default()
                },
            ),
        );
    };
    for item in items {
        let needle = normalize_text(&item.message.text);
        for stop in item.candidates.stops.as_deref().unwrap_or_default() {
            remember(stop, stop.score.wrapping_add(100));
        }
        for stop in item.stop_directory.as_deref().unwrap_or_default() {
            if needle.is_empty() {
                continue;
            }
            let mut parts = vec![stop.id.as_str(), stop.name.as_str()];
            parts.extend(stop_location_aliases(&stop.name));
            let name = normalize_text(&stop.name);
            let mut score = fuzzy_score(&needle, &normalize_text(&parts.join(" ")))
                + stop_name_token_boost(&needle, &name);
            if name.chars().count() >= 4 && needle.contains(&name) {
                score += 20;
            }
            if score > 0 {
                remember(stop, score);
            }
        }
    }
    let mut rows: Vec<_> = by_id.into_values().collect();
    rows.sort_by(|a, b| {
        b.0.cmp(&a.0)
            .then(a.1.name.cmp(&b.1.name))
            .then(a.1.id.cmp(&b.1.id))
    });
    rows.truncate(120);
    rows.into_iter().map(|v| v.1).collect()
}
fn active_incidents<'a>(
    items: &[BatchItem],
    incidents: &'a [IncidentSummary],
) -> Option<Vec<&'a IncidentSummary>> {
    if items.is_empty() || incidents.is_empty() {
        return None;
    }
    let allowed: HashSet<_> = items
        .iter()
        .flat_map(|i| i.candidates.incidents.as_deref().unwrap_or_default())
        .map(|i| i.id.trim())
        .filter(|s| !s.is_empty())
        .collect();
    if allowed.is_empty() {
        return None;
    }
    Some(
        incidents
            .iter()
            .filter(|i| allowed.contains(i.id.trim()))
            .collect(),
    )
}
pub fn decision_schema() -> Value {
    serde_json::from_str(include_str!("batch_schema.json")).expect("embedded analyzer schema")
}
#[derive(Serialize)]
pub struct CompletionRequest {
    pub model: String,
    pub messages: Vec<ChatMessage>,
    pub temperature: f64,
    pub max_tokens: i64,
    pub response_format: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub provider: Option<Value>,
}
#[derive(Serialize)]
pub struct ChatMessage {
    pub role: &'static str,
    pub content: String,
}
pub fn completion_request(
    provider: &str,
    items: &[BatchItem],
    incidents: &[IncidentSummary],
    location: Option<(&BatchDecision, &[i64])>,
) -> crate::Result<CompletionRequest> {
    let (system, content, name) = match location {
        Some((initial, recheck)) => (
            LOCATION_SYSTEM_PROMPT,
            format_location(items, incidents, initial, recheck)?,
            "satiksme_location_deduction",
        ),
        None => (
            BATCH_SYSTEM_PROMPT,
            format_batch(items, incidents)?,
            "satiksme_chat_analyzer_batch",
        ),
    };
    Ok(CompletionRequest {
        model: String::new(),
        messages: vec![
            ChatMessage {
                role: "system",
                content: system.into(),
            },
            ChatMessage {
                role: "user",
                content,
            },
        ],
        temperature: 0.,
        max_tokens: 8192,
        response_format: json!({"type":"json_schema","json_schema":{"name":name,"strict":true,"schema":decision_schema()}}),
        provider: (provider == "openrouter").then(|| json!({"require_parameters":true})),
    })
}
