use crate::Result;
use serde::Serialize;
use std::{
    env,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug, Default, Serialize)]
pub struct Config {
    #[serde(rename = "BotToken")]
    pub bot_token: String,
    #[serde(rename = "SingleInstanceLockPath")]
    pub single_instance_lock_path: String,
    #[serde(rename = "Timezone")]
    pub timezone: String,
    #[serde(rename = "ScheduleDir")]
    pub schedule_dir: String,
    #[serde(rename = "TrainRuntimeCachePath")]
    pub train_runtime_cache_path: String,
    #[serde(rename = "LongPollTimeout")]
    pub long_poll_timeout: i64,
    #[serde(rename = "HTTPTimeoutSec")]
    pub http_timeout_sec: i64,
    #[serde(rename = "DataRetentionHrs")]
    pub data_retention_hrs: i64,
    #[serde(rename = "CooldownMin")]
    pub cooldown_min: i64,
    #[serde(rename = "DedupeSec")]
    pub dedupe_sec: i64,
    #[serde(rename = "TrainWebEnabled")]
    pub train_web_enabled: bool,
    #[serde(rename = "TrainWebBindAddr")]
    pub train_web_bind_addr: String,
    #[serde(rename = "TrainWebPort")]
    pub train_web_port: i64,
    #[serde(rename = "TrainWebPublicBaseURL")]
    pub train_web_public_base_url: String,
    #[serde(rename = "TrainWebSSOEnabled")]
    pub train_web_sso_enabled: bool,
    #[serde(rename = "TrainWebSessionSecretFile")]
    pub train_web_session_secret_file: String,
    #[serde(rename = "TrainWebTelegramClientID")]
    pub train_web_telegram_client_id: String,
    #[serde(rename = "TrainWebTelegramAuthMaxAgeSec")]
    pub train_web_telegram_auth_max_age_sec: i64,
    #[serde(rename = "TrainWebTelegramAuthStateTTLSec")]
    pub train_web_telegram_auth_state_ttl_sec: i64,
    #[serde(rename = "TrainWebTestLoginEnabled")]
    pub train_web_test_login_enabled: bool,
    #[serde(rename = "TrainWebTestUserID")]
    pub train_web_test_user_id: i64,
    #[serde(rename = "TrainWebTestTicketSecretFile")]
    pub train_web_test_ticket_secret_file: String,
    #[serde(rename = "TrainWebTestTicketTTLSec")]
    pub train_web_test_ticket_ttl_sec: i64,
    #[serde(rename = "TrainWebSpacetimeHost")]
    pub train_web_spacetime_host: String,
    #[serde(rename = "TrainWebSpacetimeDatabase")]
    pub train_web_spacetime_database: String,
    #[serde(rename = "TrainWebSpacetimeOIDCIssuer")]
    pub train_web_spacetime_oidc_issuer: String,
    #[serde(rename = "TrainWebSpacetimeOIDCAudience")]
    pub train_web_spacetime_oidc_audience: String,
    #[serde(rename = "TrainWebSpacetimeJWTPrivateKeyFile")]
    pub train_web_spacetime_jwt_private_key_file: String,
    #[serde(rename = "TrainWebSpacetimeTokenTTLSec")]
    pub train_web_spacetime_token_ttl_sec: i64,
    #[serde(rename = "TrainWebPublicEdgeCacheEnabled")]
    pub train_web_public_edge_cache_enabled: bool,
    #[serde(rename = "TrainWebPublicEdgeCacheTTLSec")]
    pub train_web_public_edge_cache_ttl_sec: i64,
    #[serde(rename = "TrainWebPublicEdgeCacheStateFile")]
    pub train_web_public_edge_cache_state_file: String,
    #[serde(rename = "TrainWebBundleDir")]
    pub train_web_bundle_dir: String,
    #[serde(rename = "TrainRuntimeSpacetimeHost")]
    pub train_runtime_spacetime_host: String,
    #[serde(rename = "TrainRuntimeSpacetimeDatabase")]
    pub train_runtime_spacetime_database: String,
    #[serde(rename = "TrainRuntimeSpacetimeOIDCIssuer")]
    pub train_runtime_spacetime_oidc_issuer: String,
    #[serde(rename = "TrainRuntimeSpacetimeOIDCAudience")]
    pub train_runtime_spacetime_oidc_audience: String,
    #[serde(rename = "TrainRuntimeSpacetimeJWTPrivateKeyFile")]
    pub train_runtime_spacetime_jwt_private_key_file: String,
    #[serde(rename = "TrainRuntimeSpacetimeTokenTTLSec")]
    pub train_runtime_spacetime_token_ttl_sec: i64,
    #[serde(rename = "TrainRuntimeSpacetimeServiceSubject")]
    pub train_runtime_spacetime_service_subject: String,
    #[serde(rename = "TrainRuntimeSpacetimeServiceRoles")]
    pub train_runtime_spacetime_service_roles: Vec<String>,
    #[serde(rename = "ExternalTrainMapEnabled")]
    pub external_train_map_enabled: bool,
    #[serde(rename = "ExternalTrainMapBaseURL")]
    pub external_train_map_base_url: String,
    #[serde(rename = "ExternalTrainMapWsURL")]
    pub external_train_map_ws_url: String,
    #[serde(rename = "FeatureStationCheckin")]
    pub feature_station_checkin: bool,
    #[serde(rename = "ScraperViviGTFSURL")]
    pub scraper_vivi_gtfsurl: String,
    #[serde(rename = "ScraperExecutable")]
    pub scraper_executable: String,
    #[serde(rename = "ScraperDailyHour")]
    pub scraper_daily_hour: i64,
    #[serde(rename = "ScraperMinTrains")]
    pub scraper_min_trains: i64,
    #[serde(rename = "ScraperOutputDir")]
    pub scraper_output_dir: String,
    #[serde(rename = "ScraperUserAgent")]
    pub scraper_user_agent: String,
    #[serde(rename = "RuntimeSnapshotGCEnabled")]
    pub runtime_snapshot_gc_enabled: bool,
    #[serde(rename = "ReportDumpChatID")]
    pub report_dump_chat_id: i64,
    #[serde(skip)]
    pub commit: Option<&'static str>,
    #[serde(skip)]
    pub build_time: Option<&'static str>,
    #[serde(skip)]
    pub dirty: Option<&'static str>,
    #[serde(skip)]
    pub release_id: Option<&'static str>,
    #[serde(skip)]
    pub source_sha256: Option<&'static str>,
}

