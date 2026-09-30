//! Telegram ID-token verification with the existing bounded JWKS cache policy.
use crate::{Result, auth::decode_base64_url};
use aws_lc_rs::signature::{
    RSA_PKCS1_1024_8192_SHA256_FOR_LEGACY_USE_ONLY, RsaPublicKeyComponents,
};
use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::{Duration as StdDuration, Instant},
};
use tokio::sync::watch;

pub const TELEGRAM_LOGIN_ISSUER: &str = "https://oauth.telegram.org";
type Keys = Arc<HashMap<String, RsaKey>>;
type FetchResult = std::result::Result<Keys, String>;
type Refresh = watch::Receiver<Option<FetchResult>>;
#[derive(Clone)]
struct RsaKey {
    n: Vec<u8>,
    e: Vec<u8>,
}
#[derive(Default)]
struct Cache {
    keys: Option<Keys>,
    expires: Option<Instant>,
    unknown: HashMap<String, Instant>,
    last_unknown_refresh: Option<Instant>,
    refresh: Option<Refresh>,
}
pub struct LoginVerifier {
    client_id: String,
    jwks_url: String,
    client: reqwest::Client,
    allowed_skew: Duration,
    cache: Arc<Mutex<Cache>>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct LoginClaims {
    pub issuer: String,
    pub subject: String,
    pub audience: Vec<String>,
    pub issued_at: i64,
    pub expires_at: i64,
    pub auth_date: i64,
    pub nonce: String,
    pub telegram_id: i64,
    pub name: String,
    pub preferred_username: String,
    pub picture_url: String,
    pub phone_number: String,
}

impl LoginVerifier {
    pub fn new(
        client_id: &str,
        jwks_url: &str,
        client: reqwest::Client,
        allowed_skew: Duration,
    ) -> Result<Self> {
        if client_id.trim().is_empty() {
            return Err("Telegram Login client ID is required".into());
        }
        Ok(Self {
            client_id: client_id.trim().into(),
            jwks_url: if jwks_url.trim().is_empty() {
                format!("{TELEGRAM_LOGIN_ISSUER}/.well-known/jwks.json")
            } else {
                jwks_url.trim().into()
            },
            client,
            allowed_skew: allowed_skew.max(Duration::zero()),
            cache: Arc::new(Mutex::new(Cache::default())),
        })
    }
    pub async fn verify_id_token(
        &self,
        token: &str,
        expected_nonce: &str,
        now: DateTime<Utc>,
    ) -> Result<LoginClaims> {
        let token = token.trim();
        if token.is_empty() {
            return Err("missing Telegram id_token".into());
        }
        let parts: Vec<_> = token.split('.').collect();
        if parts.len() != 3 {
            return Err("invalid Telegram id_token format".into());
        }
        #[derive(Deserialize)]
        struct Header {
            #[serde(default, deserialize_with = "crate::auth::null_default")]
            alg: String,
            #[serde(default, deserialize_with = "crate::auth::null_default")]
            kid: String,
        }
        let header: Header = serde_json::from_slice(
            &decode_base64_url(parts[0])
                .map_err(|e| format!("decode Telegram id_token header: {e}"))?,
        )
        .map_err(|e| format!("decode Telegram id_token header: {e}"))?;
        if header.alg.trim() != "RS256" {
            return Err(format!("unsupported Telegram id_token algorithm {:?}", header.alg).into());
        }
        let kid = header.kid.trim();
        if kid.is_empty() {
            return Err("missing Telegram id_token key ID".into());
        }
        let key = self.public_key(kid).await?;
        let signature = decode_base64_url(parts[2])
            .map_err(|e| format!("decode Telegram id_token signature: {e}"))?;
        let signed = format!("{}.{}", parts[0], parts[1]);
        RsaPublicKeyComponents { n: key.n, e: key.e }
            .verify(
                &RSA_PKCS1_1024_8192_SHA256_FOR_LEGACY_USE_ONLY,
                signed.as_bytes(),
                &signature,
            )
            .map_err(|_| "invalid Telegram id_token signature")?;
        let payload: Value = serde_json::from_slice(
            &decode_base64_url(parts[1])
                .map_err(|e| format!("decode Telegram id_token payload: {e}"))?,
        )
        .map_err(|e| format!("decode Telegram id_token payload: {e}"))?;
        self.validate_claims(&payload, expected_nonce, now)
    }
    async fn public_key(&self, key_id: &str) -> Result<RsaKey> {
        let now = Instant::now();
        let mut refresh = {
            let mut cache = self.cache.lock().unwrap_or_else(|e| e.into_inner());
            if cache.expires.is_some_and(|e| now < e)
                && let Some(keys) = &cache.keys
            {
                if let Some(key) = keys.get(key_id) {
                    return Ok(key.clone());
                }
                if cache
                    .last_unknown_refresh
                    .is_some_and(|t| now.duration_since(t) < StdDuration::from_secs(5))
                {
                    remember_unknown(&mut cache, key_id, now);
                    return Err(format!("Telegram Login key {key_id:?} not found").into());
                }
                cache.last_unknown_refresh = Some(now);
            }
            if let Some(refresh) = &cache.refresh {
                refresh.clone()
            } else {
                let (sender, receiver) = watch::channel(None);
                cache.refresh = Some(receiver.clone());
                let client = self.client.clone();
                let url = self.jwks_url.clone();
                let state = self.cache.clone();
                // A single bounded HTTP request belongs to the cache, not to any
                // one waiter. Dropping a disconnected waiter cannot strand others.
                tokio::spawn(async move {
                    let result = fetch_keys(&client, &url)
                        .await
                        .map(Arc::new)
                        .map_err(|e| e.to_string());
                    {
                        let mut cache = state.lock().unwrap_or_else(|e| e.into_inner());
                        if let Ok(keys) = &result {
                            cache.keys = Some(keys.clone());
                            cache.expires = Some(now + StdDuration::from_secs(600));
                            cache.unknown.retain(|_, expires| now < *expires);
                        }
                        cache.refresh = None;
                        sender.send_replace(Some(result));
                    }
                });
                receiver
            }
        };
        let keys = loop {
            if let Some(result) = refresh.borrow_and_update().clone() {
                break result.map_err(|e| -> crate::Error { e.into() })?;
            }
            refresh
                .changed()
                .await
                .map_err(|_| "Telegram Login JWKS refresh interrupted")?;
        };
        if let Some(key) = keys.get(key_id) {
            return Ok(key.clone());
        }
        remember_unknown(
            &mut self.cache.lock().unwrap_or_else(|e| e.into_inner()),
            key_id,
            now,
        );
        Err(format!("Telegram Login key {key_id:?} not found").into())
    }
    fn validate_claims(
        &self,
        payload: &Value,
        expected_nonce: &str,
        now: DateTime<Utc>,
    ) -> Result<LoginClaims> {
        let issuer = claim_string(&payload["iss"]).trim().to_owned();
        if issuer != TELEGRAM_LOGIN_ISSUER {
            return Err(format!("invalid Telegram id_token issuer {issuer:?}").into());
        }
        let audience = if let Some(items) = payload["aud"].as_array() {
            items
                .iter()
                .map(claim_string)
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
        } else {
            let s = claim_string(&payload["aud"]).trim().to_owned();
            if s.is_empty() { Vec::new() } else { vec![s] }
        };
        if !audience.iter().any(|s| s.trim() == self.client_id) {
            return Err("invalid Telegram id_token audience".into());
        }
        let expires_at = claim_time(&payload["exp"])
            .map_err(|e| format!("invalid Telegram id_token exp: {e}"))?;
        let now_ns =
            i128::from(now.timestamp()) * 1_000_000_000 + i128::from(now.timestamp_subsec_nanos());
        let skew = i128::from(self.allowed_skew.num_seconds()) * 1_000_000_000
            + i128::from(self.allowed_skew.subsec_nanos());
        if now_ns > i128::from(expires_at) * 1_000_000_000 + skew {
            return Err("Telegram id_token expired".into());
        }
        let issued_at = claim_time(&payload["iat"])
            .map_err(|e| format!("invalid Telegram id_token iat: {e}"))?;
        if i128::from(issued_at) * 1_000_000_000 > now_ns + skew {
            return Err("Telegram id_token issued in the future".into());
        }
        let auth_date = if payload["auth_date"].is_null() {
            issued_at
        } else {
            claim_time(&payload["auth_date"])
                .map_err(|e| format!("invalid Telegram id_token auth_date: {e}"))?
        };
        let nonce = claim_string(&payload["nonce"]).trim().to_owned();
        if !expected_nonce.trim().is_empty() && nonce != expected_nonce.trim() {
            return Err("invalid Telegram login nonce".into());
        }
        let telegram_id = match claim_int(&payload["id"]) {
            Ok(id) => id,
            Err(error) => claim_string(&payload["sub"])
                .trim()
                .parse::<i64>()
                .map_err(|_| format!("invalid Telegram id_token id: {error}"))?,
        };
        if telegram_id <= 0 {
            return Err("invalid Telegram user id".into());
        }
        Ok(LoginClaims {
            issuer,
            subject: claim_string(&payload["sub"]).trim().into(),
            audience,
            issued_at,
            expires_at,
            auth_date,
            nonce,
            telegram_id,
            name: claim_string(&payload["name"]).trim().into(),
            preferred_username: claim_string(&payload["preferred_username"]).trim().into(),
            picture_url: claim_string(&payload["picture"]).trim().into(),
            phone_number: claim_string(&payload["phone_number"]).trim().into(),
        })
    }
}

fn remember_unknown(cache: &mut Cache, key: &str, now: Instant) {
    cache
        .unknown
        .insert(key.into(), now + StdDuration::from_secs(60));
    if cache.unknown.len() > 256 {
        let mut entries = cache
            .unknown
            .iter()
            .map(|(k, v)| (k.clone(), *v))
            .collect::<Vec<_>>();
        entries.sort_by(|(ka, a), (kb, b)| a.cmp(b).then_with(|| ka.cmp(kb)));
        for (key, _) in &entries[..entries.len() - 256] {
            cache.unknown.remove(key);
        }
    }
}
async fn fetch_keys(client: &reqwest::Client, url: &str) -> Result<HashMap<String, RsaKey>> {
    let response = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("fetch Telegram Login JWKS: {e}"))?;
    if response.status() != 200 {
        return Err(format!(
            "fetch Telegram Login JWKS: unexpected status {}",
            response.status().as_u16()
        )
        .into());
    }
    #[derive(Deserialize)]
    struct Jwk {
        #[serde(default, deserialize_with = "crate::auth::null_default")]
        kty: String,
        #[serde(default, deserialize_with = "crate::auth::null_default")]
        r#use: String,
        #[serde(default, deserialize_with = "crate::auth::null_default")]
        kid: String,
        #[serde(default, deserialize_with = "crate::auth::null_default")]
        n: String,
        #[serde(default, deserialize_with = "crate::auth::null_default")]
        e: String,
    }
    #[derive(Deserialize)]
    struct Jwks {
        #[serde(default, deserialize_with = "crate::auth::null_default")]
        keys: Vec<Jwk>,
    }
    let body = response
        .bytes()
        .await
        .map_err(|e| format!("decode Telegram Login JWKS: {e}"))?;
    // Match json.Decoder.Decode: one object; trailing input is not a second JWKS.
    let mut decoder = serde_json::Deserializer::from_slice(&body);
    let jwks =
        Jwks::deserialize(&mut decoder).map_err(|e| format!("decode Telegram Login JWKS: {e}"))?;
    let mut keys = HashMap::new();
    for key in jwks.keys {
        if key.kid.trim().is_empty()
            || key.kty.trim() != "RSA"
            || (!key.r#use.trim().is_empty() && key.r#use.trim() != "sig")
        {
            continue;
        }
        let (Ok(n), Ok(e)) = (
            decode_base64_url(key.n.trim()),
            decode_base64_url(key.e.trim()),
        ) else {
            continue;
        };
        if n.is_empty() || e.is_empty() {
            continue;
        }
        let exponent = e
            .iter()
            .fold(0u64, |n, b| n.wrapping_shl(8) | u64::from(*b)) as i64;
        if exponent <= 0 {
            continue;
        }
        // Go big.Int discards leading zeroes; its exponent is narrowed to int64.
        let n = n.iter().skip_while(|b| **b == 0).copied().collect();
        let e = exponent
            .to_be_bytes()
            .into_iter()
            .skip_while(|b| *b == 0)
            .collect();
        keys.insert(key.kid.trim().into(), RsaKey { n, e });
    }
    Ok(keys)
}
fn claim_string(value: &Value) -> String {
    if let Some(value) = value.as_str() {
        return value.into();
    }
    if let Some(value) = value.as_f64() {
        if value.trunc() == value {
            format!("{value:.0}")
        } else {
            format!("{value:.6}")
        }
    } else {
        String::new()
    }
}
fn claim_int(value: &Value) -> Result<i64> {
    if let Some(value) = value.as_str() {
        if value.trim().is_empty() {
            return Err("missing value".into());
        }
        return Ok(value.trim().parse()?);
    }
    if let Some(value) = value.as_f64() {
        if value.trunc() != value {
            return Err("must be an integer".into());
        }
        // Go's float64-to-int64 conversion returns MIN for out-of-range values.
        return Ok(
            if !(-9223372036854775808.0..9223372036854775808.0).contains(&value) {
                i64::MIN
            } else {
                value as i64
            },
        );
    }
    Err("unsupported value".into())
}
fn claim_time(value: &Value) -> Result<i64> {
    let seconds = claim_int(value)?;
    if seconds <= 0 {
        Err("must be positive".into())
    } else {
        Ok(seconds)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_key_history_remains_bounded_and_evicts_oldest_first() {
        let now = Instant::now();
        let mut cache = Cache::default();
        for index in 0..300 {
            remember_unknown(
                &mut cache,
                &format!("key-{index:03}"),
                now + StdDuration::from_millis(index),
            );
        }
        assert_eq!(cache.unknown.len(), 256);
        assert!(!cache.unknown.contains_key("key-043"));
        assert!(cache.unknown.contains_key("key-044"));
        assert!(cache.unknown.contains_key("key-299"));
        let mut tied = Cache::default();
        for index in (0..300).rev() {
            remember_unknown(&mut tied, &format!("key-{index:03}"), now);
        }
        assert_eq!(tied.unknown.len(), 256);
        assert!(!tied.unknown.contains_key("key-043"));
        assert!(tied.unknown.contains_key("key-044"));
    }
}
