use chrono::{DateTime, Duration, Utc};
use std::{collections::HashMap, net::IpAddr, sync::Mutex};

pub const LOGIN_CONFIG_REQUESTS_PER_MINUTE: i64 = 30;
pub const LOGIN_COMPLETE_REQUESTS_PER_MINUTE: i64 = 15;
pub const LOGIN_RATE_LIMIT_WINDOW: Duration = Duration::minutes(1);

pub struct ClientRateLimiter {
    limit: i64,
    window: Duration,
    entries: Mutex<HashMap<String, (DateTime<Utc>, i64)>>,
}
impl ClientRateLimiter {
    pub fn new(limit: i64, window: Duration) -> Self {
        Self {
            limit,
            window,
            entries: Mutex::new(HashMap::new()),
        }
    }
    pub fn allow(&self, key: &str, now: DateTime<Utc>) -> (bool, Duration) {
        if self.limit <= 0 || self.window <= Duration::zero() {
            return (true, Duration::zero());
        }
        let key = if key.trim().is_empty() {
            "unknown"
        } else {
            key.trim()
        };
        let mut entries = self.entries.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((start, count)) = entries.get_mut(key)
            && now.signed_duration_since(*start) < self.window
            && !(start.timestamp() == -62135596800 && start.timestamp_subsec_nanos() == 0)
        {
            if *count >= self.limit {
                return (false, self.window - now.signed_duration_since(*start));
            }
            *count += 1;
            return (true, Duration::zero());
        }
        entries.insert(key.into(), (now, 1));
        if entries.len() > 4096 {
            entries.retain(|_, (start, _)| now.signed_duration_since(*start) < self.window);
        }
        (true, Duration::zero())
    }
}
fn ip(raw: &str) -> Option<IpAddr> {
    let value: IpAddr = raw.trim().parse().ok()?;
    Some(match value {
        IpAddr::V6(v) => v.to_ipv4_mapped().map(IpAddr::V4).unwrap_or(value),
        _ => value,
    })
}
fn trusted(value: IpAddr) -> bool {
    match value {
        IpAddr::V4(v) => v.is_loopback() || v.is_private(),
        IpAddr::V6(v) => v.is_loopback() || (v.segments()[0] & 0xfe00) == 0xfc00,
    }
}
pub fn rate_limit_key(remote_addr: &str, cf_connecting_ip: &str) -> String {
    let remote = remote_addr.trim();
    let host = if let Some(bracketed) = remote.strip_prefix('[') {
        bracketed
            .split_once("]:")
            .map(|(host, _)| host)
            .unwrap_or(remote)
    } else if remote.bytes().filter(|b| *b == b':').count() == 1 {
        remote
            .split_once(':')
            .map(|(host, _)| host)
            .unwrap_or(remote)
    } else {
        remote
    };
    if let Some(peer) = ip(host) {
        if trusted(peer)
            && let Some(client) = ip(cf_connecting_ip)
        {
            return client.to_string();
        }
        return peer.to_string();
    }
    if host.is_empty() {
        "unknown".into()
    } else {
        host.into()
    }
}
pub fn retry_after_seconds(duration: Duration) -> i64 {
    let nanos =
        i128::from(duration.num_seconds()) * 1_000_000_000 + i128::from(duration.subsec_nanos());
    ((nanos + 999_999_999) / 1_000_000_000)
        .max(1)
        .min(i128::from(i64::MAX)) as i64
}