impl Config {
    pub fn load() -> Result<Self> {
        let mut cfg = Self {
            bot_token: env("BOT_TOKEN", ""),
            single_instance_lock_path: env("SINGLE_INSTANCE_LOCK_PATH", "").trim().to_string(),
            timezone: env("TZ", "Europe/Riga"),
            schedule_dir: env("SCHEDULE_DIR", "./data/schedules"),
            train_runtime_cache_path: env("TRAIN_RUNTIME_CACHE_PATH", "").trim().to_string(),
            long_poll_timeout: integer("LONG_POLL_TIMEOUT", 30)?,
            http_timeout_sec: integer("HTTP_TIMEOUT_SEC", 15)?,
            data_retention_hrs: integer("DATA_RETENTION_HOURS", 24)?,
            cooldown_min: integer("REPORT_COOLDOWN_MINUTES", 3)?,
            dedupe_sec: integer("REPORT_DEDUPE_SECONDS", 90)?,
            train_web_enabled: boolean("TRAIN_WEB_ENABLED", false)?,
            train_web_sso_enabled: boolean("TRAIN_WEB_SSO_ENABLED", false)?,
            train_web_bind_addr: env("TRAIN_WEB_BIND_ADDR", "127.0.0.1"),
            train_web_port: integer("TRAIN_WEB_PORT", 9317)?,
            train_web_public_base_url: env("TRAIN_WEB_PUBLIC_BASE_URL", "")
                .trim()
                .to_string()
                .trim_end_matches('/')
                .to_string(),
            train_web_session_secret_file: env("TRAIN_WEB_SESSION_SECRET_FILE", "")
                .trim()
                .to_string(),
            train_web_telegram_client_id: env("TRAIN_WEB_TELEGRAM_CLIENT_ID", "")
                .trim()
                .to_string(),
            train_web_telegram_auth_max_age_sec: integer(
                "TRAIN_WEB_TELEGRAM_AUTH_MAX_AGE_SEC",
                300,
            )?,
            train_web_telegram_auth_state_ttl_sec: integer(
                "TRAIN_WEB_TELEGRAM_AUTH_STATE_TTL_SEC",
                600,
            )?,
            train_web_test_login_enabled: boolean("TRAIN_WEB_TEST_LOGIN_ENABLED", false)?,
            train_web_test_user_id: integer("TRAIN_WEB_TEST_USER_ID", 0)?,
            train_web_test_ticket_secret_file: env("TRAIN_WEB_TEST_TICKET_SECRET_FILE", "")
                .trim()
                .to_string(),
            train_web_test_ticket_ttl_sec: integer("TRAIN_WEB_TEST_TICKET_TTL_SEC", 60)?,
            train_web_spacetime_host: env("TRAIN_WEB_SPACETIME_HOST", "")
                .trim()
                .to_string()
                .trim_end_matches('/')
                .to_string(),
            train_web_spacetime_database: env("TRAIN_WEB_SPACETIME_DATABASE", "")
                .trim()
                .to_string(),
            train_web_spacetime_oidc_issuer: env("TRAIN_WEB_SPACETIME_OIDC_ISSUER", "")
                .trim()
                .to_string()
                .trim_end_matches('/')
                .to_string(),
            train_web_spacetime_oidc_audience: env(
                "TRAIN_WEB_SPACETIME_OIDC_AUDIENCE",
                "train-bot-web",
            )
            .trim()
            .to_string(),
            train_web_spacetime_jwt_private_key_file: env(
                "TRAIN_WEB_SPACETIME_JWT_PRIVATE_KEY_FILE",
                "",
            )
            .trim()
            .to_string(),
            train_web_spacetime_token_ttl_sec: integer(
                "TRAIN_WEB_SPACETIME_TOKEN_TTL_SEC",
                24 * 60 * 60,
            )?,
            train_web_public_edge_cache_enabled: boolean(
                "TRAIN_WEB_PUBLIC_EDGE_CACHE_ENABLED",
                false,
            )?,
            train_web_public_edge_cache_ttl_sec: integer(
                "TRAIN_WEB_PUBLIC_EDGE_CACHE_TTL_SEC",
                30 * 24 * 60 * 60,
            )?,
            train_web_public_edge_cache_state_file: env(
                "TRAIN_WEB_PUBLIC_EDGE_CACHE_STATE_FILE",
                "",
            )
            .trim()
            .to_string(),
            train_web_bundle_dir: env("TRAIN_WEB_BUNDLE_DIR", "").trim().to_string(),
            train_runtime_spacetime_host: env("TRAIN_RUNTIME_SPACETIME_HOST", "")
                .trim()
                .to_string()
                .trim_end_matches('/')
                .to_string(),
            train_runtime_spacetime_database: env("TRAIN_RUNTIME_SPACETIME_DATABASE", "")
                .trim()
                .to_string(),
            train_runtime_spacetime_oidc_issuer: env("TRAIN_RUNTIME_SPACETIME_OIDC_ISSUER", "")
                .trim()
                .to_string()
                .trim_end_matches('/')
                .to_string(),
            train_runtime_spacetime_oidc_audience: env(
                "TRAIN_RUNTIME_SPACETIME_OIDC_AUDIENCE",
                "train-bot-web",
            )
            .trim()
            .to_string(),
            train_runtime_spacetime_jwt_private_key_file: env(
                "TRAIN_RUNTIME_SPACETIME_JWT_PRIVATE_KEY_FILE",
                "",
            )
            .trim()
            .to_string(),
            train_runtime_spacetime_token_ttl_sec: integer(
                "TRAIN_RUNTIME_SPACETIME_TOKEN_TTL_SEC",
                15 * 60,
            )?,
            train_runtime_spacetime_service_subject: env(
                "TRAIN_RUNTIME_SPACETIME_SERVICE_SUBJECT",
                "service:train-bot",
            )
            .trim()
            .to_string(),
            train_runtime_spacetime_service_roles: env(
                "TRAIN_RUNTIME_SPACETIME_SERVICE_ROLES",
                "train_service",
            )
            .split(',')
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .map(str::to_string)
            .collect(),
            external_train_map_enabled: boolean("EXTERNAL_TRAINMAP_ENABLED", true)?,
            external_train_map_base_url: env(
                "EXTERNAL_TRAINMAP_BASE_URL",
                "https://trainmap.vivi.lv",
            )
            .trim()
            .to_string()
            .trim_end_matches('/')
            .to_string(),
            external_train_map_ws_url: env("EXTERNAL_TRAINMAP_WS_URL", "wss://trainmap.pv.lv/ws")
                .trim()
                .to_string(),
            feature_station_checkin: boolean("FEATURE_STATION_CHECKIN", true)?,
            scraper_vivi_gtfsurl: env(
                "SCRAPER_VIVI_GTFS_URL",
                "https://www.vivi.lv/uploads/GTFS.zip",
            ),
            scraper_executable: env("SCRAPER_EXECUTABLE", "/usr/local/bin/train-scrape"),
            scraper_daily_hour: integer("SCRAPER_DAILY_HOUR", 3)?,
            scraper_min_trains: integer("SCRAPER_MIN_TRAINS", 1)?,
            scraper_output_dir: env("SCRAPER_OUTPUT_DIR", "").trim().to_string(),
            scraper_user_agent: env("SCRAPER_USER_AGENT", "telegram-train-bot-scraper/1.0"),
            runtime_snapshot_gc_enabled: boolean("TRAIN_RUNTIME_SNAPSHOT_GC_ENABLED", false)?,
            report_dump_chat_id: integer("REPORT_DUMP_CHAT_ID", 0)?,
            commit: None,
            build_time: None,
            dirty: None,
            release_id: None,
            source_sha256: None,
        };
        if cfg.bot_token.is_empty() {
            return Err("BOT_TOKEN is required".into());
        }
        if cfg.http_timeout_sec <= cfg.long_poll_timeout {
            cfg.http_timeout_sec = cfg.long_poll_timeout.wrapping_add(10);
        }
        if cfg.timezone != "Local" {
            cfg.timezone
                .parse::<chrono_tz::Tz>()
                .map_err(|_| format!("invalid TZ: unknown time zone {}", cfg.timezone))?;
        }
        cfg.scraper_min_trains = cfg.scraper_min_trains.max(1);
        if !(0..=23).contains(&cfg.scraper_daily_hour) {
            cfg.scraper_daily_hour = 3;
        }
        if !(1..=65535).contains(&cfg.train_web_port) {
            return Err(format!(
                "TRAIN_WEB_PORT must be between 1 and 65535, got {}",
                cfg.train_web_port
            )
            .into());
        }
        positive(
            "TRAIN_WEB_TELEGRAM_AUTH_MAX_AGE_SEC",
            cfg.train_web_telegram_auth_max_age_sec,
        )?;
        positive(
            "TRAIN_WEB_TELEGRAM_AUTH_STATE_TTL_SEC",
            cfg.train_web_telegram_auth_state_ttl_sec,
        )?;
        if cfg.train_web_enabled {
            for (key, value) in [
                ("TRAIN_WEB_PUBLIC_BASE_URL", &cfg.train_web_public_base_url),
                (
                    "TRAIN_WEB_SESSION_SECRET_FILE",
                    &cfg.train_web_session_secret_file,
                ),
                ("TRAIN_WEB_SPACETIME_HOST", &cfg.train_web_spacetime_host),
                (
                    "TRAIN_WEB_SPACETIME_DATABASE",
                    &cfg.train_web_spacetime_database,
                ),
                (
                    "TRAIN_WEB_SPACETIME_JWT_PRIVATE_KEY_FILE",
                    &cfg.train_web_spacetime_jwt_private_key_file,
                ),
                (
                    "TRAIN_WEB_SPACETIME_OIDC_AUDIENCE",
                    &cfg.train_web_spacetime_oidc_audience,
                ),
            ] {
                if value.is_empty() {
                    return Err(format!("{key} is required when TRAIN_WEB_ENABLED=true").into());
                }
            }
            token_ttl(
                "TRAIN_WEB_SPACETIME_TOKEN_TTL_SEC",
                cfg.train_web_spacetime_token_ttl_sec,
            )?;
        }
        if cfg.train_web_test_login_enabled && !cfg.train_web_enabled {
            return Err("TRAIN_WEB_TEST_LOGIN_ENABLED requires TRAIN_WEB_ENABLED=true".into());
        }
        if cfg.train_web_test_login_enabled {
            if cfg.train_web_test_user_id <= 0 {
                return Err("TRAIN_WEB_TEST_USER_ID must be positive when TRAIN_WEB_TEST_LOGIN_ENABLED=true".into());
            }
            if cfg.train_web_test_ticket_secret_file.is_empty() {
                return Err("TRAIN_WEB_TEST_TICKET_SECRET_FILE is required when TRAIN_WEB_TEST_LOGIN_ENABLED=true".into());
            }
            positive(
                "TRAIN_WEB_TEST_TICKET_TTL_SEC",
                cfg.train_web_test_ticket_ttl_sec,
            )?;
        }
        if cfg.train_web_public_edge_cache_enabled && !cfg.train_web_enabled {
            return Err(
                "TRAIN_WEB_PUBLIC_EDGE_CACHE_ENABLED requires TRAIN_WEB_ENABLED=true".into(),
            );
        }
        positive(
            "TRAIN_WEB_PUBLIC_EDGE_CACHE_TTL_SEC",
            cfg.train_web_public_edge_cache_ttl_sec,
        )?;
        let state_dir = runtime_state_dir(&cfg.schedule_dir);
        for (value, filename) in [
            (
                &mut cfg.train_web_public_edge_cache_state_file,
                "train-bot.public-edge-cache.json",
            ),
            (&mut cfg.train_runtime_cache_path, "train-runtime-cache.db"),
            (&mut cfg.train_web_bundle_dir, "public-bundles"),
            (&mut cfg.single_instance_lock_path, "train-bot.lock"),
        ] {
            if value.is_empty() {
                *value = state_dir.join(filename).to_string_lossy().into_owned();
            }
        }
        for (key, value) in [
            (
                "TRAIN_RUNTIME_SPACETIME_HOST",
                &cfg.train_runtime_spacetime_host,
            ),
            (
                "TRAIN_RUNTIME_SPACETIME_DATABASE",
                &cfg.train_runtime_spacetime_database,
            ),
            (
                "TRAIN_RUNTIME_SPACETIME_JWT_PRIVATE_KEY_FILE",
                &cfg.train_runtime_spacetime_jwt_private_key_file,
            ),
            (
                "TRAIN_RUNTIME_SPACETIME_OIDC_AUDIENCE",
                &cfg.train_runtime_spacetime_oidc_audience,
            ),
        ] {
            if value.is_empty() {
                return Err(format!("{key} is required").into());
            }
        }
        token_ttl(
            "TRAIN_RUNTIME_SPACETIME_TOKEN_TTL_SEC",
            cfg.train_runtime_spacetime_token_ttl_sec,
        )?;
        if cfg.train_runtime_spacetime_service_roles.is_empty() {
            cfg.train_runtime_spacetime_service_roles
                .push("train_service".into());
        }
        if cfg.external_train_map_enabled {
            for (key, value) in [
                (
                    "EXTERNAL_TRAINMAP_BASE_URL",
                    &cfg.external_train_map_base_url,
                ),
                ("EXTERNAL_TRAINMAP_WS_URL", &cfg.external_train_map_ws_url),
            ] {
                if value.is_empty() {
                    return Err(
                        format!("{key} is required when EXTERNAL_TRAINMAP_ENABLED=true").into(),
                    );
                }
            }
        }
        Ok(cfg)
    }
}

