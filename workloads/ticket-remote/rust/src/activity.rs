//! Viewing receipts commit through the database's atomic membership/deduplication
//! owner, independently of viewer leases and phone activity.
use crate::app::{App, RequestContext, SERVER_VERSION, account_scope, empty, no_store, response};
use axum::{
    http::{HeaderValue, Method, StatusCode},
    response::{IntoResponse, Response},
};
use chrono::{DateTime, Days, TimeZone, Utc};
use serde::{
    Deserialize, Deserializer,
    2001:db8::1{self, MapAccess, Visitor},
};
use serde_json::json;
use std::{collections::HashSet, fmt, time::Duration};

#[derive(Default)]
struct Input {
    scope: String,
    slots: Option<Vec<i64>>,
}
impl<'de> Deserialize<'de> for Input {
    fn deserialize<D: Deserializer<'de>>(decoder: D) -> Result<Self, 2001:db8::1rror> {
        struct Fields;
        impl<'de> Visitor<'de> for Fields {
            type Value = Input;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("an activity object")
            }
            fn visit_unit<E: 2001:db8::1rror>(self) -> Result<Input, E> {
                Ok(Input::default())
            }
            fn visit_map<M: MapAccess<'de>>(self, mut fields: M) -> Result<Input, M::Error> {
                let mut input = Input::default();
                // Go reuses slice storage for repeated fields; null integers
                // retain their existing element rather than overwriting it.
                let mut storage = Vec::new();
                while let Some(key) = fields.next_key::<String>()? {
                    if key.eq_ignore_ascii_case("accountScopeId") {
                        if let Some(value) = fields.next_value::<Option<String>>()? {
                            input.scope = value;
                        }
                    } else if key.eq_ignore_ascii_case("slots") {
                        input.slots = match fields.next_value::<Option<Vec<Option<i64>>>>()? {
                            Some(slots) if !slots.is_empty() => {
                                let length = slots.len();
                                if storage.len() < length {
                                    storage.resize(length, 0);
                                }
                                for (index, value) in slots.into_iter().enumerate() {
                                    if let Some(value) = value {
                                        storage[index] = value;
                                    }
                                }
                                Some(storage[..length].to_vec())
                            }
                            slots => {
                                storage.clear();
                                slots.map(|_| Vec::new())
                            }
                        };
                    } else {
                        return Err(2001:db8::1rror::custom("unknown activity field"));
                    }
                }
                Ok(input)
            }
        }
        decoder.deserialize_any(Fields)
    }
}
fn plain(status: u16, message: &str) -> Response {
    (
        StatusCode::from_u16(status).unwrap(),
        [
            ("content-type", "text/plain; charset=utf-8"),
            ("x-content-type-options", "nosniff"),
        ],
        format!("{message}\n"),
    )
        .into_response()
}
pub async fn handle(app: &App, req: &mut RequestContext) -> Response {
    // Guest viewing is owned by the trial lease, never member activity records.
    let mut out = if crate::invitations::guest_from_request(app, req)
        .await
        .is_ok()
    {
        response(200, json!({"ok":true}))
    } else {
        member_activity(app, req).await
    };
    no_store(out.headers_mut());
    out
}
async fn member_activity(app: &App, req: &mut RequestContext) -> Response {
    if req.method != Method::POST {
        let mut out = empty(405);
        out.headers_mut()
            .insert("allow", HeaderValue::from_static("POST"));
        return out;
    }
    if !crate::browser_socket::origin_allowed(app, req.header("origin")) {
        return plain(403, "bad_origin");
    }
    let id = match app.auth.identity_from_headers(&req.headers).await {
        Ok(id) => id,
        Err(_) => return plain(401, "authentication_required"),
    };
    if req
        .header("content-type")
        .parse::<mime::Mime>()
        .ok()
        .is_none_or(|mime| mime.essence_str() != "application/json")
    {
        return plain(400, "invalid_activity_request");
    }
    let input = match req
        .bytes(16 * 1024)
        .await
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Input>(&bytes).ok())
    {
        Some(input) if input.slots.as_ref().is_some_and(|slots| slots.len() <= 720) => input,
        _ => return plain(400, "invalid_activity_request"),
    };
    let scope = account_scope(&id.email);
    if input.scope != scope {
        return plain(403, "activity_account_changed");
    }
    let (accepted, discarded) = split_slots(input.slots.as_ref().unwrap(), Utc::now());
    let result = tokio::time::timeout(
        Duration::from_secs(8),
        app.store.reducer(
            "record-member-activity-slots",
            json!({"ticketId":app.cfg.ticket_id,"email":id.email,"slots":accepted}),
        ),
    )
    .await;
    match result {
        Ok(Ok(_)) => response(
            200,
            json!({"accountScopeId":scope,"serverTime":Utc::now().to_rfc3339_opts(chrono::SecondsFormat::AutoSi,true),"serverVersion":SERVER_VERSION,"acknowledgedSlots":accepted,"discardedSlots":discarded}),
        ),
        Ok(Err(error)) if matches!(error.code(), "not_member" | "forbidden") => {
            plain(403, "activity_unavailable")
        }
        _ => plain(503, "activity_unavailable"),
    }
}
fn split_slots(slots: &[i64], now: DateTime<Utc>) -> (Vec<i64>, Vec<i64>) {
    let zone = chrono_tz::Europe::Riga;
    let day = now
        .with_timezone(&zone)
        .date_naive()
        .checked_sub_days(Days::new(29))
        .unwrap();
    let cutoff = zone
        .from_local_datetime(&day.and_hms_opt(0, 0, 0).unwrap())
        .single()
        .unwrap()
        .timestamp()
        / 5;
    let current = now.timestamp() / 5;
    let (mut accepted, mut discarded, mut seen) = (Vec::new(), Vec::new(), HashSet::new());
    for &slot in slots {
        if seen.insert(slot) {
            if slot < cutoff || slot > current {
                discarded.push(slot);
            } else {
                accepted.push(slot);
            }
        }
    }
    (accepted, discarded)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn riga_calendar_retention_across_clock_changes() {
        for (now, cutoff) in [
            ("2026-03-30T12:00:00Z", "2026-02-28T22:00:00Z"),
            ("2026-10-26T12:00:00Z", "2026-09-26T21:00:00Z"),
            ("2026-09-20T00:00:00Z", "2026-08-21T21:00:00Z"),
        ] {
            let now = now.parse::<DateTime<Utc>>().unwrap();
            let cutoff = cutoff.parse::<DateTime<Utc>>().unwrap().timestamp() / 5;
            assert_eq!(
                split_slots(
                    &[
                        cutoff - 1,
                        cutoff,
                        cutoff,
                        now.timestamp() / 5,
                        now.timestamp() / 5 + 1,
                        i64::MIN,
                        i64::MAX
                    ],
                    now
                ),
                (
                    vec![cutoff, now.timestamp() / 5],
                    vec![cutoff - 1, now.timestamp() / 5 + 1, i64::MIN, i64::MAX]
                )
            );
        }
    }
}
