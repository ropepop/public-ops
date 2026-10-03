use crate::{
    app::{
        App, Member, MemberOptions, RequestContext, account_scope, asset_version, empty,
        error_page, no_store, random_id, redirect,
    },
    auth_routes::safe_return_path,
    invitations,
    store::{Snapshot, text},
    templates::script_json,
};
use axum::{
    http::{HeaderValue, Method},
    response::Response,
};
use chrono::{DateTime, Utc};
use serde_json::{Value, json};
use std::sync::Arc;
pub async fn index(app: &Arc<App>, req: &mut RequestContext) -> Response {
    if req.q("enterInvite") == "1" {
        return welcome(app, req);
    }
    let run = format!("ticket.startup.{}", random_id());
    let opened = Utc::now();
    let member = app
        .member(
            req,
            MemberOptions {
                cached_first: true,
                write_session: true,
                ..Default::default()
            },
        )
        .await;
    let member = match member {
        Ok(mut member) => {
            if member.session_id.is_empty() {
                member.session_id = app.session_id(req);
            }
            member
        }
        Err(error) => {
            if !app.uses_spacetime_auth() {
                return error;
            }
            if let Some(out) = invitations::guest_index(app, req).await {
                return out;
            }
            if !invitations::invitation_token(&req.cookie(invitations::INVITATION_COOKIE))
                .is_empty()
            {
                return invitations::landing(app, req).await;
            }
            return welcome(app, req);
        }
    };
    if let Some(runtime) = app.stream.get() {
        let trace = runtime.start_opening(&member.session_id, &run);
        if member.fresh {
            runtime
                .prewarm(&member.session_id, "index_auth_prewarm", Some(&trace))
                .await;
            runtime.retain_page(&member.session_id, opened).await;
        } else {
            let (app, runtime, email, session) = (
                app.clone(),
                runtime.clone(),
                member.identity.email.clone(),
                member.session_id.clone(),
            );
            tokio::spawn(async move {
                match tokio::time::timeout(
                    std::time::Duration::from_millis(1200),
                    app.fresh_snapshot(),
                )
                .await
                {
                    Ok(Ok(snapshot)) if snapshot.member(&email).is_some() => {
                        runtime
                            .prewarm(&session, "index_auth_prewarm", Some(&trace))
                            .await;
                        runtime.retain_page(&session, opened).await;
                    }
                    Ok(Ok(_)) => app.log_runtime(
                        "ticket_remote_relay",
                        "info",
                        "stream_prewarm_rejected_membership",
                        &crate::stream::trace_id("browser", &session),
                        json!({"reason":"index_auth_prewarm"}),
                    ),
                    _ => app.log_error(
                        "ticket_state_prewarm_lookup_failed",
                        &crate::stream::trace_id("browser", &session),
                        "lookup failed",
                        json!({"reason":"index_auth_prewarm"}),
                    ),
                }
            });
        }
    }
    let mut config =
        app.browser_config(&member.identity, &member.session_id, &member.snapshot, true);
    config["registrationComplete"] = json!(req.q("registered") == "1");
    config["experimentalMediaCandidate"] =
        json!(member.snapshot.member(&member.identity.email).is_some());
    let scope = account_scope(&member.identity.email);
    let preference = member.snapshot.0["memberHDRPreferences"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|v| v["accountScopeId"] == scope);
    let boost = member.snapshot.0["memberHDRBoosts"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|v| {
            text(v, "accountScopeId")
                .trim()
                .eq_ignore_ascii_case(&scope)
        })
        .and_then(|v| v["selectedDisplayBoost"].as_u64())
        .filter(|b| (2..=6).contains(b))
        .unwrap_or(4);
    config["experimentalMediaBootstrap"] = json!({"accountScopeId":scope,"enabled":preference.is_some_and(|p|p["enabled"]==true),"preferenceKnown":preference.is_some(),"capability":{"ok":true,"allowed":true,"pipelineVersion":"webgpu-mainthread-edr-v2","visualMode":"browser-hdr-canvas-v2","mimeType":"video/h264","requiresHDR":false,"targetDisplayBoost":4,"allowedDisplayBoosts":[2,3,4,5,6],"selectedDisplayBoost":boost,"allowedEngines":["client_webgpu_v2"],"selectedEngine":"client_webgpu_v2","clientPipeline":"webgpu-mainthread-edr-v2","presentationKind":"sdr_to_edr"}});
    config["startupRunOrigin"] = json!(run);
    app.html("static/index.html.tmpl",json!({"ConfigJSON":script_json(&config),"IsAdmin":member.snapshot.admin(&member.identity.email),"ManifestURL":"/manifest.webmanifest"}))
}
pub fn encode(value: &str) -> String {
    url::form_urlencoded::byte_serialize(value.as_bytes()).collect()
}
pub fn unauthorized(req: &RequestContext) -> Response {
    let mut out = redirect(
        302,
        &format!(
            "/api/v1/auth/start?returnTo={}",
            encode(&safe_return_path(&req.uri.to_string()))
        ),
    );
    no_store(out.headers_mut());
    out
}
fn welcome(app: &App, req: &RequestContext) -> Response {
    if !matches!(req.method, Method::GET | Method::HEAD) {
        let mut out = empty(405);
        out.headers_mut()
            .insert("allow", HeaderValue::from_static("GET, HEAD"));
        return out;
    }
    let mut out=app.html("welcome/index.html.tmpl",json!({"AuthURL":format!("/api/v1/auth/start?returnTo={}",encode(&safe_return_path(&req.uri.to_string()))),"ManifestURL":"/manifest.webmanifest","InvitationEntry":req.q("enterInvite")=="1"}));
    let nonce = out.headers()["content-security-policy"]
        .to_str()
        .unwrap_or_default()
        .split("'nonce-")
        .nth(1)
        .and_then(|v| v.split('\'').next())
        .unwrap_or_default()
        .to_owned();
    crate::app::security(out.headers_mut(), &nonce, &[]);
    out
}
pub async fn admin(app: &App, req: &mut RequestContext) -> Response {
    let member = if app.uses_spacetime_auth() {
        match app.member(req, MemberOptions::default()).await {
            Ok(m) => m,
            Err(_) => return unauthorized(req),
        }
    } else {
        match app.require_admin(req).await {
            Ok(m) => m,
            Err(out) => return out,
        }
    };
    if !member.snapshot.admin(&member.identity.email) {
        return error_page(403, "Admin access is required.");
    }
    render_admin(app, req, &member)
}
pub fn statistics(snapshot: &Snapshot) -> Value {
    let mut members = snapshot.0["members"].clone();
    if let Some(items) = members.as_array_mut() {
        for item in items {
            if text(item, "accountScopeId").trim().is_empty()
                && !text(item, "email").trim().is_empty()
            {
                item["accountScopeId"] = json!(account_scope(text(item, "email")));
            }
        }
    }
    let guest_trials: Vec<_> = snapshot.0["guestTrials"].as_array().into_iter().flatten()
        .map(|trial| json!({"accountScopeId":text(trial,"accountScopeId"),"label":text(trial,"label"),"createdAt":text(trial,"createdAt")}))
        .collect();
    json!({"members":members,"guestTrials":guest_trials,"pageActivityDaily":snapshot.0["pageActivityDaily"],"actionActivityDaily":snapshot.0["actionActivityDaily"],"actionStatisticsStartedAt":text(&snapshot.0,"actionStatisticsStartedAt"),"streamingStatisticsStartedAt":text(&snapshot.0,"streamingStatisticsStartedAt"),"serverTime":text(&snapshot.0,"serverTime"),"timeZone":"Europe/Riga","days":30,"secondsPerTick":5})
}
fn render_admin(app: &App, req: &RequestContext, member: &Member) -> Response {
    let snapshot = &member.snapshot;
    let owner = snapshot.owner(&member.identity.email);
    let raw = req.q("tab").trim().to_lowercase();
    let (tab, title) = match raw.as_str() {
        "tickets" => ("tickets", "Tickets"),
        "members" => ("members", "Members"),
        "statistics" => ("statistics", "Statistics"),
        "settings" => ("settings", "Settings"),
        "account" if owner => ("account", "ViVi account"),
        _ => ("overview", "Overview"),
    };
    let mut data = json!({"Email":member.identity.email,"IsOwner":owner,"Tab":tab,"PageTitle":title,"IsStatistics":tab=="statistics"});
    if tab == "overview" {
        data["PageOpenedAt"] = json!(
            Utc::now()
                .with_timezone(&chrono_tz::Europe::Riga)
                .format("%H:%M %Z")
                .to_string()
        );
    }
    if tab == "statistics" {
        data["StatisticsJSON"] = json!(script_json(&statistics(snapshot)));
        return app.html("static/admin.html.tmpl", data);
    }
    let owners = owner_count(snapshot);
    let mut members: Vec<_> = snapshot.0["members"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|m| m["active"] == true)
        .map(|m| {
            let mut item = template_fields(m);
            item["CanRemove"] =
                json!((owner || m["role"] == "member") && !(m["role"] == "owner" && owners <= 1));
            item
        })
        .collect();
    if tab == "members" {
        members.sort_by_key(|v| std::cmp::Reverse(date(text(v, "UpdatedAt"))));
    }
    data["Members"] = json!(members);
    if tab == "members" {
        return app.html("static/admin.html.tmpl", data);
    }
    let backend = app.active_backend();
    if matches!(tab, "tickets" | "settings" | "account") {
        data["AdminConfigJSON"] = json!(script_json(
            &json!({"ticketId":app.cfg.ticket_id,"backendId":backend.id,"isOwner":owner})
        ));
    }
    if tab == "tickets" {
        for (k, v) in crate::schedule::page_data(app, snapshot)
            .as_object()
            .unwrap()
        {
            data[k] = v.clone();
        }
    }
    if matches!(tab, "overview" | "settings") {
        let health = app.phone_health();
        data["Phone"] = template_fields(&serde_json::to_value(&health).unwrap());
        data["ActiveBackend"] = json!(backend.id);
        data["ViewerCount"] = json!(
            snapshot.0["viewers"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|v| v["connected"] == true)
                .count()
        );
        if tab == "settings" {
            data["Backends"] = json!(
                app.cfg
                    .phone
                    .backends
                    .iter()
                    .map(|b| template_fields(&serde_json::to_value(b).unwrap()))
                    .collect::<Vec<_>>()
            );
            let raw = redact_statistics(snapshot.clone());
            data["RawState"] = json!(script_json(&json!({"state":raw.0,"phone":health})));
        }
    }
    app.html("static/admin.html.tmpl", data)
}
pub fn owner_count(snapshot: &Snapshot) -> usize {
    snapshot.0["members"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|m| m["active"] == true && m["role"] == "owner")
        .count()
}
pub fn date(value: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(value)
        .ok()
        .map(|v| v.with_timezone(&Utc))
}
pub fn template_fields(value: &Value) -> Value {
    let mut out = json!({});
    if let Some(items) = value.as_object() {
        for (k, v) in items {
            let key = match k.as_str() {
                "id" => "ID".into(),
                "baseUrl" => "BaseURL".into(),
                _ => {
                    let mut chars = k.chars();
                    chars
                        .next()
                        .map(|c| c.to_uppercase().collect::<String>() + chars.as_str())
                        .unwrap_or_default()
                }
            };
            out[key] = v.clone();
        }
    }
    out
}
pub fn redact_statistics(mut snapshot: Snapshot) -> Snapshot {
    for key in [
        "streamingStatisticsStartedAt",
        "pageActivityDaily",
        "actionActivityDaily",
        "actionStatisticsStartedAt",
        "guestTrials",
    ] {
        snapshot.0.as_object_mut().unwrap().remove(key);
    }
    if let Some(items) = snapshot.0["members"].as_array_mut() {
        for item in items {
            item.as_object_mut().unwrap().remove("accountScopeId");
        }
    }
    snapshot
}
pub fn diagnostic(app: &App, script: bool) -> Response {
    if script {
        let mut out = axum::response::IntoResponse::into_response((
            [("content-type", "text/javascript; charset=utf-8")],
            crate::templates::asset("diagnostic/hdr-diagnostic.js").unwrap_or_default(),
        ));
        no_store(out.headers_mut());
        return out;
    }
    let mut out = app.html(
        "diagnostic/hdr-diagnostic.html.tmpl",
        json!({"AssetVersion":asset_version()}),
    );
    let csp = out.headers()["content-security-policy"]
        .to_str()
        .unwrap()
        .replacen(
            "img-src 'self' data: blob:",
            "img-src 'self' data: blob: https://ccameron-chromium.github.io",
            1,
        );
    out.headers_mut().insert(
        "content-security-policy",
        HeaderValue::from_str(&csp).unwrap(),
    );
    out
}
