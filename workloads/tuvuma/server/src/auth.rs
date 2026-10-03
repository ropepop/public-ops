use crate::{
    App, Error, Result, cookie,
    database::{connect, reducer},
    module_bindings_rust::*,
    now_ms, param, redirect,
};
use aes_gcm::{
    Aes256Gcm, Nonce,
    2001:db8::1{Aead, KeyInit},
};
use axum::{http::HeaderMap, response::Response};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use jsonwebtoken::{DecodingKey, Validation, decode, decode_header, jwk::JwkSet};
use rand::RngCore;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use spacetimedb_sdk::DbContext;
use subtle::ConstantTimeEq;

fn random() -> String {
    let mut bytes = [0; 32];
    rand::thread_rng().fill_bytes(&mut bytes);
    URL_SAFE_NO_PAD.encode(bytes)
}
fn seal(secret: &str, value: &Value) -> Result<String> {
    let mut iv = [0; 12];
    rand::thread_rng().fill_bytes(&mut iv);
    let cipher = Aes256Gcm::new(&Sha256::digest(secret.as_bytes()));
    let mut encrypted = cipher
        .encrypt(Nonce::from_slice(&iv), value.to_string().as_bytes())
        .map_err(|_| Error::from("invalid_login"))?;
    let tag = encrypted.split_off(encrypted.len() - 16);
    // Existing Node cookies store IV, authentication tag, then ciphertext.
    Ok(URL_SAFE_NO_PAD.encode([iv.as_slice(), tag.as_slice(), encrypted.as_slice()].concat()))
}
fn unseal(secret: &str, value: &str) -> Result<Value> {
    let bytes = URL_SAFE_NO_PAD
        .decode(value)
        .map_err(|_| Error::from("invalid_login"))?;
    if bytes.len() < 28 {
        return Err("invalid_login".into());
    }
    let cipher = Aes256Gcm::new(&Sha256::digest(secret.as_bytes()));
    let plain = cipher
        .decrypt(
            Nonce::from_slice(&bytes[..12]),
            [&bytes[28..], &bytes[12..28]].concat().as_slice(),
        )
        .map_err(|_| Error::from("invalid_login"))?;
    serde_json::from_slice(&plain).map_err(|_| "invalid_login".into())
}
async fn discovery(app: &App) -> Result<Value> {
    let mut saved = app.discovery.lock().await;
    if let Some(data) = saved.as_ref() {
        return Ok(data.clone());
    }
    let data: Value = app
        .http
        .get(format!(
            "{}/.well-known/openid-configuration",
            app.config.issuer
        ))
        .send()
        .await
        .map_err(|_| Error::from("authentication_unavailable"))?
        .error_for_status()
        .map_err(|_| Error::from("authentication_unavailable"))?
        .json()
        .await
        .map_err(|_| Error::from("authentication_unavailable"))?;
    if data["issuer"] != app.config.issuer {
        return Err("authentication_unavailable".into());
    }
    *saved = Some(data.clone());
    Ok(data)
}
fn field<'a>(value: &'a Value, key: &str) -> Result<&'a str> {
    value[key].as_str().ok_or_else(|| "invalid_login".into())
}
pub async fn login(app: &App, headers: &HeaderMap) -> Result<Response> {
    if app.config.client_id.is_empty() {
        return Err("authentication_not_configured".into());
    }
    let state = random();
    let verifier = random();
    let nonce = random();
    let mut link = String::new();
    let mut clear = false;
    if !cookie(headers, "tuvuma_session").is_empty() {
        let result: Result<()> = async {
            let s = app.get_session(headers).await?;
            let data = s.snapshot().await?;
            if data["me"]["account"] != true {
                link = random();
                reducer(&s, |done| {
                    s.conn
                        .reducers
                        .begin_link_then(hex::encode(Sha256::digest(link.as_bytes())), done)
                })
                .await?;
            }
            Ok(())
        }
        .await;
        match result {
            Err(e) if e.0 == "not_authenticated" => clear = true,
            Err(e) => return Err(e),
            Ok(()) => {}
        }
    }
    let saved = seal(
        &app.config.secret,
        &json!({"state":state,"verifier":verifier,"nonce":nonce,"link":link,"expires":now_ms()+600000}),
    )?;
    let data = discovery(app).await?;
    let mut url = url::Url::parse(field(&data, "authorization_endpoint")?)
        .map_err(|_| Error::from("authentication_unavailable"))?;
    url.set_query(None);
    url.query_pairs_mut().extend_pairs([
        ("client_id", app.config.client_id.as_str()),
        ("response_type", "code"),
        (
            "redirect_uri",
            &format!("{}/auth/callback", app.origin(headers)?),
        ),
        ("scope", "openid profile email"),
        ("state", &state),
        ("nonce", &nonce),
        (
            "code_challenge",
            &URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes())),
        ),
        ("code_challenge_method", "S256"),
    ]);
    let mut response = redirect(url.as_str())?;
    if clear {
        app.set_cookie(headers, &mut response, "tuvuma_session", "", 0)?;
    }
    app.set_cookie(headers, &mut response, "tuvuma_auth", &saved, 600)?;
    Ok(response)
}
pub async fn callback(app: &App, headers: &HeaderMap, url: &url::Url) -> Result<Response> {
    if app.config.client_id.is_empty() {
        return Err("authentication_not_configured".into());
    }
    let saved = unseal(&app.config.secret, cookie(headers, "tuvuma_auth"))?;
    let state = param(url, "state");
    let code = param(url, "code");
    if saved["expires"]
        .as_u64()
        .is_none_or(|expiry| expiry < now_ms())
        || !bool::from(state.as_bytes().ct_eq(field(&saved, "state")?.as_bytes()))
        || code.is_empty()
    {
        return Err("invalid_login".into());
    }
    let data = discovery(app).await?;
    let mut form = vec![
        ("grant_type", "authorization_code".to_owned()),
        ("client_id", app.config.client_id.clone()),
        ("code", code),
        (
            "redirect_uri",
            format!("{}/auth/callback", app.origin(headers)?),
        ),
        ("code_verifier", field(&saved, "verifier")?.to_owned()),
    ];
    if let Ok(secret) = std::env::var("OIDC_CLIENT_SECRET")
        && !secret.is_empty()
    {
        form.push(("client_secret", secret));
    }
    let tokens: Value = app
        .http
        .post(field(&data, "token_endpoint")?)
        .form(&form)
        .send()
        .await
        .map_err(|_| Error::from("authentication_failed"))?
        .error_for_status()
        .map_err(|_| Error::from("authentication_failed"))?
        .json()
        .await
        .map_err(|_| Error::from("authentication_failed"))?;
    let token = field(&tokens, "id_token")?;
    let keys: JwkSet = app
        .http
        .get(field(&data, "jwks_uri")?)
        .send()
        .await
        .map_err(|_| Error::from("authentication_failed"))?
        .error_for_status()
        .map_err(|_| Error::from("authentication_failed"))?
        .json()
        .await
        .map_err(|_| Error::from("authentication_failed"))?;
    let header = decode_header(token).map_err(|_| Error::from("invalid_login"))?;
    if header.crit.is_some() {
        return Err("invalid_login".into());
    }
    if !matches!(
        header.alg,
        jsonwebtoken::Algorithm::RS256
            | jsonwebtoken::Algorithm::RS384
            | jsonwebtoken::Algorithm::RS512
            | jsonwebtoken::Algorithm::PS256
            | jsonwebtoken::Algorithm::PS384
            | jsonwebtoken::Algorithm::PS512
            | jsonwebtoken::Algorithm::ES256
            | jsonwebtoken::Algorithm::ES384
            | jsonwebtoken::Algorithm::EdDSA
    ) {
        return Err("invalid_login".into());
    }
    let candidates: Vec<_> = keys
        .keys
        .iter()
        .filter(|key| {
            header
                .kid
                .as_ref()
                .is_none_or(|kid| key.common.key_id.as_ref() == Some(kid))
        })
        .filter(|key| {
            key.common
                .public_key_use
                .as_ref()
                .is_none_or(|usage| *usage == jsonwebtoken::jwk::PublicKeyUse::Signature)
        })
        .filter(|key| {
            key.common
                .key_operations
                .as_ref()
                .is_none_or(|ops| ops.contains(&jsonwebtoken::jwk::KeyOperations::Verify))
        })
        .filter(|key| {
            key.common
                .key_algorithm
                .is_none_or(|alg| format!("{alg:?}") == format!("{:?}", header.alg))
        })
        .filter_map(|key| DecodingKey::from_jwk(key).ok())
        .collect();
    let mut validation = Validation::new(header.alg);
    validation.set_issuer(&[&app.config.issuer]);
    validation.set_audience(&[&app.config.client_id]);
    validation.leeway = 0;
    validation.validate_nbf = true;
    let verified = candidates
        .iter()
        .find_map(|key| decode::<Value>(token, key, &validation).ok())
        .ok_or_else(|| Error::from("invalid_login"))?;
    if verified.claims["nonce"] != saved["nonce"]
        || verified.claims["exp"]
            .as_u64()
            .is_none_or(|exp| exp <= now_ms() / 1000)
    {
        return Err("invalid_login".into());
    }
    let oidc = connect(&app.config, Some(token.into())).await?;
    let s = connect(&app.config, None).await?;
    let claimed = reducer(&oidc, |done| {
        oidc.conn.reducers.claim_account_then(
            field(&saved, "link").unwrap_or("").into(),
            s.conn.identity(),
            done,
        )
    })
    .await;
    oidc.disconnect();
    claimed?;
    s.snapshot().await?;
    let mut response = redirect("/")?;
    app.set_cookie(
        headers,
        &mut response,
        "tuvuma_session",
        &s.token,
        30 * 86400,
    )?;
    app.set_cookie(headers, &mut response, "tuvuma_auth", "", 0)?;
    app.retain(s).await;
    Ok(response)
}
