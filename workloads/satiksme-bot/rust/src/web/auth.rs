use super::{request::RequestData, server::Server, *};
use crate::{
    Result,
    config::Config,
    model::{nickname, null_default},
    time::Time,
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::{Duration, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{path::Path, sync::Arc};
use telegramweb::{
    auth::{self, Auth, SessionClaims, User},
    login::LoginVerifier,
    rate_limit::{self, ClientRateLimiter},
    signing::{SigningKey, go_serialize, random_bytes},
};
pub const SESSION: &str = "satiksme_app_session";
const NONCE: &str = "satiksme_login_nonce";
const STATE: &str = "satiksme_login_state";
pub struct AuthState {
    pub secret: Vec<u8>,
    pub issuer: Option<Issuer>,
    pub login: Option<LoginVerifier>,
    pub config_rate: ClientRateLimiter,
    pub complete_rate: ClientRateLimiter,
    pub client_id: String,
}
pub struct Issuer {
    pub key: Arc<SigningKey>,
    pub issuer: String,
}
impl AuthState {
    pub fn new(cfg: &Config) -> Result<Self> {
        let client_id: String = if !cfg.satiksme_web_telegram_client_id.trim().is_empty() {
            cfg.satiksme_web_telegram_client_id.trim().into()
        } else {
            cfg.bot_token
                .trim()
                .split_once(':')
                .map(|v| v.0.trim())
                .unwrap_or_default()
                .into()
        };
        let secret = if cfg.satiksme_web_enabled {
            auth::load_session_secret(
                Path::new(&cfg.satiksme_web_session_secret_file),
                "satiksme web session secret",
            )?
        } else {
            Vec::new()
        };
        if cfg.satiksme_web_enabled && client_id.is_empty() {
            return Err("SATIKSME_WEB_TELEGRAM_CLIENT_ID must not be empty".into());
        }
        let login = if client_id.is_empty() || !cfg.satiksme_web_enabled {
            None
        } else {
            Some(LoginVerifier::new(
                &client_id,
                "",
                reqwest::Client::builder()
                    .timeout(std::time::Duration::from_secs(10))
                    .build()?,
                Duration::seconds(30),
            )?)
        };
        Ok(Self {
            secret,
            issuer: if cfg.satiksme_web_enabled && cfg.satiksme_web_spacetime_enabled {
                Some(Issuer::new(cfg)?)
            } else {
                None
            },
            login,
            client_id,
            config_rate: ClientRateLimiter::new(
                rate_limit::LOGIN_CONFIG_REQUESTS_PER_MINUTE,
                rate_limit::LOGIN_RATE_LIMIT_WINDOW,
            ),
            complete_rate: ClientRateLimiter::new(
                rate_limit::LOGIN_COMPLETE_REQUESTS_PER_MINUTE,
                rate_limit::LOGIN_RATE_LIMIT_WINDOW,
            ),
        })
    }
}
impl Issuer {
    pub fn new(cfg: &Config) -> Result<Self> {
        let configured = cfg
            .satiksme_web_spacetime_oidc_issuer
            .trim()
            .trim_end_matches('/');
        let issuer = if configured.is_empty() {
            format!(
                "{}/oidc",
                cfg.satiksme_web_public_base_url
                    .trim()
                    .trim_end_matches('/')
            )
        } else {
            configured.into()
        };
        if issuer.is_empty() {
            return Err("OIDC issuer is required".into());
        }
        let audience = cfg.satiksme_web_spacetime_oidc_audience.trim().to_string();
        if audience.is_empty() {
            return Err("OIDC audience is required".into());
        }
        let key = Arc::new(SigningKey::load(
            Path::new(&cfg.satiksme_web_spacetime_jwt_private_key_file),
            "satiksme web Spacetime private key",
        )?);
        Ok(Self { issuer, key })
    }
    pub fn metadata(&self) -> Value {
        json!({"issuer":self.issuer,"jwks_uri":format!("{}/jwks.json",self.issuer),"id_token_signing_alg_values_supported":["RS256"],"subject_types_supported":["public"],"response_types_supported":["id_token"],"grant_types_supported":["implicit"],"claims_supported":["iss","sub","aud","iat","nbf","exp","jti","telegram_user_id","given_name","language","roles"]})
    }
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Nonce {
    #[serde(deserialize_with = "null_default")]
    nonce: String,
    #[serde(deserialize_with = "null_default")]
    exp: i64,
}
#[derive(Default, Deserialize, Serialize)]
#[serde(default)]
struct LoginBody {
    #[serde(deserialize_with = "null_default")]
    idtoken: String,
    #[serde(deserialize_with = "null_default")]
    initdata: String,
    #[serde(deserialize_with = "null_default")]
    widgetauth: Option<serde_json::Map<String, Value>>,
}
impl Server {
    pub fn optional_session(&self, req: &RequestData, now: Time) -> Option<SessionClaims> {
        auth::parse_session(
            &self.auth.secret,
            &req.cookie(SESSION)?,
            now.with_timezone(&Utc),
        )
        .ok()
    }
    pub fn require_session(
        &self,
        req: &RequestData,
        now: Time,
    ) -> std::result::Result<SessionClaims, Reply> {
        let raw = req
            .cookie(SESSION)
            .ok_or_else(|| error(401, "missing session"))?;
        auth::parse_session(&self.auth.secret, &raw, now.with_timezone(&Utc))
            .map_err(|_| error(401, "invalid session"))
    }
    fn cookie_path(&self) -> &str {
        if self.base.is_empty() {
            "/"
        } else {
            &self.base
        }
    }
    fn rate(&self, req: &RequestData, now: Time, complete: bool) -> Option<Reply> {
        let limiter = if complete {
            &self.auth.complete_rate
        } else {
            &self.auth.config_rate
        };
        let key = rate_limit::rate_limit_key(&req.peer.to_string(), req.header("cf-connecting-ip"));
        let (ok, retry) = limiter.allow(&key, now.with_timezone(&Utc));
        if ok {
            return None;
        }
        let mut reply = error(
            429,
            if complete {
                "too many login attempts"
            } else {
                "too many login requests"
            },
        );
        header(
            reply.headers_mut(),
            "retry-after",
            &((retry.num_nanoseconds().unwrap_or(i64::MAX) + 999_999_999) / 1_000_000_000)
                .max(1)
                .to_string(),
        );
        Some(reply)
    }
    pub fn auth_config(&self, req: &RequestData, now: Time) -> Result<Reply> {
        if let Some(reply) = methods(&req.method, &["GET"]) {
            return Ok(reply);
        }
        if self.auth.client_id.is_empty() || self.auth.login.is_none() {
            return Ok(error(503, "Telegram Login is not configured"));
        }
        if let Some(reply) = self.rate(req, now, false) {
            return Ok(reply);
        }
        let ttl = if self.cfg.satiksme_web_telegram_auth_state_ttl_sec <= 0 {
            600
        } else {
            self.cfg.satiksme_web_telegram_auth_state_ttl_sec
        };
        let claims = Nonce {
            nonce: random_bytes::<16>()?
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect(),
            exp: (now + Duration::seconds(ttl)).timestamp(),
        };
        let payload = go_serialize(&claims)?;
        let token = format!(
            "{}.{}",
            URL_SAFE_NO_PAD.encode(payload.as_bytes()),
            URL_SAFE_NO_PAD.encode(auth::hmac_sha256(&self.auth.secret, payload.as_bytes()))
        );
        let public = self
            .cfg
            .satiksme_web_public_base_url
            .trim()
            .trim_end_matches('/');
        let origin = reqwest::Url::parse(public)
            .ok()
            .filter(|u| u.host_str().is_some())
            .map(|u| {
                format!(
                    "{}://{}",
                    u.scheme(),
                    &u[url::Position::BeforeHost..url::Position::AfterPort]
                )
            })
            .unwrap_or_else(|| public.into());
        let raw = self.cfg.satiksme_web_public_base_url.trim();
        let redirect = if raw.is_empty() || raw.ends_with('/') {
            raw.into()
        } else {
            format!("{raw}/")
        };
        let mut reply = json_reply(
            200,
            json!({"ok":true,"clientId":self.auth.client_id,"nonce":claims.nonce,"requestAccess":[],"origin":origin,"redirectUri":redirect}),
        );
        cookie(
            &mut reply,
            &session_cookie(NONCE, &token, self.cookie_path(), ttl, false),
        );
        cookie(&mut reply, &expired_cookie(STATE, self.cookie_path()));
        Ok(reply)
    }
    fn parse_nonce(&self, raw: &str, now: Time) -> Result<Nonce> {
        let parts: Vec<_> = raw.split('.').collect();
        if parts.len() != 2 {
            return Err("invalid login nonce format".into());
        }
        let payload = auth::decode_base64_url(parts[0])?;
        let signature = auth::decode_base64_url(parts[1])?;
        if !auth::verify_hmac_sha256(&self.auth.secret, &payload, &signature) {
            return Err("invalid login nonce signature".into());
        }
        let claims = serde_json::from_slice::<Option<Nonce>>(&payload)?.unwrap_or_default();
        if now.timestamp() > claims.exp || claims.nonce.trim().is_empty() {
            return Err("invalid login nonce".into());
        }
        Ok(claims)
    }
    pub async fn auth_complete(&self, req: &mut RequestData, now: Time) -> Result<Reply> {
        if let Some(reply) = methods(&req.method, &["POST"]) {
            return Ok(reply);
        }
        if !req.content_json() {
            return Ok(error(415, "unsupported media type"));
        }
        if let Some(reply) = self.rate(req, now, true) {
            return Ok(reply);
        }
        let body: LoginBody = match req.json(65536).await {
            Ok(body) => body,
            Err(reply) => return Ok(reply),
        };
        let mut mini = false;
        let mut auth = if !body.idtoken.trim().is_empty() {
            let Some(raw) = req.cookie(NONCE) else {
                return Ok(error(401, "missing login nonce"));
            };
            let Ok(nonce) = self.parse_nonce(&raw, now) else {
                return Ok(error(401, "invalid login nonce"));
            };
            let Some(verifier) = &self.auth.login else {
                return Ok(error(503, "Telegram Login is not configured"));
            };
            let Ok(claims) = verifier
                .verify_id_token(body.idtoken.trim(), &nonce.nonce, now.with_timezone(&Utc))
                .await
            else {
                return Ok(error(401, "invalid Telegram login"));
            };
            let first = if claims.name.trim().is_empty() {
                claims.preferred_username.trim()
            } else {
                claims.name.trim()
            };
            Auth {
                auth_date: claims.auth_date,
                user: User {
                    id: claims.telegram_id,
                    first_name: first.into(),
                    username: claims.preferred_username.trim().into(),
                    photo_url: claims.picture_url.trim().into(),
                    language_code: "lv".into(),
                    ..Default::default()
                },
                ..Default::default()
            }
        } else if body.widgetauth.as_ref().is_some_and(|v| !v.is_empty()) {
            let values = body
                .widgetauth
                .unwrap()
                .into_iter()
                .filter_map(|(key, value)| {
                    let key = key.trim();
                    if key.is_empty() {
                        None
                    } else {
                        Some((key.to_owned(), vec![widget_value(&value)]))
                    }
                })
                .collect();
            match auth::validate_login_widget(
                &values,
                self.cfg.bot_token.trim(),
                Duration::seconds(self.cfg.satiksme_web_telegram_auth_max_age_sec),
                now.with_timezone(&Utc),
            ) {
                Ok(auth) => auth,
                Err(_) => return Ok(error(401, "invalid Telegram login")),
            }
        } else if !body.initdata.trim().is_empty() {
            mini = true;
            match auth::validate_init_data(
                body.initdata.trim(),
                self.cfg.bot_token.trim(),
                Duration::seconds(self.cfg.satiksme_web_telegram_auth_max_age_sec),
                now.with_timezone(&Utc),
            ) {
                Ok(auth) => auth,
                Err(_) => return Ok(error(401, "invalid Telegram login")),
            }
        } else {
            return Ok(error(400, "missing Telegram login payload"));
        };
        if self.cfg.satiksme_web_telegram_auth_max_age_sec > 0
            && auth.auth_date != -62135596800
            && (now.timestamp() as i128 - auth.auth_date as i128) * 1_000_000_000
                + now.timestamp_subsec_nanos() as i128
                > self.cfg.satiksme_web_telegram_auth_max_age_sec as i128 * 1_000_000_000
        {
            return Ok(error(401, "invalid Telegram login"));
        }
        let language = language(&auth.user.language_code);
        auth.user.language_code = language;
        let token = auth::issue_session(
            &self.auth.secret,
            &auth,
            now.with_timezone(&Utc),
            Duration::days(30),
        )?;
        let mut reply = json_reply(200, self.auth_payload(&auth));
        cookie(
            &mut reply,
            &session_cookie(SESSION, &token, self.cookie_path(), 30 * 86400, mini),
        );
        cookie(&mut reply, &expired_cookie(NONCE, self.cookie_path()));
        cookie(&mut reply, &expired_cookie(STATE, self.cookie_path()));
        Ok(reply)
    }
    pub fn auth_payload(&self, auth: &Auth) -> Value {
        let nick = nickname(auth.user.id);
        let first = if auth.user.first_name.trim().is_empty() {
            &nick
        } else {
            auth.user.first_name.trim()
        };
        json!({"ok":true,"authenticated":true,"userId":auth.user.id,"stableUserId":format!("telegram:{}",auth.user.id),"firstName":first,"nickname":nick,"language":language(&auth.user.language_code),"baseUrl":self.cfg.satiksme_web_public_base_url})
    }
    pub fn auth_me(&self, req: &RequestData, now: Time) -> Reply {
        if let Some(reply) = methods(&req.method, &["GET"]) {
            return reply;
        }
        let claims = match self.require_session(req, now) {
            Ok(claims) => claims,
            Err(reply) => return reply,
        };
        {
            let mut reply = json_reply(
                200,
                self.auth_payload(&Auth {
                    auth_date: now.timestamp(),
                    user: User {
                        id: claims.user_id,
                        first_name: nickname(claims.user_id),
                        language_code: claims.language,
                        ..Default::default()
                    },
                    ..Default::default()
                }),
            );
            no_store(reply.headers_mut());
            reply
        }
    }
    pub fn auth_logout(&self, req: &RequestData) -> Reply {
        if let Some(reply) = methods(&req.method, &["POST"]) {
            return reply;
        }
        let mut reply = json_reply(200, json!({"ok":true}));
        for name in [SESSION, STATE, NONCE] {
            cookie(&mut reply, &expired_cookie(name, self.cookie_path()));
        }
        reply
    }
}
fn language(raw: &str) -> String {
    let value = crate::privacy::lower(raw.trim());
    if value.is_empty() { "lv".into() } else { value }
}
fn widget_value(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(v) => v.trim().into(),
        Value::Bool(v) => v.to_string(),
        Value::Number(v) => v.as_f64().unwrap_or_default().to_string(),
        Value::Array(items) => format!(
            "[{}]",
            items.iter().map(widget_value).collect::<Vec<_>>().join(" ")
        ),
        Value::Object(items) => format!(
            "map[{}]",
            items
                .iter()
                .map(|(k, v)| format!("{k}:{}", widget_value(v)))
                .collect::<Vec<_>>()
                .join(" ")
        ),
    }
}

fn cookie(reply: &mut Reply, value: &str) {
    if let Ok(value) = value.parse() {
        reply.headers_mut().append("set-cookie", value);
    }
}
fn session_cookie(name: &str, value: &str, path: &str, ttl: i64, mini: bool) -> String {
    format!(
        "{name}={value}; Path={}; Max-Age={ttl}; HttpOnly; Secure; SameSite={}",
        clean_path(path),
        if mini { "None" } else { "Lax" }
    )
}
fn expired_cookie(name: &str, path: &str) -> String {
    format!(
        "{name}=; Path={}; Expires=Thu, 01 Jan 1970 00:00:00 GMT; Max-Age=0; HttpOnly; Secure; SameSite=Lax",
        clean_path(path)
    )
}
fn clean_path(raw: &str) -> String {
    raw.chars()
        .filter(|c| *c >= ' ' && *c <= '~' && *c != ';')
        .collect()
}
