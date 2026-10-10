//! Fixed-peer session handoff. Each service keeps its own keys and native sessions.
use crate::{
    Result,
    auth::{Auth, decode_base64_url, hmac_sha256, verify_hmac_sha256},
    login::{JwksVerifier, bounded_body},
    signing::{SigningKey, random_bytes},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::{DateTime, Utc};
use reqwest::Url;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

pub const FLOW_TTL_SECONDS: i64 = 300;
pub const CODE_TTL_SECONDS: i64 = 60;
const PENDING_LIMIT: usize = 4096;
pub const LOGIN_PURPOSE: &str = "session_sso";
pub const LOGOUT_PURPOSE: &str = "session_logout";

pub struct SsoConfig {
    pub origin: String,
    pub issuer: String,
    pub client_id: String,
    pub peer_origin: String,
    pub peer_issuer: String,
    pub peer_client_id: String,
    pub peer_jwks_url: String,
}
pub struct Sso {
    config: SsoConfig,
    key: Arc<SigningKey>,
    secret: Vec<u8>,
    client: reqwest::Client,
    keys: JwksVerifier,
    codes: Mutex<HashMap<String, Code>>,
    flows: Mutex<HashMap<String, Pending>>,
}
#[derive(Default, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct AuthorizeRequest {
    pub response_type: String,
    pub client_id: String,
    pub redirect_uri: String,
    pub code_challenge_method: String,
    pub code_challenge: String,
    pub state: String,
    pub nonce: String,
    pub prompt: String,
}
#[derive(Default, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct TokenRequest {
    pub grant_type: String,
    pub client_id: String,
    pub redirect_uri: String,
    pub code: String,
    pub code_verifier: String,
    pub purpose: String,
}
#[derive(Serialize, Deserialize)]
pub struct TokenResponse {
    pub assertion: String,
}
pub struct SsoStart {
    pub cookie: String,
    pub authorize_url: String,
}
pub struct SsoIdentity {
    pub auth: Auth,
    pub expires_at: i64,
    pub return_path: String,
}
pub struct SsoReturn {
    pub return_path: String,
}
pub struct LogoutConfirmation {
    pub cookie: String,
    pub csrf: String,
}

