use crate::{auth::GuestSession, store::Store, video::QueuedFrame};
use serde_json::{Value, json};
use std::{sync::Arc, time::Duration};
use tokio::{
    sync::{Mutex, watch},
    task::AbortHandle,
    time::{Instant, timeout},
};

struct State {
    sequence: u64,
    result_only: bool,
    until_ms: i64,
    generation: u64,
    closed: bool,
    timer: Option<AbortHandle>,
    write_cancel: Option<watch::Sender<bool>>,
}
pub struct TrialMeter {
    pub invitation_id: String,
    pub session_id: String,
    ticket: String,
    store: Store,
    state: Mutex<State>,
}
impl TrialMeter {
    pub fn new(store: Store, ticket: String, guest: &GuestSession, invite: &Value) -> Arc<Self> {
        Arc::new(Self {
            invitation_id: guest.invitation_id.clone(),
            session_id: guest.session_id.clone(),
            ticket,
            store,
            state: Mutex::new(State {
                sequence: invite["leaseSequence"].as_u64().unwrap_or(0),
                result_only: false,
                until_ms: 0,
                generation: 0,
                closed: false,
                timer: None,
                write_cancel: None,
            }),
        })
    }
    fn input(&self, state: &State) -> Value {
        json!({"ticketId":self.ticket,"invitationId":self.invitation_id,"sessionId":self.session_id,"sequence":state.sequence,"resultOnly":state.result_only})
    }
    pub async fn admit(&self) -> Result<(), String> {
        let mut state = self.state.lock().await;
        if state.closed {
            return Err("trial socket closed".into());
        }
        if chrono::Utc::now().timestamp_millis() < state.until_ms {
            return Ok(());
        }
        if let Some(timer) = state.timer.take() {
            timer.abort();
        }
        state.generation = state.generation.wrapping_add(1);
        state.sequence = state.sequence.wrapping_add(1);
        state.result_only = false;
        let row = timeout(Duration::from_millis(1200), async {
            match self
                .store
                .post(
                    "/internal/v1/invitations/reserve-stream",
                    self.input(&state),
                )
                .await
            {
                Ok(row) => Ok(row),
                Err(_) => {
                    state.result_only = true;
                    self.store
                        .post(
                            "/internal/v1/invitations/reserve-stream",
                            self.input(&state),
                        )
                        .await
                }
            }
        })
        .await
        .map_err(|_| "trial reservation timeout")?
        .map_err(|e| e.to_string())?;
        state.until_ms = row["leaseUntilMs"].as_i64().unwrap_or(0);
        if chrono::Utc::now().timestamp_millis() >= state.until_ms {
            return Err("trial viewing allowance ended".into());
        }
        Ok(())
    }
    pub async fn write_deadline(&self, deadline: Instant) -> (Instant, watch::Receiver<bool>) {
        let mut state = self.state.lock().await;
        if let Some(timer) = state.timer.take() {
            timer.abort();
        }
        state.generation = state.generation.wrapping_add(1);
        let until = Instant::now()
            + Duration::from_millis(
                (state.until_ms - chrono::Utc::now().timestamp_millis()).max(0) as u64,
            );
        let (tx, rx) = watch::channel(state.closed);
        state.write_cancel = Some(tx);
        (deadline.min(until), rx)
    }
    pub async fn written(self: &Arc<Self>, frame: &QueuedFrame) {
        let mut state = self.state.lock().await;
        if state.closed {
            return;
        }
        if let Some(timer) = state.timer.take() {
            timer.abort();
        }
        state.generation = state.generation.wrapping_add(1);
        let generation = state.generation;
        let until = Instant::now()
            + Duration::from_millis(
                (state.until_ms - chrono::Utc::now().timestamp_millis()).max(0) as u64,
            );
        let deadline = frame.expires_at().min(until);
        let meter = Arc::downgrade(self);
        state.timer = Some(
            tokio::spawn(async move {
                tokio::time::sleep_until(deadline).await;
                if let Some(meter) = meter.upgrade() {
                    let mut state = meter.state.lock().await;
                    if state.generation == generation {
                        meter.release(&mut state).await;
                    }
                }
            })
            .abort_handle(),
        );
    }
    async fn release(&self, state: &mut State) {
        if let Some(cancel) = state.write_cancel.take() {
            cancel.send_replace(true);
        }
        if state.until_ms == 0 {
            return;
        }
        let _ = timeout(
            Duration::from_millis(1200),
            self.store
                .post("/internal/v1/invitations/release-stream", self.input(state)),
        )
        .await;
        state.until_ms = 0;
    }
    pub async fn pause(&self, close: bool) {
        let mut state = self.state.lock().await;
        if let Some(timer) = state.timer.take() {
            timer.abort();
        }
        state.generation = state.generation.wrapping_add(1);
        state.closed |= close;
        self.release(&mut state).await;
    }
}
