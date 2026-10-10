use crate::Result;
use serde::{Deserialize, Serialize};
use std::{
    env,
    path::{Component, Path, PathBuf},
};
#[derive(Clone, Serialize, Deserialize)]
pub struct Config {
    #[serde(skip)]
    pub analyzer: crate::analyzer::config::Options,
    pub bot_token: String,
    pub db_path: String,
    pub single_instance_lock_path: String,
    pub timezone: String,
    pub long_poll_timeout: i64,
    pub http_timeout_sec: i64,
    pub data_retention_hours: i64,
    pub report_visibility_minutes: i64,
    pub report_cooldown_minutes: i64,
    pub report_dedupe_seconds: i64,
    pub satiksme_web_enabled: bool,
    pub satiksme_web_bind_addr: String,
    pub satiksme_web_port: i64,
    pub satiksme_web_public_base_url: String,
    pub satiksme_web_sso_enabled: bool,
    pub satiksme_web_session_secret_file: String,
    pub satiksme_web_telegram_bot_username: String,
    pub satiksme_web_telegram_client_id: String,
    pub satiksme_web_telegram_client_secret_file: String,
    pub satiksme_web_telegram_auth_max_age_sec: i64,
    pub satiksme_web_telegram_auth_state_ttl_sec: i64,
    pub satiksme_web_bundle_dir: String,
    pub satiksme_web_live_snapshot_dir: String,
    pub satiksme_web_live_viewer_heartbeat_enabled: bool,
    pub satiksme_web_spacetime_enabled: bool,
    pub satiksme_web_spacetime_host: String,
    pub satiksme_web_spacetime_database: String,
    pub satiksme_web_spacetime_oidc_issuer: String,
    pub satiksme_web_spacetime_oidc_audience: String,
    pub satiksme_web_spacetime_jwt_private_key_file: String,
    pub satiksme_web_spacetime_token_ttl_sec: i64,
    pub satiksme_web_spacetime_direct_only: bool,
    pub satiksme_runtime_spacetime_enabled: bool,
    pub satiksme_runtime_spacetime_host: String,
    pub satiksme_runtime_spacetime_database: String,
    pub satiksme_runtime_spacetime_oidc_issuer: String,
    pub satiksme_runtime_spacetime_oidc_audience: String,
    pub satiksme_runtime_spacetime_jwt_private_key_file: String,
    pub satiksme_runtime_spacetime_token_ttl_sec: i64,
    pub satiksme_runtime_spacetime_service_subject: String,
    pub satiksme_runtime_spacetime_service_roles: Vec<String>,
    pub satiksme_live_viewer_window_sec: i64,
    pub satiksme_live_viewer_grace_sec: i64,
    pub satiksme_live_transport_poll_base_sec: i64,
    pub satiksme_live_transport_poll_max_unchanged_sec: i64,
    pub report_dump_chat: String,
    pub reports_channel_url: String,
    pub catalog_mirror_dir: String,
    pub catalog_output_path: String,
    pub catalog_refresh_hours: i64,
    pub cleanup_interval_minutes: i64,
    pub live_vehicles_source_url: String,
    pub source_stops_url: String,
    pub source_routes_url: String,
    pub source_gtfs_url: String,
}
impl Config {
    pub fn load() -> Result<Self> {
        let mut cfg = Self::load_common()?;
        cfg.bot_token = value("BOT_TOKEN", "").trim().into();
        cfg.validate_public()?;
        Ok(cfg)
    }
    pub fn load_analyzer() -> Result<Self> {
        let cfg = Self::load_common()?;
        if !cfg.analyzer.enabled
            || cfg.satiksme_web_enabled
            || !cfg.satiksme_runtime_spacetime_enabled
        {
            return Err("private analyzer requires enabled analysis, disabled web, and the canonical Spacetime store".into());
        }
        Ok(cfg)
    }
    fn load_common() -> Result<Self> {
        let web_enabled = boolean("SATIKSME_WEB_ENABLED", true)?;
        let web_spacetime_enabled = boolean("SATIKSME_WEB_SPACETIME_ENABLED", false)?;
        let web_live_viewer_heartbeat_enabled =
            boolean("SATIKSME_WEB_LIVE_VIEWER_HEARTBEAT_ENABLED", false)?;
        let web_spacetime_direct_only =
            boolean("SATIKSME_WEB_SPACETIME_DIRECT_ONLY", web_spacetime_enabled)?;
        let runtime_spacetime_enabled =
            boolean("SATIKSME_RUNTIME_SPACETIME_ENABLED", web_spacetime_enabled)?;
        let bot_username = value("SATIKSME_WEB_TELEGRAM_BOT_USERNAME", "");
        let mut cfg = Self {
            analyzer: crate::analyzer::config::Options::read()?,
            bot_token: String::new(),
            db_path: value("DB_PATH", "./satiksme_bot.db"),
            single_instance_lock_path: value("SINGLE_INSTANCE_LOCK_PATH", ""),
            timezone: value("TZ", "Europe/Riga"),
            long_poll_timeout: integer("LONG_POLL_TIMEOUT", 30)?,
            http_timeout_sec: integer("HTTP_TIMEOUT_SEC", 20)?,
            data_retention_hours: integer("DATA_RETENTION_HOURS", 24)?,
            report_visibility_minutes: integer("REPORT_VISIBILITY_MINUTES", 30)?,
            report_cooldown_minutes: integer("REPORT_COOLDOWN_MINUTES", 3)?,
            report_dedupe_seconds: integer("REPORT_DEDUPE_SECONDS", 90)?,
            satiksme_web_enabled: web_enabled,
            satiksme_web_sso_enabled: boolean("SATIKSME_WEB_SSO_ENABLED", false)?,
            satiksme_web_bind_addr: value("SATIKSME_WEB_BIND_ADDR", "127.0.0.1"),
            satiksme_web_port: integer("SATIKSME_WEB_PORT", 9318)?,
            satiksme_web_public_base_url: value("SATIKSME_WEB_PUBLIC_BASE_URL", "")
                .trim()
                .trim_end_matches('/')
                .into(),
            satiksme_web_session_secret_file: value("SATIKSME_WEB_SESSION_SECRET_FILE", "")
                .trim()
                .into(),
            satiksme_web_telegram_bot_username: bot_username
                .strip_prefix('@')
                .unwrap_or(&bot_username)
                .trim()
                .into(),
            satiksme_web_telegram_client_id: value("SATIKSME_WEB_TELEGRAM_CLIENT_ID", "")
                .trim()
                .into(),
            satiksme_web_telegram_client_secret_file: value(
                "SATIKSME_WEB_TELEGRAM_CLIENT_SECRET_FILE",
                "",
            )
            .trim()
            .into(),
            satiksme_web_telegram_auth_max_age_sec: integer(
                "SATIKSME_WEB_TELEGRAM_AUTH_MAX_AGE_SEC",
                300,
            )?,
            satiksme_web_telegram_auth_state_ttl_sec: integer(
                "SATIKSME_WEB_TELEGRAM_AUTH_STATE_TTL_SEC",
                600,
            )?,
            satiksme_web_bundle_dir: value("SATIKSME_WEB_BUNDLE_DIR", "").trim().into(),
            satiksme_web_live_snapshot_dir: value("SATIKSME_WEB_LIVE_SNAPSHOT_DIR", "")
                .trim()
                .into(),
            satiksme_web_live_viewer_heartbeat_enabled: web_live_viewer_heartbeat_enabled,
            satiksme_web_spacetime_enabled: web_spacetime_enabled,
            satiksme_web_spacetime_host: value("SATIKSME_WEB_SPACETIME_HOST", "")
                .trim()
                .trim_end_matches('/')
                .into(),
            satiksme_web_spacetime_database: value("SATIKSME_WEB_SPACETIME_DATABASE", "")
                .trim()
                .into(),
            satiksme_web_spacetime_oidc_issuer: value("SATIKSME_WEB_SPACETIME_OIDC_ISSUER", "")
                .trim()
                .trim_end_matches('/')
                .into(),
            satiksme_web_spacetime_oidc_audience: value(
                "SATIKSME_WEB_SPACETIME_OIDC_AUDIENCE",
                "satiksme-bot-web",
            )
            .trim()
            .into(),
            satiksme_web_spacetime_jwt_private_key_file: value(
                "SATIKSME_WEB_SPACETIME_JWT_PRIVATE_KEY_FILE",
                "",
            )
            .trim()
            .into(),
            satiksme_web_spacetime_token_ttl_sec: integer(
                "SATIKSME_WEB_SPACETIME_TOKEN_TTL_SEC",
                24 * 60 * 60,
            )?,
            satiksme_web_spacetime_direct_only: web_spacetime_direct_only,
            satiksme_runtime_spacetime_enabled: runtime_spacetime_enabled,
            satiksme_runtime_spacetime_host: value("SATIKSME_RUNTIME_SPACETIME_HOST", "")
                .trim()
                .trim_end_matches('/')
                .into(),
            satiksme_runtime_spacetime_database: value("SATIKSME_RUNTIME_SPACETIME_DATABASE", "")
                .trim()
                .into(),
            satiksme_runtime_spacetime_oidc_issuer: value(
                "SATIKSME_RUNTIME_SPACETIME_OIDC_ISSUER",
                "",
            )
            .trim()
            .trim_end_matches('/')
            .into(),
            satiksme_runtime_spacetime_oidc_audience: value(
                "SATIKSME_RUNTIME_SPACETIME_OIDC_AUDIENCE",
                "",
            )
            .trim()
            .into(),
            satiksme_runtime_spacetime_jwt_private_key_file: value(
                "SATIKSME_RUNTIME_SPACETIME_JWT_PRIVATE_KEY_FILE",
                "",
            )
            .trim()
            .into(),
            satiksme_runtime_spacetime_token_ttl_sec: integer(
                "SATIKSME_RUNTIME_SPACETIME_TOKEN_TTL_SEC",
                15 * 60,
            )?,
            satiksme_runtime_spacetime_service_subject: value(
                "SATIKSME_RUNTIME_SPACETIME_SERVICE_SUBJECT",
                "service:satiksme-bot",
            )
            .trim()
            .into(),
            satiksme_runtime_spacetime_service_roles: value(
                "SATIKSME_RUNTIME_SPACETIME_SERVICE_ROLES",
                "satiksme_service",
            )
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .collect(),
            satiksme_live_viewer_window_sec: integer("SATIKSME_LIVE_VIEWER_WINDOW_SEC", 75)?,
            satiksme_live_viewer_grace_sec: integer("SATIKSME_LIVE_VIEWER_GRACE_SEC", 10)?,
            satiksme_live_transport_poll_base_sec: integer(
                "SATIKSME_LIVE_TRANSPORT_POLL_BASE_SEC",
                5,
            )?,
            satiksme_live_transport_poll_max_unchanged_sec: integer(
                "SATIKSME_LIVE_TRANSPORT_POLL_MAX_UNCHANGED_SEC",
                30,
            )?,
            report_dump_chat: value("REPORT_DUMP_CHAT", "@satiksme_bot_reports")
                .trim()
                .into(),
            reports_channel_url: value("REPORTS_CHANNEL_URL", "").trim().into(),
            catalog_mirror_dir: value("SATIKSME_CATALOG_MIRROR_DIR", "./data/catalog/source"),
            catalog_output_path: value(
                "SATIKSME_CATALOG_OUTPUT_PATH",
                "./data/catalog/generated/catalog.json",
            ),
            catalog_refresh_hours: integer("SATIKSME_CATALOG_REFRESH_HOURS", 24)?,
            cleanup_interval_minutes: integer("SATIKSME_CLEANUP_INTERVAL_MINUTES", 10)?,
            live_vehicles_source_url: value(
                "SATIKSME_LIVE_VEHICLES_SOURCE_URL",
                "https://www.saraksti.lv/gpsdata.ashx?gps",
            )
            .trim()
            .into(),
            source_stops_url: value(
                "SATIKSME_SOURCE_STOPS_URL",
                "https://www.saraksti.lv/riga/stops.txt",
            ),
            source_routes_url: value(
                "SATIKSME_SOURCE_ROUTES_URL",
                "https://www.saraksti.lv/riga/routes.txt",
            ),
            source_gtfs_url: value(
                "SATIKSME_SOURCE_GTFS_URL",
                "https://data.gov.lv/dati/dataset/00000000-0000-4000-8000-000000000000/resource/00000000-0000-4000-8000-000000000000/download/marsrutusaraksti08_2026.zip",
            ),
        };
        cfg.normalize_common()?;
        Ok(cfg)
    }
    pub fn normalize(&mut self) -> Result<()> {
        self.normalize_common()?;
        self.validate_public()
    }
    pub fn location(&self) -> Result<chrono_tz::Tz> {
        // TZ=Local is not an IANA zone: Go falls back to UTC on our Unix hosts.
        let name = if self.timezone == "Local" {
            "UTC"
        } else {
            &self.timezone
        };
        name.parse()
            .map_err(|_| format!("invalid TZ: unknown time zone {}", self.timezone).into())
    }
    fn normalize_common(&mut self) -> Result<()> {
        let cfg = self;
        if cfg.http_timeout_sec <= cfg.long_poll_timeout {
            cfg.http_timeout_sec = cfg.long_poll_timeout.wrapping_add(10);
        }
        cfg.location()?;
        if !(1..=65535).contains(&cfg.satiksme_web_port) {
            return Err(format!(
                "SATIKSME_WEB_PORT must be between 1 and 65535, got {}",
                cfg.satiksme_web_port
            )
            .into());
        }
        if cfg.satiksme_web_telegram_auth_max_age_sec <= 0 {
            return Err("SATIKSME_WEB_TELEGRAM_AUTH_MAX_AGE_SEC must be positive".into());
        }
        if cfg.satiksme_web_telegram_auth_state_ttl_sec <= 0 {
            return Err("SATIKSME_WEB_TELEGRAM_AUTH_STATE_TTL_SEC must be positive".into());
        }
        if cfg.satiksme_web_bundle_dir.is_empty() {
            let parent = go_dir(cfg.catalog_output_path.trim());
            cfg.satiksme_web_bundle_dir = if parent == "." {
                "./data/public-bundles".into()
            } else {
                Path::new(&go_dir(&parent))
                    .join("public-bundles")
                    .to_string_lossy()
                    .into_owned()
            };
        }

        if cfg.satiksme_web_live_snapshot_dir.is_empty() {
            cfg.satiksme_web_live_snapshot_dir = Path::new(&cfg.satiksme_web_bundle_dir)
                .join("transport/live")
                .to_string_lossy()
                .into_owned();
        }
        if cfg.catalog_refresh_hours <= 0 {
            cfg.catalog_refresh_hours = 24;
        }
        if cfg.cleanup_interval_minutes <= 0 {
            cfg.cleanup_interval_minutes = 10;
        }
        if cfg.satiksme_live_viewer_window_sec <= 0 {
            cfg.satiksme_live_viewer_window_sec = 75;
        }
        if cfg.satiksme_live_viewer_grace_sec <= 0 {
            cfg.satiksme_live_viewer_grace_sec = 10;
        }
        if cfg.satiksme_live_transport_poll_base_sec <= 0 {
            cfg.satiksme_live_transport_poll_base_sec = 5;
        }
        cfg.satiksme_live_transport_poll_max_unchanged_sec = cfg
            .satiksme_live_transport_poll_max_unchanged_sec
            .max(cfg.satiksme_live_transport_poll_base_sec);
        cfg.analyzer.normalize()?;
        if cfg.reports_channel_url.is_empty() && cfg.report_dump_chat.starts_with('@') {
            cfg.reports_channel_url = format!(
                "https://t.me/{}",
                cfg.report_dump_chat
                    .strip_prefix('@')
                    .unwrap_or(&cfg.report_dump_chat)
            );
        }
        cfg.catalog_mirror_dir = clean_path(&cfg.catalog_mirror_dir);
        cfg.catalog_output_path = clean_path(&cfg.catalog_output_path);
        cfg.satiksme_web_bundle_dir = clean_path(&cfg.satiksme_web_bundle_dir);
        cfg.satiksme_web_live_snapshot_dir = clean_path(&cfg.satiksme_web_live_snapshot_dir);
        if cfg.satiksme_web_spacetime_enabled {
            if !cfg.satiksme_web_enabled {
                return Err(
                    "SATIKSME_WEB_SPACETIME_ENABLED requires SATIKSME_WEB_ENABLED=true".into(),
                );
            }
            if !cfg.satiksme_runtime_spacetime_enabled {
                return Err("SATIKSME_WEB_SPACETIME_ENABLED requires SATIKSME_RUNTIME_SPACETIME_ENABLED=true".into());
            }
            required(
                &cfg.satiksme_web_spacetime_host,
                "SATIKSME_WEB_SPACETIME_HOST",
                "SATIKSME_WEB_SPACETIME_ENABLED",
            )?;
            required(
                &cfg.satiksme_web_spacetime_database,
                "SATIKSME_WEB_SPACETIME_DATABASE",
                "SATIKSME_WEB_SPACETIME_ENABLED",
            )?;
            required(
                &cfg.satiksme_web_spacetime_jwt_private_key_file,
                "SATIKSME_WEB_SPACETIME_JWT_PRIVATE_KEY_FILE",
                "SATIKSME_WEB_SPACETIME_ENABLED",
            )?;
            required(
                &cfg.satiksme_web_spacetime_oidc_audience,
                "SATIKSME_WEB_SPACETIME_OIDC_AUDIENCE",
                "SATIKSME_WEB_SPACETIME_ENABLED",
            )?;
            token_ttl(
                cfg.satiksme_web_spacetime_token_ttl_sec,
                "SATIKSME_WEB_SPACETIME_TOKEN_TTL_SEC",
            )?;
        }
        if cfg.satiksme_web_spacetime_direct_only && !cfg.satiksme_web_spacetime_enabled {
            return Err(
                "SATIKSME_WEB_SPACETIME_DIRECT_ONLY requires SATIKSME_WEB_SPACETIME_ENABLED=true"
                    .into(),
            );
        }
        if cfg.satiksme_runtime_spacetime_enabled {
            if cfg.satiksme_runtime_spacetime_host.is_empty() {
                cfg.satiksme_runtime_spacetime_host = cfg.satiksme_web_spacetime_host.clone();
            }
            if cfg.satiksme_runtime_spacetime_database.is_empty() {
                cfg.satiksme_runtime_spacetime_database =
                    cfg.satiksme_web_spacetime_database.clone();
            }
            if cfg.satiksme_runtime_spacetime_oidc_issuer.is_empty() {
                cfg.satiksme_runtime_spacetime_oidc_issuer =
                    cfg.satiksme_web_spacetime_oidc_issuer.clone();
            }
            if cfg.satiksme_runtime_spacetime_oidc_audience.is_empty() {
                cfg.satiksme_runtime_spacetime_oidc_audience =
                    cfg.satiksme_web_spacetime_oidc_audience.clone();
            }
            if cfg
                .satiksme_runtime_spacetime_jwt_private_key_file
                .is_empty()
            {
                cfg.satiksme_runtime_spacetime_jwt_private_key_file =
                    cfg.satiksme_web_spacetime_jwt_private_key_file.clone();
            }
            required(
                &cfg.satiksme_runtime_spacetime_host,
                "SATIKSME_RUNTIME_SPACETIME_HOST",
                "SATIKSME_RUNTIME_SPACETIME_ENABLED",
            )?;
            required(
                &cfg.satiksme_runtime_spacetime_database,
                "SATIKSME_RUNTIME_SPACETIME_DATABASE",
                "SATIKSME_RUNTIME_SPACETIME_ENABLED",
            )?;
            required(
                &cfg.satiksme_runtime_spacetime_jwt_private_key_file,
                "SATIKSME_RUNTIME_SPACETIME_JWT_PRIVATE_KEY_FILE",
                "SATIKSME_RUNTIME_SPACETIME_ENABLED",
            )?;
            required(
                &cfg.satiksme_runtime_spacetime_oidc_audience,
                "SATIKSME_RUNTIME_SPACETIME_OIDC_AUDIENCE",
                "SATIKSME_RUNTIME_SPACETIME_ENABLED",
            )?;
            token_ttl(
                cfg.satiksme_runtime_spacetime_token_ttl_sec,
                "SATIKSME_RUNTIME_SPACETIME_TOKEN_TTL_SEC",
            )?;
            if cfg.satiksme_runtime_spacetime_service_roles.is_empty() {
                cfg.satiksme_runtime_spacetime_service_roles
                    .push("satiksme_service".into());
            }
        }
        Ok(())
    }
    fn validate_public(&self) -> Result<()> {
        let cfg = self;
        if cfg.bot_token.is_empty() {
            return Err("BOT_TOKEN is required".into());
        }
        if cfg.satiksme_web_enabled {
            required(
                &cfg.satiksme_web_public_base_url,
                "SATIKSME_WEB_PUBLIC_BASE_URL",
                "SATIKSME_WEB_ENABLED",
            )?;
            required(
                &cfg.satiksme_web_session_secret_file,
                "SATIKSME_WEB_SESSION_SECRET_FILE",
                "SATIKSME_WEB_ENABLED",
            )?;
            required(
                &cfg.satiksme_web_telegram_bot_username,
                "SATIKSME_WEB_TELEGRAM_BOT_USERNAME",
                "SATIKSME_WEB_ENABLED",
            )?;
        }
        Ok(())
    }
}
pub(crate) fn required(value: &str, name: &str, when: &str) -> Result<()> {
    if value.is_empty() {
        Err(format!("{name} is required when {when}=true").into())
    } else {
        Ok(())
    }
}
fn token_ttl(value: i64, name: &str) -> Result<()> {
    if value <= 0 {
        Err(format!("{name} must be positive, got {value}").into())
    } else if value > 86400 {
        Err(format!("{name} must be at most 86400, got {value}").into())
    } else {
        Ok(())
    }
}
pub(crate) fn value(name: &str, default: &str) -> String {
    env::var(name)
        .ok()
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| default.into())
}
pub(crate) fn integer(name: &str, default: i64) -> Result<i64> {
    let v = value(name, "");
    if v.is_empty() {
        Ok(default)
    } else {
        v.parse()
            .map_err(|_| format!("{name} must be an integer, got {v:?}").into())
    }
}
pub(crate) fn boolean(name: &str, default: bool) -> Result<bool> {
    let v = value(name, "");
    if v.is_empty() {
        return Ok(default);
    }
    match v.trim().to_lowercase().as_str() {
        "1" | "true" | "yes" | "on" => Ok(true),
        "0" | "false" | "no" | "off" => Ok(false),
        _ => Err(format!("{name} must be a boolean, got {v:?}").into()),
    }
}

pub fn clean_path(raw: &str) -> String {
    let path = Path::new(raw);
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                if out.file_name().is_some_and(|v| v != "..") {
                    out.pop();
                } else if !out.has_root() {
                    out.push("..");
                }
            }
            other => out.push(other.as_os_str()),
        }
    }
    if out.as_os_str().is_empty() {
        ".".into()
    } else {
        out.to_string_lossy().into_owned()
    }
}

fn go_dir(path: &str) -> String {
    clean_path(path.rfind('/').map(|index| &path[..=index]).unwrap_or(""))
}