pub fn logout_html(
    transit_script: &str,
    transit_style: &str,
    complete_url: &str,
    csrf: Option<&str>,
    destination: Option<&str>,
) -> Result<(String, String)> {
    let nonce = URL_SAFE_NO_PAD.encode(random_bytes::<16>()?);
    let csrf = crate::signing::go_json(&serde_json::json!(csrf))?;
    let destination = crate::signing::go_json(&serde_json::json!(destination))?;
    let endpoint = crate::signing::go_json(&serde_json::json!(complete_url))?;
    let script = format!(
        r#"
const csrf={csrf},destination={destination};
const clear=()=>window.TransitUI.clearSessionTokens();
const message=document.querySelector("p");
if(destination){{clear();location.replace(destination);}}
else{{fetch({endpoint},{{method:"POST",credentials:"same-origin",headers:{{"Content-Type":"application/json"}},body:JSON.stringify({{csrf}})}})
.then(async response=>{{const result=await response.json();if(!response.ok){{const failure=new Error("Sign-out failed");failure.status=response.status;throw failure;}}clear();location.replace(result.redirect);}})
.catch(failure=>{{const english=document.documentElement.lang==="en";message.textContent=failure.status===409?(english?"This sign-out expired or this site uses a different account. Return to the site to continue.":"Izrakstīšanās pieprasījums beidzās vai šeit ir pieslēgts cits konts. Atgriezieties vietnē, lai turpinātu."):(english?"Sign-out could not finish. Return to the site and try again.":"Izrakstīšanos neizdevās pabeigt. Atgriezieties vietnē un mēģiniet vēlreiz.");}});}}
"#
    );
    let escape = |value: &str| {
        value
            .replace('&', "&amp;")
            .replace('"', "&quot;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
    };
    let body = format!(
        r#"<!doctype html><html lang="lv"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><meta name="darkreader-lock"><meta name="color-scheme" content="light dark"><title>Kontrole · Vilciens</title><script data-cfasync="false" src="{}"></script><link rel="stylesheet" href="{}"></head><body><main><p>Izrakstīšanās…</p><a href="/">Atgriezties / Return</a></main><script data-cfasync="false" nonce="{nonce}">{script}</script></body></html>"#,
        escape(transit_script),
        escape(transit_style)
    );
    let csp = format!(
        "default-src 'self'; base-uri 'none'; object-src 'none'; frame-ancestors 'none'; form-action 'self'; script-src 'self' 'nonce-{nonce}'; style-src 'self'; connect-src 'self'"
    );
    Ok((body, csp))
}
struct Code {
    auth: Auth,
    source_expires_at: i64,
    expires_at: i64,
    nonce: String,
    challenge: String,
    purpose: String,
}
struct Pending {
    expires_at: i64,
    purpose: String,
}
#[derive(Serialize, Deserialize)]
struct Flow {
    state: String,
    nonce: String,
    verifier: String,
    return_path: String,
    purpose: String,
    issued_at: i64,
    expires_at: i64,
    user_id: Option<i64>,
}
#[derive(Serialize, Deserialize)]
struct Assertion {
    iss: String,
    sub: String,
    aud: String,
    purpose: String,
    nonce: String,
    iat: i64,
    exp: i64,
    session_exp: i64,
    telegram_user_id: i64,
    auth: Auth,
}

impl Sso {
    pub fn new(config: SsoConfig, key: Arc<SigningKey>, secret: Vec<u8>) -> Result<Self> {
        let local = origin(&config.origin)?;
        let peer = origin(&config.peer_origin)?;
        if local == peer
            || config.client_id.is_empty()
            || config.peer_client_id.is_empty()
            || config.client_id == config.peer_client_id
            || secret.len() < 16
        {
            return Err("invalid SSO configuration".into());
        }
        for url in [&config.issuer, &config.peer_issuer, &config.peer_jwks_url] {
            endpoint(url)?;
        }
        if !same_origin(&Url::parse(&config.peer_jwks_url)?, &peer) {
            return Err("SSO JWKS must belong to the configured peer".into());
        }
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(10))
            .redirect(reqwest::redirect::Policy::none())
            .user_agent("Kontrole-SSO/1.0")
            .build()?;
        let keys = JwksVerifier::new(config.peer_jwks_url.clone(), client.clone());
        Ok(Self {
            config,
            key,
            secret,
            client,
            keys,
            codes: Mutex::new(HashMap::new()),
            flows: Mutex::new(HashMap::new()),
        })
    }

    pub fn start(&self, return_path: &str, now: DateTime<Utc>) -> Result<SsoStart> {
        validate_return_path(return_path)?;
        let flow = Flow {
            state: random_token()?,
            nonce: random_token()?,
            verifier: random_token()?,
            return_path: return_path.into(),
            purpose: LOGIN_PURPOSE.into(),
            issued_at: now.timestamp(),
            expires_at: now.timestamp() + FLOW_TTL_SECONDS,
            user_id: None,
        };
        let cookie = self.store_flow(&flow, now)?;
        let mut url = self.peer_url("/auth/sso/authorize")?;
        url.query_pairs_mut().extend_pairs([
            ("response_type", "code"),
            ("client_id", &self.config.client_id),
            (
                "redirect_uri",
                self.local_url("/auth/sso/callback")?.as_str(),
            ),
            ("code_challenge_method", "S256"),
            ("code_challenge", &challenge(&flow.verifier)),
            ("state", &flow.state),
            ("nonce", &flow.nonce),
            ("prompt", "none"),
        ]);
        Ok(SsoStart {
            cookie,
            authorize_url: url.into(),
        })
    }

    pub fn validate_authorize(&self, request: &AuthorizeRequest) -> Result<()> {
        if request.response_type != "code"
            || request.client_id != self.config.peer_client_id
            || request.redirect_uri != self.peer_url("/auth/sso/callback")?.as_str()
            || request.code_challenge_method != "S256"
            || !opaque(&request.code_challenge)
            || !opaque(&request.state)
            || !opaque(&request.nonce)
            || request.prompt != "none"
        {
            return Err("invalid SSO authorization request".into());
        }
        Ok(())
    }

    pub fn authorize(
        &self,
        request: &AuthorizeRequest,
        auth: &Auth,
        source_expires_at: i64,
        now: DateTime<Utc>,
    ) -> Result<String> {
        self.validate_authorize(request)?;
        let code = self.issue_code(
            auth,
            source_expires_at,
            &request.nonce,
            &request.code_challenge,
            LOGIN_PURPOSE,
            now,
        )?;
        let mut url = self.peer_url("/auth/sso/callback")?;
        url.query_pairs_mut()
            .extend_pairs([("state", &request.state), ("code", &code)]);
        Ok(url.into())
    }

    pub fn authorize_error_url(&self, request: &AuthorizeRequest, error: &str) -> Result<String> {
        self.validate_authorize(request)?;
        validate_error(error)?;
        let mut url = self.peer_url("/auth/sso/callback")?;
        url.query_pairs_mut()
            .extend_pairs([("state", request.state.as_str()), ("error", error)]);
        Ok(url.into())
    }

    pub fn token(&self, request: &TokenRequest, now: DateTime<Utc>) -> Result<TokenResponse> {
        if request.grant_type != "authorization_code"
            || request.client_id != self.config.peer_client_id
            || !opaque(&request.code)
            || !matches!(request.purpose.as_str(), LOGIN_PURPOSE | LOGOUT_PURPOSE)
            || request.redirect_uri
                != self
                    .peer_url(if request.purpose == LOGIN_PURPOSE {
                        "/auth/sso/callback"
                    } else {
                        "/auth/sso/logout"
                    })?
                    .as_str()
        {
            return Err("invalid SSO token request".into());
        }
        let mut codes = self.codes.lock().unwrap_or_else(|e| e.into_inner());
        let code = codes
            .get(&request.code)
            .ok_or("unknown or consumed SSO code")?;
        if code.purpose != request.purpose
            || code.expires_at <= now.timestamp()
            || code.source_expires_at <= now.timestamp()
            || (request.purpose == LOGIN_PURPOSE
                && (!opaque(&request.code_verifier)
                    || challenge(&request.code_verifier) != code.challenge))
            || (request.purpose == LOGOUT_PURPOSE && !request.code_verifier.is_empty())
        {
            return Err("invalid or expired SSO code".into());
        }
        let code = codes.remove(&request.code).ok_or("consumed SSO code")?;
        drop(codes);
        let claims = Assertion {
            iss: self.config.issuer.clone(),
            sub: format!("telegram:{}", code.auth.user.id),
            aud: self.config.peer_client_id.clone(),
            purpose: code.purpose,
            nonce: code.nonce,
            iat: now.timestamp(),
            exp: (now.timestamp() + CODE_TTL_SECONDS).min(code.source_expires_at),
            session_exp: code.source_expires_at,
            telegram_user_id: code.auth.user.id,
            auth: code.auth,
        };
        Ok(TokenResponse {
            assertion: self.key.sign(&serde_json::to_value(claims)?)?,
        })
    }

    pub async fn callback(
        &self,
        cookie: &str,
        state: &str,
        code: &str,
        now: DateTime<Utc>,
    ) -> Result<SsoIdentity> {
        let flow = self.take_flow(cookie, state, LOGIN_PURPOSE, now)?;
        let assertion = self
            .exchange(code, &flow.verifier, &flow.nonce, LOGIN_PURPOSE, now)
            .await?;
        Ok(SsoIdentity {
            auth: assertion.auth,
            expires_at: assertion.session_exp,
            return_path: flow.return_path,
        })
    }

    pub fn callback_error(
        &self,
        cookie: &str,
        state: &str,
        error: &str,
        now: DateTime<Utc>,
    ) -> Result<SsoReturn> {
        validate_error(error)?;
        let flow = self.take_flow(cookie, state, LOGIN_PURPOSE, now)?;
        Ok(SsoReturn {
            return_path: flow.return_path,
        })
    }

    pub fn begin_logout(
        &self,
        auth: &Auth,
        source_expires_at: i64,
        now: DateTime<Utc>,
    ) -> Result<String> {
        let nonce = random_token()?;
        let code = self.issue_code(auth, source_expires_at, &nonce, "", LOGOUT_PURPOSE, now)?;
        let mut url = self.peer_url("/auth/sso/logout")?;
        url.query_pairs_mut()
            .extend_pairs([("code", &code), ("nonce", &nonce)]);
        Ok(url.into())
    }

    pub async fn accept_logout(
        &self,
        code: &str,
        nonce: &str,
        now: DateTime<Utc>,
    ) -> Result<LogoutConfirmation> {
        let assertion = self.exchange(code, "", nonce, LOGOUT_PURPOSE, now).await?;
        let flow = Flow {
            state: random_token()?,
            nonce: nonce.into(),
            verifier: String::new(),
            return_path: String::new(),
            purpose: LOGOUT_PURPOSE.into(),
            issued_at: now.timestamp(),
            expires_at: (now.timestamp() + FLOW_TTL_SECONDS).min(assertion.session_exp),
            user_id: Some(assertion.telegram_user_id),
        };
        Ok(LogoutConfirmation {
            cookie: self.store_flow(&flow, now)?,
            csrf: flow.state,
        })
    }

    pub fn confirm_logout(
        &self,
        cookie: &str,
        csrf: &str,
        current_user: Option<i64>,
        now: DateTime<Utc>,
    ) -> Result<String> {
        let flow = self.read_flow(cookie, csrf, LOGOUT_PURPOSE, now)?;
        if current_user.is_some() && current_user != flow.user_id {
            return Err("SSO logout account conflict".into());
        }
        self.take_flow(cookie, csrf, LOGOUT_PURPOSE, now)?;
        Ok(self.peer_url("/auth/sso/logout/done")?.into())
    }

    fn issue_code(
        &self,
        auth: &Auth,
        source_expires_at: i64,
        nonce: &str,
        challenge: &str,
        purpose: &str,
        now: DateTime<Utc>,
    ) -> Result<String> {
        if auth.user.id <= 0
            || source_expires_at <= now.timestamp()
            || serde_json::to_vec(auth)?.len() > 4096
        {
            return Err("invalid SSO source session".into());
        }
        let mut codes = self.codes.lock().unwrap_or_else(|e| e.into_inner());
        codes.retain(|_, code| code.expires_at > now.timestamp());
        if codes.len() >= PENDING_LIMIT {
            return Err("too many pending SSO codes".into());
        }
        let code = random_token()?;
        codes.insert(
            code.clone(),
            Code {
                auth: auth.clone(),
                source_expires_at,
                expires_at: (now.timestamp() + CODE_TTL_SECONDS).min(source_expires_at),
                nonce: nonce.into(),
                challenge: challenge.into(),
                purpose: purpose.into(),
            },
        );
        Ok(code)
    }

    async fn exchange(
        &self,
        code: &str,
        verifier: &str,
        nonce: &str,
        purpose: &str,
        now: DateTime<Utc>,
    ) -> Result<Assertion> {
        let started = Instant::now();
        if !opaque(code) || !opaque(nonce) {
            return Err("invalid SSO exchange".into());
        }
        let request = TokenRequest {
            grant_type: "authorization_code".into(),
            client_id: self.config.client_id.clone(),
            redirect_uri: self
                .local_url(if purpose == LOGIN_PURPOSE {
                    "/auth/sso/callback"
                } else {
                    "/auth/sso/logout"
                })?
                .into(),
            code: code.into(),
            code_verifier: verifier.into(),
            purpose: purpose.into(),
        };
        let response = self
            .client
            .post(self.peer_url("/auth/sso/token")?)
            .json(&request)
            .send()
            .await?;
        if response.status() != 200 {
            return Err("SSO code exchange failed".into());
        }
        let response: TokenResponse =
            serde_json::from_slice(&bounded_body(response, 24576).await?)?;
        let payload = self.keys.verify_token(&response.assertion).await?;
        // Verification happens after the bounded network reads, not at request arrival.
        let verified_at = now + chrono::Duration::from_std(started.elapsed())?;
        self.validate_assertion(payload, nonce, purpose, verified_at)
    }

    fn validate_assertion(
        &self,
        payload: serde_json::Value,
        nonce: &str,
        purpose: &str,
        now: DateTime<Utc>,
    ) -> Result<Assertion> {
        let assertion: Assertion = serde_json::from_value(payload)?;
        if assertion.iss != self.config.peer_issuer
            || assertion.aud != self.config.client_id
            || assertion.purpose != purpose
            || assertion.nonce != nonce
            || !opaque(nonce)
            || assertion.telegram_user_id <= 0
            || assertion.auth.user.id != assertion.telegram_user_id
            || assertion.sub != format!("telegram:{}", assertion.telegram_user_id)
            || assertion.iat > now.timestamp()
            || assertion.iat <= 0
            || assertion.exp <= now.timestamp()
            || assertion.exp <= assertion.iat
            || assertion.exp - assertion.iat > CODE_TTL_SECONDS
            || assertion.exp > assertion.session_exp
        {
            return Err("invalid SSO assertion".into());
        }
        Ok(assertion)
    }

    fn store_flow(&self, flow: &Flow, now: DateTime<Utc>) -> Result<String> {
        let payload = serde_json::to_vec(flow)?;
        let cookie = format!(
            "{}.{}",
            URL_SAFE_NO_PAD.encode(&payload),
            URL_SAFE_NO_PAD.encode(hmac_sha256(&self.secret, &payload))
        );
        if cookie.len() > 3800 {
            return Err("SSO flow cookie is too large".into());
        }
        let mut flows = self.flows.lock().unwrap_or_else(|e| e.into_inner());
        flows.retain(|_, pending| pending.expires_at > now.timestamp());
        if flows.len() >= PENDING_LIMIT {
            return Err("too many pending SSO flows".into());
        }
        flows.insert(
            flow.state.clone(),
            Pending {
                expires_at: flow.expires_at,
                purpose: flow.purpose.clone(),
            },
        );
        Ok(cookie)
    }

    fn read_flow(
        &self,
        cookie: &str,
        state: &str,
        purpose: &str,
        now: DateTime<Utc>,
    ) -> Result<Flow> {
        if cookie.len() > 3800 || !opaque(state) {
            return Err("invalid SSO flow".into());
        }
        let (payload, signature) = cookie.split_once('.').ok_or("invalid SSO flow cookie")?;
        let payload = decode_base64_url(payload)?;
        if !verify_hmac_sha256(&self.secret, &payload, &decode_base64_url(signature)?) {
            return Err("invalid SSO flow signature".into());
        }
        let flow: Flow = serde_json::from_slice(&payload)?;
        if flow.state != state
            || flow.purpose != purpose
            || !opaque(&flow.nonce)
            || flow.expires_at <= now.timestamp()
            || flow.issued_at > now.timestamp()
            || flow.expires_at - flow.issued_at > FLOW_TTL_SECONDS
        {
            return Err("expired or invalid SSO flow".into());
        }
        let flows = self.flows.lock().unwrap_or_else(|e| e.into_inner());
        let pending = flows.get(state).ok_or("unknown or consumed SSO flow")?;
        if pending.expires_at != flow.expires_at || pending.purpose != purpose {
            return Err("invalid SSO flow state".into());
        }
        Ok(flow)
    }

    fn take_flow(
        &self,
        cookie: &str,
        state: &str,
        purpose: &str,
        now: DateTime<Utc>,
    ) -> Result<Flow> {
        let flow = self.read_flow(cookie, state, purpose, now)?;
        if self
            .flows
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(state)
            .is_none()
        {
            return Err("consumed SSO flow".into());
        }
        Ok(flow)
    }
    fn local_url(&self, path: &str) -> Result<Url> {
        Ok(origin(&self.config.origin)?.join(path)?)
    }
    fn peer_url(&self, path: &str) -> Result<Url> {
        Ok(origin(&self.config.peer_origin)?.join(path)?)
    }
}

