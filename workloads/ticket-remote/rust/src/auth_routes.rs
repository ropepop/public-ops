use crate::{
    app::{
        App, MemberOptions, RequestContext, account_scope, api_error, empty, error_page, random_id,
        redirect, response,
    },
    auth::Identity,
    invitations,
    store::{Snapshot, text},
};
use axum::{http::Method, response::Response};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::{SecondsFormat, Utc};
use futures_util::StreamExt;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, sync::LazyLock};

const INVITATION_COOKIE: &str = "ticket_remote_invitation";
const TRIAL_COOKIE: &str = "ticket_remote_trial";
const INVITATION_FAILURE: &str = "This invitation cannot grant access. Sign in with an existing account or ask an administrator.";
static TOKEN_CLIENT: LazyLock<reqwest::Client> = LazyLock::new(reqwest::Client::new);

pub async fn handle(app: &App, req: &mut RequestContext, path: &str) -> Option<Response> {
    Some(match path {
        "/api/v1/auth/start" => start(app, req).await,
        "/api/v1/auth/config" => config(app, req),
        "/api/v1/auth/session" => session(app, req).await,
        "/api/v1/auth/logout" => logout(app, req),
        "/auth/callback" => callback(app, req).await,
        _ => return None,
    })
}

async fn start(app: &App, req: &mut RequestContext) -> Response {
    if req.method != Method::GET {
        return empty(405);
    }
    if !app.uses_spacetime_auth() {
        return error_page(400, "SpacetimeAuth login is not enabled.");
    }
    if app.cfg.access.oidc_client_id.trim().is_empty() {
        return error_page(503, "SpacetimeAuth client is not configured.");
    }
    let invite = req.q("invite") == "1";
    if invite {
        let token = req.cookie(INVITATION_COOKIE);
        if !token.is_empty()
            && let Err(response) = invitations::allow_invitation_code(app, req, &token).await
        {
            return response;
        }
    }
    let verifier = format!("{}{}", random_id(), random_id());
    let state = random_id();
    let return_to = safe_return_path(req.q("returnTo"));
    for (name, value, age) in [
        ("verifier", verifier.as_str(), 600),
        ("state", state.as_str(), 600),
        ("return_to", return_to.as_str(), 600),
        ("invite_hash", "", -1),
    ] {
        app.set_cookie(req, &flow_cookie(name), value, age);
    }
    if invite {
        let token = req.cookie(INVITATION_COOKIE);
        if let Ok(guest) = app
            .auth
            .validate_guest_session(&req.cookie(TRIAL_COOKIE), Utc::now())
        {
            invitations::close_trial_clients(app, &guest.invitation_id).await;
        }
        if let Ok(invitation) = invitations::invitation_from_request(app, req).await
            && text(&invitation, "revokedAt").is_empty()
            && text(&invitation, "redeemedAt").is_empty()
        {
            invitations::remember_invitation_code(app, req, &token).await;
            app.set_cookie(
                req,
                &flow_cookie("invite_hash"),
                &invitations::invitation_fingerprint(&token),
                600,
            );
        }
    }
    let Ok(mut next) = url::Url::parse(&format!(
        "{}/auth",
        app.cfg.access.oidc_issuer.trim_end_matches('/')
    )) else {
        return error_page(503, "SpacetimeAuth issuer is invalid.");
    };
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
    let query = BTreeMap::from([
        ("response_type", "code"),
        ("client_id", app.cfg.access.oidc_client_id.as_str()),
        ("redirect_uri", app.cfg.access.oidc_redirect.as_str()),
        ("scope", app.cfg.access.oidc_scope.trim()),
        ("state", state.as_str()),
        ("code_challenge", challenge.as_str()),
        ("code_challenge_method", "S256"),
    ]);
    next.set_query(Some(&form(&query)));
    redirect(302, next.as_str())
}

