//! One serial private worker owns collection, modeling and durable finalization.
use super::{
    collector::Collector, config::Options, decisions::*, effects::Effects, store::MessageOutcome,
    transport::Model, *,
};
use crate::{
    Result,
    live::Vehicle,
    live_fetch,
    model::{Catalog, IncidentSummary},
    reports::epoch,
    spacetime::Database,
    time::Time,
};
use chrono::{Duration, TimeZone, Timelike};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, RwLock},
};
use tokio_util::sync::CancellationToken;

#[derive(Clone)]
pub struct Settings {
    pub options: Options,
    pub zone: chrono_tz::Tz,
}
impl Settings {
    pub fn retry_delay(&self, attempt: i64) -> Duration {
        if attempt <= 0 {
            return Duration::zero();
        }
        let mut delay = self.options.retry_base_delay;
        for _ in 1..attempt {
            delay = delay.saturating_mul(2);
            if delay >= self.options.retry_max_delay {
                return Duration::nanoseconds(self.options.retry_max_delay);
            }
        }
        Duration::nanoseconds(delay.min(self.options.retry_max_delay))
    }
    pub fn ready(&self, item: &ChatAnalyzerMessage, now: Time) -> bool {
        let attempts = message_processing_attempts(item);
        attempts <= 0
            || item.processed_at.is_zero()
            || now >= item.processed_at + self.retry_delay(attempts)
    }
    pub fn throttled(&self, candidate: Time, last: Time) -> Time {
        if candidate.is_zero() {
            return candidate;
        }
        let next = if last.is_zero() {
            candidate.utc()
        } else {
            candidate
                .utc()
                .max(last.utc() + Duration::nanoseconds(self.options.process_interval))
        };
        next.max(self.window_open(next))
    }
    fn clock_on_day(&self, now: Time, minute: i64) -> chrono::DateTime<chrono_tz::Tz> {
        let local = now.0.with_timezone(&self.zone);
        self.resolve_local(
            local
                .date_naive()
                .and_hms_opt((minute / 60) as u32, (minute % 60) as u32, 0)
                .unwrap(),
        )
    }
    fn day_after(
        &self,
        time: chrono::DateTime<chrono_tz::Tz>,
        days: i64,
    ) -> chrono::DateTime<chrono_tz::Tz> {
        let local = time.naive_local() + Duration::days(days);
        self.resolve_local(local)
    }
    fn resolve_local(&self, local: chrono::NaiveDateTime) -> chrono::DateTime<chrono_tz::Tz> {
        // Match Go time.Date's two offset lookups, including skipped and repeated
        // wall-clock hours. Choosing an arbitrary earliest instant differs by zone.
        let offset = self
            .zone
            .offset_from_utc_datetime(&local)
            .fix()
            .local_minus_utc();
        let candidate = local - Duration::seconds(i64::from(offset));
        let offset = self
            .zone
            .offset_from_utc_datetime(&candidate)
            .fix()
            .local_minus_utc();
        self.zone
            .from_utc_datetime(&(local - Duration::seconds(i64::from(offset))))
    }
    pub fn scheduled(&self, now: Time) -> Time {
        let local = now.0.with_timezone(&self.zone);
        let start = self.clock_on_day(now, self.options.process_start_minute);
        let end = self.clock_on_day(now, self.options.process_end_minute);
        let candidate = |start: chrono::DateTime<chrono_tz::Tz>, end| {
            if local < start || local > end {
                return None;
            }
            let interval = self.options.process_interval;
            let elapsed = (local - start).num_nanoseconds().unwrap();
            let slots = elapsed / interval;
            let mut next = start + Duration::nanoseconds(slots * interval);
            if next < local {
                next += Duration::nanoseconds(interval)
            }
            (next <= end).then_some(next)
        };
        if self.options.process_end_minute > self.options.process_start_minute {
            if local < start {
                return Time::from(start).utc();
            }
            return Time::from(candidate(start, end).unwrap_or_else(|| self.day_after(start, 1)))
                .utc();
        }
        if local <= end
            && let Some(next) = candidate(self.day_after(start, -1), end)
        {
            return Time::from(next).utc();
        }
        if local < start {
            return Time::from(start).utc();
        }
        Time::from(
            candidate(start, self.day_after(end, 1)).unwrap_or_else(|| self.day_after(start, 1)),
        )
        .utc()
    }
    pub fn window_open(&self, now: Time) -> Time {
        let local = now.0.with_timezone(&self.zone);
        let start = self.clock_on_day(now, self.options.process_start_minute);
        let end = self.clock_on_day(now, self.options.process_end_minute);
        if self.options.process_end_minute > self.options.process_start_minute {
            if local < start {
                return Time::from(start).utc();
            }
            if local <= end {
                return now.utc();
            }
            return Time::from(self.day_after(start, 1)).utc();
        }
        if local <= end || local >= start {
            now.utc()
        } else {
            Time::from(start).utc()
        }
    }
    pub fn delay(&self, now: Time, collect: Time, process: Time, retry: Time) -> Duration {
        let next = [collect, process, retry]
            .into_iter()
            .filter(|t| !t.is_zero())
            .min()
            .unwrap_or(now);
        let delay = next - now;
        if delay <= Duration::zero() {
            Duration::seconds(1)
        } else {
            delay.min(Duration::nanoseconds(self.options.poll_interval))
        }
    }
}
use chrono::Offset;

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
pub struct Health {
    pub enabled: bool,
    pub dry_run: bool,
    pub session_state: String,
    pub last_collect_attempt: Time,
    pub last_collect_success: Time,
    pub last_collect_error_at: Time,
    pub consecutive_collect_errors: i64,
    pub last_collected_count: i64,
    pub last_skipped_stale: i64,
    pub skipped_stale_total: i64,
    pub last_expired_pending: i64,
    pub expired_pending_total: i64,
    pub last_maintenance_attempt: Time,
    pub last_maintenance_success: Time,
    pub last_maintenance_error_at: Time,
    pub consecutive_maintenance_errors: i64,
    pub last_maintenance_error_code: String,
    pub last_process_attempt: Time,
    pub last_process_success: Time,
    pub last_process_error_at: Time,
    pub consecutive_process_errors: i64,
    #[serde(rename = "LastBatchID")]
    pub last_batch_id: String,
    pub last_batch_status: String,
    pub selected_model: String,
    pub last_error_code: String,
    pub model_circuit_open_until: Time,
    pub stale_batches_recovered: i64,
}
impl Health {
    pub fn healthy(&self) -> bool {
        self.session_state == "authorized"
            && self.consecutive_collect_errors == 0
            && self.consecutive_process_errors == 0
            && self.consecutive_maintenance_errors == 0
    }
    pub fn collection(&mut self, at: Time, count: i64, stale: i64, session: &str, error: &str) {
        self.last_collect_attempt = at.utc();
        self.last_collected_count = count;
        self.last_skipped_stale = stale;
        if stale > 0 {
            self.skipped_stale_total += stale
        }
        if !session.is_empty() {
            self.session_state = session.into()
        }
        if error.is_empty() {
            self.last_collect_success = at.utc();
            self.last_collect_error_at = Time::default();
            self.consecutive_collect_errors = 0;
            if self.last_batch_status != "failed" {
                self.last_error_code.clear()
            }
        } else {
            self.last_collect_error_at = at.utc();
            self.consecutive_collect_errors += 1;
            self.last_error_code = error.into()
        }
    }
    pub fn maintenance(&mut self, at: Time, error: &str) {
        self.last_maintenance_attempt = at.utc();
        if error.is_empty() {
            self.last_maintenance_success = at.utc();
            self.last_maintenance_error_at = Time::default();
            self.consecutive_maintenance_errors = 0;
            self.last_maintenance_error_code.clear()
        } else {
            self.last_maintenance_error_at = at.utc();
            self.consecutive_maintenance_errors += 1;
            self.last_maintenance_error_code = error.into()
        }
    }
    pub fn process(&mut self, at: Time, batch: &ChatAnalyzerBatch, error: &str, circuit: Time) {
        self.last_process_attempt = at.utc();
        self.last_batch_id = batch.id.clone();
        self.last_batch_status = batch.status.clone();
        self.selected_model = batch.selected_model.clone();
        self.model_circuit_open_until = circuit.utc();
        if error.is_empty() && batch.status != "failed" {
            self.last_process_success = at.utc();
            self.last_process_error_at = Time::default();
            self.consecutive_process_errors = 0;
            if self.consecutive_collect_errors == 0 {
                self.last_error_code.clear()
            }
        } else {
            self.last_process_error_at = at.utc();
            self.consecutive_process_errors += 1;
            self.last_error_code = if error.is_empty() {
                "batch_failed"
            } else {
                error
            }
            .into()
        }
    }
}
pub fn error_code(error: &str) -> &'static str {
    let text = error.trim().to_lowercase();
    if text.contains("not authorized") {
        "session_unauthorized"
    } else if text.contains("context canceled") {
        "canceled"
    } else if text.contains("429") {
        "model_rate_limited"
    } else if text.contains("model endpoint returned 5") {
        "model_unavailable"
    } else if [
        "invalid batch decision json",
        "decode model response",
        "model response had no choices",
    ]
    .iter()
    .any(|v| text.contains(v))
    {
        "model_output_invalid"
    } else if text.contains("deadline") || text.contains("timeout") {
        "timeout"
    } else if text.contains("circuit") {
        "model_circuit_open"
    } else if text.contains("model") {
        "model_request_failed"
    } else {
        "processing_failed"
    }
}
#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Pass {
    pub collected: i64,
    pub processed: bool,
    pub retry_at: Time,
    pub batch: Option<ChatAnalyzerBatch>,
}
pub struct Worker {
    pub settings: Settings,
    pub database: Arc<Database>,
    pub collector: Collector,
    pub analyzer: Model,
    pub effects: Effects,
    pub health: Arc<RwLock<Health>>,
    pub now: fn() -> Time,
    pub catalog_path: String,
    pub catalog: Catalog,
    pub live_source: String,
    pub client: reqwest::Client,
    consecutive_model_failures: i64,
    circuit_until: Time,
    last_recovery: Time,
}
impl Worker {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        settings: Settings,
        database: Arc<Database>,
        collector: Collector,
        analyzer: Model,
        effects: Effects,
        catalog_path: String,
        catalog: Catalog,
        live_source: String,
        client: reqwest::Client,
    ) -> Self {
        let health = Arc::new(RwLock::new(Health {
            enabled: true,
            dry_run: settings.options.dry_run,
            session_state: "unchecked".into(),
            ..Default::default()
        }));
        Self {
            settings,
            database,
            collector,
            analyzer,
            effects,
            health,
            now: Time::now,
            catalog_path,
            catalog,
            live_source,
            client,
            consecutive_model_failures: 0,
            circuit_until: Time::default(),
            last_recovery: Time::default(),
        }
    }
    fn maintenance(&self, at: Time, error: &str) {
        self.health.write().unwrap().maintenance(at, error)
    }
    fn recover(&mut self) {
        let now = (self.now)();
        if !self.last_recovery.is_zero() && now - self.last_recovery < Duration::minutes(5) {
            return;
        }
        // Canonical Spacetime has no running-batch recovery procedure. Like Go,
        // this owner stores only terminal batches, never a recoverable running row.
        self.last_recovery = now;
        self.maintenance(now, "");
    }
    pub async fn collect(&mut self, stop: &CancellationToken) -> Result<i64> {
        let at = (self.now)();
        let result = match self.collector.collect(&self.database, at, stop).await {
            Ok(result) => result,
            Err(error) => {
                let code = error_code(&error.to_string());
                self.health.write().unwrap().collection(
                    at,
                    0,
                    0,
                    if code == "session_unauthorized" {
                        "unauthorized"
                    } else {
                        "error"
                    },
                    code,
                );
                return Err(error);
            }
        };
        let mut checkpoints = result.checkpoint_message_ids;
        for item in &result.messages {
            if let Err(error) = self.database.analyzer_enqueue(item).await {
                self.health
                    .write()
                    .unwrap()
                    .collection(at, 0, 0, "authorized", "storage_failed");
                return Err(error);
            }
            let max = checkpoints.entry(item.chat_id.clone()).or_default();
            *max = (*max).max(item.message_id);
        }
        for (chat, id) in checkpoints {
            if chat.trim().is_empty() || id <= 0 {
                continue;
            }
            if let Err(error) = self
                .database
                .analyzer_set_checkpoint(&chat, id, (self.now)())
                .await
            {
                self.health
                    .write()
                    .unwrap()
                    .collection(at, 0, 0, "authorized", "storage_failed");
                return Err(error);
            }
        }
        let count = result.messages.len() as i64;
        self.health
            .write()
            .unwrap()
            .collection(at, count, result.skipped_stale, "authorized", "");
        Ok(count)
    }
    async fn expire(&self, now: Time) -> Result<bool> {
        if self.settings.options.max_message_age <= 0 {
            return Ok(true);
        }
        let pending = self.database.analyzer_pending(5000).await?;
        let mut expired = 0;
        for item in &pending {
            if item.message_date.is_zero()
                || item.message_date
                    >= now - Duration::nanoseconds(self.settings.options.max_message_age)
            {
                continue;
            }
            self.database
                .analyzer_mark(&MessageOutcome {
                    id: item.id.clone(),
                    status: "ignored".into(),
                    analysis_json: batch_outcome_json::<serde_json::Value>(
                        "",
                        "ignored",
                        "message exceeded processing age limit",
                        None,
                    ),
                    processed_at: now,
                    ..Default::default()
                })
                .await?;
            expired += 1;
        }
        let mut health = self.health.write().unwrap();
        health.last_expired_pending = expired;
        health.expired_pending_total += expired;
        Ok(pending.len() < 5000)
    }
    async fn reconcile(
        &self,
        pending: Vec<ChatAnalyzerMessage>,
        now: Time,
    ) -> Result<(Vec<ChatAnalyzerMessage>, i64)> {
        let mut seen = HashSet::new();
        let mut ids = Vec::new();
        let mut since = Time::default();
        for item in &pending {
            let action = item.applied_action_id.trim();
            if !action.starts_with("chat-action-") {
                continue;
            }
            if seen.insert(action.to_string()) {
                ids.push(action.to_string());
            }
            for time in [item.message_date, item.received_at, item.processed_at] {
                if !time.is_zero() && (since.is_zero() || time < since) {
                    since = time.utc()
                }
            }
        }
        if ids.is_empty() {
            return Ok((pending, 0));
        }
        if since > now {
            since = epoch()
        }
        let committed = self
            .effects
            .reports
            .committed_action_ids(&ids, since)
            .await?;
        let mut remaining = Vec::new();
        let mut count = 0;
        let id = format!("{}-reconcile", batch_id(now));
        for item in pending {
            if !committed.contains(item.applied_action_id.trim()) {
                remaining.push(item);
                continue;
            }
            self.database
                .analyzer_mark(&MessageOutcome {
                    id: item.id,
                    status: "applied".into(),
                    analysis_json: if item.analysis_json.trim().is_empty() {
                        batch_outcome_json::<serde_json::Value>(
                            &item.batch_id,
                            "reconciled",
                            "action was committed before message finalization",
                            None,
                        )
                    } else {
                        item.analysis_json.trim().into()
                    },
                    applied_action_id: item.applied_action_id.trim().into(),
                    applied_target_key: item.applied_target_key,
                    batch_id: id.clone(),
                    processed_at: now,
                    ..Default::default()
                })
                .await?;
            count += 1;
        }
        if count > 0 {
            self.database
                .analyzer_save_batch(&ChatAnalyzerBatch {
                    id: id.clone(),
                    status: "completed".into(),
                    started_at: now,
                    finished_at: now,
                    message_count: count,
                    applied_count: count,
                    model: self.settings.options.model_name.trim().into(),
                    result_json: batch_outcome_json::<serde_json::Value>(
                        &id,
                        "reconciled",
                        "actions committed before message finalization",
                        None,
                    ),
                    ..Default::default()
                })
                .await?;
        }
        Ok((remaining, count))
    }
    async fn live(&self, catalog: &Catalog, stop: &CancellationToken) -> Vec<Vehicle> {
        let fetch = async {
            let value = serde_json::to_value(catalog)?;
            live_fetch::fetch(&self.client, &self.live_source, &value, (self.now)()).await
        };
        tokio::select! {biased;_=stop.cancelled()=>Vec::new(),result=tokio::time::timeout(std::time::Duration::from_secs(8),fetch)=>result.ok().and_then(Result::ok).unwrap_or_default()}
    }
    pub async fn process_pending(&mut self, stop: &CancellationToken) -> Result<Pass> {
        let now = (self.now)();
        match self.expire(now).await {
            Ok(false) => {
                self.maintenance(now, "");
                return Ok(Pass::default());
            }
            Ok(true) => {}
            Err(error) => {
                self.maintenance(now, "pending_expiry_failed");
                return Err(error);
            }
        }
        // ponytail: 5000 rows matches Go; add database paging if that queue ceiling is reached.
        let pending = match self
            .database
            .analyzer_pending(self.settings.options.batch_limit.max(5000))
            .await
        {
            Ok(v) => v,
            Err(e) => {
                self.maintenance(now, "pending_list_failed");
                return Err(e);
            }
        };
        let (pending, reconciled) = match self.reconcile(pending, now).await {
            Ok(v) => v,
            Err(e) => {
                self.maintenance(now, "action_reconciliation_failed");
                return Err(e);
            }
        };
        let mut pass = Pass {
            processed: reconciled > 0,
            ..Default::default()
        };
        if pending.is_empty() {
            self.maintenance(now, "");
            return Ok(pass);
        }
        if self.circuit_until > now {
            pass.retry_at = self.circuit_until;
            self.maintenance(now, "");
            return Ok(pass);
        }
        let mut ready = Vec::new();
        for item in pending {
            if self.settings.ready(&item, now) {
                if ready.len() < (self.settings.options.batch_limit as usize) {
                    ready.push(item)
                }
            } else {
                let retry = item.processed_at
                    + self
                        .settings
                        .retry_delay(message_processing_attempts(&item));
                if pass.retry_at.is_zero() || retry < pass.retry_at {
                    pass.retry_at = retry
                }
            }
        }
        if ready.is_empty() {
            self.maintenance(now, "");
            return Ok(pass);
        }
        if let Ok(bytes) = tokio::fs::read(&self.catalog_path).await
            && let Ok(catalog) = serde_json::from_slice(&bytes)
        {
            self.catalog = catalog
        }
        let catalog = self.catalog.clone();
        let vehicles = self.live(&catalog, stop).await;
        let incidents = match self.effects.reports.incidents(0, 50).await {
            Ok(v) => v,
            Err(e) => {
                self.maintenance(now, "incident_load_failed");
                return Err(e);
            }
        };
        self.maintenance(now, "");
        let batch = self
            .process_batch(&catalog, &vehicles, &incidents, &ready, now, stop)
            .await?;
        let code = if batch.status == "failed" {
            error_code(&batch.error)
        } else {
            ""
        };
        self.health
            .write()
            .unwrap()
            .process(batch.finished_at, &batch, code, self.circuit_until);
        Ok(Pass {
            processed: true,
            batch: Some(batch),
            ..Default::default()
        })
    }
    async fn finalize(&self, batch: &ChatAnalyzerBatch, outcomes: &[MessageOutcome]) -> Result<()> {
        // Message outcomes precede the terminal batch, matching the canonical
        // store's portable path. Lost acknowledgements never trigger write retries.
        for outcome in outcomes {
            self.database.analyzer_mark(outcome).await?
        }
        self.database.analyzer_save_batch(batch).await
    }
    pub async fn process_batch(
        &mut self,
        catalog: &Catalog,
        vehicles: &[Vehicle],
        incidents: &[IncidentSummary],
        messages: &[ChatAnalyzerMessage],
        now: Time,
        stop: &CancellationToken,
    ) -> Result<ChatAnalyzerBatch> {
        if self.circuit_until > now {
            return Err(format!(
                "model circuit is open until {}",
                self.circuit_until.seconds()
            )
            .into());
        }
        if messages.is_empty() {
            return Ok(ChatAnalyzerBatch::default());
        }
        let mut batch = ChatAnalyzerBatch {
            id: batch_id(now),
            status: "running".into(),
            dry_run: self.settings.options.dry_run,
            started_at: now,
            message_count: messages.len() as i64,
            model: self.settings.options.model_name.trim().into(),
            ..Default::default()
        };
        let result = self
            .process_batch_inner(
                catalog, vehicles, incidents, messages, &mut batch, now, stop,
            )
            .await;
        if let Err(error) = &result {
            batch.status = "failed".into();
            batch.finished_at = (self.now)();
            if batch.error.is_empty() {
                batch.error = "interrupted before completion".into()
            }
            if batch.error_count == 0 {
                batch.error_count = messages.len() as i64
            }
            let db = self.database.with_cancellation(CancellationToken::new());
            let _ = tokio::time::timeout(
                std::time::Duration::from_secs(15),
                db.analyzer_save_batch(&batch),
            )
            .await;
            self.health.write().unwrap().process(
                (self.now)(),
                &batch,
                error_code(&error.to_string()),
                self.circuit_until,
            );
        }
        result.map(|_| batch)
    }
    #[allow(clippy::too_many_arguments)]
    async fn process_batch_inner(
        &mut self,
        catalog: &Catalog,
        vehicles: &[Vehicle],
        incidents: &[IncidentSummary],
        messages: &[ChatAnalyzerMessage],
        batch: &mut ChatAnalyzerBatch,
        now: Time,
        stop: &CancellationToken,
    ) -> Result<()> {
        let directory = build_stop_directory(Some(catalog));
        let mut items: Vec<_> = messages
            .iter()
            .map(|message| BatchItem {
                message: message.clone(),
                candidates: build_candidate_context(
                    Some(catalog),
                    vehicles,
                    incidents,
                    &message.text,
                ),
                stop_directory: directory.clone(),
            })
            .collect();
        let modeled = self.analyzer.analyze(&items, incidents, None, stop).await;
        let completion = match modeled {
            Ok(v) => v,
            Err(failure) => {
                self.consecutive_model_failures += 1;
                if self.consecutive_model_failures >= 3 {
                    self.circuit_until = now + Duration::minutes(10)
                }
                batch.status = "failed".into();
                batch.finished_at = (self.now)();
                batch.selected_model = failure.selected.trim().into();
                batch.error = failure.error.to_string();
                batch.error_count = messages.len() as i64;
                let outcomes: Vec<_> = messages
                    .iter()
                    .map(|m| MessageOutcome {
                        id: m.id.clone(),
                        status: "pending".into(),
                        analysis_json: analysis_json_with_processing_attempt(
                            &batch_outcome_json::<serde_json::Value>(
                                &batch.id,
                                "model_error",
                                &batch.error,
                                None,
                            ),
                            next_message_processing_attempt(m),
                        ),
                        applied_action_id: m.applied_action_id.clone(),
                        applied_target_key: m.applied_target_key.clone(),
                        batch_id: batch.id.clone(),
                        last_error: batch.error.clone(),
                        processed_at: batch.finished_at,
                    })
                    .collect();
                return self.finalize(batch, &outcomes).await;
            }
        };
        self.consecutive_model_failures = 0;
        self.circuit_until = Time::default();
        let mut decision = completion.decision;
        batch.selected_model = completion.selected.trim().into();
        if batch.selected_model.is_empty() {
            batch.selected_model = decision.model_meta.selected_model.trim().into()
        }
        batch.result_json = completion.content.clone();
        if validate_unique_batch_decision_sources(&items, &decision).is_ok() {
            let fresh = self.live(catalog, stop).await;
            let mut reasoning = items.clone();
            if !fresh.is_empty() {
                for item in &mut reasoning {
                    item.candidates = build_candidate_context(
                        Some(catalog),
                        &fresh,
                        incidents,
                        &item.message.text,
                    )
                }
            }
            let (reasoning, ids) = location_reasoning_items(&reasoning, &decision);
            let reasoning = reasoning.unwrap_or_default();
            let ids = ids.unwrap_or_default();
            if !ids.is_empty()
                && let Ok(reasoned) = self
                    .analyzer
                    .analyze(&reasoning, incidents, Some((&decision, &ids)), stop)
                    .await
            {
                decision = merge_location_reasoning_decision(&decision, &reasoned.decision, &ids);
                items = reasoning;
                if !reasoned.selected.trim().is_empty() {
                    batch.selected_model = reasoned.selected.trim().into()
                }
                batch.result_json =
                    combined_batch_result_json(&completion.content, &reasoned.content);
            }
        }
        batch.report_count = decision.reports.as_ref().map_or(0, |v| v.len() as i64);
        batch.vote_count = decision.votes.as_ref().map_or(0, |v| v.len() as i64);
        batch.ignored_count = decision.ignored.as_ref().map_or(0, |v| v.len() as i64);
        let outcomes = if let Err(error) = validate_unique_batch_decision_sources(&items, &decision)
        {
            batch.error_count = items.len() as i64;
            items
                .iter()
                .map(|item| {
                    (
                        item.message.message_id,
                        MessageOutcome {
                            status: "uncertain".into(),
                            analysis_json: batch_outcome_json::<serde_json::Value>(
                                &batch.id,
                                "invalid_model_output",
                                &error.to_string(),
                                None,
                            ),
                            last_error: error.to_string(),
                            ..Default::default()
                        },
                    )
                })
                .collect::<HashMap<_, _>>()
        } else {
            let (outcomes, stats) = self
                .effects
                .evaluate(catalog, incidents, &items, &decision, &batch.id, now, stop)
                .await?;
            batch.ignored_count += stats.expired;
            batch.would_apply = stats.would_apply;
            batch.applied_count = stats.applied;
            batch.error_count = stats.errors;
            outcomes
        };
        batch.status = "completed".into();
        batch.finished_at = (self.now)();
        let outcomes: Vec<_> = messages
            .iter()
            .map(|m| {
                let mut outcome =
                    outcomes
                        .get(&m.message_id)
                        .cloned()
                        .unwrap_or_else(|| MessageOutcome {
                            status: "ignored".into(),
                            analysis_json: batch_outcome_json::<serde_json::Value>(
                                &batch.id,
                                "ignored",
                                "model returned no decision",
                                None,
                            ),
                            last_error: "model returned no decision".into(),
                            ..Default::default()
                        });
                outcome.id = m.id.clone();
                outcome.batch_id = batch.id.clone();
                outcome.processed_at = batch.finished_at;
                outcome.analysis_json = analysis_json_with_processing_attempt(
                    &outcome.analysis_json,
                    next_message_processing_attempt(m),
                );
                outcome
            })
            .collect();
        self.finalize(batch, &outcomes).await
    }
    pub async fn once(&mut self, stop: &CancellationToken) -> Result<Pass> {
        self.recover();
        let collected = self.collect(stop).await?;
        let mut pass = self.process_pending(stop).await?;
        pass.collected = collected;
        Ok(pass)
    }
    pub async fn run(&mut self, stop: &CancellationToken) -> Result<()> {
        self.recover();
        let mut next_collect = Time::default();
        let mut next_process = self.settings.scheduled((self.now)());
        let mut last = Time::default();
        let mut delay = Duration::zero();
        loop {
            tokio::select! {biased;_=stop.cancelled()=>break,_=tokio::time::sleep(delay.to_std().unwrap_or_default())=>{}}
            let now = (self.now)();
            self.recover();
            if now >= next_collect {
                match self.collect(stop).await {
                    Ok(count) if count > 0 => {
                        let event = self.settings.throttled(now, last);
                        if next_process.is_zero() || event < next_process {
                            next_process = event
                        }
                    }
                    Ok(_) => {}
                    Err(_) => eprintln!("private analyzer collection failed"),
                }
                next_collect = now + Duration::nanoseconds(self.settings.options.poll_interval);
            }
            let mut retry = Time::default();
            if now >= next_process {
                let pass = match self.process_pending(stop).await {
                    Ok(pass) => pass,
                    Err(_) => {
                        eprintln!("private analyzer processing failed");
                        Pass::default()
                    }
                };
                if pass.processed {
                    last = now
                }
                next_process = self
                    .settings
                    .throttled(self.settings.scheduled(now + Duration::seconds(1)), last);
                if !pass.retry_at.is_zero() {
                    retry = self.settings.throttled(pass.retry_at, last);
                    if next_process.is_zero() || retry < next_process {
                        next_process = retry
                    }
                }
            }
            delay = self.settings.delay(now, next_collect, next_process, retry);
        }
        self.collector.shutdown().await;
        Ok(())
    }
}
pub fn batch_id(now: Time) -> String {
    format!(
        "chat-batch-{}-{}",
        now.utc().0.format("%Y%m%dT%H%M%SZ"),
        now.timestamp()
            .wrapping_mul(1_000_000_000)
            .wrapping_add(i64::from(now.nanosecond()))
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn processing_window_opens_at_the_configured_riga_clock_time() {
        let settings = Settings {
            zone: chrono_tz::Europe::Riga,
            options: Options {
                process_start_minute: 330,
                process_end_minute: 60,
                process_interval: 300_000_000_000,
                ..Default::default()
            },
        };
        for (day, expected) in [
            ("2026-10-24T00:00:00Z", "2026-10-24T02:30:00Z"),
            ("2026-10-25T00:00:00Z", "2026-10-25T03:30:00Z"),
            ("2026-03-29T00:00:00Z", "2026-03-29T02:30:00Z"),
        ] {
            let now = day.parse().unwrap();
            let opening: Time = expected.parse().unwrap();
            assert_eq!(settings.scheduled(now), opening, "{day}");
            assert_eq!(settings.window_open(now), opening, "{day}");
            assert_eq!(settings.window_open(opening), opening, "{day}");
        }
    }
}