fn random_token() -> Result<String> {
    Ok(URL_SAFE_NO_PAD.encode(random_bytes::<32>()?))
}
fn challenge(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}
fn opaque(value: &str) -> bool {
    value.len() == 43
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}
fn validate_error(error: &str) -> Result<()> {
    if !matches!(
        error,
        "login_required" | "access_denied" | "account_conflict"
    ) {
        return Err("invalid SSO callback error".into());
    }
    Ok(())
}
fn validate_return_path(path: &str) -> Result<()> {
    if !path.starts_with('/')
        || path.starts_with("//")
        || path.len() > 1024
        || path.bytes().any(|b| b.is_ascii_control() || b == b'\\')
        || path
            .split('?')
            .next()
            .is_some_and(|path| path.starts_with("/auth/sso/"))
    {
        return Err("invalid SSO return path".into());
    }
    Ok(())
}
fn origin(raw: &str) -> Result<Url> {
    let url = endpoint(raw)?;
    if url.path() != "/" {
        return Err("SSO origin must not contain a path".into());
    }
    Ok(url)
}
fn endpoint(raw: &str) -> Result<Url> {
    let url = Url::parse(raw)?;
    let loopback = url.host_str().is_some_and(|host| {
        host == "localhost"
            || host
                .parse::<std::net::IpAddr>()
                .is_ok_and(|ip| ip.is_loopback())
    });
    if !(url.scheme() == "https" || url.scheme() == "http" && loopback)
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err("SSO endpoints require HTTPS (HTTP is only allowed on loopback)".into());
    }
    Ok(url)
}
fn same_origin(first: &Url, second: &Url) -> bool {
    first.origin() == second.origin()
}
