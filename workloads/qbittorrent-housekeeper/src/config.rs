use anyhow::{Context, Result, ensure};
use std::{env, fs, time::Duration};

pub struct Config {
    pub url: String,
    pub username: String,
    pub password: String,
    pub download_path: String,
    pub soft_cap: i64,
    pub min_age: Duration,
    pub min_ratio: f64,
    pub poll_interval: Duration,
    pub request_timeout: Duration,
    pub health_addr: String,
    pub health_max_age: Duration,
}

fn value(key: &str, fallback: &str) -> String {
    env::var(key)
        .ok()
        .filter(|v| !v.trim().is_empty())
        .map_or_else(|| fallback.to_owned(), |v| v.trim().to_owned())
}

impl Config {
    pub fn load() -> Result<Self> {
        let username = value("QBITTORRENT_USERNAME", "");
        let password_file = value("QBITTORRENT_PASSWORD_FILE", "");
        ensure!(
            username.is_empty() == password_file.is_empty(),
            "QBITTORRENT_USERNAME and QBITTORRENT_PASSWORD_FILE must be configured together"
        );
        let password = if username.is_empty() {
            String::new()
        } else {
            let password = fs::read_to_string(password_file)
                .context("read qBittorrent password file")?
                .trim_end_matches(['\r', '\n'])
                .to_owned();
            ensure!(!password.is_empty(), "qBittorrent password file is empty");
            password
        };
        let cfg = Self {
            url: value("QBITTORRENT_URL", "http://qbittorrent:8080"),
            username,
            password,
            download_path: value("DOWNLOAD_PATH", "/downloads"),
            soft_cap: value("SOFT_CAP_BYTES", "25769803776")
                .parse()
                .context("parse SOFT_CAP_BYTES")?,
            min_ratio: value("MIN_RATIO", "1.0")
                .parse()
                .context("parse MIN_RATIO")?,
            min_age: duration("MIN_COMPLETED_AGE", "168h", true)?,
            poll_interval: duration("POLL_INTERVAL", "30s", false)?,
            request_timeout: duration("REQUEST_TIMEOUT", "10s", false)?,
            health_addr: value("HEALTH_ADDR", ":9091"),
            health_max_age: duration("HEALTH_MAX_AGE", "2m", false)?,
        };
        ensure!(
            cfg.download_path.starts_with('/') && clean_path(&cfg.download_path) != "/",
            "DOWNLOAD_PATH must be an absolute dedicated directory, not the filesystem root"
        );
        ensure!(cfg.soft_cap > 0, "SOFT_CAP_BYTES must be positive");
        ensure!(
            cfg.min_ratio.is_finite() && cfg.min_ratio >= 0.0,
            "MIN_RATIO must be a finite non-negative number"
        );
        ensure!(
            cfg.request_timeout.as_nanos() <= i64::MAX as u128 / 8,
            "REQUEST_TIMEOUT is too large"
        );
        Ok(cfg)
    }
}

fn duration(key: &str, fallback: &str, allow_zero: bool) -> Result<Duration> {
    let raw = value(key, fallback);
    let nanos = go_duration(&raw).with_context(|| format!("parse {key}"))?;
    ensure!(
        nanos > 0 || (allow_zero && nanos == 0),
        "{key} must {}",
        if allow_zero {
            "not be negative"
        } else {
            "be positive"
        }
    );
    Ok(Duration::from_nanos(nanos as u64))
}

// Keep Go's duration grammar for existing env files (including compound units).
fn go_duration(raw: &str) -> Result<i64> {
    let negative = raw.starts_with('-');
    let mut rest = raw.strip_prefix(['+', '-']).unwrap_or(raw);
    if rest == "0" {
        return Ok(0);
    }
    ensure!(!rest.is_empty(), "invalid duration");
    let mut total = 0_u128;
    while !rest.is_empty() {
        let end = rest
            .find(|c: char| !c.is_ascii_digit() && c != '.')
            .unwrap_or(rest.len());
        let number = &rest[..end];
        ensure!(
            number.chars().any(|c| c.is_ascii_digit()),
            "invalid duration"
        );
        let mut parts = number.split('.');
        let whole = parts.next().unwrap();
        let fraction = parts.next().unwrap_or("");
        ensure!(parts.next().is_none(), "invalid duration");
        rest = &rest[end..];
        let (unit, scale) = [
            ("ns", 1_u128),
            ("us", 1_000),
            ("µs", 1_000),
            ("μs", 1_000),
            ("ms", 1_000_000),
            ("s", 1_000_000_000),
            ("m", 60_000_000_000),
            ("h", 3_600_000_000_000),
        ]
        .into_iter()
        .find(|(unit, _)| rest.starts_with(unit))
        .context("invalid duration unit")?;
        rest = &rest[unit.len()..];
        let whole = if whole.is_empty() {
            0
        } else {
            whole.parse::<u64>().context("duration overflow")? as u128
        };
        // Go retains a bounded fractional mantissa; extra digits cannot add a nanosecond.
        let fraction = &fraction[..fraction.len().min(18)];
        let fractional = if fraction.is_empty() {
            0
        } else {
            fraction.parse::<u128>()? * scale / 10_u128.pow(fraction.len() as u32)
        };
        total = total
            .checked_add(whole * scale + fractional)
            .context("duration overflow")?;
        ensure!(
            total <= i64::MAX as u128 + u128::from(negative),
            "duration overflow"
        );
    }
    if negative && total == i64::MAX as u128 + 1 {
        Ok(i64::MIN)
    } else if negative {
        Ok(-(total as i64))
    } else {
        Ok(total as i64)
    }
}

pub fn clean_path(path: &str) -> String {
    let mut parts = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            _ => parts.push(part),
        }
    }
    format!("/{}", parts.join("/"))
}
