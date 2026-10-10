use crate::{trial::TrialMeter, video::VideoQueue};
use std::sync::{Arc, Mutex, atomic::AtomicBool};
use tokio::sync::{Notify, watch};

pub struct Client {
    pub id: String,
    pub email: String,
    pub session_id: String,
    pub trial_page: String,
    pub trial: Option<Arc<TrialMeter>>,
    pub video: Mutex<VideoQueue>,
    pub wake: Notify,
    pub cancel: watch::Sender<bool>,
    pub presented: AtomicBool,
    pub startup_trace: String,
    pub log_rate: Mutex<crate::logging::Rate>,
    pub opening_logged: AtomicBool,
}
impl Client {
    pub fn text(&self, bytes: &[u8]) {
        if self.video.lock().unwrap().enqueue_text(bytes) {
            self.wake.notify_one();
        }
    }
    pub fn config(&self, bytes: &[u8], frame: Option<&[u8]>, expected: Option<u64>) {
        let mut queue = self.video.lock().unwrap();
        let writing_candidate = queue.handoff_inflight();
        let accepted = queue.enqueue_config(bytes, frame, expected);
        drop(queue);
        if accepted {
            if writing_candidate {
                self.close("handoff_config_changed");
            } else {
                self.wake.notify_one();
            }
        }
    }
    pub fn frame(&self, bytes: &[u8]) {
        let mut queue = self.video.lock().unwrap();
        if queue.ready && queue.enqueue_frame(bytes) {
            self.wake.notify_one();
        }
    }
    pub fn close(&self, reason: &str) {
        self.video.lock().unwrap().close(reason);
        self.cancel.send_replace(true);
        self.wake.notify_one();
    }
}
