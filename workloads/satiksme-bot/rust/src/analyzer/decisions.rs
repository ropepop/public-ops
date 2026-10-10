//! Private analyzer decision validation. This module performs no external effects.
use super::{
    candidates::{
        area_description, looks_like_approximate_area_text, lower, normalize_route, normalize_text,
        route_labels,
    },
    types::*,
};
use crate::{
    model::{AreaReportInput, IncidentSummary},
    privacy,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, HashSet};

type Result<T> = std::result::Result<T, String>;
#[derive(Clone, Default, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Decision {
    pub action: String,
    pub target_type: String,
    pub target_id: String,
    pub confidence: f64,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub language: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub reason: String,
}
#[derive(Clone, Default, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ValidatedTarget {
    pub stop: StopCandidate,
    pub vehicle: VehicleCandidate,
    pub area: AreaCandidate,
    pub incident_id: String,
    pub dedupe_key: String,
}
#[derive(Clone, Default, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct BatchReportRef {
    pub incident_id: String,
    pub dedupe_key: String,
    pub source_message_ids: Vec<i64>,
    pub source_candidates: CandidateContext,
}
#[derive(Clone, Default, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct BatchMessageOutcome {
    pub status: String,
    pub analysis_json: String,
    pub applied_action_id: String,
    pub applied_target_key: String,
    pub last_error: String,
}
fn slice<T>(v: &Option<Vec<T>>) -> &[T] {
    v.as_deref().unwrap_or_default()
}
fn append<T: Clone>(v: &mut Option<Vec<T>>, source: &[T]) {
    if !source.is_empty() {
        v.get_or_insert_with(Vec::new).extend_from_slice(source);
    }
}
fn go_json<T: Serialize>(value: &T) -> String {
    telegramweb::signing::go_serialize(value).unwrap_or_default()
}

