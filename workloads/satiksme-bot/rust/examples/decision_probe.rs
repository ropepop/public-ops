use satiksme_catalog::{
    analyzer::{decisions::*, *},
    model::IncidentSummary,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    io::{self, BufRead},
};
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Query {
    operation: String,
    text: String,
    fallback: String,
    base: i64,
    confidence: f64,
    minimum: f64,
    clean: bool,
    decision: Decision,
    candidates: CandidateContext,
    other: CandidateContext,
    area: AreaCandidate,
    items: Vec<BatchItem>,
    batch: BatchDecision,
    reasoned: BatchDecision,
    recheck: Vec<i64>,
    source_ids: Vec<i64>,
    incidents: Vec<IncidentSummary>,
    refs: HashMap<String, BatchReportRef>,
    outcomes: HashMap<i64, BatchMessageOutcome>,
    message: ChatAnalyzerMessage,
    raw: String,
    reasoning_raw: String,
    attempt: i64,
}
fn result<T: serde::Serialize>(value: Result<T, String>) -> Value {
    match value {
        Ok(v) => json!({"value":v}),
        Err(e) => json!({"error":e}),
    }
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    for line in io::stdin().lock().lines() {
        let q: Query = serde_json::from_str(&line?)?;
        let value = match q.operation.as_str() {
            "normalize" => {
                let normalized = normalize_decision(q.decision);
                match normalized {
                    Ok(d) => {
                        json!({"decision":d,"wire":decision_json(&d),"target":result(validate_target(&d,&q.candidates))})
                    }
                    Err(e) => json!({"error":e}),
                }
            }
            "text" => {
                json!({"clear":looks_like_no_inspection_status(&q.text),"signal":looks_like_transport_signal(&q.text),"radius":area_radius_for_confidence(q.base,q.confidence),"description":area_report_description(&q.text,&q.fallback),"public":area_public_description(&q.area),"actionThreshold":confidence_threshold_for_action(&q.decision.action,q.minimum),"reportThreshold":confidence_threshold_for_report(&q.decision,q.minimum),"voteThreshold":confidence_threshold_for_vote(&q.decision,q.minimum,q.clean)})
            }
            "context" => {
                let by_id = q
                    .items
                    .iter()
                    .map(|i| (i.message.message_id, i.clone()))
                    .collect();
                let sources = batch_sources_and_candidates(&by_id, &q.source_ids);
                let source = result(sources.map(|(s, c)| json!({"sources":s,"candidates":c})));
                let fallbacks: Vec<_> = q
                    .items
                    .iter()
                    .map(fallback_omitted_signal_decision)
                    .collect();
                let omitted: Vec<_> = q
                    .items
                    .iter()
                    .map(|i| omitted_signal_near_decided_outcome(i, &q.items, &q.outcomes))
                    .collect();
                json!({"overlap":candidate_contexts_overlap(&q.candidates,&q.other),"dedupe":dedupe_candidates(q.candidates),"sources":source,"fallbacks":fallbacks,"omitted":omitted,"valid":result(validate_unique_batch_decision_sources(&q.items,&q.batch)),"grounded":clean_vote_has_grounded_target(&q.items,&q.decision,&q.incidents,&q.refs),"clear":sources_contain_no_inspection_status(&q.items)})
            }
            "location" => {
                let (items, ids) = location_reasoning_items(&q.items, &q.batch);
                let mut recheck: Vec<_> = location_reasoning_message_ids(&q.items, &q.batch)
                    .into_iter()
                    .collect();
                recheck.sort();
                json!({"items":items,"ids":ids,"recheck":recheck,"merged":merge_location_reasoning_decision(&q.batch,&q.reasoned,&q.recheck)})
            }
            "state" => {
                json!({"combined":combined_batch_result_json(&q.raw,&q.reasoning_raw),"attemptJson":analysis_json_with_processing_attempt(&q.raw,q.attempt),"attempts":message_processing_attempts(&q.message),"next":next_message_processing_attempt(&q.message),"user":result(reporter_user_id(&q.message)),"active":result(validate_active_incident(&q.decision.target_id,&q.incidents,&q.decision.action)),"outcome":batch_outcome_json(" batch ",&q.decision.action,&q.text,Some(&q.batch))})
            }
            _ => return Err("unknown operation".into()),
        };
        println!("{}", serde_json::to_string(&value)?);
    }
    Ok(())
}
