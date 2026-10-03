use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub const FRAME_HEADER: usize = 93;
pub const FRAME_MAX: usize = 2 * 1024 * 1024 + FRAME_HEADER;
pub const FRAME_MAX_AGE_US: i64 = 3_000_000;
pub const CLOCK_MAX_AGE_US: i64 = 5_000_000;
pub const PROTOCOL_MAX: u64 = 9_007_199_254_740_991;

#[derive(Clone, Debug)]
pub struct Frame {
    pub keyframe: bool,
    pub epoch: u64,
    pub sequence: u64,
    pub attempt: u64,
    pub codec_generation: u64,
    pub stages: [u64; 5],
    pub calibration: u64,
    pub uncertainty: u64,
}
impl Frame {
    pub fn parse(bytes: &[u8]) -> Option<Self> {
        if bytes.len() < FRAME_HEADER || &bytes[..4] != b"TSF3" {
            return None;
        }
        let field = |i: usize| u64::from_be_bytes(bytes[5 + i * 8..13 + i * 8].try_into().unwrap());
        Some(Self {
            keyframe: bytes[4] & 1 == 1,
            epoch: field(0),
            sequence: field(1),
            attempt: field(2),
            codec_generation: field(3),
            stages: [field(4), field(5), field(6), field(7), field(8)],
            calibration: field(9),
            uncertainty: field(10),
        })
    }
    pub fn valid_stages(&self) -> bool {
        self.attempt > 0
            && self.codec_generation > 0
            && self.stages[0] > 0
            && self.stages.windows(2).all(|p| p[0] <= p[1])
    }
    pub fn visual_age(&self, now: i64) -> Option<i64> {
        if self.stages[0] < 1_000_000_000_000_000
            || self.uncertainty > 2_000_000
            || self.stages[0] > i64::MAX as u64
        {
            return None;
        }
        let age = now.checked_sub(self.stages[0] as i64)?;
        if age < -250_000 {
            return None;
        }
        let age = age.max(0).checked_add(self.uncertainty as i64)?;
        (age <= FRAME_MAX_AGE_US).then_some(age)
    }
}

#[derive(Default, Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Health {
    pub backend_id: String,
    pub attach_name: String,
    pub base_url: String,
    pub viewers: usize,
    pub connected: bool,
    pub desired: bool,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub last_error: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub last_config: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub last_seen_at: String,
    pub stream_state: String,
}