pub fn area_radius_for_confidence(base: i64, confidence: f64) -> i64 {
    let mut radius = if base <= 0 { 250 } else { base };
    if confidence < 0.88 && radius < 500 {
        radius = 500
    } else if confidence < 0.94 && radius < 250 {
        radius = 250
    }
    radius.min(500)
}
pub fn area_report_description(text: &str, fallback: &str) -> String {
    area_description(text, fallback)
}
pub fn area_public_description(area: &AreaCandidate) -> String {
    let mut label = area.label.split_whitespace().collect::<Vec<_>>().join(" ");
    if label.is_empty() {
        let anchors: Vec<_> = slice(&area.anchors)
            .iter()
            .map(|a| a.split_whitespace().collect::<Vec<_>>().join(" "))
            .filter(|a| !a.is_empty())
            .collect();
        if !anchors.is_empty() {
            label = format!("near {}", anchors.join(" / "));
        }
    }
    area_report_description(&label, "approximate inspection area")
}
pub fn is_clear_action(action: &str) -> bool {
    matches!(lower(action.trim()).as_str(), "cleared" | "denial")
}
pub fn confidence_threshold_for_action(action: &str, mut minimum: f64) -> f64 {
    if minimum <= 0.0 {
        minimum = 0.82
    }
    if is_clear_action(action) {
        if minimum > 0.94 { minimum } else { 0.94 }
    } else {
        minimum
    }
}
pub fn confidence_threshold_for_report(decision: &Decision, minimum: f64) -> f64 {
    let t = confidence_threshold_for_action(&decision.action, minimum);
    if lower(decision.target_type.trim()) == "area" && t > 0.80 {
        0.80
    } else {
        t
    }
}
pub fn confidence_threshold_for_vote(decision: &Decision, minimum: f64, clean: bool) -> f64 {
    let t = confidence_threshold_for_action(&decision.action, minimum);
    if clean
        && is_clear_action(&decision.action)
        && lower(decision.target_type.trim()) == "report"
        && t > 0.90
    {
        0.90
    } else {
        t
    }
}
pub fn looks_like_no_inspection_status(text: &str) -> bool {
    let text = normalize_text(text);
    let tokens: Vec<_> = text.split_whitespace().collect();
    if tokens.iter().any(|t| {
        matches!(
            *t,
            "dirty" | "griazno" | "grjazno" | "netirs" | "netira" | "netiru" | "netiri" | "netiras"
        )
    }) {
        return false;
    }
    tokens.iter().any(|t| {
        matches!(
            *t,
            "clean"
                | "tirs"
                | "tira"
                | "tiri"
                | "tiras"
                | "chisto"
                | "cisto"
                | "ok"
                | "good"
                | "gud"
                | "gone"
                | "prom"
                | "aizbrauca"
                | "aizbrauc"
                | "aizgaja"
                | "aiziet"
                | "izkapa"
                | "izkap"
                | "visli"
                | "vysli"
                | "uehal"
                | "uehali"
                | "usli"
                | "empty"
                | "pusto"
                | "pusts"
                | "tukss"
                | "tuksa"
        ) || t.starts_with("cist")
    }) || no_control_phrase(&tokens)
}
pub fn no_control_phrase(tokens: &[&str]) -> bool {
    tokens
        .iter()
        .any(|t| matches!(*t, "no" | "not" | "nav" | "bez" | "net" | "netu"))
        && tokens.iter().any(|t| {
            ["kontrol", "controller", "inspection", "parbaud"]
                .iter()
                .any(|p| t.starts_with(p))
        })
}
pub fn sources_contain_no_inspection_status(sources: &[BatchItem]) -> bool {
    sources
        .iter()
        .any(|s| looks_like_no_inspection_status(&s.message.text))
}
fn overlap<'a>(
    left: impl Iterator<Item = (&'a str, i64)>,
    mut right: impl Iterator<Item = (&'a str, i64)>,
) -> bool {
    let ids: HashSet<_> = left
        .filter(|(id, score)| *score > 0 && !id.trim().is_empty())
        .map(|(id, _)| id.trim())
        .collect();
    right.any(|(id, score)| score > 0 && ids.contains(id.trim()))
}
pub fn candidate_contexts_overlap(a: &CandidateContext, b: &CandidateContext) -> bool {
    overlap(
        slice(&a.stops).iter().map(|x| (x.id.as_str(), x.score)),
        slice(&b.stops).iter().map(|x| (x.id.as_str(), x.score)),
    ) || overlap(
        slice(&a.vehicles).iter().map(|x| (x.id.as_str(), x.score)),
        slice(&b.vehicles).iter().map(|x| (x.id.as_str(), x.score)),
    ) || overlap(
        slice(&a.areas).iter().map(|x| (x.id.as_str(), x.score)),
        slice(&b.areas).iter().map(|x| (x.id.as_str(), x.score)),
    ) || overlap(
        slice(&a.incidents).iter().map(|x| (x.id.as_str(), x.score)),
        slice(&b.incidents).iter().map(|x| (x.id.as_str(), x.score)),
    )
}
pub fn clean_vote_references_report(sources: &[BatchItem], reference: &BatchReportRef) -> bool {
    sources.iter().any(|s| {
        (s.message.reply_to_message_id != 0
            && reference
                .source_message_ids
                .contains(&s.message.reply_to_message_id))
            || candidate_contexts_overlap(&s.candidates, &reference.source_candidates)
    })
}
pub fn clean_vote_has_grounded_target(
    sources: &[BatchItem],
    decision: &Decision,
    incidents: &[IncidentSummary],
    refs: &HashMap<String, BatchReportRef>,
) -> bool {
    match lower(decision.target_type.trim()).as_str() {
        "incident" => {
            validate_active_incident(&decision.target_id, incidents, &decision.action).is_ok()
        }
        "report" => refs
            .get(decision.target_id.trim())
            .is_some_and(|r| clean_vote_references_report(sources, r)),
        _ => false,
    }
}
fn merge_candidates(target: &mut CandidateContext, source: &CandidateContext) {
    append(&mut target.stops, slice(&source.stops));
    append(&mut target.vehicles, slice(&source.vehicles));
    append(&mut target.areas, slice(&source.areas));
    append(&mut target.incidents, slice(&source.incidents));
}
pub fn dedupe_candidates(mut c: CandidateContext) -> CandidateContext {
    macro_rules! dedupe {
        ($field:ident) => {
            if let Some(items) = c.$field.as_mut() {
                let mut seen = HashSet::new();
                items.retain(|i| seen.insert(i.id.clone()));
            }
        };
    }
    dedupe!(stops);
    dedupe!(vehicles);
    dedupe!(areas);
    dedupe!(incidents);
    c
}
pub fn source_candidate_context(sources: &[BatchItem]) -> CandidateContext {
    let mut c = CandidateContext::default();
    for s in sources {
        merge_candidates(&mut c, &s.candidates);
    }
    dedupe_candidates(c)
}
pub fn fallback_omitted_signal_decision(item: &BatchItem) -> Option<Decision> {
    if !looks_like_transport_signal(&item.message.text)
        || looks_like_no_inspection_status(&item.message.text)
    {
        return None;
    }
    let selected = if let Some(v) = slice(&item.candidates.vehicles)
        .first()
        .filter(|v| v.score >= 20)
    {
        Some(("vehicle", &v.id))
    } else if let Some(a) = slice(&item.candidates.areas)
        .first()
        .filter(|a| a.score >= 20)
    {
        Some(("area", &a.id))
    } else if let Some(s) = slice(&item.candidates.stops)
        .first()
        .filter(|s| s.score >= 20)
    {
        if ambiguous_stop_report_needs_area(&item.message.text, s, &item.candidates) {
            slice(&item.candidates.areas)
                .iter()
                .find(|a| a.score >= 20)
                .map(|a| ("area", &a.id))
        } else {
            Some(("stop", &s.id))
        }
    } else {
        None
    };
    selected.map(|(kind, id)| Decision {
        action: "sighting".into(),
        target_type: kind.into(),
        target_id: id.clone(),
        confidence: 0.90,
        reason: "fallback for omitted transport signal".into(),
        ..Default::default()
    })
}
pub fn validate_unique_batch_decision_sources(
    items: &[BatchItem],
    decision: &BatchDecision,
) -> Result<()> {
    let mut ids = HashSet::new();
    for item in items {
        let id = item.message.message_id;
        if !ids.insert(id) {
            return Err(format!("batch contains duplicate source message {id}"));
        }
    }
    let mut claimed = HashMap::new();
    let mut claim = |id: i64, location: String| -> Result<()> {
        if !ids.contains(&id) {
            return Err(format!(
                "{location} references source message {id} outside the batch"
            ));
        }
        if let Some(prior) = claimed.insert(id, location.clone()) {
            return Err(format!(
                "source message {id} appears more than once ({prior} and {location})"
            ));
        }
        Ok(())
    };
    for (i, r) in slice(&decision.reports).iter().enumerate() {
        if slice(&r.source_message_i_ds).is_empty() {
            return Err(format!("report {i} has no source messages"));
        }
        for (j, id) in slice(&r.source_message_i_ds).iter().enumerate() {
            claim(*id, format!("report {i} source {j}"))?;
        }
    }
    for (i, r) in slice(&decision.votes).iter().enumerate() {
        if slice(&r.source_message_i_ds).is_empty() {
            return Err(format!("vote {i} has no source messages"));
        }
        for (j, id) in slice(&r.source_message_i_ds).iter().enumerate() {
            claim(*id, format!("vote {i} source {j}"))?;
        }
    }
    for (i, r) in slice(&decision.ignored).iter().enumerate() {
        claim(r.message_id, format!("ignored {i}"))?;
    }
    Ok(())
}
pub fn omitted_signal_near_decided_outcome(
    target: &BatchItem,
    items: &[BatchItem],
    outcomes: &HashMap<i64, BatchMessageOutcome>,
) -> bool {
    items.iter().any(|i| {
        i.message.message_id != target.message.message_id
            && outcomes
                .get(&i.message.message_id)
                .is_some_and(|o| matches!(o.status.as_str(), "applied" | "dry_run"))
            && nearby_for_location_reasoning(&target.message, &i.message)
    })
}
pub fn location_reasoning_items(
    items: &[BatchItem],
    decision: &BatchDecision,
) -> (Option<Vec<BatchItem>>, Option<Vec<i64>>) {
    if items.is_empty() {
        return (None, None);
    }
    let recheck = location_reasoning_message_ids(items, decision);
    let mut out = items.to_vec();
    if recheck.is_empty() {
        return (Some(out), None);
    }
    for i in 0..out.len() {
        if recheck.contains(&out[i].message.message_id) {
            out[i].candidates = location_reasoning_candidates(&out, i);
        }
    }
    let ids = out
        .iter()
        .filter(|i| recheck.contains(&i.message.message_id))
        .map(|i| i.message.message_id)
        .collect();
    (Some(out), Some(ids))
}
pub fn location_reasoning_message_ids(
    items: &[BatchItem],
    decision: &BatchDecision,
) -> HashSet<i64> {
    let mut decided = HashSet::new();
    let mut recheck = HashSet::new();
    for r in slice(&decision.reports) {
        for id in slice(&r.source_message_i_ds) {
            if !should_recheck_report_location(items, *id, r) {
                decided.insert(*id);
            }
        }
    }
    for v in slice(&decision.votes) {
        decided.extend(slice(&v.source_message_i_ds));
    }
    for i in slice(&decision.ignored) {
        if [
            "vague",
            "location",
            "ambiguous",
            "unclear",
            "target",
            "place",
        ]
        .iter()
        .any(|s| lower(i.reason.trim()).contains(s))
        {
            recheck.insert(i.message_id);
        }
        decided.insert(i.message_id);
    }
    for i in items {
        if !decided.contains(&i.message.message_id) && looks_like_transport_signal(&i.message.text)
        {
            recheck.insert(i.message.message_id);
        }
    }
    recheck
}
pub fn should_recheck_report_location(
    items: &[BatchItem],
    id: i64,
    report: &BatchReportDecision,
) -> bool {
    let kind = lower(report.target_type.trim());
    if kind == "area" {
        return false;
    }
    if report.confidence > 0.0 && report.confidence < 0.88 {
        return true;
    }
    if ["vague", "approx", "between", "ambiguous", "unclear"]
        .iter()
        .any(|s| lower(report.reason.trim()).contains(s))
    {
        return true;
    }
    if let Some(item) = items.iter().find(|i| i.message.message_id == id) {
        if kind != "stop" {
            return false;
        }
        if let Some(stop) = find_stop_candidate(&report.target_id, slice(&item.candidates.stops)) {
            return (looks_like_approximate_area_text(&item.message.text)
                && !slice(&item.candidates.areas).is_empty())
                || ambiguous_stop_report_needs_area(&item.message.text, stop, &item.candidates);
        }
    }
    false
}
pub fn find_stop_candidate<'a>(id: &str, stops: &'a [StopCandidate]) -> Option<&'a StopCandidate> {
    stops.iter().find(|s| s.id.trim() == id.trim())
}
pub fn same_name_stop_candidates<'a>(
    stop: &StopCandidate,
    stops: &'a [StopCandidate],
) -> Vec<&'a StopCandidate> {
    let key = normalize_text(&stop.name);
    if key.is_empty() {
        return Vec::new();
    }
    stops
        .iter()
        .filter(|s| normalize_text(&s.name) == key)
        .collect()
}
pub fn has_same_name_area_candidate(stop: &StopCandidate, areas: &[AreaCandidate]) -> bool {
    let id = format!("name:{}", normalize_text(&stop.name).replace(' ', "-"));
    areas.iter().any(|a| a.id.trim() == id)
}
pub fn ambiguous_stop_report_needs_area(
    text: &str,
    stop: &StopCandidate,
    c: &CandidateContext,
) -> bool {
    let group = same_name_stop_candidates(stop, slice(&c.stops));
    group.len() >= 2
        && has_same_name_area_candidate(stop, slice(&c.areas))
        && !stop_report_disambiguated_by_text(text, stop, &group)
}
pub fn stop_has_route(stop: &StopCandidate, route: &str) -> bool {
    slice(&stop.route_labels)
        .iter()
        .any(|v| normalize_route(v) == route)
}
pub fn mentioned_modes(text: &str) -> HashSet<&'static str> {
    let mut out = HashSet::new();
    if text.contains("tram") || text.contains("tramv") {
        out.insert("tram");
    }
    if text.contains("trol") {
        out.insert("trol");
    }
    if text.contains("bus") || text.contains("autobus") || text.contains("avtobus") {
        out.insert("bus");
    }
    out
}
pub fn stop_has_mode(stop: &StopCandidate, mode: &str) -> bool {
    slice(&stop.modes)
        .iter()
        .any(|m| lower(m.trim()).contains(mode))
}
pub fn stop_report_disambiguated_by_text(
    text: &str,
    stop: &StopCandidate,
    group: &[&StopCandidate],
) -> bool {
    let text = normalize_text(text);
    for route in route_labels(&text) {
        let matching: Vec<_> = group.iter().filter(|s| stop_has_route(s, &route)).collect();
        if matching.len() == 1 && matching[0].id == stop.id {
            return true;
        }
    }
    for mode in mentioned_modes(&text) {
        let matching: Vec<_> = group.iter().filter(|s| stop_has_mode(s, mode)).collect();
        if matching.len() == 1 && matching[0].id == stop.id {
            return true;
        }
    }
    false
}
pub fn copy_candidate_context(c: &CandidateContext) -> CandidateContext {
    let mut copy = c.clone();
    if slice(&copy.stops).is_empty() {
        copy.stops = None
    }
    if slice(&copy.vehicles).is_empty() {
        copy.vehicles = None
    }
    if slice(&copy.areas).is_empty() {
        copy.areas = None
    }
    if slice(&copy.incidents).is_empty() {
        copy.incidents = None
    }
    copy
}
pub fn location_reasoning_candidates(items: &[BatchItem], index: usize) -> CandidateContext {
    let mut c = copy_candidate_context(&items[index].candidates);
    for (i, item) in items.iter().enumerate() {
        if i != index && nearby_for_location_reasoning(&items[index].message, &item.message) {
            merge_candidates(&mut c, &item.candidates);
        }
    }
    c = dedupe_candidates(c);
    if let Some(v) = &mut c.stops {
        v.truncate(12)
    }
    if let Some(v) = &mut c.vehicles {
        v.truncate(12)
    }
    if let Some(v) = &mut c.areas {
        v.truncate(10)
    }
    if let Some(v) = &mut c.incidents {
        v.truncate(12)
    }
    c
}
pub fn nearby_for_location_reasoning(a: &ChatAnalyzerMessage, b: &ChatAnalyzerMessage) -> bool {
    if a.reply_to_message_id != 0 && a.reply_to_message_id == b.message_id
        || b.reply_to_message_id != 0 && b.reply_to_message_id == a.message_id
    {
        return true;
    }
    if !a.message_date.is_zero() && !b.message_date.is_zero() {
        return (a.message_date.0 - b.message_date.0).abs() <= chrono::Duration::minutes(15);
    }
    let delta = a.message_id.wrapping_sub(b.message_id);
    let delta = if delta < 0 {
        delta.wrapping_neg()
    } else {
        delta
    };
    delta <= 5
}
pub fn looks_like_transport_signal(text: &str) -> bool {
    let text = normalize_text(text);
    !text.is_empty()
        && [
            "kontrole",
            "kontrol",
            "controller",
            "inspection",
            "ticket",
            "parbaude",
            "sods",
            "menti",
            "ment",
            "policija",
            "municipal",
            "rpp",
            "reid",
            "raid",
            "iekap",
            "iekapa",
            "izkap",
            "izkapa",
            "stav",
            "brauc",
            "gaid",
            "sed",
            "sez",
            "divi",
            "dvoe",
            "dvoje",
            "2oe",
            "2e",
            "two",
            "waiting",
            "standing",
            "sitting",
            "есть",
            "контрол",
            "провер",
            "штраф",
            "полици",
            "зашли",
            "зашел",
            "сели",
            "сел",
            "вошли",
            "вошел",
            "вышли",
            "вышел",
            "едут",
            "ехали",
            "стоят",
            "стоит",
            "ждут",
            "сидят",
        ]
        .iter()
        .any(|n| text.contains(&normalize_text(n)))
}
pub fn only_recheck_source_ids(ids: &[i64], recheck: &HashSet<i64>) -> Vec<i64> {
    let mut seen = HashSet::new();
    ids.iter()
        .copied()
        .filter(|i| recheck.contains(i) && seen.insert(*i))
        .collect()
}
pub fn location_reasoning_reason(reason: &str) -> String {
    let r = reason.trim();
    if r.is_empty() {
        "location deduction".into()
    } else if lower(r).contains("deduc") {
        r.into()
    } else {
        format!("location deduction: {r}")
    }
}
pub fn merge_location_reasoning_decision(
    initial: &BatchDecision,
    reasoned: &BatchDecision,
    recheck: &[i64],
) -> BatchDecision {
    let recheck: HashSet<_> = recheck.iter().copied().collect();
    let mut ids = HashSet::new();
    let mut reports = Vec::new();
    let mut votes = Vec::new();
    let mut ignored = BTreeMap::new();
    for r in slice(&reasoned.reports) {
        let selected = only_recheck_source_ids(slice(&r.source_message_i_ds), &recheck);
        if selected.is_empty() {
            continue;
        }
        ids.extend(&selected);
        let mut r = r.clone();
        r.source_message_i_ds = Some(selected);
        r.reason = location_reasoning_reason(&r.reason);
        reports.push(r);
    }
    for v in slice(&reasoned.votes) {
        let selected = only_recheck_source_ids(slice(&v.source_message_i_ds), &recheck);
        if selected.is_empty() {
            continue;
        }
        ids.extend(&selected);
        let mut v = v.clone();
        v.source_message_i_ds = Some(selected);
        v.reason = location_reasoning_reason(&v.reason);
        votes.push(v);
    }
    for i in slice(&reasoned.ignored) {
        if recheck.contains(&i.message_id) {
            let mut i = i.clone();
            i.reason = location_reasoning_reason(&i.reason);
            ids.insert(i.message_id);
            ignored.insert(i.message_id, i);
        }
    }
    let mut out = BatchDecision {
        model_meta: initial.model_meta.clone(),
        ..Default::default()
    };
    for r in slice(&initial.reports) {
        if !slice(&r.source_message_i_ds)
            .iter()
            .any(|id| ids.contains(id))
        {
            append(&mut out.reports, std::slice::from_ref(r));
        }
    }
    for v in slice(&initial.votes) {
        if !slice(&v.source_message_i_ds)
            .iter()
            .any(|id| ids.contains(id))
        {
            append(&mut out.votes, std::slice::from_ref(v));
        }
    }
    let mut kept = Vec::new();
    for i in slice(&initial.ignored) {
        if ids.contains(&i.message_id) {
            continue;
        }
        kept.push(ignored.remove(&i.message_id).unwrap_or_else(|| i.clone()));
    }
    kept.extend(ignored.into_values());
    append(&mut out.reports, &reports);
    append(&mut out.votes, &votes);
    out.ignored = Some(kept);
    out
}
pub fn combined_batch_result_json(initial: &str, reasoned: &str) -> String {
    let mut fields = Vec::new();
    for (name, raw) in [("initial", initial), ("locationReasoning", reasoned)] {
        if let Some(v) = raw_json_or_string(raw) {
            fields.push(format!("{name:?}:{v}"));
        }
    }
    format!("{{{}}}", fields.join(","))
}
pub fn raw_json_or_string(raw: &str) -> Option<String> {
    let clean = raw.trim();
    if clean.is_empty() {
        return None;
    }
    // RawValue preserves original number tokens, key order and duplicate keys.
    let value = serde_json::from_str::<&serde_json::value::RawValue>(clean).ok();
    Some(if value.is_some() {
        compact_go_json(clean)
    } else {
        go_json(&clean)
    })
}
fn compact_go_json(raw: &str) -> String {
    let mut out = String::new();
    let mut quoted = false;
    let mut escape = false;
    for c in raw.chars() {
        if quoted {
            match c {
                '<' => out.push_str("\\u003c"),
                '>' => out.push_str("\\u003e"),
                '&' => out.push_str("\\u0026"),
                '\u{2028}' => out.push_str("\\u2028"),
                '\u{2029}' => out.push_str("\\u2029"),
                _ => out.push(c),
            }
            if escape {
                escape = false
            } else if c == '\\' {
                escape = true
            } else if c == '"' {
                quoted = false
            }
        } else if !c.is_ascii_whitespace() {
            out.push(c);
            if c == '"' {
                quoted = true
            }
        }
    }
    out
}
pub fn reporter_user_id(item: &ChatAnalyzerMessage) -> Result<i64> {
    if item.sender_id > 0 {
        Ok(item.sender_id)
    } else {
        Err("telegram user id is required".into())
    }
}
pub fn batch_sources_and_candidates(
    by_id: &HashMap<i64, BatchItem>,
    ids: &[i64],
) -> Result<(Vec<BatchItem>, CandidateContext)> {
    if ids.is_empty() {
        return Err("sourceMessageIds is required".into());
    }
    let mut seen = HashSet::new();
    let mut sources = Vec::new();
    let mut c = CandidateContext::default();
    for id in ids {
        if !seen.insert(*id) {
            continue;
        }
        let item = by_id
            .get(id)
            .ok_or_else(|| format!("source message {id} was not in the batch"))?;
        append(&mut c.stops, slice(&item.candidates.stops));
        append(&mut c.stops, slice(&item.stop_directory));
        append(&mut c.vehicles, slice(&item.candidates.vehicles));
        append(&mut c.areas, slice(&item.candidates.areas));
        append(&mut c.incidents, slice(&item.candidates.incidents));
        sources.push(item.clone());
    }
    Ok((sources, dedupe_candidates(c)))
}
pub fn validate_active_incident(
    id: &str,
    incidents: &[IncidentSummary],
    action: &str,
) -> Result<ValidatedTarget> {
    let id = id.trim();
    if incidents.iter().any(|i| i.id.trim() == id) {
        let action = lower(action.trim());
        Ok(ValidatedTarget {
            incident_id: id.into(),
            dedupe_key: if action == "confirmation" {
                ongoing_vote_dedupe_key(id)
            } else {
                format!("vote:{id}:{action}")
            },
            ..Default::default()
        })
    } else {
        Err("incident was not active".into())
    }
}
pub fn ongoing_vote_dedupe_key(id: &str) -> String {
    format!("vote:{}:sighting", id.trim())
}
pub fn mark_sources(
    outcomes: &mut HashMap<i64, BatchMessageOutcome>,
    sources: &[BatchItem],
    outcome: &BatchMessageOutcome,
) {
    for s in sources {
        outcomes.insert(s.message.message_id, outcome.clone());
    }
}
pub fn batch_outcome_json<T: Serialize>(
    batch_id: &str,
    kind: &str,
    note: &str,
    payload: Option<&T>,
) -> String {
    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Outcome<'a, T: Serialize> {
        batch_id: &'a str,
        kind: &'a str,
        #[serde(skip_serializing_if = "str::is_empty")]
        note: &'a str,
        #[serde(skip_serializing_if = "Option::is_none")]
        payload: Option<&'a T>,
    }
    go_json(&Outcome {
        batch_id,
        kind: kind.trim(),
        note: note.trim(),
        payload,
    })
}
pub fn analysis_json_with_processing_attempt(raw: &str, attempt: i64) -> String {
    let clean = raw.trim();
    if attempt <= 0 {
        return clean.into();
    }
    let mut body = if clean.is_empty() {
        serde_json::Map::new()
    } else {
        match serde_json::from_str::<Value>(&crate::json_compat::go_json_text(clean.as_bytes())) {
            Ok(Value::Object(map)) => map,
            _ => return clean.into(),
        }
    };
    // encoding/json decodes an untyped map through float64 before it is saved.
    fn numbers(value: &mut Value) {
        match value {
            Value::Number(n) => {
                *value = serde_json::Number::from_f64(n.as_f64().unwrap())
                    .unwrap()
                    .into()
            }
            Value::Array(items) => items.iter_mut().for_each(numbers),
            Value::Object(fields) => fields.values_mut().for_each(numbers),
            _ => {}
        }
    }
    body.values_mut().for_each(numbers);
    body.insert("processingAttempt".into(), attempt.into());
    go_json(&body)
}
pub fn message_processing_attempts(item: &ChatAnalyzerMessage) -> i64 {
    if let Ok(fields) = serde_json::from_str::<crate::json_compat::Fields>(
        &crate::json_compat::go_json_text(item.analysis_json.trim().as_bytes()),
    ) {
        let mut marker = 0;
        let mut valid = true;
        for (k, v) in fields.0 {
            if crate::json_compat::fold(&k) == "PROCESSINGATTEMPT" {
                if v.get().trim() == "null" {
                    continue;
                }
                if let Ok(n) = serde_json::from_str::<i64>(v.get()) {
                    marker = n
                } else {
                    valid = false;
                }
            }
        }
        if valid && marker > 0 {
            return marker;
        }
    }
    if item.attempts > 1 && item.applied_action_id.trim().starts_with("chat-action-") {
        item.attempts.wrapping_add(1) / 2
    } else {
        item.attempts
    }
}
pub fn next_message_processing_attempt(item: &ChatAnalyzerMessage) -> i64 {
    message_processing_attempts(item).wrapping_add(1)
}
pub fn normalize_decision(mut d: Decision) -> Result<Decision> {
    d.action = lower(d.action.trim());
    d.target_type = lower(d.target_type.trim());
    d.target_id = d.target_id.trim().into();
    if !matches!(
        d.action.as_str(),
        "sighting" | "notice" | "cleared" | "confirmation" | "denial" | "ignore"
    ) {
        return Err(format!("unsupported action {}", go_quote(&d.action)));
    }
    if d.action == "ignore" {
        d.target_type = "none".into();
        return Ok(d);
    }
    match d.target_type.as_str() {
        "stop" | "vehicle" | "area" | "incident" => {
            if d.target_id.is_empty() {
                return Err("missing target id".into());
            }
        }
        "none" | "" => return Err("missing target type".into()),
        _ => {
            return Err(format!(
                "unsupported target type {}",
                go_quote(&d.target_type)
            ));
        }
    }
    Ok(d)
}
pub fn validate_target(d: &Decision, c: &CandidateContext) -> Result<ValidatedTarget> {
    let mut target = ValidatedTarget::default();
    let scope = match d.target_type.as_str() {
        "stop" => {
            let Some(stop) = slice(&c.stops).iter().find(|s| s.id == d.target_id) else {
                return Err("target was not in validated candidates".into());
            };
            target.stop = stop.clone();
            target.incident_id = privacy::stop_id(&stop.id);
            format!("sighting:stop:{}", stop.id)
        }
        "vehicle" => {
            let Some(v) = slice(&c.vehicles).iter().find(|v| v.id == d.target_id) else {
                return Err("target was not in validated candidates".into());
            };
            target.vehicle = v.clone();
            let scope = if v.public_vehicle_id.is_empty() {
                v.id.clone()
            } else {
                format!("public:{}", v.public_vehicle_id)
            };
            target.incident_id = privacy::vehicle_id(&scope);
            format!("sighting:vehicle:{scope}")
        }
        "area" => {
            let Some(a) = slice(&c.areas).iter().find(|a| a.id == d.target_id) else {
                return Err("target was not in validated candidates".into());
            };
            target.area = a.clone();
            target.area.radius_meters = area_radius_for_confidence(a.radius_meters, d.confidence);
            let scope = privacy::area_scope(&AreaReportInput {
                latitude: a.latitude,
                longitude: a.longitude,
                radius_meters: target.area.radius_meters,
                description: area_public_description(&target.area),
            });
            target.incident_id = privacy::area_id(&scope);
            format!("sighting:area:{scope}")
        }
        "incident" => {
            let Some(i) = slice(&c.incidents).iter().find(|i| i.id == d.target_id) else {
                return Err("target was not in validated candidates".into());
            };
            target.incident_id = i.id.clone();
            format!("vote:{}:{}", i.id, d.action)
        }
        _ => return Err("target was not in validated candidates".into()),
    };
    target.dedupe_key = if matches!(d.action.as_str(), "denial" | "cleared") {
        format!("vote:{}:{}", target.incident_id, d.action)
    } else {
        scope
    };
    Ok(target)
}
pub fn decision_json(d: &Decision) -> String {
    go_json(d)
}

