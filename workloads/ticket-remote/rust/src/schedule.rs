use crate::{
    app::{App, Member, RequestContext, api_error, empty, response},
    pages::{date, template_fields},
    store::{Snapshot, text},
};
use axum::{http::Method, response::Response};
use chrono::{DateTime, Local, TimeZone, Utc};
use serde_json::{Value, json};
use std::time::Duration;
const PURPOSE: &str = "ticket_action_v3_redetect_latest";
pub async fn cancel(app: &App, req: &mut RequestContext, member: &Member) -> Response {
    if req.method != Method::POST {
        return empty(405);
    }
    let input = match crate::admin::input(
        req,
        4096,
        Some(&["action", "date", "time", "scheduleId", "backendId"]),
    )
    .await
    {
        Ok(v) => v,
        Err(e) => return api_error(400, "bad_request", &format!("read schedule request: {e}")),
    };
    if !text(&input, "action").trim().eq_ignore_ascii_case("cancel") {
        return crate::http::retired();
    }
    let id = text(&input, "scheduleId").trim();
    if id.is_empty() || id.len() > 120 {
        return api_error(400, "bad_schedule_id", "A valid schedule ID is required.");
    }
    let mut backend = text(&input, "backendId").trim().to_owned();
    let mut ticket = app.cfg.ticket_id.clone();
    if let Some(item) = member.snapshot.0["latestTicketReselectSchedules"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|v| text(v, "id").trim() == id)
    {
        if text(item, "purpose").trim() != PURPOSE {
            return api_error(
                409,
                "cancel_failed",
                "Only a manual scheduled redetection can be cancelled.",
            );
        }
        if !text(item, "backendId").trim().is_empty() {
            backend = text(item, "backendId").trim().into();
        }
        if !text(item, "ticketId").trim().is_empty() {
            ticket = text(item, "ticketId").trim().into();
        }
    }
    if backend.is_empty() {
        backend = app.active_backend().id.trim().into();
    }
    if backend.is_empty() {
        return api_error(
            503,
            "phone_backend_unavailable",
            "The schedule has no phone backend.",
        );
    }
    let result = tokio::time::timeout(
        Duration::from_secs(2),
        app.store.reducer(
            "cancel-latest-ticket-reselect",
            json!({"scheduleId":id,"ticketId":ticket,"backendId":backend,"nowArg":Utc::now()}),
        ),
    )
    .await;
    if !matches!(result, Ok(Ok(_))) {
        app.log_error(
            "latest_ticket_reselect_cancel_failed",
            id,
            "cancel failed",
            json!({"backendId":backend}),
        );
        return api_error(
            409,
            "cancel_failed",
            "The latest-ticket schedule could not be cancelled.",
        );
    }
    app.audit(
        &member.identity.email,
        "latest_ticket_reselect_cancelled",
        json!({"scheduleId":id,"backendId":backend}),
    );
    if let Some(out) = crate::admin::form_redirect(req) {
        return out;
    }
    response(
        200,
        json!({"ok":true,"scheduleId":id,"backendId":backend,"status":"canceled"}),
    )
}
pub fn page_data(app: &App, snapshot: &Snapshot) -> Value {
    let raw = app.cfg.phone.time_zone.trim();
    let zone = if raw == "Local" || raw.parse::<chrono_tz::Tz>().is_ok() {
        raw
    } else {
        "Europe/Riga"
    };
    let now = Utc::now();
    let format = |value: DateTime<Utc>, pattern: &str| {
        if zone == "Local" {
            value.with_timezone(&Local).format(pattern).to_string()
        } else {
            value
                .with_timezone(&zone.parse::<chrono_tz::Tz>().unwrap())
                .format(pattern)
                .to_string()
        }
    };
    let default = Utc
        .timestamp_opt(((now.timestamp() + 900) / 300) * 300, 0)
        .unwrap();
    let backend = app.active_backend().id;
    let items: Vec<_> = snapshot.0["latestTicketReselectSchedules"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|v| {
            text(v, "purpose").trim() == PURPOSE
                && (backend.trim().is_empty() || text(v, "backendId").trim() == backend.trim())
        })
        .collect();
    let pending = items
        .iter()
        .filter(|v| {
            text(v, "status").trim().eq_ignore_ascii_case("pending")
                && date(text(v, "scheduledAt").trim()).is_some_and(|at| at > now)
        })
        .min_by_key(|v| date(text(v, "scheduledAt").trim()));
    let latest = items.iter().max_by(|a, b| {
        sort_time(a)
            .cmp(&sort_time(b))
            .then_with(|| text(a, "id").trim().cmp(text(b, "id").trim()))
    });
    let selected = pending.or(latest);
    let view = selected.map(|v| {
        let mut view = template_fields(v);
        view["BackendID"] = json!(text(v, "backendId"));
        view["CommandID"] = json!(text(v, "commandId"));
        view["ScheduledAt"] = json!(
            date(text(v, "scheduledAt").trim())
                .map(|t| t.to_rfc3339_opts(chrono::SecondsFormat::Secs, true))
                .unwrap_or_else(|| text(v, "scheduledAt").trim().into())
        );
        view["PhoneLocalTime"] = json!(text(v, "phoneLocalTime").trim().replacen('T', " ", 1));
        view["Cancelable"] = json!(pending.is_some());
        view
    });
    json!({"PhoneTimeZone":zone,"PhoneLocalNow":format(now,"%a, %-d %b %Y %H:%M:%S %Z"),"PhoneLocalDate":format(now,"%Y-%m-%d"),"PhoneLocalMaxDate":format(now+chrono::Duration::days(90),"%Y-%m-%d"),"ScheduleDefaultDate":format(default,"%Y-%m-%d"),"ScheduleDefaultTime":format(default,"%H:%M"),"LatestTicketSchedule":view,"CanScheduleLatestTicketReselect":!selected.is_some_and(|v|matches!(text(v,"status").trim().to_lowercase().as_str(),"queued"|"running"))})
}
fn sort_time(value: &Value) -> Option<DateTime<Utc>> {
    [
        "updatedAt",
        "completedAt",
        "triggeredAt",
        "createdAt",
        "scheduledAt",
    ]
    .into_iter()
    .find_map(|k| date(text(value, k).trim()))
}