async fn callback(app: &App, req: &mut RequestContext) -> Response {
    if req.method != Method::GET {
        return empty(405);
    }
    let auth_error = req.q("error").trim();
    if !auth_error.is_empty() {
        return error_page(
            401,
            if req.q("error_description").trim().is_empty() {
                auth_error
            } else {
                req.q("error_description").trim()
            },
        );
    }
    let code = req.q("code").trim().to_owned();
    let received = req.q("state").trim().to_owned();
    let verifier = req.cookie(&flow_cookie("verifier"));
    let expected = req.cookie(&flow_cookie("state"));
    let mut return_to = safe_return_path(&req.cookie(&flow_cookie("return_to")));
    let invite_hash = req.cookie(&flow_cookie("invite_hash"));
    if !invite_hash.is_empty()
        && !code.is_empty()
        && !verifier.is_empty()
        && !expected.is_empty()
        && received == expected
        && let Err(response) = invitations::allow_invitation_code(app, req, &invite_hash).await
    {
        return response;
    }
    for name in ["verifier", "state", "return_to", "invite_hash"] {
        app.set_cookie(req, &flow_cookie(name), "", -1);
    }
    if code.is_empty() || verifier.is_empty() || expected.is_empty() || received != expected {
        return error_page(
            401,
            "Login callback did not match this browser. Start sign-in again.",
        );
    }
    let id_token = match exchange_code(app, &code, &verifier).await {
        Ok(token) => token,
        Err(error) => return error_page(401, &error),
    };
    let id = match app.auth.validate_oidc_jwt(&id_token).await {
        Ok(id) => id,
        Err(error) => return error_page(401, &error),
    };
    if !invite_hash.is_empty() {
        if invitations::redeem_invitation_hash(app, &invite_hash, &id)
            .await
            .is_err()
        {
            return error_page(403, INVITATION_FAILURE);
        }
        invitations::remember_invitation_code(app, req, &invite_hash).await;
    }
    let snapshot = match app.fresh_snapshot().await {
        Ok(snapshot) => snapshot,
        Err(_) => return error_page(503, "Ticket state is unavailable."),
    };
    if snapshot.member(&id.email).is_none() {
        return error_page(403, &not_member(&id.email));
    }
    let token = match app
        .auth
        .issue_server_session(&id, app.cfg.cookie_ttl, Utc::now())
    {
        Ok((token, _)) => token,
        Err(_) => return error_page(500, "Ticket session could not be created."),
    };
    app.set_auth_cookie(req, &token, app.cookie_max_age());
    if !invite_hash.is_empty() {
        app.set_cookie(req, TRIAL_COOKIE, "", -1);
        app.set_cookie(req, INVITATION_COOKIE, "", -1);
        return_to = "/?registered=1".into();
    }
    redirect(302, &return_to)
}

async fn exchange_code(app: &App, code: &str, verifier: &str) -> Result<String, String> {
    let response = TOKEN_CLIENT
        .post(format!(
            "{}/token",
            app.cfg.access.oidc_issuer.trim_end_matches('/')
        ))
        .form(&[
            ("grant_type", "authorization_code"),
            ("client_id", app.cfg.access.oidc_client_id.as_str()),
            ("code", code),
            ("redirect_uri", app.cfg.access.oidc_redirect.as_str()),
            ("code_verifier", verifier),
        ])
        .send()
        .await
        .map_err(|e| format!("SpacetimeAuth token exchange failed: {e}"))?;
    let status = response.status();
    let mut stream = response.bytes_stream();
    let mut bytes = Vec::new();
    let payload = loop {
        let error = match decode_strings(&bytes, &["id_token", "error", "error_description"], false)
        {
            Ok(payload) => break payload,
            Err(error) if error.is_eof() => error,
            Err(error) => return Err(format!("SpacetimeAuth token response was invalid: {error}")),
        };
        if bytes.len() == 64 * 1024 {
            return Err(format!("SpacetimeAuth token response was invalid: {error}"));
        }
        let Some(chunk) = stream.next().await else {
            return Err(format!("SpacetimeAuth token response was invalid: {error}"));
        };
        let chunk = chunk.map_err(|e| format!("SpacetimeAuth token response was invalid: {e}"))?;
        bytes.extend_from_slice(&chunk[..chunk.len().min(64 * 1024 - bytes.len())]);
    };
    let id_token = payload
        .get("id_token")
        .map(String::as_str)
        .unwrap_or_default()
        .trim();
    if !status.is_success() || id_token.is_empty() {
        for field in ["error_description", "error"] {
            if let Some(message) = payload.get(field).filter(|s| !s.is_empty()) {
                return Err(message.clone());
            }
        }
        return Err(format!(
            "SpacetimeAuth token exchange failed with HTTP {}",
            status.as_u16()
        ));
    }
    Ok(id_token.into())
}