fn go_quote(value: &str) -> String {
    use unicode_general_category::{GeneralCategory::*, get_general_category};
    let mut out = String::from("\"");
    for c in value.chars() {
        match c {
            '\x07' => out.push_str("\\a"),
            '\x08' => out.push_str("\\b"),
            '\x0c' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\x0b' => out.push_str("\\v"),
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            _ => {
                let printable = c == ' '
                    || matches!(
                        get_general_category(c),
                        UppercaseLetter
                            | LowercaseLetter
                            | TitlecaseLetter
                            | ModifierLetter
                            | OtherLetter
                            | NonspacingMark
                            | SpacingMark
                            | EnclosingMark
                            | DecimalNumber
                            | LetterNumber
                            | OtherNumber
                            | ConnectorPunctuation
                            | DashPunctuation
                            | OpenPunctuation
                            | ClosePunctuation
                            | InitialPunctuation
                            | FinalPunctuation
                            | OtherPunctuation
                            | MathSymbol
                            | CurrencySymbol
                            | ModifierSymbol
                            | OtherSymbol
                    );
                if printable {
                    out.push(c)
                } else if (c as u32) < 0x100 {
                    out.push_str(&format!("\\x{:02x}", c as u32))
                } else if (c as u32) < 0x10000 {
                    out.push_str(&format!("\\u{:04x}", c as u32))
                } else {
                    out.push_str(&format!("\\U{:08x}", c as u32))
                }
            }
        }
    }
    out.push('"');
    out
}
