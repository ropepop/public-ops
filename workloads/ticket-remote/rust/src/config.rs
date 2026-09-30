use crate::auth::AccessConfig;
use chrono::{Duration as SignedDuration, SecondsFormat, Utc};
use serde::{Deserialize, Serialize};
use std::{
    env, fs,
    io::Write,
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
    path::Path,
    time::Duration,
};

pub const DURATION_NEVER: SignedDuration = SignedDuration::nanoseconds(-1);
pub const DEFAULT_PHONE_TIME_ZONE: &str = "Europe/Riga";

#[derive(Clone, Debug, Serialize)]
pub struct Config {
    pub bind_addr: String,
    pub port: u16,
    pub production: bool,
    pub public_base_url: String,
    pub ticket_id: String,
    pub ticket_display_name: String,
    pub bootstrap_admin_email: String,
    pub cookie_name: String,
    pub cookie_ttl: SignedDuration,
    pub access: AccessConfig,
    pub state: StateConfig,
    pub phone: PhoneConfig,
    pub service_events: ServiceEventsConfig,
    pub web_push_key_file: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct ServiceEventsConfig {
    pub token: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct StateConfig {
    pub backend: String,
    pub ticket_id: String,
    pub spacetime_host: String,
    pub spacetime_database: String,
    pub spacetime_client_url: String,
    pub spacetime_sidecar_write_token_file: String,
    pub http_timeout: Duration,
    pub auth_issuer: String,
    pub auth_audience: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct PhoneConfig {
    pub backend_id: String,
    pub attach_name: String,
    pub base_url: String,
    pub time_zone: String,
    pub backends: Vec<PhoneBackend>,
    pub default_backend_id: String,
    pub active_backend_file: String,
    pub request_timeout: Duration,
    pub reconnect_min_delay: Duration,
    pub reconnect_max_delay: Duration,
    pub no_viewer_stop_delay: Duration,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PhoneBackend {
    pub id: String,
    pub attach_name: String,
    pub base_url: String,
}

impl Config {
    pub fn load() -> Result<Self, String> {
        let mut backends: Vec<_> = get("PHONE_BACKENDS", "")
            .split(';')
            .filter_map(|entry| {
                let parts: Vec<_> = entry.trim().split('|').collect();
                if parts.len() != 3 {
                    return None;
                }
                let id = parts[0].trim();
                let base_url = parts[2].trim().trim_end_matches('/');
                if id.is_empty() || base_url.is_empty() {
                    return None;
                }
                let attach_name = parts[1].trim();
                Some(PhoneBackend {
                    id: id.into(),
                    attach_name: if attach_name.is_empty() {
                        id
                    } else {
                        attach_name
                    }
                    .into(),
                    base_url: base_url.into(),
                })
            })
            .collect();
        if backends.is_empty() {
            backends.push(PhoneBackend {
                id: get("PHONE_BACKEND_ID", "pixel"),
                attach_name: get("PHONE_ATTACH_NAME", "Pixel"),
                base_url: url("PHONE_BASE_URL", "http://127.0.0.1:9388"),
            });
        }
        let default_backend_id = get("DEFAULT_PHONE_BACKEND_ID", &backends[0].id);
        let active_backend_file = get(
            "ACTIVE_PHONE_BACKEND_FILE",
            "/srv/ticket-remote/state/active-phone-backend.json",
        );
        let active_id = fs::read(&active_backend_file)
            .ok()
            .and_then(|raw| serde_json::from_slice::<serde_json::Value>(&raw).ok())
            .and_then(|v| {
                v.get("backendId")
                    .and_then(|v| v.as_str())
                    .map(|s| s.trim().to_owned())
            })
            .unwrap_or_default();
        let active = find_phone_backend(
            &backends,
            if active_id.is_empty() {
                &default_backend_id
            } else {
                &active_id
            },
        )
        .or_else(|| find_phone_backend(&backends, &default_backend_id))
        .unwrap_or(&backends[0])
        .clone();
        let port = get("PORT", "9338").parse::<i64>().unwrap_or(9338);
        if !(1..=65535).contains(&port) {
            return Err(format!("TICKET_REMOTE_PORT out of range: {port}"));
        }
        let public_base_url = url("PUBLIC_BASE_URL", "https://ticket.jolkins.id.lv");
        let cookie_ttl = match get("COOKIE_TTL", "").to_lowercase().as_str() {
            "never" | "none" | "no-expiry" | "noexpiry" | "forever" | "infinite" | "infinity" => {
                DURATION_NEVER
            }
            _ => duration("COOKIE_TTL", SignedDuration::days(30)),
        };
        let mut cfg = Self {
            bind_addr: get("BIND_ADDR", "0.0.0.0"),
            port: port as u16,
            production: boolean("PRODUCTION", false),
            public_base_url,
            ticket_id: get("TICKET_ID", "vivi-default"),
            ticket_display_name: get("TICKET_DISPLAY_NAME", "ViVi timed ticket"),
            bootstrap_admin_email: normalize_email(&get(
                "BOOTSTRAP_ADMIN_EMAIL",
                "ticket@jolkins.id.lv",
            )),
            cookie_name: get("COOKIE_NAME", "ticket_remote_session"),
            cookie_ttl,
            access: AccessConfig {
                mode: get("AUTH_MODE", "spacetime"),
                dev_email: normalize_email(&get("DEV_EMAIL", "ticket@jolkins.id.lv")),
                http_timeout: timeout("AUTH_HTTP_TIMEOUT", Duration::from_secs(10)),
                auth_cookie_name: get("AUTH_COOKIE_NAME", "ticket_remote_auth"),
                session_signing_key: get("SESSION_SIGNING_KEY", ""),
                team_domain: url("CF_ACCESS_TEAM_DOMAIN", ""),
                audience: get("CF_ACCESS_AUDIENCE", ""),
                oidc_issuer: url("SPACETIME_AUTH_ISSUER", "https://auth.spacetimedb.com/oidc"),
                oidc_client_id: get("SPACETIME_AUTH_CLIENT_ID", ""),
                oidc_scope: get("SPACETIME_AUTH_SCOPE", "openid profile email"),
                oidc_redirect: url("SPACETIME_AUTH_REDIRECT_URL", ""),
            },
            state: StateConfig {
                backend: get("STATE_BACKEND", "auto"),
                ticket_id: get("TICKET_ID", "vivi-default"),
                spacetime_host: url("SPACETIME_HOST", "https://maincloud.spacetimedb.com"),
                spacetime_database: get("SPACETIME_DATABASE", ""),
                spacetime_client_url: url("SPACETIME_CLIENT_URL", ""),
                spacetime_sidecar_write_token_file: get("SPACETIME_SIDECAR_WRITE_TOKEN_FILE", ""),
                http_timeout: timeout("SPACETIME_HTTP_TIMEOUT", Duration::from_secs(10)),
                auth_issuer: url("SPACETIME_AUTH_ISSUER", "https://auth.spacetimedb.com/oidc"),
                auth_audience: get("SPACETIME_AUTH_CLIENT_ID", ""),
            },
            phone: PhoneConfig {
                backend_id: active.id,
                attach_name: active.attach_name,
                base_url: active.base_url,
                time_zone: get("PHONE_TIME_ZONE", DEFAULT_PHONE_TIME_ZONE),
                backends,
                default_backend_id,
                active_backend_file,
                request_timeout: timeout("PHONE_REQUEST_TIMEOUT", Duration::from_secs(10)),
                reconnect_min_delay: timeout(
                    "PHONE_RECONNECT_MIN_DELAY",
                    Duration::from_millis(500),
                ),
                reconnect_max_delay: timeout("PHONE_RECONNECT_MAX_DELAY", Duration::from_secs(5)),
                no_viewer_stop_delay: duration(
                    "PHONE_NO_VIEWER_STOP_DELAY",
                    SignedDuration::seconds(60),
                )
                .to_std()
                .unwrap_or(Duration::from_secs(10)),
            },
            service_events: ServiceEventsConfig {
                token: get("SERVICE_EVENT_TOKEN", ""),
            },
            web_push_key_file: get("WEB_PUSH_KEY_FILE", ""),
        };
        if cfg.ticket_id.is_empty() {
            return Err("TICKET_REMOTE_TICKET_ID is required".into());
        }
        if cfg.bootstrap_admin_email.is_empty() {
            return Err("TICKET_REMOTE_BOOTSTRAP_ADMIN_EMAIL is required".into());
        }
        if cfg.access.oidc_redirect.is_empty() {
            cfg.access.oidc_redirect = format!("{}/auth/callback", cfg.public_base_url);
        }
        match cfg.access.mode.trim().to_lowercase().as_str() {
            "" | "spacetime" | "spacetimeauth" | "oidc" => {
                for (value, key) in [
                    (&cfg.access.oidc_client_id, "SPACETIME_AUTH_CLIENT_ID"),
                    (&cfg.access.oidc_issuer, "SPACETIME_AUTH_ISSUER"),
                    (&cfg.access.session_signing_key, "SESSION_SIGNING_KEY"),
                ] {
                    if value.trim().is_empty() {
                        return Err(format!(
                            "TICKET_REMOTE_{key} is required when SpacetimeAuth is enabled"
                        ));
                    }
                }
            }
            "cloudflare" | "cloudflare-access" | "cf-access" => {
                for (value, key) in [
                    (&cfg.access.team_domain, "CF_ACCESS_TEAM_DOMAIN"),
                    (&cfg.access.audience, "CF_ACCESS_AUDIENCE"),
                ] {
                    if value.is_empty() {
                        return Err(format!(
                            "TICKET_REMOTE_{key} is required when Cloudflare Access auth is enabled"
                        ));
                    }
                }
            }
            "dev" | "development" => {}
            _ => {
                return Err(format!(
                    "unsupported TICKET_REMOTE_AUTH_MODE {:?}",
                    cfg.access.mode
                ));
            }
        }
        if cfg.phone.base_url.is_empty() {
            return Err("TICKET_REMOTE_PHONE_BASE_URL is required".into());
        }
        // Go LoadLocation also accepts Local and an empty name (the latter defaults above).
        if cfg.phone.time_zone != "Local" && cfg.phone.time_zone.parse::<chrono_tz::Tz>().is_err() {
            return Err(format!(
                "TICKET_REMOTE_PHONE_TIME_ZONE is invalid: unknown time zone {}",
                cfg.phone.time_zone
            ));
        }
        if cfg.production {
            if matches!(
                cfg.access.mode.to_lowercase().as_str(),
                "dev" | "development"
            ) {
                return Err(format!(
                    "production auth mode {:?} is not allowed",
                    cfg.access.mode
                ));
            }
            if !matches!(
                cfg.state.backend.trim().to_lowercase().as_str(),
                "spacetime" | "spacetimedb"
            ) {
                return Err(format!(
                    "production state backend must be spacetime, got {:?}",
                    cfg.state.backend
                ));
            }
            for (value, key) in [
                (&cfg.state.spacetime_database, "SPACETIME_DATABASE"),
                (&cfg.state.spacetime_client_url, "SPACETIME_CLIENT_URL"),
                (
                    &cfg.state.spacetime_sidecar_write_token_file,
                    "SPACETIME_SIDECAR_WRITE_TOKEN_FILE",
                ),
            ] {
                if value.trim().is_empty() {
                    return Err(format!("TICKET_REMOTE_{key} is required in production"));
                }
            }
        }
        Ok(cfg)
    }
}

pub fn find_phone_backend<'a>(backends: &'a [PhoneBackend], id: &str) -> Option<&'a PhoneBackend> {
    backends.iter().find(|backend| backend.id == id.trim())
}

pub fn write_active_phone_backend_id(path: &str, backend_id: &str) -> Result<(), String> {
    let path = path.trim();
    if path.is_empty() {
        return Ok(());
    }
    let path = Path::new(path);
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o755)
        .create(parent)
        .map_err(|e| e.to_string())?;
    let raw = serde_json::to_string_pretty(&serde_json::json!({"backendId": backend_id.trim(), "updatedAt": Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true)})).map_err(|e| e.to_string())? + "\n";
    let tmp = path.with_file_name(format!(
        "{}.tmp",
        path.file_name()
            .ok_or("invalid active backend path")?
            .to_string_lossy()
    ));
    fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o644)
        .open(&tmp)
        .and_then(|mut file| file.write_all(raw.as_bytes()))
        .map_err(|e| e.to_string())?;
    fs::rename(tmp, path).map_err(|e| e.to_string())
}