// The existing Go scalar-string structs accept case-folded fields and nulls,
// retain input order, and reject a wrong scalar even if a later duplicate is valid.
fn decode_strings(
    raw: &[u8],
    names: &[&str],
    strict: bool,
) -> Result<BTreeMap<String, String>, serde_json::Error> {
    struct Fields<'a>(&'a [&'a str]);
    impl<'de> serde::de::Visitor<'de> for Fields<'_> {
        type Value = BTreeMap<String, String>;
        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("auth object")
        }
        fn visit_unit<E: serde::de::Error>(self) -> Result<Self::Value, E> {
            Ok(BTreeMap::new())
        }
        fn visit_map<M: serde::de::MapAccess<'de>>(
            self,
            mut map: M,
        ) -> Result<Self::Value, M::Error> {
            let mut result = BTreeMap::new();
            while let Some((key, value)) = map.next_entry::<String, Value>()? {
                let key = key.to_lowercase();
                if value.is_null() || !self.0.contains(&key.as_str()) {
                    continue;
                }
                let Some(value) = value.as_str() else {
                    return Err(serde::de::Error::custom(format!(
                        "invalid auth field {key}"
                    )));
                };
                result.insert(key, value.to_owned());
            }
            Ok(result)
        }
    }
    let text = String::from_utf8_lossy(raw);
    let mut decoder = serde_json::Deserializer::from_str(&text);
    let value = serde::de::Deserializer::deserialize_any(&mut decoder, Fields(names))?;
    if strict {
        decoder.end()?;
    }
    Ok(value)
}

fn config(app: &App, req: &RequestContext) -> Response {
    if req.method != Method::GET {
        return empty(405);
    }
    let browser = app.browser_config(&Identity::default(), "", &Snapshot(json!({})), false);
    response(
        200,
        json!({"ok":true,"auth":browser["auth"],"spacetime":browser["spacetime"]}),
    )
}
async fn session(app: &App, req: &mut RequestContext) -> Response {
    if req.method == Method::GET {
        let member = match app.member(req, MemberOptions::default()).await {
            Ok(member) => member,
            Err(_) => {
                return invitations::handle_guest_auth_session(app, req)
                    .await
                    .unwrap_or_else(|| {
                        api_error(401, "auth_required", "SpacetimeAuth login is required.")
                    });
            }
        };
        let session_id = if member.session_id.is_empty() {
            app.session_id(req)
        } else {
            member.session_id
        };
        app.set_cookie(req, "ticket_remote_direct_spacetime", "", -1);
        return response(
            200,
            json!({"ok":true,"authenticated":true,"email":member.identity.email,"accountScopeId":account_scope(&member.identity.email),"sessionId":session_id,
            "state":member.snapshot.public(&member.identity.email),"spacetime":app.direct_session(&member.identity.email).await}),
        );
    }
    if req.method != Method::POST {
        return empty(405);
    }
    let bytes = match req.bytes(32 * 1024).await {
        Ok(bytes) => bytes,
        Err(_) => return api_error(400, "bad_request", "Auth payload was too large."),
    };
    let payload = match decode_strings(&bytes, &["idtoken"], true) {
        Ok(payload) => payload,
        Err(_) => return api_error(400, "bad_request", "Auth payload was invalid."),
    };
    let token = payload
        .get("idtoken")
        .map(String::as_str)
        .unwrap_or_default()
        .trim();
    let id = match app.auth.validate_oidc_jwt(token).await {
        Ok(id) => id,
        Err(error) => return api_error(401, "auth_invalid", &error),
    };
    let invitation = invitations::invitation_token(&req.cookie(INVITATION_COOKIE));
    if !invitation.is_empty() {
        if let Err(response) = invitations::allow_invitation_code(app, req, &invitation).await {
            return response;
        }
        if invitations::redeem_invitation_hash(
            app,
            &invitations::invitation_fingerprint(&invitation),
            &id,
        )
        .await
        .is_err()
        {
            return api_error(403, "invitation_unavailable", INVITATION_FAILURE);
        }
        invitations::remember_invitation_code(app, req, &invitation).await;
    }
    let snapshot = match app.fresh_snapshot().await {
        Ok(snapshot) => snapshot,
        Err(_) => return api_error(503, "state_unavailable", "Ticket state is unavailable."),
    };
    if snapshot.member(&id.email).is_none() {
        return api_error(403, "not_member", &not_member(&id.email));
    }
    let (token, expires) = match app
        .auth
        .issue_server_session(&id, app.cfg.cookie_ttl, Utc::now())
    {
        Ok(value) => value,
        Err(_) => {
            return api_error(
                500,
                "session_failed",
                "Ticket session could not be created.",
            );
        }
    };
    app.set_auth_cookie(req, &token, app.cookie_max_age());
    if !invitation.is_empty() {
        app.set_cookie(req, TRIAL_COOKIE, "", -1);
        app.set_cookie(req, INVITATION_COOKIE, "", -1);
    }
    let session_id = app.session_id(req);
    response(
        200,
        json!({"ok":true,"authenticated":true,"email":id.email,"sessionId":session_id,"state":snapshot.public(&id.email),
        "session":{"expires":true,"expiresAt":expires.to_rfc3339_opts(SecondsFormat::Secs,true)},"spacetime":app.direct_session(&id.email).await}),
    )
}
fn logout(app: &App, req: &mut RequestContext) -> Response {
    if req.method != Method::POST {
        return empty(405);
    }
    app.set_auth_cookie(req, "", -1);
    for name in [
        TRIAL_COOKIE,
        INVITATION_COOKIE,
        "ticket_remote_direct_spacetime",
    ] {
        app.set_cookie(req, name, "", -1);
    }
    response(200, json!({"ok":true}))
}
fn flow_cookie(suffix: &str) -> String {
    format!("ticket_remote_auth_{}", suffix.trim())
}
fn not_member(email: &str) -> String {
    format!(
        "No ticket has been assigned to your account ({email}). Ask the ticket owner or an administrator to give you access."
    )
}
fn form(values: &BTreeMap<&str, &str>) -> String {
    values
        .iter()
        .map(|(key, value)| {
            format!(
                "{}={}",
                query_escape(key.as_bytes()),
                query_escape(value.as_bytes())
            )
        })
        .collect::<Vec<_>>()
        .join("&")
}

