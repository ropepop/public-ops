use crate::{
    app::{App, SERVER_VERSION, asset_version, random_id},
    client::Client,
    protocol::now_us,
    relay::{CaptureReceipt, Event},
    store::text,
    video::Candidate,
};
use chrono::{DateTime, Utc};
use futures_util::StreamExt;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeSet, HashMap},
    sync::{Arc, Mutex, Weak},
    time::Duration,
};
use tokio::{
    sync::{Notify, RwLock, oneshot, watch},
    task::{AbortHandle, JoinHandle},
    time::{Instant, timeout},
};

struct Lease {
    session: String,
    owner: String,
    kind: String,
    sequence: u64,
    until: DateTime<Utc>,
    timer: AbortHandle,
}
struct Opening {
    id: String,
    session: String,
    run: String,
    at: Instant,
    complete: bool,
}
struct Desired {
    active: bool,
    viewers: usize,
    reason: String,
    source: String,
    result: Option<oneshot::Sender<bool>>,
}
#[derive(Default)]
struct Capture {
    epoch: u64,
    connection: u64,
    fence: u64,
    sending: Option<AbortHandle>,
    frame_observed_while_sending: Option<Instant>,
    receipt: Option<CaptureReceipt>,
    expiry: Option<AbortHandle>,
}
#[derive(Default)]
struct State {
    closed: bool,
    blocked: bool,
    cold: Value,
    leases: HashMap<String, Lease>,
    refs: HashMap<String, usize>,
    viewer_generation: u64,
    lease_sequence: u64,
    idle_sequence: u64,
    idle_timer: Option<AbortHandle>,
    opening: Option<Opening>,
    desired: Option<Desired>,
    report: Option<String>,
    start_inflight: bool,
    last_start: Option<Instant>,
    capture: Capture,
    last_verdict: String,
    last_drop_total: u64,
    handoff: Option<(u64, u64)>,
    candidate: Option<Candidate>,
}
pub struct Runtime {
    app: Weak<App>,
    state: Mutex<State>,
    lifecycle: RwLock<()>,
    desired_wake: Notify,
    report_wake: Notify,
    cancel: watch::Sender<bool>,
    tasks: Mutex<Vec<JoinHandle<()>>>,
}
impl Runtime {
    pub async fn start(app: &Arc<App>) -> Result<Arc<Self>, String> {
        let initial = timeout(Duration::from_millis(1200), app.store.snapshot())
            .await
            .map_err(|_| "read initial stream control timed out")?
            .map_err(|e| format!("read initial stream control: {e}"))?;
        let (tx, _) = watch::channel(false);
        let cold = initial.0["coldRestart"].clone();
        let runtime = Arc::new(Self {
            app: Arc::downgrade(app),
            state: Mutex::new(State {
                blocked: blocks(&cold),
                cold: cold.clone(),
                ..Default::default()
            }),
            lifecycle: RwLock::new(()),
            desired_wake: Notify::new(),
            report_wake: Notify::new(),
            cancel: tx,
            tasks: Mutex::new(Vec::new()),
        });
        let weak = Arc::downgrade(&runtime);
        app.relay.set_handler(Arc::new(move |event| {
            if let Some(runtime) = weak.upgrade() {
                runtime.phone_event(event);
            }
        }));
        for task in [
            tokio::spawn(runtime.clone().desired_loop()),
            tokio::spawn(runtime.clone().report_loop()),
            tokio::spawn(runtime.clone().streaming_loop()),
            tokio::spawn(runtime.clone().cold_loop(cold)),
        ] {
            runtime.tasks.lock().unwrap().push(task);
        }
        Ok(runtime)
    }
    async fn streaming_loop(self: Arc<Self>) {
        let mut cancel = self.cancel.subscribe();
        let mut tick = tokio::time::interval(Duration::from_secs(1));
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        let mut pending = None;
        let mut logged = None;
        let mut initialized = false;
        loop {
            tokio::select! {
                _ = cancel.changed() => break,
                _ = tick.tick() => {
                    if pending.as_ref().is_some_and(|task: &JoinHandle<_>| !task.is_finished()) { continue; }
                    let result = if let Some(task) = pending.take() { Some(matches!(task.await, Ok(true))) } else { None };
                    initialized |= result == Some(true);
                    let Some(app) = self.app.upgrade() else { break; };
                    if result == Some(false) && logged.is_none_or(|at: Instant| at.elapsed() >= Duration::from_secs(30)) {
                        app.log_error("streaming_statistics_save_failed", "", "streaming save failed", json!({}));
                        logged = Some(Instant::now());
                    }
                    let now = Instant::now();
                    let emails: BTreeSet<_> = self.clients().into_iter()
                        .filter(|client| !*client.cancel.borrow())
                        .filter(|client| { let queue = client.video.lock().unwrap();
                            !queue.closed && queue.streaming_until.is_some_and(|until| now <= until)
                        })
                        .map(|client| client.email.trim().to_ascii_lowercase()).collect();
                    if initialized && emails.is_empty() { continue; }
                    // Empty first ticks establish the persistent changeover date.
                    let second = Utc::now().timestamp();
                    pending = Some(tokio::spawn(async move {
                        let result = timeout(Duration::from_secs(2), app.store.reducer("record-streaming-second",
                            json!({"ticketId":app.cfg.ticket_id,"second":second,"emails":emails}))).await;
                        matches!(result, Ok(Ok(_)))
                    }));
                }
            }
        }
        if let Some(task) = pending {
            task.abort();
            let _ = task.await;
        }
    }
    pub fn blocked(&self) -> bool {
        self.state.lock().unwrap().blocked
    }
    pub fn cold_state(&self) -> Value {
        self.state.lock().unwrap().cold.clone()
    }
    pub async fn close(&self) {
        self.cancel.send_replace(true);
        // Fence queued writers immediately, then drain the one already holding
        // lifecycle admission before closing relay ownership. A write whose
        // acknowledgement was lost is never replayed by shutdown.
        self.state.lock().unwrap().closed = true;
        {
            let _gate = self.lifecycle.write().await;
            let mut state = self.state.lock().unwrap();
            state.desired = None;
            clear_capture(&mut state.capture);
            for (_, lease) in state.leases.drain() {
                lease.timer.abort();
            }
            if let Some(timer) = state.idle_timer.take() {
                timer.abort();
            }
            drop(state);
            if let Some(app) = self.app.upgrade() {
                for client in self.clients() {
                    client.close("server_closed");
                }
                app.relay.close();
            }
        }
        let tasks = std::mem::take(&mut *self.tasks.lock().unwrap());
        for mut task in tasks {
            if timeout(Duration::from_secs(3), &mut task).await.is_err() {
                task.abort();
            }
        }
    }
    fn clients(&self) -> Vec<Arc<Client>> {
        self.app
            .upgrade()
            .map(|a| a.clients.lock().unwrap().values().cloned().collect())
            .unwrap_or_default()
    }
    fn demand(&self) -> bool {
        self.app.upgrade().is_some_and(|a| {
            !a.clients.lock().unwrap().is_empty() || a.relay.snapshot().viewers > 0
        })
    }
    pub fn page_warm(&self) -> Value {
        let now = Utc::now();
        let state = self.state.lock().unwrap();
        let mut count = 0;
        let mut last = None;
        for lease in state
            .leases
            .values()
            .filter(|l| l.kind == "page_open_warm" && l.until > now)
        {
            count += 1;
            last = Some(last.map_or(lease.until, |at: DateTime<Utc>| at.max(lease.until)));
        }
        json!({"retainedSessions":count,"expiresAt":last.map(|t|t.to_rfc3339_opts(chrono::SecondsFormat::AutoSi,true)).unwrap_or_default()})
    }
    pub fn start_opening(&self, session: &str, run: &str) -> String {
        let mut state = self.state.lock().unwrap();
        let id = format!(
            "stream:{}:{}",
            Utc::now().format("%Y%m%dT%H%M%S.%9fZ"),
            random_id()
        );
        state.opening = Some(Opening {
            id: id.clone(),
            session: trace_id("session", session),
            run: bounded_run(run),
            at: Instant::now(),
            complete: false,
        });
        id
    }
    pub fn join_opening(&self, session: &str, run: &str) -> String {
        let state = self.state.lock().unwrap();
        let session = trace_id("session", session);
        let run = bounded_run(run);
        if session.is_empty() || run.is_empty() {
            return String::new();
        }
        state
            .opening
            .as_ref()
            .filter(|o| active(o) && o.session == session && o.run == run)
            .map(|o| o.id.clone())
            .unwrap_or_default()
    }
    fn add_locked(self: &Arc<Self>, state: &mut State, session: &str) {
        if state.blocked || state.closed {
            return;
        }
        if !session.is_empty() {
            let count = state.refs.entry(session.into()).or_default();
            *count += 1;
            if *count > 1 {
                return;
            }
        }
        let Some(app) = self.app.upgrade() else {
            return;
        };
        app.relay.add_viewer();
        cancel_idle(state);
        let count = app.relay.snapshot().viewers;
        self.queue_desired_locked(
            state,
            true,
            count,
            "relay_viewer_added",
            "ticket_remote_relay",
            None,
        );
        self.report_locked(state, "relay_viewer_added");
    }
    pub async fn add_viewer(self: &Arc<Self>, session: &str) -> u64 {
        let _gate = self.lifecycle.read().await;
        let mut state = self.state.lock().unwrap();
        self.add_locked(&mut state, session.trim());
        state.viewer_generation
    }
    fn remove_locked(self: &Arc<Self>, state: &mut State, session: &str) {
        let remove = if session.is_empty() {
            true
        } else {
            match state.refs.get_mut(session) {
                Some(count) if *count > 1 => {
                    *count -= 1;
                    false
                }
                Some(_) => {
                    state.refs.remove(session);
                    true
                }
                None => false,
            }
        };
        if !remove {
            return;
        }
        if let Some(app) = self.app.upgrade() {
            app.relay.remove_viewer();
            let count = app.relay.snapshot().viewers;
            if count > 0 {
                self.queue_desired_locked(
                    state,
                    true,
                    count,
                    "relay_viewer_removed",
                    "ticket_remote_relay",
                    None,
                );
            } else {
                self.schedule_idle_locked(state, "relay_viewer_removed");
            }
            self.report_locked(state, "relay_viewer_removed");
        }
    }
    pub async fn remove_viewer(self: &Arc<Self>, session: &str, generation: u64) {
        let _gate = self.lifecycle.read().await;
        let mut state = self.state.lock().unwrap();
        if state.viewer_generation == generation {
            self.remove_locked(&mut state, session.trim());
        }
    }
    pub async fn retain_opening(
        self: &Arc<Self>,
        session: &str,
        hold: Duration,
        kind: &str,
        opening: &str,
    ) {
        let _gate = self.lifecycle.read().await;
        let mut state = self.state.lock().unwrap();
        if session.trim().is_empty() || hold.is_zero() || state.blocked || state.closed {
            return;
        }
        let allowed = if opening.is_empty() {
            !state
                .opening
                .as_ref()
                .is_some_and(|o| active(o) && o.session == trace_id("session", session))
        } else {
            state
                .opening
                .as_ref()
                .is_some_and(|o| active(o) && o.id == opening)
        };
        if !allowed {
            return;
        }
        self.retain_locked(&mut state, session, session, hold, kind, opening);
    }
    fn retain_locked(
        self: &Arc<Self>,
        state: &mut State,
        key: &str,
        session: &str,
        hold: Duration,
        kind: &str,
        owner: &str,
    ) {
        if let Some(existing) = state.leases.get(key)
            && existing.owner != owner
            && owner.is_empty()
        {
            return;
        }
        let existed = state.leases.remove(key);
        if let Some(ref lease) = existed {
            lease.timer.abort();
        }
        state.lease_sequence = state.lease_sequence.wrapping_add(1);
        let sequence = state.lease_sequence;
        let weak = Arc::downgrade(self);
        let timer_key = key.to_owned();
        let timer = tokio::spawn(async move {
            tokio::time::sleep(hold).await;
            if let Some(runtime) = weak.upgrade() {
                let _gate = runtime.lifecycle.read().await;
                let mut state = runtime.state.lock().unwrap();
                if state
                    .leases
                    .get(&timer_key)
                    .is_some_and(|lease| lease.sequence == sequence)
                {
                    let lease = state.leases.remove(&timer_key).unwrap();
                    runtime.remove_locked(&mut state, &lease.session);
                }
            }
        })
        .abort_handle();
        state.leases.insert(
            key.into(),
            Lease {
                session: session.into(),
                owner: owner.into(),
                kind: kind.into(),
                sequence,
                until: Utc::now() + chrono::Duration::from_std(hold).unwrap(),
                timer,
            },
        );
        if existed.is_none() {
            self.add_locked(state, session);
        }
    }
    pub async fn retain_page(self: &Arc<Self>, session: &str, opened: DateTime<Utc>) {
        let _gate = self.lifecycle.read().await;
        let mut state = self.state.lock().unwrap();
        let until = opened + chrono::Duration::minutes(30);
        if session.trim().is_empty() || until <= Utc::now() || state.closed || state.blocked {
            return;
        }
        let key = format!("page_open_warm:{session}");
        if state
            .leases
            .get(&key)
            .is_some_and(|lease| lease.until >= until)
        {
            return;
        }
        let hold = (until - Utc::now()).to_std().unwrap_or_default();
        if !hold.is_zero() {
            self.retain_locked(&mut state, &key, session, hold, "page_open_warm", "");
        }
    }
    pub async fn release_opening(self: &Arc<Self>, session: &str, opening: &str, complete: bool) {
        let _gate = self.lifecycle.read().await;
        let mut state = self.state.lock().unwrap();
        if complete
            && let Some(trace) = state
                .opening
                .as_mut()
                .filter(|o| o.id == opening && !opening.is_empty())
        {
            trace.complete = true;
        }
        if opening.is_empty()
            && state
                .opening
                .as_ref()
                .is_some_and(|o| active(o) && o.session == trace_id("session", session))
        {
            return;
        }
        if state
            .leases
            .get(session)
            .is_some_and(|lease| lease.owner == opening)
        {
            let lease = state.leases.remove(session).unwrap();
            lease.timer.abort();
            self.remove_locked(&mut state, session);
        }
    }
    pub async fn prewarm(self: &Arc<Self>, session: &str, reason: &str, trace: Option<&str>) {
        let session = if session.trim().is_empty() {
            random_id()
        } else {
            session.trim().into()
        };
        let opening = if let Some(trace) = trace {
            let state = self.state.lock().unwrap();
            if !trace.is_empty()
                && !state
                    .opening
                    .as_ref()
                    .is_some_and(|o| active(o) && o.id == trace)
            {
                if state
                    .opening
                    .as_ref()
                    .is_some_and(|o| active(o) && o.session == trace_id("session", &session))
                {
                    return;
                }
                String::new()
            } else {
                trace.into()
            }
        } else {
            let mut state = self.state.lock().unwrap();
            if let Some(existing) = state.opening.as_ref().filter(|o| {
                active(o) && (o.session.is_empty() || o.session == trace_id("session", &session))
            }) {
                existing.id.clone()
            } else {
                let id = format!(
                    "stream:{}:{}",
                    Utc::now().format("%Y%m%dT%H%M%S.%9fZ"),
                    random_id()
                );
                state.opening = Some(Opening {
                    id: id.clone(),
                    session: trace_id("session", &session),
                    run: String::new(),
                    at: Instant::now(),
                    complete: false,
                });
                id
            }
        };
        self.retain_opening(&session, Duration::from_secs(30), "prewarm", &opening)
            .await;
        self.ensure_started(reason);
    }
    pub fn ensure_started(self: &Arc<Self>, reason: &str) {
        let Some(app) = self.app.upgrade() else {
            return;
        };
        let health = app.relay.snapshot();
        if health.viewers == 0 {
            return;
        }
        if app.hub.lock().unwrap().reusable(&health) {
            self.request_capture();
            return;
        }
        let mut state = self.state.lock().unwrap();
        if state.blocked
            || state.closed
            || state.start_inflight
            || state
                .last_start
                .is_some_and(|at| at.elapsed() < Duration::from_secs(2))
        {
            return;
        }
        state.start_inflight = true;
        state.last_start = Some(Instant::now());
        drop(state);
        let runtime = self.clone();
        let reason = clean(reason, "stream_command");
        tokio::spawn(async move {
            let _gate = runtime.lifecycle.read().await;
            let admitted = {
                let state = runtime.state.lock().unwrap();
                !state.blocked && !state.closed
            };
            if admitted && runtime.demand() {
                let backend = app.active_backend();
                let now = Utc::now();
                let revision = revision();
                let id = format!(
                    "{}:{}:{revision}:start",
                    clean(&app.cfg.ticket_id, "ticket"),
                    clean(&backend.id, "pixel")
                );
                if let Err(error)=write_result(timeout(Duration::from_secs(2),app.store.reducer("append-stream-command",json!({"ticketId":app.cfg.ticket_id,"backendId":backend.id,"commandId":id,"commandType":"start","revision":revision,"reason":reason,"payloadJson":"{\"source\":\"ticket_remote\"}","ttlMillis":120000,"nowArg":now}))).await) {
                    app.log_error("stream_command_publish_failed","start",&error,json!({"reason":reason}));
                }
            }
            runtime.state.lock().unwrap().start_inflight = false;
        });
    }
    fn queue_desired_locked(
        &self,
        state: &mut State,
        active: bool,
        viewers: usize,
        reason: &str,
        source: &str,
        result: Option<oneshot::Sender<bool>>,
    ) {
        if state.blocked || state.closed {
            return;
        }
        state.desired = Some(Desired {
            active,
            viewers,
            reason: clean(reason, "stream_state"),
            source: clean(source, "ticket_remote"),
            result,
        });
        self.desired_wake.notify_one();
    }
    fn report_locked(&self, state: &mut State, reason: &str) {
        if state.report.is_none() {
            state.report = Some(clean(reason, "relay_state_changed"));
            self.report_wake.notify_one();
        }
    }
    pub fn report(&self, reason: &str) {
        self.report_locked(&mut self.state.lock().unwrap(), reason);
    }
    fn schedule_idle_locked(self: &Arc<Self>, state: &mut State, reason: &str) {
        if state.blocked || state.closed {
            return;
        }
        if self.demand() {
            cancel_idle(state);
            return;
        }
        cancel_idle(state);
        let sequence = state.idle_sequence;
        let reason = clean(reason, "relay_no_video_clients");
        let weak = Arc::downgrade(self);
        state.idle_timer = Some(
            tokio::spawn(async move {
                tokio::time::sleep(Duration::from_secs(60)).await;
                if let Some(runtime) = weak.upgrade() {
                    let applies = {
                        let mut state = runtime.state.lock().unwrap();
                        if state.idle_sequence != sequence {
                            false
                        } else {
                            state.idle_timer = None;
                            true
                        }
                    };
                    if applies {
                        runtime.release_idle(&reason).await;
                    }
                }
            })
            .abort_handle(),
        );
    }
    pub fn schedule_idle(self: &Arc<Self>, reason: &str) {
        let mut state = self.state.lock().unwrap();
        self.schedule_idle_locked(&mut state, reason);
    }
    async fn release_idle(self: &Arc<Self>, reason: &str) {
        let (tx, rx) = oneshot::channel();
        {
            let _gate = self.lifecycle.read().await;
            let mut state = self.state.lock().unwrap();
            if self.demand() {
                return;
            }
            self.queue_desired_locked(
                &mut state,
                false,
                0,
                reason,
                "ticket_remote_relay",
                Some(tx),
            );
        }
        if matches!(rx.await, Ok(true))
            && let Some(app) = self.app.upgrade()
        {
            app.log_runtime(
                "ticket_remote_relay",
                "info",
                "stream_desired_state_idle_released",
                reason,
                json!({"reason":reason}),
            );
            if let Err(error) = self.publish_report(reason).await {
                app.log_error(
                    "relay_report_idle_release_failed",
                    reason,
                    &error,
                    json!({"reason":reason}),
                );
            }
        }
    }
    async fn desired_loop(self: Arc<Self>) {
        let mut cancel = self.cancel.subscribe();
        loop {
            tokio::select! {_=cancel.changed()=>return,_=self.desired_wake.notified()=>{}}
            loop {
                let update = self.state.lock().unwrap().desired.take();
                let Some(update) = update else {
                    break;
                };
                let Some(app) = self.app.upgrade() else {
                    return;
                };
                let _gate = self.lifecycle.read().await;
                let fenced = {
                    let state = self.state.lock().unwrap();
                    state.blocked || state.closed
                };
                let written = if fenced || update.active != self.demand() {
                    true
                } else {
                    let backend = app.active_backend();
                    let revision = revision();
                    match write_result(timeout(Duration::from_secs(2),app.store.reducer("set-stream-desired-state",json!({"ticketId":app.cfg.ticket_id,"backendId":backend.id,"desiredActive":update.active,"viewerCount":update.viewers.min(u32::MAX as usize),"reason":update.reason,"revision":revision,"updatedBy":update.source,"nowArg":Utc::now()}))).await) {
                        Ok(())=>{app.log_runtime(&update.source,"info","stream_desired_state_publish_ok",&revision,json!({"desiredActive":update.active,"viewerCount":update.viewers,"backendId":backend.id,"reason":update.reason,"revision":revision}));true},
                        Err(error)=>{if !*cancel.borrow(){app.log_error("stream_desired_state_publish_failed",&update.source,&error,json!({"reason":update.reason,"active":update.active,"viewerCount":update.viewers}));if update.result.is_some(){app.log_error("stream_desired_state_idle_release_failed",&update.reason,&error,json!({"reason":update.reason}));}}false}
                    }
                };
                if let Some(result) = update.result {
                    let _ = result.send(written);
                }
                if *cancel.borrow() {
                    return;
                }
            }
        }
    }
    async fn report_loop(self: Arc<Self>) {
        let mut cancel = self.cancel.subscribe();
        let mut heartbeat = tokio::time::interval_at(
            Instant::now() + Duration::from_secs(3),
            Duration::from_secs(3),
        );
        loop {
            let reason = tokio::select! {_=cancel.changed()=>return,_=self.report_wake.notified()=>{tokio::select!{_=cancel.changed()=>return,_=tokio::time::sleep(Duration::from_millis(75))=>{}}self.state.lock().unwrap().report.take().unwrap_or_else(||"relay_state_changed".into())},_=heartbeat.tick()=>{if !self.demand(){continue;}"video_socket_heartbeat".into()}};
            if let Err(error) = self.publish_report(&reason).await
                && !*cancel.borrow()
                && let Some(app) = self.app.upgrade()
            {
                app.log_error(
                    "relay_report_publish_failed",
                    &reason,
                    &error,
                    json!({"reason":reason}),
                );
            }
        }
    }
    pub fn stream_status(&self, full: bool) -> Value {
        let Some(app) = self.app.upgrade() else {
            return Value::Null;
        };
        let now = now_us();
        let hub = app.hub.lock().unwrap();
        let mut value = if full {
            hub.snapshot(now, &app.relay.snapshot())
        } else {
            hub.status(now, &app.relay.snapshot())
        };
        if !full {
            value["type"] = json!("stream_status");
            value["serverTime"] = json!(Utc::now());
        }
        value
    }
    async fn publish_report(&self, reason: &str) -> Result<(), String> {
        let Some(app) = self.app.upgrade() else {
            return Ok(());
        };
        let mut status = self.stream_status(false);
        status["pageOpenWarm"] = self.page_warm();
        status["reportReason"] = json!(clean(reason, "relay_report"));
        self.note_product_state(&app, &status, reason);
        status
            .as_object_mut()
            .unwrap()
            .retain(|key, _| key != "startupTrace" && !key.ends_with("AgoMillis"));
        let count = status["activeVideoClients"]
            .as_u64()
            .unwrap_or(0)
            .min(u32::MAX as u64);
        write_result(timeout(Duration::from_secs(2),app.store.reducer("update-relay-current-report",json!({"ticketId":app.cfg.ticket_id,"backendId":app.active_backend().id,"videoClients":count,"streamVerdict":clean(text(&status,"streamVerdict"),"unknown"),"lastFrameAt":text(&status,"lastFrameAt"),"framesForwarded":status["framesForwarded"].to_string(),"statusJson":status.to_string(),"nowArg":Utc::now()}))).await)
    }
    fn note_product_state(&self, app: &App, status: &Value, reason: &str) {
        let verdict = clean(text(status, "streamVerdict"), "unknown");
        let drops = status["dropReasons"]
            .as_object()
            .map(|m| m.values().filter_map(Value::as_u64).sum::<u64>())
            .unwrap_or(0);
        let (previous, old_drops) = {
            let mut state = self.state.lock().unwrap();
            let previous = std::mem::replace(&mut state.last_verdict, verdict.clone());
            let old = state.last_drop_total;
            state.last_drop_total = old.max(drops);
            (previous, old)
        };
        if !previous.is_empty() && previous != verdict {
            app.log_runtime("ticket_remote_relay","info","stream_verdict_changed","",json!({"category":"stream","action":"verdict_changed","status":verdict,"reason":crate::logging::redact(reason),"backendId":app.active_backend().id,"count":0,"state_previousVerdict":previous,"state_videoClients":status["activeVideoClients"],"state_lastFrameAgoMillis":status["lastFrameAgoMillis"].as_u64().unwrap_or(0).min(u32::MAX as u64),"state_framesForwarded":status["framesForwarded"],"state_reportedAt":Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs,true)}));
        }
        if drops > old_drops && (old_drops == 0 || drops - old_drops >= 20) {
            let reasons = status["dropReasons"]
                .as_object()
                .map(|m| {
                    format!(
                        "map[{}]",
                        m.iter()
                            .map(|(k, v)| format!("{k}:{v}"))
                            .collect::<Vec<_>>()
                            .join(" ")
                    )
                })
                .unwrap_or_default();
            app.log_runtime("ticket_remote_relay","warn","stream_frame_drop_threshold","",json!({"category":"stream","action":"frame_drop_threshold","status":"warn","reason":crate::logging::redact(reason),"backendId":app.active_backend().id,"count":drops-old_drops,"state_dropTotal":drops,"state_dropReasons":reasons,"state_lastFrameAgoMillis":status["lastFrameAgoMillis"].as_u64().unwrap_or(0).min(u32::MAX as u64),"state_framesForwarded":status["framesForwarded"]}));
        }
    }
    fn phone_event(self: &Arc<Self>, event: Event) {
        let observed_at = Instant::now();
        let Some(app) = self.app.upgrade() else {
            return;
        };
        let mut state = self.state.lock().unwrap();
        if state.blocked || state.closed {
            return;
        }
        if let Event::Disconnected(ref error) = event {
            state.handoff = None;
            state.candidate = None;
            if let Some(error) = error {
                app.log_error("phone_stream_disconnected", "", error, Value::Null);
            }
            clear_capture(&mut state.capture);
            state.capture.epoch = 0;
            app.hub.lock().unwrap().phone_reconnects += 1;
            self.report_locked(&mut state, "phone_stream_disconnected");
            let count = app.clients.lock().unwrap().len();
            if count == 0 {
                drop(state);
                let runtime = self.clone();
                tokio::spawn(async move {
                    runtime.release_idle("phone_stream_disconnected").await;
                });
            } else {
                self.schedule_idle_locked(&mut state, "phone_stream_disconnected");
            }
            return;
        }
        let generation = match &event {
            Event::Text(_, g) | Event::Frame(_, g) => *g,
            Event::Clock { generation, .. } => *generation,
            _ => 0,
        };
        if generation != 0 {
            if state.capture.connection != 0 && state.capture.connection != generation {
                clear_capture(&mut state.capture);
                state.handoff = None;
                state.candidate = None;
            }
            state.capture.connection = generation;
        }
        match event {
            Event::Clock { t0, t1, t2, t3, .. } => {
                app.hub.lock().unwrap().calibrate(t0, t1, t2, t3);
            }
            Event::Frame(bytes, _) => {
                // A picture settles its lease, not the write still using the socket.
                let capture = &mut state.capture;
                capture.frame_observed_while_sending = capture.sending.as_ref().map(|_| observed_at);
                if let Some(timer) = capture.expiry.take() {
                    timer.abort();
                }
                capture.receipt = None;
                let output = app.hub.lock().unwrap().forward(&bytes, now_us());
                let candidate = state.candidate.take().filter(|candidate| crate::protocol::Frame::parse(&bytes)
                    .is_some_and(|frame| frame.epoch == candidate.epoch && frame.sequence == candidate.sequence));
                drop(state);
                if let Some(bytes) = output {
                    for client in self.clients() {
                        let authority = app.authority.lock().unwrap();
                        let selected = candidate.as_ref().filter(|candidate| authority.permits(&client, &candidate.request_id, Utc::now().timestamp_millis()));
                        if let Some(candidate) = selected {
                            let mut queue = client.video.lock().unwrap();
                            if queue.armed(&candidate.request_id) {
                                if queue.enqueue_candidate(&bytes, candidate.clone()) { client.wake.notify_one(); }
                                continue;
                            }
                        }
                        client.frame(&bytes);
                    }
                }
                self.request_capture();
            }
            Event::Text(bytes, _) => {
                let value = serde_json::from_slice::<Value>(&bytes).ok();
                if let Some(mut value) = value {
                    let kind = text(&value, "type").to_owned();
                    if kind != "config"
                        && let Some(uptime) = value["phoneUptimeMillis"].as_i64()
                    {
                        app.hub.lock().unwrap().record_uptime(uptime, now_us());
                    }
                    match kind.as_str() {
                        "control_code_handoff_ready" => {
                            let epoch = text(&value,"streamEpoch").parse::<u64>().unwrap_or(0);
                            let hub = app.hub.lock().unwrap();
                            if value["version"] != 1 || generation == 0 || epoch == 0 || epoch != hub.epoch
                                || hub.config_raw.is_empty() || serde_json::from_slice::<Value>(&hub.config_raw)
                                    .map_or(true, |config| config["controlCodeCandidateVersion"] != 1) { return; }
                            state.handoff = Some((generation, epoch));
                            drop(hub);
                            drop(state);
                            self.advertise_handoff();
                            return;
                        }
                        "control_code_candidate" => {
                            state.candidate = None;
                            let epoch = text(&value,"streamEpoch").parse::<u64>().unwrap_or(0);
                            let sequence = text(&value,"frameSequence").parse::<u64>().unwrap_or(0);
                            let request = text(&value,"requestId");
                            let deadline = text(&value,"ackDeadlinePhoneUptimeMillis").parse::<i64>().ok();
                            let hub = app.hub.lock().unwrap();
                            let now = now_us();
                            if value["version"] != 1 || state.handoff != Some((generation,epoch))
                                || !hub.calibrated(now) || !(1..=crate::protocol::PROTOCOL_MAX).contains(&sequence)
                                || request.is_empty() || request.len() > 160 { return; }
                            let Some(deadline) = deadline.and_then(|deadline| deadline.checked_mul(1000))
                                .and_then(|deadline| deadline.checked_add(hub.clock_offset))
                                .and_then(|deadline| deadline.checked_sub(hub.uncertainty as i64))
                                .filter(|deadline| *deadline > now && *deadline <= now.saturating_add(20_000_000)) else { return; };
                            state.candidate = Some(Candidate { request_id:request.into(), epoch, sequence, ack_deadline_ms:deadline/1000 });
                            return;
                        }
                        "ticket_state_event" => return,
                        "health" => {
                            if let Some(uptime) = value["data"]["phoneUptimeMillis"].as_i64() {
                                app.hub.lock().unwrap().record_uptime(uptime, now_us());
                            }
                            return;
                        }
                        "config" => {
                            state.handoff = None;
                            state.candidate = None;
                            value["controlCodeHandoffVersion"] = json!(0);
                            value["serverVersion"] = json!(SERVER_VERSION);
                            value["assetVersion"] = json!(asset_version());
                            value["feedbackVersion"] = json!(2);
                            if text(&value, "frameDependencyMode")
                                .trim()
                                .eq_ignore_ascii_case("all_intra")
                            {
                                value["frameDependencyMode"] = json!("all_intra");
                            }
                            let raw = serde_json::to_vec(&value).unwrap();
                            let mut hub = app.hub.lock().unwrap();
                            let previous = hub.epoch;
                            if !hub.set_config(&raw, now_us()) {
                                return;
                            }
                            if hub.epoch != previous {
                                clear_capture(&mut state.capture);
                                state.capture.epoch = hub.epoch;
                            }
                            let (_, frame) = hub.warm_start(now_us());
                            let epoch = hub.epoch;
                            let capable = value["controlCodeCandidateVersion"] == 1;
                            drop(hub);
                            drop(state);
                            for client in self.clients() {
                                client.config(&raw, frame.as_deref(), None);
                            }
                            if capable {
                                let relay = app.relay.clone();
                                tokio::spawn(async move { let _ = relay.control_code_handoff(epoch, generation).await; });
                            }
                            return;
                        }
                        _ => {}
                    }
                }
                drop(state);
                for client in self.clients() {
                    client.text(&bytes);
                }
            }
            Event::Disconnected(_) => {}
        }
    }
    fn advertise_handoff(&self) {
        let Some(app) = self.app.upgrade() else { return; };
        let state = self.state.lock().unwrap();
        let mut hub = app.hub.lock().unwrap();
        let Ok(mut config) = serde_json::from_slice::<Value>(&hub.config_raw) else { return; };
        let available = state.handoff == Some((state.capture.connection, hub.epoch))
            && app.authority.lock().unwrap().available;
        if config["controlCodeHandoffVersion"] == if available { 1 } else { 0 } { return; }
        config["controlCodeHandoffVersion"] = json!(if available { 1 } else { 0 });
        hub.config_raw = serde_json::to_vec(&config).unwrap();
        let config = hub.config_raw.clone();
        drop(hub);
        drop(state);
        // Capability changes require a fresh picture, never replay an already-written one.
        for client in self.clients() { client.config(&config, None, None); }
    }
    pub fn candidate_allowed(&self, client: &Client, candidate: &Candidate, generation: u64) -> bool {
        let Some(app) = self.app.upgrade() else { return false; };
        let authority = app.authority.lock().unwrap();
        let queue = client.video.lock().unwrap();
        let now = Utc::now().timestamp_millis();
        now < candidate.ack_deadline_ms && queue.generation == generation && queue.armed(&candidate.request_id)
            && authority.permits(client, &candidate.request_id, now)
    }
    fn useful(&self, epoch: u64) -> bool {
        self.clients()
            .iter()
            .any(|client| client.video.lock().unwrap().useful(epoch))
    }
    pub fn request_capture(self: &Arc<Self>) {
        let Some(app) = self.app.upgrade() else {
            return;
        };
        let epoch = app.hub.lock().unwrap().epoch;
        if epoch == 0 || !self.useful(epoch) {
            return;
        }
        let mut state = self.state.lock().unwrap();
        if state.closed || state.blocked {
            return;
        }
        if state.capture.epoch != 0 && state.capture.epoch != epoch {
            clear_capture(&mut state.capture);
        }
        state.capture.epoch = epoch;
        if state
            .capture
            .receipt
            .as_ref()
            .is_some_and(|r| Instant::now() < r.expires_at)
        {
            return;
        }
        if state.capture.receipt.is_some() {
            state.capture.receipt = None;
            if let Some(timer) = state.capture.expiry.take() {
                timer.abort();
            }
        }
        if state.capture.sending.is_some() {
            return;
        }
        state.capture.fence = state.capture.fence.wrapping_add(1);
        let fence = state.capture.fence;
        state.capture.frame_observed_while_sending = None;
        let weak = Arc::downgrade(self);
        state.capture.sending = Some(
            tokio::spawn(async move {
                let Some(runtime) = weak.upgrade() else {
                    return;
                };
                if !runtime.useful(epoch) {
                    runtime.finish_capture(fence, epoch, Err("no useful viewer".into()));
                    return;
                }
                let receipt = app.relay.capture_demand(epoch).await;
                runtime.finish_capture(fence, epoch, receipt);
            })
            .abort_handle(),
        );
    }
    fn finish_capture(
        self: &Arc<Self>,
        fence: u64,
        epoch: u64,
        result: Result<CaptureReceipt, String>,
    ) {
        let mut state = self.state.lock().unwrap();
        if state.closed
            || state.capture.fence != fence
            || state.capture.epoch != epoch
            || state.capture.sending.is_none()
        {
            return;
        }
        state.capture.sending = None;
        let frame_observed = state.capture.frame_observed_while_sending.take();
        let Ok(receipt) = result else {
            return;
        };
        if receipt.epoch != epoch
            || receipt.generation == 0
            || receipt.connection == 0
            || (state.capture.connection != 0 && state.capture.connection != receipt.connection)
        {
            return;
        }
        if frame_observed.is_some_and(|observed| observed >= receipt.sent_at) {
            drop(state);
            self.request_capture();
            return;
        }
        state.capture.receipt = Some(receipt.clone());
        let weak = Arc::downgrade(self);
        state.capture.expiry = Some(
            tokio::spawn(async move {
                tokio::time::sleep_until(receipt.expires_at).await;
                if let Some(runtime) = weak.upgrade() {
                    let applies = {
                        let mut state = runtime.state.lock().unwrap();
                        if state.closed
                            || !state.capture.receipt.as_ref().is_some_and(|r| {
                                r.epoch == receipt.epoch
                                    && r.generation == receipt.generation
                                    && r.connection == receipt.connection
                            })
                        {
                            false
                        } else {
                            state.capture.receipt = None;
                            state.capture.expiry = None;
                            true
                        }
                    };
                    if applies {
                        runtime.request_capture();
                    }
                }
            })
            .abort_handle(),
        );
    }
    async fn quiesce(&self) {
        let _gate = self.lifecycle.write().await;
        let mut state = self.state.lock().unwrap();
        cancel_idle(&mut state);
        clear_capture(&mut state.capture);
        state.capture.epoch = 0;
        state.desired = None;
        for (_, lease) in state.leases.drain() {
            lease.timer.abort();
        }
        state.refs.clear();
        state.viewer_generation = state.viewer_generation.wrapping_add(1);
        if let Some(app) = self.app.upgrade() {
            app.relay.close();
            let mut hub = app.hub.lock().unwrap();
            hub.clear_frame();
            hub.config_raw.clear();
            hub.epoch = 0;
            hub.valid = false;
            drop(hub);
            for client in app.clients.lock().unwrap().values() {
                client.close("cold_restart");
            }
        }
        self.report_locked(&mut state, "cold_restart_quiesced");
    }
    async fn advance(&self, value: &Value, phase: &str) {
        if let Some(app) = self.app.upgrade()
            && let Err(error)=write_result(timeout(Duration::from_secs(3),app.store.reducer("advance-cold-restart",json!({"ticketId":app.cfg.ticket_id,"backendId":app.active_backend().id,"operationId":text(value,"operationId"),"phase":phase}))).await){app.log_error("cold_restart_progress_failed",text(value,"operationId"),&error,json!({"phase":phase}));}
    }
    async fn apply_cold(
        &self,
        value: Value,
        quiesced: &mut String,
        had_viewers: &mut bool,
    ) -> Option<Instant> {
        let blocked = blocks(&value);
        {
            let mut state = self.state.lock().unwrap();
            state.cold = value.clone();
            state.blocked = blocked;
        }
        let deadline = if blocked && value["phase"] != "failed" {
            let started = DateTime::parse_from_rfc3339(text(&value, "startedAt")).ok();
            let Some(remaining) = started.and_then(|s| {
                (s.with_timezone(&Utc) + chrono::Duration::seconds(15) - Utc::now())
                    .to_std()
                    .ok()
            }) else {
                self.advance(&value, "failed").await;
                return None;
            };
            Some(Instant::now() + remaining)
        } else {
            None
        };
        if blocked && *quiesced != text(&value, "operationId") {
            *had_viewers = !self.clients().is_empty();
            self.quiesce().await;
            *quiesced = text(&value, "operationId").into();
        }
        match text(&value, "phase") {
            "quiescing" => self.advance(&value, "stopping").await,
            "confirmed" => {
                self.quiesce().await;
                if let Some(app) = self.app.upgrade() {
                    let health = app.relay.snapshot();
                    let (config, frame) = app.hub.lock().unwrap().warm_start(now_us());
                    self.advance(
                        &value,
                        if health.desired
                            || health.connected
                            || health.viewers != 0
                            || !config.is_empty()
                            || frame.is_some()
                        {
                            "failed"
                        } else if *had_viewers {
                            "reloading"
                        } else {
                            "asleep"
                        },
                    )
                    .await;
                }
            }
            _ => {}
        }
        deadline
    }
    async fn cold_loop(self: Arc<Self>, initial: Value) {
        let (mut quiesced, mut had_viewers) = (String::new(), false);
        let mut deadline = self
            .apply_cold(initial, &mut quiesced, &mut had_viewers)
            .await;
        let mut cancel = self.cancel.subscribe();
        let (tx, mut updates) = tokio::sync::mpsc::channel(1);
        let runtime = self.clone();
        let watcher = tokio::spawn(async move {
            runtime.watch_cold(tx).await;
        });
        loop {
            let value = tokio::select! {_=cancel.changed()=>break,value=updates.recv()=>{let Some(value)=value else{break;};value},_=tokio::time::sleep_until(deadline.unwrap_or(Instant::now()+Duration::from_secs(86400))),if deadline.is_some()=>{deadline=None;let value=self.cold_state();self.advance(&value,"failed").await;continue;}};
            let current = self.cold_state();
            if value["operationId"] == current["operationId"] && value["phase"] == current["phase"]
            {
                continue;
            }
            deadline = self
                .apply_cold(value, &mut quiesced, &mut had_viewers)
                .await;
        }
        watcher.abort();
        let _ = watcher.await;
    }
    async fn watch_cold(self: Arc<Self>, tx: tokio::sync::mpsc::Sender<Value>) {
        let mut cancel = self.cancel.subscribe();
        loop {
            let Some(app) = self.app.upgrade() else {
                return;
            };
            let response = tokio::select! {_=cancel.changed()=>return,response=timeout(Duration::from_secs(10),app.store.events("/internal/v1/stream-control/events"))=>response};
            if let Ok(Ok(response)) = response {
                let mut stream = response.bytes_stream();
                let mut pending = Vec::new();
                let mut deadline = Instant::now() + Duration::from_secs(15);
                'stream: loop {
                    let chunk =
                        tokio::select! {_=cancel.changed()=>return,chunk=tokio::time::timeout_at(deadline,stream.next())=>chunk};
                    let Ok(Some(Ok(chunk))) = chunk else {
                        break;
                    };
                    pending.extend_from_slice(&chunk);
                    while let Some(end) = pending.iter().position(|&b| b == b'\n') {
                        if end >= 1024 * 1024 {
                            break 'stream;
                        }
                        let line: Vec<_> = pending.drain(..=end).collect();
                        deadline = Instant::now() + Duration::from_secs(15);
                        if line.iter().all(u8::is_ascii_whitespace) {
                            continue;
                        }
                        let Ok(value) = serde_json::from_slice::<Value>(&line) else {
                            break 'stream;
                        };
                        if app.apply_authority(&value).is_err() { break 'stream; }
                        self.advertise_handoff();
                        // Private delivery grants must never become cold-state/report payloads.
                        let cold = json!({"operationId":text(&value,"operationId"),"phase":text(&value,"phase"),
                            "startedAt":text(&value,"startedAt"),"updatedAt":text(&value,"updatedAt"),"error":text(&value,"error")});
                        let current = self.cold_state();
                        if cold["operationId"] != current["operationId"] || cold["phase"] != current["phase"] {
                            tokio::select! {_=cancel.changed()=>return,result=tx.send(cold)=>{if result.is_err(){return;}}}
                        }
                    }
                    if pending.len() >= 1024 * 1024 {
                        break;
                    }
                }
            }
            app.invalidate_authority();
            self.advertise_handoff();
            tokio::select! {_=cancel.changed()=>return,_=tokio::time::sleep(Duration::from_secs(1))=>{}}
        }
    }
}
fn clear_capture(capture: &mut Capture) {
    capture.frame_observed_while_sending = None;
    if let Some(send) = capture.sending.take() {
        send.abort();
    }
    if let Some(timer) = capture.expiry.take() {
        timer.abort();
    }
    capture.receipt = None;
    capture.fence = capture.fence.wrapping_add(1);
}
fn cancel_idle(state: &mut State) {
    state.idle_sequence = state.idle_sequence.wrapping_add(1);
    if let Some(timer) = state.idle_timer.take() {
        timer.abort();
    }
}
fn blocks(value: &Value) -> bool {
    matches!(
        text(value, "phase"),
        "quiescing" | "stopping" | "confirmed" | "failed"
    )
}
fn active(opening: &Opening) -> bool {
    !opening.complete && opening.at.elapsed() <= Duration::from_secs(120)
}
pub fn clean(value: &str, fallback: &str) -> String {
    let clean = if value.trim().is_empty() {
        fallback.trim()
    } else {
        value.trim()
    };
    if clean.is_empty() {
        return "unknown".into();
    }
    clean
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || "_-:.".contains(c) {
                c
            } else {
                '_'
            }
        })
        .take(180)
        .collect()
}
pub fn revision() -> String {
    format!(
        "{}-{}",
        Utc::now().timestamp_nanos_opt().unwrap(),
        random_id()
    )
}
pub fn bounded_run(value: &str) -> String {
    let value = value.trim();
    if value.len() == 47
        && value.starts_with("ticket.startup.")
        && value[15..]
            .bytes()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
    {
        value.into()
    } else {
        String::new()
    }
}
pub fn trace_id(prefix: &str, value: &str) -> String {
    if value.trim().is_empty() {
        String::new()
    } else {
        format!(
            "{}_{}",
            clean(prefix, "trace"),
            hex::encode(&Sha256::digest(value.as_bytes())[..4])
        )
    }
}
fn write_result(
    result: Result<Result<Value, crate::store::Error>, tokio::time::error::Elapsed>,
) -> Result<(), String> {
    result
        .map_err(|_| "context deadline exceeded".to_owned())?
        .map(|_| ())
        .map_err(|e| e.to_string())
}