pub(crate) fn normalize_email(value: &str) -> String {
    value
        .trim()
        .chars()
        .map(|c| c.to_lowercase().next().unwrap_or(c))
        .collect()
}
fn get(key: &str, fallback: &str) -> String {
    env::var(format!("TICKET_REMOTE_{key}"))
        .ok()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| fallback.into())
}
fn url(key: &str, fallback: &str) -> String {
    get(key, fallback).trim_end_matches('/').to_owned()
}
fn boolean(key: &str, fallback: bool) -> bool {
    match get(key, "").to_lowercase().as_str() {
        "1" | "true" | "yes" | "y" | "on" => true,
        "0" | "false" | "no" | "n" | "off" => false,
        _ => fallback,
    }
}
fn timeout(key: &str, fallback: Duration) -> Duration {
    let value = duration(key, SignedDuration::from_std(fallback).unwrap());
    value
        .to_std()
        .ok()
        .filter(|v| !v.is_zero())
        .unwrap_or(fallback)
}
fn duration(key: &str, fallback: SignedDuration) -> SignedDuration {
    let raw = get(key, "");
    parse_duration(&raw)
        .or_else(|| {
            raw.parse::<i64>()
                .ok()
                .map(|hours| SignedDuration::nanoseconds(hours.wrapping_mul(3_600_000_000_000)))
        })
        .unwrap_or(fallback)
}

