//! Private-worker options. Durations retain Go's signed nanosecond representation.
use crate::{
    Result,
    config::{boolean, integer, required, value},
};
use serde::{Deserialize, Serialize};
use std::{fs, os::unix::fs::PermissionsExt};

const PREFIX: &str = "SATIKSME_CHAT_ANALYZER_";
const SECOND: i64 = 1_000_000_000;
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Options {
    pub enabled: bool,
    pub api_id: i64,
    pub api_hash: String,
    pub session_file: String,
    pub chat_id: String,
    pub poll_interval: i64,
    pub collection_page_size: i64,
    pub batch_limit: i64,
    pub max_message_age: i64,
    pub min_confidence: f64,
    pub dry_run: bool,
    pub process_start_minute: i64,
    pub process_end_minute: i64,
    pub process_interval: i64,
    pub model_provider: String,
    pub model_base_url: String,
    pub model_name: String,
    pub model_api_key: String,
    pub google_api_key: String,
    pub google_model_auto: bool,
    pub google_models_url: String,
    pub google_model_policy: String,
    pub model_timeout: i64,
    pub model_native_ollama: bool,
    pub model_call_delay: i64,
    pub retry_base_delay: i64,
    pub retry_max_delay: i64,
}
impl Options {
    pub(crate) fn read() -> Result<Self> {
        let enabled = boolean(&key("ENABLED"), false)?;
        let api_raw = secret("API_ID")?;
        let api_id = if api_raw.is_empty() {
            0
        } else {
            api_raw.parse().map_err(|_| "SATIKSME_CHAT_ANALYZER_API_ID or SATIKSME_CHAT_ANALYZER_API_ID_FILE must contain an integer")?
        };
        let api_hash = secret("API_HASH")?;
        let poll_interval = duration("POLL_INTERVAL", 30 * SECOND)?;
        let collection_page_size = integer(&key("COLLECTION_PAGE_SIZE"), 25)?;
        let batch_limit = integer(&key("BATCH_LIMIT"), 5)?;
        let max_message_age = duration("MAX_MESSAGE_AGE", 86400 * SECOND)?;
        let raw_confidence = value(&key("MIN_CONFIDENCE"), "");
        let min_confidence = if raw_confidence.is_empty() {
            0.82
        } else {
            parse_float(raw_confidence.trim()).ok_or_else(|| {
                format!(
                    "{} must be a number, got {:?}",
                    key("MIN_CONFIDENCE"),
                    raw_confidence
                )
            })?
        };
        let dry_run = boolean(&key("DRY_RUN"), true)?;
        let process_start_minute = clock("PROCESS_START", "08:00")?;
        let process_end_minute = clock("PROCESS_END", "20:00")?;
        if process_start_minute == process_end_minute {
            return Err("SATIKSME_CHAT_ANALYZER_PROCESS_END must differ from SATIKSME_CHAT_ANALYZER_PROCESS_START".into());
        }
        let process_interval = duration("PROCESS_INTERVAL", 300 * SECOND)?;
        let mut model_provider = value(&key("MODEL_PROVIDER"), "google")
            .trim()
            .to_lowercase();
        if model_provider.is_empty() {
            model_provider = "google".into();
        }
        let (base, name, auto) = model_defaults(&model_provider);
        let google_model_auto = boolean(&key("GOOGLE_MODEL_AUTO"), auto)?;
        let model_timeout = duration("MODEL_TIMEOUT", 180 * SECOND)?;
        let model_native_ollama = boolean(&key("MODEL_NATIVE_OLLAMA"), false)?;
        let model_call_delay = duration("MODEL_CALL_DELAY", 5 * SECOND)?;
        let retry_base_delay = duration("RETRY_BASE_DELAY", 60 * SECOND)?;
        let retry_max_delay = duration("RETRY_MAX_DELAY", 1800 * SECOND)?;
        let google_api_key = secret("GOOGLE_API_KEY")?;
        let mut model_api_key = secret("MODEL_API_KEY")?;
        if model_provider == "google" && model_api_key.is_empty() {
            model_api_key = google_api_key.clone();
        }
        Ok(Self {
            enabled,
            api_id,
            api_hash,
            session_file: value(&key("SESSION_FILE"), "./state/chat-analyzer.session")
                .trim()
                .into(),
            chat_id: value(&key("CHAT_ID"), "").trim().into(),
            poll_interval,
            collection_page_size,
            batch_limit,
            max_message_age,
            min_confidence,
            dry_run,
            process_start_minute,
            process_end_minute,
            process_interval,
            model_provider: model_provider.clone(),
            model_base_url: value(&key("MODEL_BASE_URL"), base)
                .trim()
                .trim_end_matches('/')
                .into(),
            model_name: value(&key("MODEL_NAME"), name).trim().into(),
            model_api_key,
            google_api_key,
            google_model_auto,
            google_models_url: value(
                &key("GOOGLE_MODELS_URL"),
                "https://generativelanguage.googleapis.com/v1beta/models",
            )
            .trim()
            .trim_end_matches('/')
            .into(),
            google_model_policy: value(&key("GOOGLE_MODEL_POLICY"), "gemma_parameter")
                .trim()
                .into(),
            model_timeout,
            model_native_ollama,
            model_call_delay,
            retry_base_delay,
            retry_max_delay,
        })
    }
    pub(crate) fn normalize(&mut self) -> Result<()> {
        if self.collection_page_size <= 0 {
            self.collection_page_size = 25;
        }
        if self.batch_limit <= 0 {
            self.batch_limit = 5;
        }
        if self.min_confidence <= 0.0 || self.min_confidence > 1.0 {
            return Err("SATIKSME_CHAT_ANALYZER_MIN_CONFIDENCE must be between 0 and 1".into());
        }
        positive("POLL_INTERVAL", self.poll_interval)?;
        positive("MAX_MESSAGE_AGE", self.max_message_age)?;
        positive("PROCESS_INTERVAL", self.process_interval)?;
        if self.process_interval < 300 * SECOND {
            return Err("SATIKSME_CHAT_ANALYZER_PROCESS_INTERVAL must be at least 5m".into());
        }
        if !matches!(
            self.model_provider.as_str(),
            "google" | "openrouter" | "openai" | "ollama"
        ) {
            return Err("SATIKSME_CHAT_ANALYZER_MODEL_PROVIDER must be one of google, openrouter, openai, ollama".into());
        }
        if self.model_provider != "google" {
            self.google_model_auto = false;
        } else {
            let lower = self.model_base_url.to_lowercase();
            if ["openrouter.ai", "ollama", "satiksme_qwen"]
                .iter()
                .any(|v| lower.contains(v))
            {
                self.model_base_url = model_defaults("google").0.into();
            }
            let lower = self.model_name.to_lowercase();
            if ["openrouter", "qwen"].iter().any(|v| lower.contains(v)) {
                self.model_name = "auto".into();
                self.google_model_auto = true;
            }
        }
        positive("MODEL_TIMEOUT", self.model_timeout)?;
        if self.model_call_delay < 0 {
            return Err("SATIKSME_CHAT_ANALYZER_MODEL_CALL_DELAY must not be negative".into());
        }
        positive("RETRY_BASE_DELAY", self.retry_base_delay)?;
        positive("RETRY_MAX_DELAY", self.retry_max_delay)?;
        self.retry_max_delay = self.retry_max_delay.max(self.retry_base_delay);
        if self.enabled {
            if self.api_id <= 0 {
                return Err("SATIKSME_CHAT_ANALYZER_API_ID or SATIKSME_CHAT_ANALYZER_API_ID_FILE is required when SATIKSME_CHAT_ANALYZER_ENABLED=true".into());
            }
            if self.api_hash.is_empty() {
                return Err("SATIKSME_CHAT_ANALYZER_API_HASH or SATIKSME_CHAT_ANALYZER_API_HASH_FILE is required when SATIKSME_CHAT_ANALYZER_ENABLED=true".into());
            }
            for (field, name) in [
                (&self.session_file, "SESSION_FILE"),
                (&self.chat_id, "CHAT_ID"),
                (&self.model_base_url, "MODEL_BASE_URL"),
                (&self.model_name, "MODEL_NAME"),
            ] {
                required(field, &key(name), &key("ENABLED"))?;
            }
            if self.model_provider == "google" {
                if self.model_api_key.is_empty() {
                    return Err("a Google analyzer API key environment value or private key file is required when SATIKSME_CHAT_ANALYZER_ENABLED=true and provider is google".into());
                }
                if self.google_model_auto && self.google_models_url.is_empty() {
                    return Err("SATIKSME_CHAT_ANALYZER_GOOGLE_MODELS_URL is required when Google model auto-selection is enabled".into());
                }
            }
        }
        Ok(())
    }
}
fn key(suffix: &str) -> String {
    format!("{PREFIX}{suffix}")
}
fn model_defaults(provider: &str) -> (&'static str, &'static str, bool) {
    if provider == "openrouter" {
        ("https://openrouter.ai/api/v1", "openrouter/free", false)
    } else {
        (
            "https://generativelanguage.googleapis.com/v1beta/openai",
            "auto",
            true,
        )
    }
}
fn positive(suffix: &str, v: i64) -> Result<()> {
    if v <= 0 {
        Err(format!("{} must be positive", key(suffix)).into())
    } else {
        Ok(())
    }
}
fn secret(suffix: &str) -> Result<String> {
    let raw = value(&key(suffix), "");
    if !raw.trim().is_empty() {
        return Ok(raw.trim().into());
    }
    let file_key = key(&format!("{suffix}_FILE"));
    let raw = value(&file_key, "");
    let path = raw.trim();
    if path.is_empty() {
        return Ok(String::new());
    }
    let metadata = fs::symlink_metadata(path).map_err(|e| format!("read {file_key}: {e}"))?;
    if !metadata.file_type().is_file() {
        return Err(format!("{file_key} must point to a regular file").into());
    }
    if metadata.permissions().mode() & 0o077 != 0 {
        return Err(
            format!("{file_key} must not be readable or writable by group or others").into(),
        );
    }
    let body = fs::read(path).map_err(|e| format!("read {file_key}: {e}"))?;
    let value = crate::json_compat::go_lossy(&body).trim().to_string();
    if value.is_empty() {
        return Err(format!("{file_key} is empty").into());
    }
    Ok(value)
}
fn clock(suffix: &str, fallback: &str) -> Result<i64> {
    let key = key(suffix);
    let raw = value(&key, fallback);
    let raw = raw.trim();
    let parts: Vec<_> = raw.split(':').collect();
    if parts.len() != 2 {
        return Err(format!("{key} must use HH:MM, got {raw:?}").into());
    }
    let hour: i64 = parts[0]
        .parse()
        .map_err(|_| format!("{key} hour must be an integer, got {raw:?}"))?;
    let minute: i64 = parts[1]
        .parse()
        .map_err(|_| format!("{key} minute must be an integer, got {raw:?}"))?;
    if !(0..=23).contains(&hour) || !(0..=59).contains(&minute) {
        return Err(format!("{key} must be a valid 24-hour HH:MM time, got {raw:?}").into());
    }
    Ok(hour * 60 + minute)
}
fn duration(suffix: &str, fallback: i64) -> Result<i64> {
    let name = key(suffix);
    let raw = value(&name, "");
    let clean = raw.trim();
    if clean.is_empty() {
        return Ok(fallback);
    }
    parse_duration(clean)
        .or_else(|| clean.parse::<i64>().ok().map(|v| v.wrapping_mul(SECOND)))
        .ok_or_else(|| format!("{name} must be a duration like 5m or seconds, got {raw:?}").into())
}
// Same narrow compound-unit grammar and bounded fractional mantissa as time.ParseDuration.
fn parse_duration(raw: &str) -> Option<i64> {
    let negative = raw.starts_with('-');
    let mut rest = raw.strip_prefix(['+', '-']).unwrap_or(raw);
    if rest == "0" {
        return Some(0);
    }
    if rest.is_empty() {
        return None;
    }
    let mut total = 0u64;
    while !rest.is_empty() {
        let count = rest.bytes().take_while(u8::is_ascii_digit).count();
        let whole = if count == 0 {
            0
        } else {
            rest[..count].parse::<u64>().ok()?
        };
        if whole > 1u64 << 63 {
            return None;
        }
        rest = &rest[count..];
        let mut fraction = 0u64;
        let mut scale = 1f64;
        let mut digits = 0;
        if let Some(next) = rest.strip_prefix('.') {
            rest = next;
            digits = rest.bytes().take_while(u8::is_ascii_digit).count();
            let mut overflow = false;
            for c in rest[..digits].bytes() {
                if overflow {
                    continue;
                }
                if fraction > (i64::MAX as u64) / 10 {
                    overflow = true;
                    continue;
                }
                let next = fraction * 10 + u64::from(c - b'0');
                if next > 1u64 << 63 {
                    overflow = true;
                    continue;
                }
                fraction = next;
                scale *= 10.0;
            }
            rest = &rest[digits..];
        }
        if count == 0 && digits == 0 {
            return None;
        }
        let (unit, multiplier) = [
            ("ns", 1u64),
            ("us", 1000),
            ("µs", 1000),
            ("μs", 1000),
            ("ms", 1_000_000),
            ("s", 1_000_000_000),
            ("m", 60_000_000_000),
            ("h", 3_600_000_000_000),
        ]
        .into_iter()
        .find(|(unit, _)| rest.starts_with(unit))?;
        rest = &rest[unit.len()..];
        let value = whole
            .checked_mul(multiplier)?
            .checked_add((fraction as f64 * (multiplier as f64 / scale)) as u64)?;
        total = total.checked_add(value)?;
        if total > 1u64 << 63 {
            return None;
        }
    }
    if negative {
        Some((total as i64).wrapping_neg())
    } else {
        i64::try_from(total).ok()
    }
}
fn parse_float(raw: &str) -> Option<f64> {
    // Go permits underscores between numeric digits, hexadecimal floats and nonfinite spellings.
    if raw.eq_ignore_ascii_case("nan") {
        return Some(2001:db8::1rom_bits(0x7ff8000000000001));
    }
    if ["inf", "+inf", "infinity", "+infinity"]
        .iter()
        .any(|s| raw.eq_ignore_ascii_case(s))
    {
        return Some(2001:db8::1INFINITY);
    }
    if ["-inf", "-infinity"]
        .iter()
        .any(|s| raw.eq_ignore_ascii_case(s))
    {
        return Some(2001:db8::1NEG_INFINITY);
    }
    let unsigned = raw.strip_prefix(['+', '-']).unwrap_or(raw);
    let hex = unsigned.starts_with("0x") || unsigned.starts_with("0X");
    let body = if hex { &unsigned[2..] } else { unsigned };
    if raw.contains('_') {
        let mut digit = hex;
        let mut underscore = false;
        for c in body.bytes() {
            if c.is_ascii_digit() || (hex && c.is_ascii_hexdigit()) {
                digit = true;
                underscore = false;
            } else if c == b'_' {
                if !digit {
                    return None;
                }
                digit = false;
                underscore = true;
            } else {
                if underscore {
                    return None;
                }
                digit = false;
            }
        }
        if underscore {
            return None;
        }
    }
    if hex {
        return hexadecimal_float(&body.replace('_', ""), raw.starts_with('-'));
    }
    let parsed = raw.replace('_', "").parse::<f64>().ok()?;
    parsed.is_finite().then_some(parsed)
}