#[derive(Default)]
pub struct Hub {
    pub config: Value,
    pub config_raw: Vec<u8>,
    pub valid: bool,
    pub epoch: u64,
    pub last_uptime_ms: i64,
    pub clock_offset: i64,
    pub clock_at: i64,
    pub clock_bounded: bool,
    pub clock_generation: u64,
    pub uncertainty: u64,
    pub last_frame: Vec<u8>,
    pub received_at: i64,
    pub frame_at: i64,
    pub source_at: i64,
    pub last_epoch: u64,
    pub sequence: u64,
    pub observed_age_ms: i64,
    pub frame_uncertainty: u64,
    admitted_epoch: u64,
    admitted_sequence: u64,
    pub source_frames: u64,
    pub forwarded: u64,
    pub dropped: BTreeMap<String, u64>,
    pub config_mismatches: u64,
    pub regressed_configs: u64,
    pub rejected_clocks: u64,
    pub active_clients: usize,
    pub video_connections: u64,
    pub phone_reconnects: u64,
    pub last_config_at: i64,
    pub last_client_at: i64,
    pub start_timeouts: u64,
    pub start_error: String,
    pub start_error_at: i64,
}
pub fn canonical_config(epoch: u64, uptime_ms: i64) -> Value {
    json!({"type":"config","codec":"avc1.42C028","transport":"hardware-h264-annexb","captureMode":"root_hardware_h264","captureSource":"root_display_capture","captureMethod":"app_process_mediacodec_surface_secure_screen_capture","rootCapture":true,"width":994,"height":2046,"sourceWidth":1080,"sourceHeight":2424,"sourceLeftCrop":4,"sourceTopCrop":200,"sourceRightCrop":3,"sourceBottomCrop":3,"sourceVisibleWidth":1073,"sourceVisibleHeight":2221,"bitrate":8_000_000,"qualityProfile":"hardware_h264_crisp_all_intra_1fps","colorCorrection":"red_blue_swap_high_brightness_sdr_gpu_paint_r1.08_g1.05_b1.03","colorStandard":"bt709_limited_sdr","frameDependencyMode":"all_intra","fps":1,"sourceFps":1,"keyframeIntervalFrames":1,"frameEnvelope":"tsf3","streamEpoch":epoch,"phoneUptimeMillis":uptime_ms})
}
impl Hub {
    pub fn set_config(&mut self, raw: &[u8], now: i64) -> bool {
        let Ok(mut value) = serde_json::from_slice::<Value>(raw) else {
            return false;
        };
        if !value.is_object() {
            return false;
        }
        // Decode the existing typed phone contract before touching shared state.
        // Go accepts absent/null primitive fields, but rejects a wrong JSON type.
        let expected = canonical_config(0, 0);
        let mut decoded = serde_json::Map::new();
        for (field, want) in expected.as_object().unwrap() {
            let supplied = value
                .as_object()
                .unwrap()
                .iter()
                .find(|(key, _)| key.eq_ignore_ascii_case(field))
                .map(|(_, v)| v);
            let actual = match supplied.filter(|v| !v.is_null()) {
                None => match want {
                    Value::String(_) => json!(""),
                    Value::Bool(_) => json!(false),
                    _ => json!(0),
                },
                Some(v) => {
                    let valid = match want {
                        Value::String(_) => v.is_string(),
                        Value::Bool(_) => v.is_boolean(),
                        _ if field == "streamEpoch" => v.as_u64().is_some(),
                        _ => v.as_i64().is_some(),
                    };
                    if !valid {
                        return false;
                    }
                    v.clone()
                }
            };
            decoded.insert(field.clone(), actual);
        }
        value = Value::Object(decoded);
        if value["type"] != "config" {
            return false;
        }
        let epoch = value["streamEpoch"].as_u64().unwrap_or(0);
        let uptime = value["phoneUptimeMillis"].as_i64().unwrap_or(0);
        let restarted = uptime > 0 && self.last_uptime_ms > 0 && uptime < self.last_uptime_ms;
        if self.epoch != 0 && epoch != 0 && epoch < self.epoch && !restarted {
            self.regressed_configs += 1;
            return false;
        }
        let previous_epoch = self.epoch;
        let previous_envelope = self.config["frameEnvelope"].clone();
        for field in ["frameDependencyMode", "frameEnvelope"] {
            if let Some(text) = value[field].as_str() {
                value[field] = json!(text.trim().to_lowercase());
            }
        }
        let expected = canonical_config(epoch, uptime);
        self.valid = epoch != 0
            && expected
                .as_object()
                .unwrap()
                .iter()
                .all(|(key, want)| key == "phoneUptimeMillis" || value[key] == *want);
        self.epoch = epoch;
        self.last_config_at = now;
        self.record_uptime(uptime, now);
        self.config = value;
        if !self.valid {
            self.config_mismatches += 1;
            self.config_raw.clear();
            self.clear_frame();
            return false;
        }
        if previous_epoch != 0
            && (epoch != previous_epoch || previous_envelope != self.config["frameEnvelope"])
        {
            self.clear_frame();
        }
        self.config_raw = raw.to_vec();
        true
    }
    pub fn clear_frame(&mut self) {
        self.last_frame.clear();
        self.received_at = 0;
        self.frame_at = 0;
        self.source_at = 0;
        self.last_epoch = 0;
        self.sequence = 0;
        self.observed_age_ms = 0;
        self.frame_uncertainty = 0;
    }
    pub fn record_uptime(&mut self, uptime: i64, now: i64) {
        if uptime <= 0 || uptime > i64::MAX / 1000 || uptime * 1000 >= now {
            return;
        }
        if self.last_uptime_ms > 0 && uptime < self.last_uptime_ms {
            self.clock_bounded = false;
            self.clock_at = 0;
        }
        self.last_uptime_ms = uptime;
    }
    pub fn calibrate(&mut self, t0: i64, t1: i64, t2: i64, t3: i64) -> bool {
        let Some((offset, uncertainty)) = clock_mapping(t0, t1, t2, t3) else {
            self.rejected_clocks += 1;
            return false;
        };
        if uncertainty > 2_000_000 || t2 / 1000 <= 0 || offset.checked_add(t2).is_none() {
            self.rejected_clocks += 1;
            return false;
        }
        self.clock_offset = offset;
        self.uncertainty = uncertainty;
        self.clock_at = t3;
        self.clock_bounded = true;
        self.last_uptime_ms = t2 / 1000;
        self.clock_generation += 1;
        true
    }
    pub fn calibrated(&self, now: i64) -> bool {
        self.clock_bounded
            && self.clock_at > 0
            && (0..=CLOCK_MAX_AGE_US).contains(&(now - self.clock_at))
    }
    pub fn forward(&mut self, bytes: &[u8], now: i64) -> Option<Vec<u8>> {
        if bytes.is_empty() {
            return None;
        }
        self.source_frames += 1;
        match self.admit(bytes, now) {
            Ok(output) => Some(output),
            Err(reason) => {
                *self.dropped.entry(reason.into()).or_default() += 1;
                None
            }
        }
    }
    fn admit(&mut self, bytes: &[u8], now: i64) -> Result<Vec<u8>, &'static str> {
        let frame = Frame::parse(bytes).ok_or("invalid")?;
        if bytes.len() > FRAME_MAX {
            return Err("oversize");
        }
        if self.epoch != 0 && self.epoch != frame.epoch {
            return Err("wrong_epoch");
        }
        if !self.valid {
            return Err("all_intra_config_mismatch");
        }
        if frame.epoch == 0 || frame.sequence == 0 || bytes.len() <= FRAME_HEADER {
            return Err("invalid");
        }
        if !frame.keyframe {
            return Err("unexpected_delta");
        }
        if self.admitted_epoch == frame.epoch && frame.sequence <= self.admitted_sequence {
            return Err("non_monotonic");
        }
        if !frame.valid_stages() {
            return Err("timestamp");
        }
        if !self.calibrated(now) {
            return Err("uncalibrated");
        }
        let mut stages = [0u64; 5];
        for (index, &value) in frame.stages.iter().enumerate() {
            let value = i64::try_from(value)
                .ok()
                .and_then(|v| v.checked_add(self.clock_offset))
                .filter(|&v| v > 0)
                .ok_or("timestamp")?;
            stages[index] = value as u64;
        }
        if now - (stages[4] as i64) < -(250_000 + self.uncertainty as i64) {
            return Err("future_clock");
        }
        let age_ms = ((now - stages[0] as i64).max(0) + self.uncertainty as i64) / 1000;
        if age_ms > 3000 {
            return Err("forward_age");
        }
        let mut output = bytes.to_vec();
        for (index, value) in stages
            .iter()
            .chain([self.clock_generation, self.uncertainty].iter())
            .enumerate()
        {
            output[37 + 8 * index..45 + 8 * index].copy_from_slice(&value.to_be_bytes());
        }
        self.forwarded += 1;
        self.received_at = now;
        self.source_at = stages[0] as i64;
        self.frame_at = self.source_at - self.uncertainty as i64;
        self.last_epoch = frame.epoch;
        self.sequence = frame.sequence;
        self.admitted_epoch = frame.epoch;
        self.admitted_sequence = frame.sequence;
        self.observed_age_ms = age_ms;
        self.frame_uncertainty = self.uncertainty;
        self.last_frame = output.clone();
        Ok(output)
    }
    pub fn visual_age_ms(&self, now: i64) -> Option<i64> {
        if self.received_at == 0 {
            None
        } else {
            Some(self.observed_age_ms + ((now - self.received_at) / 1000).max(0))
        }
    }
    pub fn warm_start(&self, now: i64) -> (Vec<u8>, Option<Vec<u8>>) {
        if self.epoch == 0 || self.config_raw.is_empty() {
            return (Vec::new(), None);
        }
        let fresh = self.last_epoch == self.epoch
            && !self.last_frame.is_empty()
            && self.received_at > 0
            && now - self.received_at <= FRAME_MAX_AGE_US
            && self.visual_age_ms(now).is_some_and(|age| age <= 3000);
        (
            self.config_raw.clone(),
            fresh.then(|| self.last_frame.clone()),
        )
    }
    pub fn reusable(&self, health: &Health) -> bool {
        health.desired
            && health.connected
            && health.stream_state == "streaming"
            && self.epoch != 0
            && self.last_epoch == self.epoch
            && !self.config_raw.is_empty()
    }
    pub fn status(&self, now: i64, health: &Health) -> Value {
        let age = self.visual_age_ms(now);
        let fresh = age.is_some_and(|a| (0..=3000).contains(&a));
        let has_visual =
            self.epoch != 0 && self.last_epoch == self.epoch && age.is_some_and(|a| a <= 3000);
        let mut verdict = if !self.valid {
            "invalid_source_config"
        } else if self.active_clients == 0
            && has_visual
            && health.desired
            && health.connected
            && health.stream_state == "streaming"
        {
            "live"
        } else if self.active_clients == 0 {
            "idle"
        } else if !health.desired || !health.connected {
            "preparing_phone"
        } else if has_visual {
            "live"
        } else if self.received_at > 0 && age.is_none() {
            "timing_uncertain"
        } else if age.is_some_and(|a| a > 3000) {
            "stale_recovering"
        } else {
            "waiting_keyframe"
        };
        let continuity = verdict == "live" && fresh;
        let live = continuity && self.config["frameEnvelope"] == "tsf3" && self.calibrated(now);
        if verdict == "live" && !live {
            verdict = "stale_recovering";
        }
        let mut value = json!({"mode":"live_latest_all_intra","allIntraConfigAdvertised":self.config["frameDependencyMode"]=="all_intra","allIntraConfigValid":self.valid,"allIntraConfigMismatchCount":self.config_mismatches,"regressedConfigDropCount":self.regressed_configs,"streamVerdict":verdict,"freshnessState":if fresh {"LIVE_FRESH"} else {"STALE"},"live":live,"continuity":continuity,"liveFrameMaxAgeMillis":3000,"liveFreshMaxAgeMillis":3000,"bridgeForwardFrameMaxAgeMillis":3000,"phoneClockCalibrated":self.calibrated(now),"phoneClockBoundedCalibrated":self.calibrated(now),"phoneClockCalibrationGeneration":self.clock_generation,"phoneClockUncertaintyMillis":self.uncertainty/1000,"phoneClockFutureToleranceMillis":250,"framesForwarded":self.forwarded,"sourceFramesReceived":self.source_frames,"dropReasons":self.dropped,"lastFrameAt":iso(self.frame_at),"lastFrameReceivedAt":iso(self.received_at),"lastFrameSourceEstimateAt":iso(self.source_at),"lastFrameUncertaintyMillis":self.frame_uncertainty/1000,"lastFrameAgoMillis":if self.frame_at==0 {-1} else {(now-self.frame_at)/1000},"lastFrameVisualAgeKnown":age.is_some(),"lastFrameVisualAgeMillis":age.unwrap_or(-1),"lastFrameSequence":self.sequence,"activeVideoClients":self.active_clients,"streamEpoch":self.epoch,"phoneConnected":health.connected,"phoneDesired":health.desired,"phoneStreamState":health.stream_state,"phoneViewers":health.viewers,"phoneLastError":health.last_error,"phoneStartTimeouts":self.start_timeouts,"phoneStartError":self.start_error});
        for key in [
            "frameDependencyMode",
            "fps",
            "sourceFps",
            "keyframeIntervalFrames",
            "frameEnvelope",
        ] {
            value[key] = self.config.get(key).cloned().unwrap_or_else(|| {
                if matches!(key, "frameDependencyMode" | "frameEnvelope") {
                    json!("")
                } else {
                    json!(0)
                }
            });
        }
        value
    }
    pub fn snapshot(&self, now: i64, health: &Health) -> Value {
        let mut value = self.status(now, health);
        for (key, item) in [
            ("path", json!("https_websocket_h264")),
            ("warmStartFrameMaxAgeMillis", json!(3000)),
            ("phoneClockCalibrationMaxAgeMillis", json!(5000)),
            ("phoneClockBounded", json!(self.clock_bounded)),
            ("phoneClockProbeRejections", json!(self.rejected_clocks)),
            ("lastPhoneUptimeMillis", json!(self.last_uptime_ms)),
            ("videoConnections", json!(self.video_connections)),
            ("phoneReconnects", json!(self.phone_reconnects)),
            ("lastRelayEvent", json!({"event":"","at":""})),
            ("recentRelayEvents", Value::Null),
        ] {
            value[key] = item;
        }
        for key in [
            "codec",
            "transport",
            "captureMode",
            "width",
            "height",
            "rootCapture",
        ] {
            value[key] = self.config.get(key).cloned().unwrap_or_else(|| match key {
                "width" | "height" => json!(0),
                "rootCapture" => json!(false),
                _ => json!(""),
            });
        }
        for (key, at) in [
            ("lastBoundedPhoneClockAt", self.clock_at),
            ("lastConfigAt", self.last_config_at),
            ("lastFrameAt", self.frame_at),
            ("lastFrameReceivedAt", self.received_at),
            ("lastFrameSourceEstimateAt", self.source_at),
            ("lastVideoClientAt", self.last_client_at),
            ("phoneStartErrorAt", self.start_error_at),
        ] {
            value[key] = json!(iso(at));
            value[format!("{key}AgoMillis")] = json!(if at == 0 { -1 } else { (now - at) / 1000 });
        }
        value
    }
}
pub fn iso(micros: i64) -> String {
    if micros == 0 {
        String::new()
    } else {
        chrono::DateTime::from_timestamp_micros(micros)
            .map(|t| t.to_rfc3339_opts(chrono::SecondsFormat::AutoSi, true))
            .unwrap_or_default()
    }
}
pub fn now_us() -> i64 {
    chrono::Utc::now().timestamp_micros()
}
pub fn clock_mapping(t0: i64, t1: i64, t2: i64, t3: i64) -> Option<(i64, u64)> {
    if t0 <= 0 || t3 < t0 || t1 <= 0 || t2 < t1 {
        return None;
    }
    let lower = t0.checked_sub(t1)?;
    let upper = t3.checked_sub(t2)?;
    if lower <= 0 || upper < lower {
        return None;
    }
    let width = (upper - lower) as u64;
    Some((lower + (width / 2) as i64, width.div_ceil(2)))
}

#[derive(Default, Deserialize, Debug)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Feedback {
    #[serde(rename = "type")]
    pub kind: String,
    pub version: u32,
    pub epoch: u64,
    pub config_generation: u64,
    #[serde(default)]
    pub received_sequence: u64,
    #[serde(default)]
    pub decoded_sequence: u64,
    #[serde(default)]
    pub rendered_sequence: u64,
    #[serde(default)]
    pub presented_sequence: u64,
    #[serde(default)]
    pub rendered_keyframe_sequence: u64,
    #[serde(default)]
    pub decoder_queue_size: i64,
    #[serde(default)]
    pub rendered_visual_age_millis: i64,
    #[serde(default)]
    pub age_known: bool,
    #[serde(default)]
    pub visibility: String,
}
impl Feedback {
    pub fn parse(bytes: &[u8]) -> Option<Self> {
        let value: Self = serde_json::from_slice(bytes).ok()?;
        (value.kind == "stream_feedback"
            && value.version == 2
            && value.config_generation > 0
            && matches!(value.visibility.as_str(), "" | "visible" | "hidden"))
        .then_some(value)
    }
}
