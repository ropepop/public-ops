use chrono::{DateTime, Duration, Utc};
use serde_json::{Value, json};
use std::{
    io::{self, BufRead, Write},
    sync::Arc,
};
use telegramweb::{Result, auth::*, login::LoginVerifier, rate_limit::*, sso::*};
fn strval<'a>(q: &'a Value, k: &str) -> &'a str {
    q[k].as_str().unwrap_or("")
}
fn now(q: &Value) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(strval(q, "now"))
        .unwrap()
        .with_timezone(&Utc)
}
fn duration(q: &Value, k: &str) -> Duration {
    Duration::nanoseconds(q[k].as_i64().unwrap_or(0))
}
fn reply<T: serde::Serialize>(value: Result<T>) -> Value {
    match value {
        Ok(v) => json!({"ok":v}),
        Err(e) => json!({"error":e.to_string()}),
    }
}
async fn request(
    q: Value,
    verifier: &mut Option<Arc<LoginVerifier>>,
    sso: &mut Option<Arc<Sso>>,
) -> Result<Value> {
    let secret = strval(&q, "secret").as_bytes();
    match strval(&q, "operation") {
        "sso_configure" => {
            let cfg = &q["config"];
            *sso = Some(Arc::new(Sso::new(
                SsoConfig {
                    origin: strval(cfg, "origin").into(),
                    issuer: strval(cfg, "issuer").into(),
                    client_id: strval(cfg, "client_id").into(),
                    peer_origin: strval(cfg, "peer_origin").into(),
                    peer_issuer: strval(cfg, "peer_issuer").into(),
                    peer_client_id: strval(cfg, "peer_client_id").into(),
                    peer_jwks_url: strval(cfg, "peer_jwks_url").into(),
                },
                Arc::new(telegramweb::signing::SigningKey::load(
                    std::path::Path::new(strval(&q, "path")),
                    "SSO fixture",
                )?),
                secret.to_vec(),
            )?));
            Ok(json!(true))
        }
        "sso_start" => {
            let start = sso
                .as_ref()
                .ok_or("missing SSO")?
                .start(strval(&q, "return_path"), now(&q))?;
            Ok(json!({"cookie":start.cookie,"authorize_url":start.authorize_url}))
        }
        "sso_authorize" => Ok(json!(sso.as_ref().ok_or("missing SSO")?.authorize(
            &serde_json::from_value(q["request"].clone())?,
            &serde_json::from_value(q["auth"].clone())?,
            q["expires_at"].as_i64().unwrap(),
            now(&q)
        )?)),
        "sso_authorize_error" => Ok(json!(
            sso.as_ref().ok_or("missing SSO")?.authorize_error_url(
                &serde_json::from_value(q["request"].clone())?,
                strval(&q, "error")
            )?
        )),
        "sso_token" => Ok(json!(
            sso.as_ref()
                .ok_or("missing SSO")?
                .token(&serde_json::from_value(q["request"].clone())?, now(&q))?
        )),
        "sso_callback" => {
            let identity = sso
                .as_ref()
                .ok_or("missing SSO")?
                .callback(
                    strval(&q, "cookie"),
                    strval(&q, "state"),
                    strval(&q, "code"),
                    now(&q),
                )
                .await?;
            Ok(
                json!({"auth":identity.auth,"expires_at":identity.expires_at,"return_path":identity.return_path}),
            )
        }
        "sso_callback_error" => Ok(json!(
            sso.as_ref()
                .ok_or("missing SSO")?
                .callback_error(
                    strval(&q, "cookie"),
                    strval(&q, "state"),
                    strval(&q, "error"),
                    now(&q)
                )?
                .return_path
        )),
        "sso_begin_logout" => Ok(json!(sso.as_ref().ok_or("missing SSO")?.begin_logout(
            &serde_json::from_value(q["auth"].clone())?,
            q["expires_at"].as_i64().unwrap(),
            now(&q)
        )?)),
        "sso_accept_logout" => {
            let confirmation = sso
                .as_ref()
                .ok_or("missing SSO")?
                .accept_logout(strval(&q, "code"), strval(&q, "nonce"), now(&q))
                .await?;
            Ok(json!({"cookie":confirmation.cookie,"csrf":confirmation.csrf}))
        }
        "sso_confirm_logout" => Ok(json!(sso.as_ref().ok_or("missing SSO")?.confirm_logout(
            strval(&q, "cookie"),
            strval(&q, "csrf"),
            q["user_id"].as_i64(),
            now(&q)
        )?)),
        "issue" => Ok(json!(issue_session(
            secret,
            &serde_json::from_value(q["auth"].clone())?,
            now(&q),
            duration(&q, "ttl")
        )?)),
        "parse" => Ok(json!(parse_session(secret, strval(&q, "token"), now(&q))?)),
        "init" => Ok(json!(validate_init_data(
            strval(&q, "raw"),
            strval(&q, "bot"),
            duration(&q, "maxAge"),
            now(&q)
        )?)),
        "widget" => Ok(json!(validate_login_widget(
            &parse_query(strval(&q, "raw"))?,
            strval(&q, "bot"),
            duration(&q, "maxAge"),
            now(&q)
        )?)),
        "rate" => {
            let rate = ClientRateLimiter::new(q["limit"].as_i64().unwrap(), duration(&q, "window"));
            Ok(json!(q["calls"].as_array().unwrap().iter().map(|call|{let (allow,retry)=rate.allow(strval(call,"key"),now(call));json!({"allow":allow,"retry":retry.num_nanoseconds().unwrap(),"header":retry_after_seconds(retry)})}).collect::<Vec<_>>()))
        }
        "ip" => Ok(json!(
            q["calls"]
                .as_array()
                .unwrap()
                .iter()
                .map(|call| rate_limit_key(strval(call, "remote"), strval(call, "cf")))
                .collect::<Vec<_>>()
        )),
        "configure" => {
            let client = reqwest::Client::builder()
                .timeout(std::time::Duration::from_millis(
                    q["timeoutMs"].as_u64().unwrap_or(10000),
                ))
                .build()?;
            *verifier = Some(Arc::new(LoginVerifier::new(
                strval(&q, "clientId"),
                strval(&q, "url"),
                client,
                duration(&q, "skew"),
            )?));
            Ok(json!(true))
        }
        "login" => {
            let verifier = verifier.as_ref().ok_or("missing verifier")?.clone();
            let calls = q["calls"].as_array().unwrap();
            let mut out = Vec::new();
            let mut tasks = Vec::new();
            for call in calls {
                let verifier = verifier.clone();
                let call = call.clone();
                if q["parallel"] == true {
                    tasks.push(tokio::spawn(async move {
                        reply(
                            verifier
                                .verify_id_token(
                                    strval(&call, "token"),
                                    strval(&call, "nonce"),
                                    now(&call),
                                )
                                .await,
                        )
                    }));
                } else {
                    out.push(reply(
                        verifier
                            .verify_id_token(
                                strval(&call, "token"),
                                strval(&call, "nonce"),
                                now(&call),
                            )
                            .await,
                    ));
                }
            }
            for task in tasks {
                out.push(task.await?);
            }
            Ok(json!(out))
        }
        "jwks" => Ok(telegramweb::signing::SigningKey::load(
            std::path::Path::new(strval(&q, "path")),
            "fixture",
        )?
        .jwks()),
        "sign" => Ok(json!(
            telegramweb::signing::SigningKey::load(
                std::path::Path::new(strval(&q, "path")),
                "fixture"
            )?
            .sign(&q["claims"])?
        )),
        _ => Err("unknown operation".into()),
    }
}
fn main() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let mut verifier = None;
    let mut sso = None;
    for line in io::stdin().lock().lines() {
        let q: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let result = reply(runtime.block_on(request(q, &mut verifier, &mut sso)));
        println!("{}", result);
        io::stdout().flush().unwrap();
    }
}
