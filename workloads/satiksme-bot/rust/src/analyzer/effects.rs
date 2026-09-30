//! The private analyzer claims every source before committing a public effect.
use super::{config::Options, decisions::*, store::MessageOutcome, types::*};
use crate::{
    Result,
    dump::Dump,
    model::*,
    privacy,
    reports::{RateLimit, Reports, SubmitOptions},
    spacetime::Database,
    time::Time,
};
use chrono::Duration;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{collections::HashMap, sync::Arc};
use tokio_util::sync::CancellationToken;

pub struct Effects {
    pub database: Arc<Database>,
    pub reports: Arc<Reports>,
    pub dump: Option<Arc<Dump>>,
    pub options: Options,
    pub now: fn() -> Time,
}
#[derive(Default, Serialize)]
pub struct Stats {
    pub expired: i64,
    pub would_apply: i64,
    pub applied: i64,
    pub errors: i64,
}
#[derive(Default)]
struct Applied {
    action_id: String,
    target_key: String,
    incident_id: String,
}
#[derive(Debug)]
struct SourceExpired;
impl std::fmt::Display for SourceExpired {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("message exceeded processing age limit")
    }
}
impl std::error::Error for SourceExpired {}
#[derive(Debug)]
struct Rejected(String);
impl std::fmt::Display for Rejected {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for Rejected {}
fn accepted(result: &ReportResult) -> Result<()> {
    if result.accepted {
        return Ok(());
    }
    Err(Rejected(if result.deduped {
        "duplicate report".into()
    } else if result.rate_limited {
        format!("rate limited: {}", result.reason)
    } else {
        "report was not accepted".into()
    })
    .into())
}
fn uncertain(analysis: String, error: impl ToString) -> BatchMessageOutcome {
    BatchMessageOutcome {
        status: "uncertain".into(),
        analysis_json: analysis,
        last_error: error.to_string(),
        ..Default::default()
    }
}
fn slice<T>(items: &Option<Vec<T>>) -> &[T] {
    items.as_deref().unwrap_or_default()
}

impl Effects {
    #[allow(clippy::too_many_arguments)]
    pub async fn evaluate(
        &self,
        _catalog: &Catalog,
        incidents: &[IncidentSummary],
        items: &[BatchItem],
        decision: &BatchDecision,
        batch_id: &str,
        now: Time,
        cancel: &CancellationToken,
    ) -> Result<(HashMap<i64, MessageOutcome>, Stats)> {
        tokio::select! {
            biased;
            _ = cancel.cancelled() => Err("context canceled".into()),
            result = self.evaluate_inner(incidents, items, decision, batch_id, now) => result,
        }
    }
    async fn check_target(
        &self,
        sources: &[BatchItem],
        target: &ValidatedTarget,
        now: Time,
    ) -> Result<()> {
        reporter_user_id(&sources[0].message)?;
        if !target.dedupe_key.is_empty()
            && self
                .database
                .analyzer_count_target(&target.dedupe_key, now - Duration::minutes(5))
                .await?
                > 0
        {
            return Err("target duplicate window".into());
        }
        Ok(())
    }
    #[allow(clippy::too_many_arguments)]
    async fn signal(
        &self,
        sources: &[BatchItem],
        decision: &Decision,
        target: &mut ValidatedTarget,
        batch_id: &str,
        analysis: String,
        now: Time,
        stats: &mut Stats,
    ) -> BatchMessageOutcome {
        if self.options.dry_run {
            stats.would_apply += 1;
            return BatchMessageOutcome {
                status: "dry_run".into(),
                analysis_json: analysis,
                applied_target_key: target.dedupe_key.clone(),
                ..Default::default()
            };
        }
        let (applied, result) = self
            .apply_claimed(sources, decision, target, batch_id, &analysis, now)
            .await;
        if let Err(error) = result {
            if error.is::<SourceExpired>() {
                stats.expired += sources.len() as i64;
                return BatchMessageOutcome {
                    status: "ignored".into(),
                    analysis_json: batch_outcome_json::<()>(
                        "",
                        "ignored",
                        &error.to_string(),
                        None,
                    ),
                    ..Default::default()
                };
            }
            stats.errors += 1;
            if error.is::<Rejected>() || error.is::<RateLimit>() {
                return uncertain(analysis, error);
            }
            return BatchMessageOutcome {
                status: "pending".into(),
                analysis_json: analysis,
                applied_action_id: applied.action_id,
                applied_target_key: applied.target_key,
                last_error: error.to_string(),
            };
        }
        stats.applied += 1;
        target.dedupe_key = applied.target_key.clone();
        target.incident_id = applied.incident_id;
        BatchMessageOutcome {
            status: "applied".into(),
            analysis_json: analysis,
            applied_action_id: applied.action_id,
            applied_target_key: applied.target_key,
            ..Default::default()
        }
    }
    async fn apply_claimed(
        &self,
        sources: &[BatchItem],
        decision: &Decision,
        target: &ValidatedTarget,
        batch_id: &str,
        analysis: &str,
        now: Time,
    ) -> (Applied, Result<()>) {
        let mut applied = Applied {
            action_id: action_id(batch_id, decision, target, sources),
            target_key: target.dedupe_key.clone(),
            incident_id: target.incident_id.clone(),
        };
        let result = async {
            if sources.is_empty() {
                return Err("source messages are required".into());
            }
            for source in sources {
                if source.message.id.trim().is_empty() {
                    return Err("source message identity is required".into());
                }
                self.database
                    .analyzer_mark(&MessageOutcome {
                        id: source.message.id.clone(),
                        status: "pending".into(),
                        analysis_json: analysis_json_with_processing_attempt(
                            analysis,
                            next_message_processing_attempt(&source.message),
                        ),
                        applied_action_id: applied.action_id.clone(),
                        applied_target_key: target.dedupe_key.clone(),
                        batch_id: batch_id.into(),
                        processed_at: now,
                        ..Default::default()
                    })
                    .await
                    .map_err(|e| format!("persist report action claim: {e}"))?;
            }
            if self.options.max_message_age > 0 {
                let cutoff = (self.now)() - Duration::nanoseconds(self.options.max_message_age);
                if sources
                    .iter()
                    .any(|s| !s.message.message_date.is_zero() && s.message.message_date < cutoff)
                {
                    return Err(SourceExpired.into());
                }
            }
            applied = self
                .apply_decision(
                    &sources[0].message,
                    decision,
                    target,
                    &applied.action_id,
                    earliest_source_date(sources),
                    now,
                )
                .await?;
            Ok(())
        }
        .await;
        (applied, result)
    }
    async fn apply_decision(
        &self,
        item: &ChatAnalyzerMessage,
        decision: &Decision,
        target: &ValidatedTarget,
        action_id: &str,
        since: Time,
        now: Time,
    ) -> Result<Applied> {
        let user = reporter_user_id(item)?;
        let options = SubmitOptions {
            source: "telegram_chat".into(),
            idempotency_id: action_id.trim().into(),
            idempotency_key: item.id.clone(),
            idempotency_since: if since.is_zero() {
                item.message_date
            } else {
                since
            },
            ..Default::default()
        };
        let ongoing = matches!(
            decision.action.as_str(),
            "sighting" | "notice" | "confirmation"
        );
        if decision.target_type == "stop" && ongoing {
            let (result, sighting) = self
                .reports
                .submit_stop_with_options(user, &target.stop.id, now, &options)
                .await?;
            accepted(&result)?;
            let sighting = sighting.ok_or("accepted stop report did not return a sighting")?;
            if !result.reconciled
                && !sighting.hidden
                && let Some(dump) = &self.dump
            {
                dump.enqueue_stop(
                    &Stop {
                        id: target.stop.id.trim().into(),
                        name: target.stop.name.trim().into(),
                        modes: Some(slice(&target.stop.modes).to_vec()),
                        route_labels: Some(slice(&target.stop.route_labels).to_vec()),
                        ..Default::default()
                    },
                    &sighting,
                )
                .await;
            }
            return Ok(Applied {
                action_id: sighting.id,
                target_key: format!("sighting:stop:{}", sighting.stop_id.trim()),
                incident_id: result.incident_id,
            });
        }
        if decision.target_type == "vehicle" && ongoing {
            let input = VehicleReportInput {
                mode: target.vehicle.mode.clone(),
                route_label: target.vehicle.route_label.clone(),
                direction: target.vehicle.direction.clone(),
                destination: target.vehicle.destination.clone(),
                departure_seconds: target.vehicle.departure_seconds,
                live_row_id: target.vehicle.live_row_id.clone(),
                ..Default::default()
            };
            let (result, sighting) = self
                .reports
                .submit_vehicle_with_options(user, &input, now, &options)
                .await?;
            accepted(&result)?;
            let sighting = sighting.ok_or("accepted vehicle report did not return a sighting")?;
            if !result.reconciled
                && !sighting.hidden
                && let Some(dump) = &self.dump
            {
                dump.enqueue_vehicle(&sighting).await;
            }
            // The analyzer uses the logical scope even for legacy rows with a stored alias.
            let scope = privacy::vehicle_scope(&VehicleReportInput {
                mode: sighting.mode,
                route_label: sighting.route_label,
                direction: sighting.direction,
                destination: sighting.destination,
                departure_seconds: sighting.departure_seconds,
                live_row_id: sighting.live_row_id,
                ..Default::default()
            });
            return Ok(Applied {
                action_id: sighting.id,
                target_key: format!("sighting:vehicle:{scope}"),
                incident_id: result.incident_id,
            });
        }
        if decision.target_type == "area" && ongoing {
            let input = AreaReportInput {
                latitude: target.area.latitude,
                longitude: target.area.longitude,
                radius_meters: area_radius_for_confidence(
                    target.area.radius_meters,
                    decision.confidence,
                ),
                description: area_public_description(&target.area),
            };
            let (result, report) = self
                .reports
                .submit_area_with_options(user, &input, now, &options)
                .await?;
            accepted(&result)?;
            let report = report.ok_or("accepted area report did not return a report")?;
            let stored = privacy::lower(report.scope_key.trim());
            let scope = if stored.is_empty() || privacy::opaque_area(&stored) {
                privacy::area_scope(&privacy::area_input(&report))
            } else {
                stored
            };
            return Ok(Applied {
                action_id: report.id,
                target_key: format!("sighting:area:{scope}"),
                incident_id: result.incident_id,
            });
        }
        let value = match decision.action.as_str() {
            "confirmation" => "ONGOING",
            "denial" | "cleared" => "CLEARED",
            _ => {
                return Err(format!(
                    "unsupported validated action {:?} for target {:?}",
                    decision.action, decision.target_type
                )
                .into());
            }
        };
        let action_id = if action_id.trim().is_empty() {
            item.id.clone()
        } else {
            action_id.trim().into()
        };
        self.reports
            .vote_from_source(
                &target.incident_id,
                user,
                value,
                "telegram_chat",
                &action_id,
                now,
            )
            .await?;
        Ok(Applied {
            action_id,
            target_key: target.dedupe_key.clone(),
            incident_id: target.incident_id.clone(),
        })
    }
    async fn evaluate_inner(
        &self,
        incidents: &[IncidentSummary],
        items: &[BatchItem],
        decision: &BatchDecision,
        batch_id: &str,
        now: Time,
    ) -> Result<(HashMap<i64, MessageOutcome>, Stats)> {
        let mut outcomes = HashMap::new();
        let mut stats = Stats::default();
        let by_id: HashMap<_, _> = items
            .iter()
            .map(|i| (i.message.message_id, i.clone()))
            .collect();
        let mut refs = HashMap::new();
        for report in slice(&decision.reports) {
            let (sources, candidates) =
                match batch_sources_and_candidates(&by_id, slice(&report.source_message_i_ds)) {
                    Ok(value) => value,
                    Err(_) => {
                        stats.errors += 1;
                        continue;
                    }
                };
            let normalized = normalize_decision(Decision {
                action: report.action.clone(),
                target_type: report.target_type.clone(),
                target_id: report.target_id.clone(),
                confidence: report.confidence,
                language: report.language.clone(),
                reason: report.reason.clone(),
            })
            .and_then(|d| {
                if !matches!(d.action.as_str(), "sighting" | "notice" | "confirmation") {
                    Err(format!(
                        "report action {:?} is not publishable as an ongoing incident signal",
                        d.action
                    ))
                } else if d.confidence
                    < confidence_threshold_for_report(&d, self.options.min_confidence)
                {
                    Err("low confidence".into())
                } else {
                    Ok(d)
                }
            });
            if let Ok(d) = &normalized
                && d.action == "confirmation"
                && let Ok(mut target) = validate_active_incident(&d.target_id, incidents, &d.action)
            {
                let analysis = batch_outcome_json(
                    batch_id,
                    "vote",
                    "incident confirmation returned as report",
                    Some(report),
                );
                let outcome = match self.check_target(&sources, &target, now).await {
                    Err(e) => {
                        stats.errors += 1;
                        uncertain(analysis, e)
                    }
                    Ok(()) => {
                        let mut d = d.clone();
                        d.target_type = "incident".into();
                        d.target_id = target.incident_id.clone();
                        self.signal(
                            &sources,
                            &d,
                            &mut target,
                            batch_id,
                            analysis,
                            now,
                            &mut stats,
                        )
                        .await
                    }
                };
                mark_sources(&mut outcomes, &sources, &outcome);
                continue;
            }
            let analysis = batch_outcome_json(batch_id, "report", "", Some(report));
            let validated: Result<_> = async {
                let d = normalized?;
                let target = validate_target(&d, &candidates)?;
                if d.target_type == "stop"
                    && ambiguous_stop_report_needs_area(
                        &sources[0].message.text,
                        &target.stop,
                        &candidates,
                    )
                {
                    return Err("ambiguous stop name should use area target".into());
                }
                self.check_target(&sources, &target, now).await?;
                Ok((d, target))
            }
            .await;
            let outcome = match validated {
                Err(e) => {
                    stats.errors += 1;
                    uncertain(analysis, e)
                }
                Ok((d, mut target)) => {
                    let outcome = self
                        .signal(
                            &sources,
                            &d,
                            &mut target,
                            batch_id,
                            analysis,
                            now,
                            &mut stats,
                        )
                        .await;
                    if matches!(outcome.status.as_str(), "applied" | "dry_run")
                        && !report.id.trim().is_empty()
                    {
                        refs.insert(
                            report.id.trim().into(),
                            BatchReportRef {
                                incident_id: target.incident_id,
                                dedupe_key: target.dedupe_key,
                                source_message_ids: slice(&report.source_message_i_ds).to_vec(),
                                source_candidates: source_candidate_context(&sources),
                            },
                        );
                    }
                    outcome
                }
            };
            mark_sources(&mut outcomes, &sources, &outcome);
        }
        for vote in slice(&decision.votes) {
            let (sources, candidates) =
                match batch_sources_and_candidates(&by_id, slice(&vote.source_message_i_ds)) {
                    Ok(value) => value,
                    Err(_) => {
                        stats.errors += 1;
                        continue;
                    }
                };
            let mut d = Decision {
                action: privacy::lower(vote.action.trim()),
                target_type: privacy::lower(vote.target_type.trim()),
                target_id: vote.target_id.trim().into(),
                confidence: vote.confidence,
                language: vote.language.clone(),
                reason: vote.reason.clone(),
            };
            let clean = sources_contain_no_inspection_status(&sources);
            if clean && d.action == "confirmation" {
                d.action = "cleared".into();
            }
            let analysis = batch_outcome_json(batch_id, "vote", "", Some(vote));
            if !matches!(d.action.as_str(), "confirmation" | "denial" | "cleared") {
                stats.errors += 1;
                mark_sources(
                    &mut outcomes,
                    &sources,
                    &uncertain(analysis, format!("unsupported vote action {:?}", d.action)),
                );
                continue;
            }
            if clean
                && is_clear_action(&d.action)
                && !clean_vote_has_grounded_target(&sources, &d, incidents, &refs)
            {
                mark_sources(
                    &mut outcomes,
                    &sources,
                    &BatchMessageOutcome {
                        status: "ignored".into(),
                        analysis_json: batch_outcome_json(
                            batch_id,
                            "ignored",
                            "clean message without matching active incident",
                            Some(vote),
                        ),
                        last_error: "clean message without matching active incident".into(),
                        ..Default::default()
                    },
                );
                continue;
            }
            let validated: Result<ValidatedTarget> = async {
                if d.confidence
                    < confidence_threshold_for_vote(&d, self.options.min_confidence, clean)
                {
                    return Err("low confidence".into());
                }
                let target = match d.target_type.as_str() {
                    "incident" => validate_active_incident(&d.target_id, incidents, &d.action)?,
                    "report" => {
                        let reference = refs
                            .get(&d.target_id)
                            .ok_or("referenced report was not validated")?;
                        ValidatedTarget {
                            incident_id: reference.incident_id.clone(),
                            dedupe_key: ongoing_vote_dedupe_key(&reference.incident_id),
                            ..Default::default()
                        }
                    }
                    _ => {
                        d.target_type = "incident".into();
                        validate_target(&d, &candidates)?
                    }
                };
                self.check_target(&sources, &target, now).await?;
                Ok(target)
            }
            .await;
            let outcome = match validated {
                Err(e) => {
                    stats.errors += 1;
                    uncertain(analysis, e)
                }
                Ok(mut target) => {
                    d.target_type = "incident".into();
                    d.target_id = target.incident_id.clone();
                    self.signal(
                        &sources,
                        &d,
                        &mut target,
                        batch_id,
                        analysis,
                        now,
                        &mut stats,
                    )
                    .await
                }
            };
            mark_sources(&mut outcomes, &sources, &outcome);
        }
        for ignored in slice(&decision.ignored) {
            if by_id.contains_key(&ignored.message_id) {
                outcomes
                    .entry(ignored.message_id)
                    .or_insert_with(|| BatchMessageOutcome {
                        status: "ignored".into(),
                        analysis_json: batch_outcome_json(
                            batch_id,
                            "ignored",
                            &ignored.reason,
                            Some(ignored),
                        ),
                        last_error: ignored.reason.trim().into(),
                        ..Default::default()
                    });
            }
        }
        for item in items {
            if outcomes.contains_key(&item.message.message_id)
                || omitted_signal_near_decided_outcome(item, items, &outcomes)
            {
                continue;
            }
            let Some(d) = fallback_omitted_signal_decision(item) else {
                continue;
            };
            let report = BatchReportDecision {
                id: format!("fallback-{}", item.message.message_id),
                action: d.action.clone(),
                target_type: d.target_type.clone(),
                target_id: d.target_id.clone(),
                confidence: d.confidence,
                reason: d.reason.clone(),
                source_message_i_ds: Some(vec![item.message.message_id]),
                ..Default::default()
            };
            let analysis = batch_outcome_json(
                batch_id,
                "report",
                "fallback for omitted transport signal",
                Some(&report),
            );
            let validated: Result<_> = async {
                let target = validate_target(&d, &item.candidates)?;
                self.check_target(std::slice::from_ref(item), &target, now)
                    .await?;
                Ok(target)
            }
            .await;
            let outcome = match validated {
                Err(e) => {
                    stats.errors += 1;
                    uncertain(analysis, e)
                }
                Ok(mut target) => {
                    self.signal(
                        std::slice::from_ref(item),
                        &d,
                        &mut target,
                        batch_id,
                        analysis,
                        now,
                        &mut stats,
                    )
                    .await
                }
            };
            outcomes.insert(item.message.message_id, outcome);
        }
        Ok((
            outcomes
                .into_iter()
                .map(|(id, o)| {
                    (
                        id,
                        MessageOutcome {
                            status: o.status,
                            analysis_json: o.analysis_json,
                            applied_action_id: o.applied_action_id,
                            applied_target_key: o.applied_target_key,
                            last_error: o.last_error,
                            ..Default::default()
                        },
                    )
                })
                .collect(),
            stats,
        ))
    }
}
fn action_id(
    batch_id: &str,
    decision: &Decision,
    target: &ValidatedTarget,
    sources: &[BatchItem],
) -> String {
    let mut identities: Vec<_> = sources
        .iter()
        .map(|s| {
            if s.message.id.trim().is_empty() {
                format!("{}:{}", s.message.chat_id.trim(), s.message.message_id)
            } else {
                s.message.id.trim().into()
            }
        })
        .collect();
    identities.sort();
    let identities = identities.join("\0");
    let payload = [
        "satiksme-chat-action-v1",
        batch_id.trim(),
        decision.action.trim(),
        decision.target_type.trim(),
        decision.target_id.trim(),
        target.incident_id.trim(),
        target.dedupe_key.trim(),
        &identities,
    ]
    .join("\0");
    let sum = Sha256::digest(payload);
    format!(
        "chat-action-{}",
        sum[..12]
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    )
}
fn earliest_source_date(sources: &[BatchItem]) -> Time {
    sources
        .iter()
        .map(|s| {
            if s.message.message_date.is_zero() {
                s.message.received_at.utc()
            } else {
                s.message.message_date.utc()
            }
        })
        .filter(|t| !t.is_zero())
        .min()
        .unwrap_or_default()
}