// Go duration syntax is deliberately narrower than human-readable duration parsers.
fn parse_duration(raw: &str) -> Option<SignedDuration> {
    let (negative, mut rest) = match raw.as_bytes().first() {
        Some(b'-') => (true, &raw[1..]),
        Some(b'+') => (false, &raw[1..]),
        _ => (false, raw),
    };
    if rest == "0" {
        return Some(SignedDuration::zero());
    }
    if rest.is_empty() {
        return None;
    }
    let mut total = 0i128;
    while !rest.is_empty() {
        let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
        let whole: i128 = if digits == 0 {
            0
        } else {
            rest[..digits].parse().ok()?
        };
        rest = &rest[digits..];
        let mut fraction = 0.0;
        if rest.starts_with('.') {
            rest = &rest[1..];
            let length = rest.bytes().take_while(u8::is_ascii_digit).count();
            if digits == 0 && length == 0 {
                return None;
            }
            fraction = format!("0.{}", &rest[..length]).parse::<f64>().ok()?;
            rest = &rest[length..];
        } else if digits == 0 {
            return None;
        }
        let (unit, scale) = [
            ("ns", 1i128),
            ("us", 1_000),
            ("µs", 1_000),
            ("μs", 1_000),
            ("ms", 1_000_000),
            ("s", 1_000_000_000),
            ("m", 60_000_000_000),
            ("h", 3_600_000_000_000),
        ]
        .into_iter()
        .find(|(unit, _)| rest.starts_with(unit))?;
        rest = &rest[unit.len()..];
        total = total
            .checked_add(whole.checked_mul(scale)?)?
            .checked_add((fraction * scale as f64) as i128)?;
        if total > i64::MAX as i128 + i128::from(negative) {
            return None;
        }
    }
    Some(SignedDuration::nanoseconds(
        i64::try_from(if negative { -total } else { total }).ok()?,
    ))
}