pub fn safe_return_path(value: &str) -> String {
    // These are relative Go net/url references, not WHATWG URLs. Joining a base
    // URL would silently normalize dot segments, backslashes and encoded paths.
    let value = value.trim();
    if value.is_empty() || value.starts_with("//") || value.bytes().any(|b| b < 32 || b == 127) {
        return "/".into();
    }
    let (reference, fragment) = value
        .split_once('#')
        .map_or((value, None), |(a, b)| (a, Some(b)));
    let (path, query) = reference
        .split_once('?')
        .map_or((reference, None), |(a, b)| (a, Some(b)));
    if path.split('/').next().unwrap_or_default().contains(':') {
        return "/".into();
    }
    let Some(decoded) = unescape(path, false) else {
        return "/".into();
    };
    if decoded == b"/auth/callback" {
        return "/".into();
    }
    let mut result = if path.is_empty() {
        "/".into()
    } else {
        escaped_reference(path, &decoded, false)
    };
    let mut values: BTreeMap<Vec<u8>, Vec<Vec<u8>>> = BTreeMap::new();
    for item in query
        .unwrap_or_default()
        .split('&')
        .filter(|s| !s.is_empty() && !s.contains(';'))
    {
        let (key, value) = item.split_once('=').unwrap_or((item, ""));
        if let (Some(key), Some(value)) = (unescape(key, true), unescape(value, true))
            && key != b"invite"
        {
            values.entry(key).or_default().push(value);
        }
    }
    let encoded = values
        .iter()
        .flat_map(|(key, values)| {
            values
                .iter()
                .map(move |value| format!("{}={}", query_escape(key), query_escape(value)))
        })
        .collect::<Vec<_>>()
        .join("&");
    if !encoded.is_empty() || query == Some("") {
        result.push('?');
        result.push_str(&encoded);
    }
    if let Some(fragment) = fragment {
        let Some(decoded) = unescape(fragment, false) else {
            return "/".into();
        };
        if !decoded.is_empty() {
            result.push('#');
            result.push_str(&escaped_reference(fragment, &decoded, true));
        }
    }
    result
}
fn unescape(value: &str, plus: bool) -> Option<Vec<u8>> {
    let mut bytes = value.bytes();
    let mut result = Vec::with_capacity(value.len());
    while let Some(byte) = bytes.next() {
        result.push(match byte {
            b'%' => {
                let high = (bytes.next()? as char).to_digit(16)?;
                let low = (bytes.next()? as char).to_digit(16)?;
                (high * 16 + low) as u8
            }
            b'+' if plus => b' ',
            other => other,
        });
    }
    Some(result)
}
fn query_escape(value: &[u8]) -> String {
    let mut result = String::new();
    for &byte in value {
        if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) {
            result.push(byte as char);
        } else if byte == b' ' {
            result.push('+');
        } else {
            result.push_str(&format!("%{byte:02X}"));
        }
    }
    result
}
fn escaped_reference(raw: &str, decoded: &[u8], fragment: bool) -> String {
    if raw.bytes().all(|b| {
        b.is_ascii_alphanumeric()
            || b"-_.~!$&'()*+,;=:@[]%/".contains(&b)
            || (fragment && b == b'?')
    }) {
        return raw.into();
    }
    let mut result = String::new();
    for &byte in decoded {
        if byte.is_ascii_alphanumeric()
            || b"-_.~$&+,/:;=@".contains(&byte)
            || (fragment && b"?!()*".contains(&byte))
        {
            result.push(byte as char);
        } else {
            result.push_str(&format!("%{byte:02X}"));
        }
    }
    result
}
