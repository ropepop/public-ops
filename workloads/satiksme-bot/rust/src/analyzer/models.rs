use super::candidates::lower;
use crate::model::null_default;
use serde::{Deserialize, Serialize};

#[derive(Clone, Default, Debug, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct GoogleModel {
    #[serde(deserialize_with = "null_default")]
    pub name: String,
    #[serde(deserialize_with = "null_default")]
    pub version: String,
    #[serde(deserialize_with = "null_default")]
    pub display_name: String,
    #[serde(deserialize_with = "null_default")]
    pub description: String,
    #[serde(deserialize_with = "null_default")]
    pub input_token_limit: i64,
    #[serde(deserialize_with = "null_default")]
    pub output_token_limit: i64,
    pub supported_generation_methods: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub free_tier_eligible: Option<bool>,
}
pub fn normalize_model_name(name: &str) -> &str {
    let name = name.trim().strip_prefix("models/").unwrap_or(name.trim());
    if name.eq_ignore_ascii_case("google:auto") {
        "auto"
    } else {
        name
    }
}
pub fn normalize_model_policy(policy: &str) -> String {
    let policy = lower(policy.trim());
    if policy == "free_rpd_parameter" {
        "gemma_parameter".into()
    } else {
        policy
    }
}
pub fn normalize_provider(provider: &str, base_url: &str, native_ollama: bool) -> String {
    if native_ollama {
        return "ollama".into();
    }
    let provider = lower(provider.trim());
    if !provider.is_empty() {
        return provider;
    }
    let base = lower(base_url.trim());
    if base.contains("generativelanguage.googleapis.com") {
        "google"
    } else if base.contains("openrouter.ai") {
        "openrouter"
    } else {
        "openai"
    }
    .into()
}
pub fn select_google_model(models: &[GoogleModel], policy: &str) -> Option<GoogleModel> {
    let policy = lower(policy);
    let mut ranks = Vec::new();
    for model in models {
        let name = lower(normalize_model_name(&model.name));
        let all = format!(
            "{} {} {}",
            name,
            lower(&model.display_name),
            lower(&model.description)
        );
        if !model
            .supported_generation_methods
            .as_deref()
            .unwrap_or_default()
            .iter()
            .any(|s| s.trim().eq_ignore_ascii_case("generateContent"))
            || !all.contains("gem")
        {
            continue;
        }
        if [
            "embedding",
            "imagen",
            "veo",
            "lyria",
            "tts",
            "aqa",
            "computer-use",
            "image generation",
            "native audio",
            "live",
            "robotics",
            "customtools",
        ]
        .iter()
        .any(|s| all.contains(s))
        {
            continue;
        }
        if (policy.contains("gemini") && !name.contains("gemini"))
            || (policy.contains("gemma") && !name.contains("gemma"))
            || (policy.contains("verified_free") && model.free_tier_eligible != Some(true))
        {
            continue;
        }
        let capability = if name.contains("gemma") {
            2
        } else if name.contains("flash-lite") {
            3
        } else if name.contains("flash") {
            4
        } else if name.contains("pro") {
            5
        } else {
            1
        };
        let parameters = parameters(&all);
        let parameters = if parameters == 0 {
            capability * 100
        } else {
            parameters
        };
        let rank = (
            parameters,
            version(&name),
            capability,
            (model.input_token_limit / 1024).wrapping_add(model.output_token_limit / 1024),
            i64::from(name.contains("latest")),
        );
        ranks.push((rank, normalize_model_name(&model.name), model));
    }
    ranks.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(b.1)));
    ranks.first().map(|v| v.2.clone())
}
fn digits(bytes: &[u8], mut i: usize) -> usize {
    while bytes.get(i).is_some_and(u8::is_ascii_digit) {
        i += 1;
    }
    i
}
fn parameters(text: &str) -> i64 {
    let bytes = text.as_bytes();
    let (mut i, mut best) = (0, 0);
    while i < bytes.len() {
        if !bytes[i].is_ascii_digit() {
            i += 1;
            continue;
        }
        let mut end = digits(bytes, i);
        if bytes.get(end) == Some(&b'.') && bytes.get(end + 1).is_some_and(u8::is_ascii_digit) {
            end = digits(bytes, end + 1);
        }
        let mut b = end;
        while bytes
            .get(b)
            .is_some_and(|c| matches!(c, b' ' | b'\t' | b'\n' | b'\r' | b'\x0c'))
        {
            b += 1;
        }
        let boundary = bytes
            .get(b + 1)
            .is_none_or(|c| !c.is_ascii_alphanumeric() || *c == b'-' || *c == b'_');
        if bytes.get(b).is_some_and(|c| *c == b'b' || *c == b'B') && boundary {
            if let Ok(value) = text[i..end].parse::<f64>()
                && value.is_finite()
            {
                let value = value * 100.;
                let score = if value >= i64::MAX as f64 || !value.is_finite() {
                    i64::MIN
                } else {
                    value as i64
                };
                best = best.max(score);
            }
            i = b + 1;
        } else {
            i += 1;
        }
    }
    best
}
fn version(name: &str) -> i64 {
    let bytes = name.as_bytes();
    let (mut i, mut best) = (0, 0);
    while i < bytes.len() {
        let prefix = if bytes[i..].starts_with(b"gemini-") {
            7
        } else if bytes[i..].starts_with(b"gemma-") {
            6
        } else {
            0
        };
        if prefix == 0 || !bytes.get(i + prefix).is_some_and(u8::is_ascii_digit) {
            i += 1;
            continue;
        }
        let start = i + prefix;
        let mut end = digits(bytes, start);
        let major = name[start..end].parse::<i64>().unwrap_or(i64::MAX);
        let mut minor = 0;
        if bytes.get(end) == Some(&b'.') && bytes.get(end + 1).is_some_and(u8::is_ascii_digit) {
            let start = end + 1;
            end = digits(bytes, start);
            minor = name[start..end].parse::<i64>().unwrap_or(i64::MAX);
        }
        best = best.max(major.wrapping_mul(100).wrapping_add(minor));
        i = end;
    }
    best
}