fn env(key: &str, fallback: &str) -> String {
    env::var(key)
        .ok()
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| fallback.into())
}
fn integer(key: &str, fallback: i64) -> Result<i64> {
    let value = env(key, "");
    if value.is_empty() {
        return Ok(fallback);
    }
    value
        .parse()
        .map_err(|_| format!("{key} must be an integer, got {value:?}").into())
}
fn boolean(key: &str, fallback: bool) -> Result<bool> {
    let value = env(key, "");
    if value.is_empty() {
        return Ok(fallback);
    }
    match value.trim().to_lowercase().as_str() {
        "1" | "true" | "yes" | "on" => Ok(true),
        "0" | "false" | "no" | "off" => Ok(false),
        _ => Err(format!("{key} must be a boolean, got {value:?}").into()),
    }
}
fn positive(key: &str, value: i64) -> Result<()> {
    if value <= 0 {
        Err(format!("{key} must be positive, got {value}").into())
    } else {
        Ok(())
    }
}
fn token_ttl(key: &str, value: i64) -> Result<()> {
    positive(key, value)?;
    if value > 86400 {
        return Err(format!("{key} must be at most 86400, got {value}").into());
    }
    Ok(())
}
fn runtime_state_dir(schedule: &str) -> PathBuf {
    // filepath.Dir removes the final component before cleaning its parent.
    let raw = schedule.trim();
    let parent = match raw.rfind('/') {
        Some(0) => "/",
        Some(index) => &raw[..index],
        None => return PathBuf::from("data"),
    };
    let mut clean = PathBuf::new();
    for part in Path::new(parent).components() {
        use std::path::Component;
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                if clean.file_name().is_some_and(|v| v != "..") {
                    clean.pop();
                } else if !clean.has_root() {
                    clean.push("..");
                }
            }
            other => clean.push(other.as_os_str()),
        }
    }
    if clean.as_os_str().is_empty() {
        PathBuf::from("data")
    } else {
        clean
    }
}

#[cfg(test)]
mod tests {
    use super::Config;

    #[test]
    fn baked_metadata_defaults_none_and_skips_json() {
        let absent = Config::default();
        assert!(
            absent.commit.is_none()
                && absent.build_time.is_none()
                && absent.dirty.is_none()
                && absent.release_id.is_none()
                && absent.source_sha256.is_none()
        );
        let mut populated = absent.clone();
        populated.commit = Some("");
        populated.build_time = Some("2026-10-11T00:00:01Z");
        populated.dirty = Some("clean");
        populated.release_id = Some("release-a");
        populated.source_sha256 = Some("ab");
        for value in [
            serde_json::to_value(absent).unwrap(),
            serde_json::to_value(populated).unwrap(),
        ] {
            for key in ["commit", "build_time", "dirty", "release_id", "source_sha256"] {
                assert!(value.get(key).is_none(), "{key}");
            }
        }
    }
}
