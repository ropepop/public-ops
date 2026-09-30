use crate::{Result, domain::CheckIn, state::State, time::Time};
use chrono::Duration;
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};
pub struct Rides {
    pub state: Arc<State>,
    undo: Mutex<HashMap<i64, (CheckIn, Time)>>,
}
impl Rides {
    pub fn new(state: Arc<State>) -> Self {
        Self {
            state,
            undo: Mutex::new(HashMap::new()),
        }
    }
    pub async fn checkout(&self, user: i64, now: Time) -> Result<()> {
        if let Some(active) = self.state.active_check_in(user, now).await? {
            self.undo
                .lock()
                .unwrap()
                .insert(user, (active, now + Duration::seconds(10)));
        }
        self.state.checkout(user).await
    }
    pub async fn undo(&self, user: i64, now: Time) -> Result<bool> {
        let Some((record, expires)) = self.undo.lock().unwrap().remove(&user) else {
            return Ok(false);
        };
        if now > expires {
            return Ok(false);
        }
        self.state
            .check_in(
                user,
                &record.train_instance_id,
                record.boarding_station_id.as_deref(),
                record.checked_in_at,
                record.auto_checkout_at,
            )
            .await?;
        Ok(true)
    }
    pub fn cleanup(&self, now: Time) {
        self.undo
            .lock()
            .unwrap()
            .retain(|_, (_, expires)| now <= *expires);
    }
}
