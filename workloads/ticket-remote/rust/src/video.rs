use crate::protocol::{FRAME_MAX, FRAME_MAX_AGE_US, Feedback, Frame, PROTOCOL_MAX, now_us};
use crate::relay::valid_probe_id;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{collections::VecDeque, sync::Arc, time::Duration};
use tokio::time::Instant;

#[derive(Clone)]
pub struct QueuedFrame {
    pub data: Vec<u8>,
    pub meta: Frame,
    pub queued_at: Instant,
    pub visual_age: Duration,
    pub generation: u64,
    pub candidate: Option<Candidate>,
}
#[derive(Clone)]
pub struct Candidate {
    pub request_id: String,
    pub epoch: u64,
    pub sequence: u64,
    pub ack_deadline_ms: i64,
}
impl Candidate {
    pub fn announcement(&self, generation: u64) -> String {
        json!({"type":"control_code_candidate","version":1,"requestId":self.request_id,
            "streamEpoch":self.epoch.to_string(),"frameSequence":self.sequence.to_string(),
            "configGeneration":generation,"ackDeadlineUnixMillis":self.ack_deadline_ms}).to_string()
    }
}
struct Arm {
    request_id: String,
    until: Instant,
    ack_deadline_ms: Option<i64>,
    authorized: bool,
}
impl QueuedFrame {
    pub fn expires_at(&self) -> Instant {
        self.queued_at
            + Duration::from_micros(FRAME_MAX_AGE_US as u64).saturating_sub(self.visual_age)
    }
    pub fn expired(&self, now: Instant) -> bool {
        now > self.expires_at()
    }
}
pub struct Control {
    pub data: Vec<u8>,
    pub config: bool,
    pub epoch: u64,
    pub generation: u64,
}
pub enum Item {
    Control(Control),
    Frame(Arc<QueuedFrame>),
}
#[derive(Default)]
pub struct FeedbackOutcome {
    pub presented: bool,
    pub released: bool,
    pub became_visible: bool,
}
pub struct VideoQueue {
    pub closed: bool,
    pub close_reason: String,
    pub ready: bool,
    pub epoch: u64,
    pub generation: u64,
    pub config_written_epoch: u64,
    pub config_written_generation: u64,
    pub written_sequence: u64,
    pub inflight: Option<Arc<QueuedFrame>>,
    pub pending: Option<Arc<QueuedFrame>>,
    pub receipt_sequence: u64,
    pub receipt_deadline: Option<Instant>,
    pub visibility: String,
    pub streaming_until: Option<Instant>,
    controls: VecDeque<Control>,
    control_bytes: usize,
    evidence: VecDeque<u64>,
    received: u64,
    decoded: u64,
    rendered: u64,
    presented: u64,
    last_probe: Option<Instant>,
    pub probes_dropped: u64,
    handoff: bool,
    arm: Option<Arm>,
}
impl Default for VideoQueue {
    fn default() -> Self {
        Self {
            closed: false,
            close_reason: String::new(),
            ready: false,
            epoch: 0,
            generation: 0,
            config_written_epoch: 0,
            config_written_generation: 0,
            written_sequence: 0,
            inflight: None,
            pending: None,
            receipt_sequence: 0,
            receipt_deadline: None,
            visibility: "visible".into(),
            streaming_until: None,
            controls: VecDeque::new(),
            control_bytes: 0,
            evidence: VecDeque::new(),
            received: 0,
            decoded: 0,
            rendered: 0,
            presented: 0,
            last_probe: None,
            probes_dropped: 0,
            handoff: false,
            arm: None,
        }
    }
}
impl VideoQueue {
    pub fn close(&mut self, reason: &str) {
        self.disarm();
        self.streaming_until = None;
        self.closed = true;
        self.close_reason = reason.into();
        self.inflight = None;
        self.pending = None;
        self.receipt_sequence = 0;
        self.receipt_deadline = None;
    }
    pub fn expire_receipt(&mut self, now: Instant) -> bool {
        if self
            .receipt_deadline
            .is_some_and(|deadline| now >= deadline)
        {
            self.close("receipt_timeout");
            true
        } else {
            false
        }
    }
    pub fn useful(&self, epoch: u64) -> bool {
        !self.closed
            && self.visibility != "hidden"
            && epoch != 0
            && self.epoch == epoch
            && self.generation > 0
            && self.config_written_epoch == epoch
            && self.config_written_generation == self.generation
            && self.receipt_sequence == 0
            && self
                .inflight
                .as_ref()
                .is_none_or(|frame| self.received == frame.meta.sequence)
            && self.pending.is_none()
    }
    pub fn enqueue_text(&mut self, data: &[u8]) -> bool {
        let payload = serde_json::from_slice::<Value>(data).unwrap_or_default();
        let is_config = payload["type"] == "config";
        let accepted = self.control(Control {
            data: data.into(),
            config: is_config,
            epoch: payload["streamEpoch"].as_u64().unwrap_or(0),
            generation: 0,
        });
        if accepted && is_config {
            self.ready = true;
        }
        accepted
    }
    pub fn enqueue_config(
        &mut self,
        config: &[u8],
        frame: Option<&[u8]>,
        expected: Option<u64>,
    ) -> bool {
        if expected.is_some_and(|generation| generation != self.generation) {
            return false;
        }
        let Ok(value) = serde_json::from_slice::<Value>(config) else {
            return false;
        };
        if value["type"] != "config" {
            return false;
        }
        let epoch = value["streamEpoch"].as_u64().unwrap_or(0);
        if !self.control(Control {
            data: config.to_vec(),
            config: true,
            epoch,
            generation: 0,
        }) {
            return false;
        }
        self.ready = true;
        if let Some(data) = frame.filter(|data| data.len() <= FRAME_MAX)
            && let Some(meta) = Frame::parse(data).filter(|m| m.keyframe && m.epoch == epoch)
            && let Some(age) = meta.visual_age(now_us())
        {
            self.pending = Some(Arc::new(QueuedFrame {
                data: data.to_vec(),
                meta,
                queued_at: Instant::now(),
                visual_age: Duration::from_micros(age as u64),
                generation: self.generation,
                candidate: None,
            }));
        }
        true
    }
    fn control(&mut self, mut message: Control) -> bool {
        if self.closed {
            return false;
        }
        if message.config {
            self.disarm();
            self.handoff = serde_json::from_slice::<Value>(&message.data)
                .is_ok_and(|value| value["controlCodeHandoffVersion"] == 1);
            let Some(generation) = self.generation.checked_add(1) else {
                return false;
            };
            let Ok(mut value) = serde_json::from_slice::<Value>(&message.data) else {
                return false;
            };
            if value["type"] != "config" {
                return false;
            }
            value["feedbackVersion"] = json!(2);
            value["feedbackConfigGeneration"] = json!(generation);
            message.data = serde_json::to_vec(&value).unwrap();
        }
        if message.data.is_empty() || message.data.len() > 64 * 1024 {
            return false;
        }
        if message.config {
            self.streaming_until = None;
            self.inflight = None;
            self.controls.retain(|item| !item.config);
            self.control_bytes = self.controls.iter().map(|item| item.data.len()).sum();
            self.pending = None;
            self.epoch = message.epoch;
            self.generation += 1;
            message.generation = self.generation;
            self.config_written_epoch = 0;
            self.config_written_generation = 0;
            self.written_sequence = 0;
            self.evidence.clear();
            self.received = 0;
            self.decoded = 0;
            self.rendered = 0;
            self.presented = 0;
            self.receipt_sequence = 0;
            self.receipt_deadline = None;
        }
        while self.controls.len() >= 16 || self.control_bytes + message.data.len() > 64 * 1024 {
            let index = self.controls.iter().position(|item| !item.config);
            let index = match index {
                Some(i) => i,
                None if !message.config => return false,
                None => 0,
            };
            let old = self.controls.remove(index).unwrap();
            self.control_bytes -= old.data.len();
        }
        self.control_bytes += message.data.len();
        self.controls.push_back(message);
        true
    }
    pub fn enqueue_frame(&mut self, data: &[u8]) -> bool {
        self.enqueue_picture(data, None)
    }
    pub fn enqueue_candidate(&mut self, data: &[u8], mut candidate: Candidate) -> bool {
        if !self.armed(&candidate.request_id) || self.inflight.as_ref().is_some_and(|frame| frame.candidate.is_some()) {
            return false;
        }
        let arm = self.arm.as_mut().unwrap();
        let deadline = arm.ack_deadline_ms.map_or(candidate.ack_deadline_ms, |old| old.min(candidate.ack_deadline_ms));
        if deadline <= chrono::Utc::now().timestamp_millis() { return false; }
        candidate.ack_deadline_ms = deadline;
        if !self.enqueue_picture(data, Some(candidate)) { return false; }
        let arm = self.arm.as_mut().unwrap();
        arm.ack_deadline_ms = Some(deadline);
        arm.authorized = true;
        true
    }
    fn enqueue_picture(&mut self, data: &[u8], candidate: Option<Candidate>) -> bool {
        if data.len() > FRAME_MAX {
            return false;
        }
        let Some(meta) = Frame::parse(data).filter(|m| m.keyframe) else {
            return false;
        };
        let Some(age) = meta.visual_age(now_us()) else {
            return false;
        };
        if self.closed || self.generation == 0 || meta.epoch != self.epoch {
            return false;
        }
        if candidate.as_ref().is_some_and(|value| value.epoch != meta.epoch || value.sequence != meta.sequence)
            || (candidate.is_none() && self.pending.as_ref().is_some_and(|frame| frame.candidate.is_some() && !frame.expired(Instant::now()))) {
            return false;
        }
        let newest = self
            .inflight
            .iter()
            .chain(self.pending.iter())
            .map(|frame| frame.meta.sequence)
            .fold(self.written_sequence, u64::max);
        if meta.sequence <= newest {
            return false;
        }
        self.pending = Some(Arc::new(QueuedFrame {
            data: data.to_vec(),
            meta,
            queued_at: Instant::now(),
            visual_age: Duration::from_micros(age as u64),
            generation: self.generation,
            candidate,
        }));
        true
    }
    pub fn arm(&mut self, request: &str, generation: u64) -> bool {
        if self.closed || !self.handoff || self.visibility != "visible" || generation != self.generation
            || self.config_written_generation != generation || request.is_empty() || request.len() > 160
            || !request.bytes().all(|c| c.is_ascii_alphanumeric() || b"._:-".contains(&c)) {
            return false;
        }
        if self.arm.as_ref().is_some_and(|arm| arm.request_id == request
            && (Instant::now() >= arm.until || arm.ack_deadline_ms.is_some_and(|deadline| chrono::Utc::now().timestamp_millis() >= deadline))) {
            return false;
        }
        if self.arm.as_ref().is_none_or(|arm| arm.request_id != request) {
            self.disarm();
            self.arm = Some(Arm { request_id: request.into(), until: Instant::now() + Duration::from_secs(300), ack_deadline_ms: None, authorized: false });
        }
        self.enqueue_text(json!({"type":"control_code_armed","version":1,"requestId":request,"configGeneration":generation}).to_string().as_bytes())
    }
    pub fn armed(&self, request: &str) -> bool {
        !self.closed && self.handoff && self.visibility == "visible" && self.arm.as_ref().is_some_and(|arm|
            arm.request_id == request && Instant::now() < arm.until
            && arm.ack_deadline_ms.is_none_or(|deadline| chrono::Utc::now().timestamp_millis() < deadline))
    }
    pub fn authorized_request(&self) -> Option<String> {
        self.arm.as_ref().filter(|arm| arm.authorized).map(|arm| arm.request_id.clone())
    }
    pub fn handoff_inflight(&self) -> bool {
        self.inflight.as_ref().is_some_and(|frame| frame.candidate.is_some())
    }
    pub fn disarm(&mut self) {
        self.arm = None;
        if self.pending.as_ref().is_some_and(|frame| frame.candidate.is_some()) { self.pending = None; }
    }
    pub fn next_item(&mut self) -> Option<Item> {
        if self.closed {
            return None;
        }
        if let Some(item) = self.controls.pop_front() {
            self.control_bytes -= item.data.len();
            return Some(Item::Control(item));
        }
        if self.receipt_sequence != 0 {
            return None;
        }
        let item = self.pending.take()?;
        if item.expired(Instant::now()) {
            return None;
        }
        self.inflight = Some(item.clone());
        Some(Item::Frame(item))
    }
    pub fn clear_inflight(&mut self, frame: &Arc<QueuedFrame>) {
        if self
            .inflight
            .as_ref()
            .is_some_and(|f| Arc::ptr_eq(f, frame))
        {
            self.inflight = None;
        }
    }
    pub fn frame_written(&mut self, frame: &Arc<QueuedFrame>, now: Instant) {
        self.clear_inflight(frame);
        if self.closed || frame.generation != self.generation {
            return;
        }
        self.streaming_until = Some(frame.expires_at());
        self.epoch = frame.meta.epoch;
        self.written_sequence = frame.meta.sequence;
        self.evidence.push_back(frame.meta.sequence);
        while self.evidence.len() > 128 {
            self.evidence.pop_front();
        }
        if self.received < frame.meta.sequence {
            self.receipt_sequence = frame.meta.sequence;
            self.receipt_deadline = Some(now + Duration::from_secs(3));
        }
    }
    pub fn config_written(&mut self, message: &Control) -> bool {
        if !message.config
            || message.epoch == 0
            || message.generation == 0
            || self.closed
            || message.epoch != self.epoch
            || message.generation != self.generation
        {
            return false;
        }
        self.config_written_epoch = message.epoch;
        self.config_written_generation = message.generation;
        true
    }
    pub fn feedback(&mut self, bytes: &[u8]) -> FeedbackOutcome {
        let mut outcome = FeedbackOutcome::default();
        let Some(value) = Feedback::parse(bytes) else {
            return outcome;
        };
        if self.closed || value.epoch != self.epoch || value.config_generation != self.generation {
            return outcome;
        }
        let early = value.received_sequence > self.written_sequence
            && self.inflight.as_ref().is_some_and(|f| {
                f.generation == value.config_generation
                    && f.meta.epoch == value.epoch
                    && f.meta.sequence == value.received_sequence
            });
        if value.decoded_sequence > value.received_sequence
            || value.rendered_sequence > value.decoded_sequence
            || value.presented_sequence > value.rendered_sequence
            || value.rendered_keyframe_sequence > value.received_sequence
            || (value.received_sequence > self.written_sequence && !early)
            || value.received_sequence < self.received
            || value.decoded_sequence < self.decoded
            || value.rendered_sequence < self.rendered
            || value.presented_sequence < self.presented
        {
            return outcome;
        }
        self.received = value.received_sequence;
        self.decoded = value.decoded_sequence;
        self.rendered = value.rendered_sequence;
        self.presented = value.presented_sequence;
        let previous = self.visibility.clone();
        if !value.visibility.is_empty() {
            self.visibility = value.visibility.clone();
        }
        if self.visibility == "hidden" { self.disarm(); }
        outcome.became_visible = previous == "hidden" && self.visibility == "visible";
        outcome.released = early;
        if self.receipt_sequence != 0 && value.received_sequence == self.receipt_sequence {
            self.receipt_sequence = 0;
            self.receipt_deadline = None;
            outcome.released = true;
        }
        outcome.presented = value.presented_sequence > 0
            && value.visibility == "visible"
            && self.evidence.contains(&value.presented_sequence);
        outcome
    }
    pub fn clock_response(
        &mut self,
        bytes: &[u8],
        received_us: i64,
        received_at: Instant,
    ) -> Option<Vec<u8>> {
        let probe: BrowserProbe = serde_json::from_slice(bytes).ok()?;
        if probe.kind != "clock_probe"
            || probe.version != 1
            || !valid_probe_id(&probe.probe_id)
            || probe.config_generation == 0
            || !(1..=PROTOCOL_MAX as i64).contains(&probe.client_send_unix_micros)
            || !(1..=PROTOCOL_MAX as i64).contains(&received_us)
        {
            return None;
        }
        if probe.config_generation != self.generation
            || self.last_probe.is_some_and(|at| {
                received_at < at || received_at.duration_since(at) < Duration::from_millis(250)
            })
        {
            self.probes_dropped += 1;
            return None;
        }
        self.last_probe = Some(received_at);
        let sent = now_us();
        let sent = if sent < received_us || sent > PROTOCOL_MAX as i64 {
            received_us
        } else {
            sent
        };
        Some(serde_json::to_vec(&json!({"type":"clock_probe_result","version":1,"probeId":probe.probe_id,"configGeneration":self.generation,"clientSendUnixMicros":probe.client_send_unix_micros,"serverReceiveUnixMicros":received_us,"serverSendUnixMicros":sent})).unwrap())
    }
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct BrowserProbe {
    #[serde(rename = "type")]
    kind: String,
    version: u32,
    probe_id: String,
    config_generation: u64,
    client_send_unix_micros: i64,
}
