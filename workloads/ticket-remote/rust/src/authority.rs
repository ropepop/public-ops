//! Subscription-owned media membership and exact control-code delivery grants.
use crate::{app::App, client::Client, store::normalize_email};
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Delivery {
    pub request_id: String,
    pub ticket_id: String,
    pub actor_id: String,
    pub session_id: String,
    pub status: String,
    pub expires_at: String,
}
#[derive(Default)]
pub struct Authority {
    pub available: bool,
    pub generation: u64,
    pub members: BTreeSet<String>,
    pub deliveries: BTreeMap<String, Delivery>,
}
impl Authority {
    pub fn permits(&self, client: &Client, request: &str, now_ms: i64) -> bool {
        self.available
            && (client.trial.is_some() || self.members.contains(&normalize_email(&client.email)))
            && self.deliveries.get(request).is_some_and(|row| {
                row.actor_id == normalize_email(&client.email)
                    && row.session_id == client.session_id
                    && matches!(
                        row.status.as_str(),
                        "queued" | "running" | "generated" | "succeeded"
                    )
                    && chrono::DateTime::parse_from_rfc3339(&row.expires_at)
                        .is_ok_and(|expiry| expiry.timestamp_millis() > now_ms)
            })
    }
}
impl App {
    pub fn apply_authority(&self, value: &Value) -> Result<(), ()> {
        let members: Vec<String> =
            serde_json::from_value(value["activeMemberEmails"].clone()).map_err(|_| ())?;
        let mut deliveries: Vec<Delivery> =
            serde_json::from_value(value["controlCodeDeliveries"].clone()).map_err(|_| ())?;
        if members
            .iter()
            .any(|email| email.is_empty() || email.len() > 320)
            || deliveries.iter().any(|row| {
                row.ticket_id != self.cfg.ticket_id
                    || row.request_id.is_empty()
                    || row.request_id.len() > 160
                    || row.actor_id.is_empty()
                    || row.session_id.is_empty()
                    || chrono::DateTime::parse_from_rfc3339(&row.expires_at).is_err()
            })
        {
            return Err(());
        }
        for row in &mut deliveries {
            row.actor_id = normalize_email(&row.actor_id);
        }
        let mut authority = self.authority.lock().unwrap();
        let members = members
            .into_iter()
            .map(|email| normalize_email(&email))
            .collect::<BTreeSet<_>>();
        if !authority.available || authority.members != members {
            authority.generation = authority.generation.wrapping_add(1);
        }
        authority.members = members;
        authority.deliveries = deliveries
            .into_iter()
            .map(|row| (row.request_id.clone(), row))
            .collect();
        authority.available = true;
        for client in self.clients.lock().unwrap().values() {
            if client.trial.is_none()
                && !authority.members.contains(&normalize_email(&client.email))
            {
                client.close("access_removed");
                continue;
            }
            let revoked = client
                .video
                .lock()
                .unwrap()
                .authorized_request()
                .is_some_and(|request| {
                    !authority.permits(client, &request, chrono::Utc::now().timestamp_millis())
                });
            if revoked {
                let mut queue = client.video.lock().unwrap();
                let writing = queue.handoff_inflight();
                queue.disarm();
                drop(queue);
                if writing {
                    client.close("result_authority_removed");
                }
            }
        }
        Ok(())
    }
    pub fn invalidate_authority(&self) {
        let mut authority = self.authority.lock().unwrap();
        authority.generation = authority.generation.wrapping_add(1);
        authority.available = false;
        authority.members.clear();
        authority.deliveries.clear();
        for client in self.clients.lock().unwrap().values() {
            if client.trial.is_none() || client.video.lock().unwrap().handoff_inflight() {
                client.close("membership_unavailable");
            } else {
                client.video.lock().unwrap().disarm();
            }
        }
    }
    pub fn revoke_member_streams(&self, email: &str) {
        let email = normalize_email(email);
        let mut authority = self.authority.lock().unwrap();
        authority.generation = authority.generation.wrapping_add(1);
        authority.members.remove(&email);
        authority.deliveries.retain(|_, row| row.actor_id != email);
        for client in self.clients.lock().unwrap().values() {
            if client.trial.is_none() && normalize_email(&client.email) == email {
                client.close("access_removed");
            }
        }
    }
}