// Round a hexadecimal significand using guard and sticky bits, including subnormals.
fn hexadecimal_float(raw: &str, negative: bool) -> Option<f64> {
    let (digits, exponent) = raw.split_once(['p', 'P'])?;
    let (negative_exp, exponent) = (
        exponent.starts_with('-'),
        exponent.strip_prefix(['+', '-']).unwrap_or(exponent),
    );
    if exponent.is_empty() || !exponent.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let mut exponent_value = 0i64;
    for c in exponent.bytes() {
        if exponent_value < 10000 {
            exponent_value = exponent_value * 10 + i64::from(c - b'0');
        }
    }
    if negative_exp {
        exponent_value = -exponent_value;
    }
    let mut mantissa = 0u64;
    let mut retained = 0i64;
    let mut significant = 0i64;
    let mut point = 0i64;
    let mut saw_point = false;
    let mut saw_digit = false;
    let mut truncated = false;
    for c in digits.chars() {
        if c == '.' {
            if saw_point {
                return None;
            }
            saw_point = true;
            point = significant;
            continue;
        }
        let digit = c.to_digit(16)?;
        if !c.is_ascii() {
            return None;
        }
        saw_digit = true;
        if digit == 0 && significant == 0 {
            point -= 1;
            continue;
        }
        significant += 1;
        if retained < 16 {
            mantissa = mantissa * 16 + u64::from(digit);
            retained += 1;
        } else if digit != 0 {
            truncated = true;
        }
    }
    if !saw_digit {
        return None;
    }
    if !saw_point {
        point = significant;
    }
    let mut exponent = if mantissa == 0 {
        52
    } else {
        4 * (point - retained) + exponent_value + 52
    };
    while mantissa != 0 && mantissa >> 54 == 0 {
        mantissa <<= 1;
        exponent -= 1;
    }
    if truncated {
        mantissa |= 1;
    }
    while mantissa >> 55 != 0 {
        mantissa = (mantissa >> 1) | (mantissa & 1);
        exponent += 1;
    }
    while mantissa > 1 && exponent < -1024 {
        mantissa = (mantissa >> 1) | (mantissa & 1);
        exponent += 1;
    }
    let round = mantissa & 3;
    mantissa >>= 2;
    exponent += 2;
    if round | (mantissa & 1) == 3 {
        mantissa += 1;
        if mantissa == 1 << 53 {
            mantissa >>= 1;
            exponent += 1;
        }
    }
    if mantissa >> 52 == 0 {
        exponent = -1023;
    }
    if exponent > 1023 {
        return None;
    }
    let mut bits = mantissa & ((1 << 52) - 1);
    bits |= (((exponent + 1023) as u64) & 2047) << 52;
    if negative {
        bits |= 1 << 63;
    }
    Some(2001:db8::1rom_bits(bits))
}
