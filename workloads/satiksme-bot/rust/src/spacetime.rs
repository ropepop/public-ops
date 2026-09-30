use crate::{Result, config::Config, time::Time};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{path::Path, sync::Arc, time::Duration};
use telegramweb::signing::{SigningKey, go_json, random_id};
use tokio_util::sync::CancellationToken;

#[derive(Clone)]
pub struct Database {
    pub host: String,
    pub name: String,
    client: reqwest::Client,
    key: Arc<SigningKey>,
    issuer: String,
    audience: String,
    subject: String,
    roles: Vec<String>,
    token_ttl: i64,
    stop: CancellationToken,
}
impl Database {
    pub fn with_cancellation(&self, stop: CancellationToken) -> Self {
        Self {
            stop,
            ..self.clone()
        }
    }
    pub fn new(cfg: &Config, stop: CancellationToken) -> Result<Self> {
        let host = cfg
            .satiksme_runtime_spacetime_host
            .trim()
            .trim_end_matches('/')
            .to_owned();
        let name = cfg.satiksme_runtime_spacetime_database.trim().to_owned();
        if host.is_empty() {
            return Err("spacetime host is required".into());
        }
        if name.is_empty() {
            return Err("spacetime database is required".into());
        }
        Ok(Self {
            host,
            name,
            client: reqwest::Client::builder()
                .timeout(Duration::from_secs(if cfg.http_timeout_sec > 0 {
                    cfg.http_timeout_sec as u64
                } else {
                    10
                }))
                .build()?,
            key: Arc::new(SigningKey::load(
                Path::new(&cfg.satiksme_runtime_spacetime_jwt_private_key_file),
                "Spacetime private key",
            )?),
            issuer: first(
                &cfg.satiksme_runtime_spacetime_oidc_issuer,
                "satiksme-bot-runtime",
            )
            .into(),
            audience: first(&cfg.satiksme_runtime_spacetime_oidc_audience, "spacetimedb").into(),
            subject: first(
                &cfg.satiksme_runtime_spacetime_service_subject,
                "service:satiksme-bot",
            )
            .into(),
            roles: if cfg.satiksme_runtime_spacetime_service_roles.is_empty() {
                vec!["satiksme_service".into()]
            } else {
                cfg.satiksme_runtime_spacetime_service_roles.clone()
            },
            token_ttl: if cfg.satiksme_runtime_spacetime_token_ttl_sec > 0 {
                cfg.satiksme_runtime_spacetime_token_ttl_sec
            } else {
                300
            },
            stop,
        })
    }
    pub fn token(
        &self,
        now: Time,
        subject: &str,
        roles: &[String],
        extra: Option<&serde_json::Map<String, Value>>,
    ) -> Result<String> {
        let mut claims = json!({"iss":self.issuer,"sub":first(subject,&self.subject),"aud":[self.audience],"iat":now.timestamp(),"nbf":now.timestamp(),"exp":now.timestamp().wrapping_add(self.token_ttl),"jti":random_id("satiksme"),"roles":if roles.is_empty(){&self.roles}else{roles}});
        if let Some(extra) = extra {
            claims.as_object_mut().unwrap().extend(extra.clone());
        }
        self.key.sign(&claims)
    }
    pub async fn procedure(&self, name: &str, args: Value) -> Result<Value> {
        self.procedure_with_token(name, args, &self.token(Time::now(), "", &[], None)?)
            .await
    }
    pub async fn procedure_with_token(
        &self,
        name: &str,
        args: Value,
        token: &str,
    ) -> Result<Value> {
        let clean = name.trim();
        if clean.is_empty() {
            return Err("spacetime procedure name is required".into());
        }
        let name = if clean.starts_with("satiksmebot_") {
            clean.to_owned()
        } else {
            format!("satiksmebot_{clean}")
        };
        let url = format!(
            "{}/v1/database/{}/call/{}",
            self.host,
            path_escape(&self.name),
            path_escape(&name)
        );
        let task = async {
            let response = self
                .client
                .post(url)
                .header("Content-Type", "application/json")
                .bearer_auth(token)
                .body(go_json(&args)?)
                .send()
                .await
                .map_err(|e| format!("call spacetime procedure {name}: {e}"))?;
            let status = response.status();
            let body = response
                .bytes()
                .await
                .map_err(|e| format!("read spacetime response {name}: {e}"))?;
            if !status.is_success() {
                return Err(format!(
                    "spacetime procedure {name} failed: {}",
                    String::from_utf8_lossy(&body).trim()
                )
                .into());
            }
            decode_response(&body)
                .map_err(|e| format!("decode spacetime response {name}: {e}").into())
        };
        tokio::select! {biased;_=self.stop.cancelled()=>Err("context canceled".into()),result=task=>result}
    }
    pub async fn sql(&self, query: &str) -> Result<Value> {
        self.sql_with_token(query, &self.token(Time::now(), "", &[], None)?)
            .await
    }
    pub async fn sql_with_token(&self, query: &str, token: &str) -> Result<Value> {
        let url = format!("{}/v1/database/{}/sql", self.host, path_escape(&self.name));
        let task = async {
            let response = self
                .client
                .post(url)
                .header("Content-Type", "text/plain")
                .bearer_auth(token)
                .body(query.trim().to_owned())
                .send()
                .await
                .map_err(|e| format!("call spacetime sql: {e}"))?;
            let status = response.status();
            let body = response
                .bytes()
                .await
                .map_err(|e| format!("read spacetime sql response: {e}"))?;
            if !status.is_success() {
                return Err(format!(
                    "spacetime sql failed: {}",
                    String::from_utf8_lossy(&body).trim()
                )
                .into());
            }
            if body.iter().all(u8::is_ascii_whitespace) {
                return Ok(Value::Null);
            }
            let value =
                decode_first(&body).map_err(|e| format!("decode spacetime sql response: {e}"))?;
            if !value.is_null() && !value.is_array() {
                return Err("decode spacetime sql response: expected statements".into());
            }
            let statements: Option<Vec<SQLStatement>> = serde_json::from_value(value)
                .map_err(|e| format!("decode spacetime sql response: {e}"))?;
            Ok(serde_json::to_value(statements)?)
        };
        tokio::select! {biased;_=self.stop.cancelled()=>Err("context canceled".into()),result=task=>result}
    }
    pub async fn publish_catalog(
        &self,
        version: &str,
        generated_at: &str,
        stops: &[Value],
        routes: &[Value],
    ) -> Result<()> {
        let import_id = format!("bundle-{}", random_id("satiksme"));
        self.procedure(
            "begin_bundle_import",
            json!([import_id, version.trim(), generated_at.trim()]),
        )
        .await?;
        let publish = async {
            for (kind, items, size) in [("stops", stops, 200), ("routes", routes, 50)] {
                for batch in items.chunks(size) {
                    self.procedure(
                        "append_bundle_chunk",
                        json!([import_id, kind, go_json(&json!(batch))?]),
                    )
                    .await?;
                }
            }
            self.procedure("commit_bundle_import", json!([import_id]))
                .await?;
            Ok::<_, crate::Error>(())
        }
        .await;
        if let Err(error) = publish {
            if let Err(abort) = self
                .procedure("abort_bundle_import", json!([import_id]))
                .await
            {
                return Err(format!("{error} (abort failed: {abort})").into());
            }
            return Err(error);
        }
        Ok(())
    }
    pub async fn schema_preflight(&self) -> Result<()> {
        let url = format!(
            "{}/v1/database/{}/call/satiksmebot_schema_info",
            self.host,
            path_escape(&self.name)
        );
        let response = self
            .client
            .post(url)
            .header("Content-Type", "application/json")
            .body("[]")
            .send()
            .await?;
        let status = response.status();
        let body = response.bytes().await?;
        if !status.is_success() {
            return Err(format!(
                "spacetime schema info request failed with HTTP {}: {}",
                status.as_u16(),
                String::from_utf8_lossy(&body).trim()
            )
            .into());
        }
        let info = decode_response(&body)?;
        if info["module"] != "satiksme-bot"
            || info["schemaVersion"] != "2026-05-11-public-direct-privacy-v2"
        {
            return Err("spacetime schema mismatch: expected satiksme-bot 2026-05-11-public-direct-privacy-v2".into());
        }
        Ok(())
    }
}
fn first<'a>(value: &'a str, fallback: &'a str) -> &'a str {
    if value.trim().is_empty() {
        fallback
    } else {
        value.trim()
    }
}
pub fn path_escape(value: &str) -> String {
    let mut out = String::new();
    for b in value.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~$&+:=@".contains(&b) {
            out.push(b as char)
        } else {
            out.push_str(&format!("%{b:02X}"))
        }
    }
    out
}
fn decode_first(raw: &[u8]) -> Result<Value> {
    Ok(Value::deserialize(
        &mut serde_json::Deserializer::from_slice(raw),
    )?)
}
pub fn decode_response(raw: &[u8]) -> Result<Value> {
    if raw.iter().all(u8::is_ascii_whitespace) {
        return Ok(Value::Null);
    }
    let value = decode_first(raw)?;
    if let Some(inner) = value.as_str() {
        return decode_first(inner.as_bytes())
            .map_err(|e| format!("decode procedure JSON payload: {e}").into());
    }
    Ok(value)
}

#[derive(Default, Deserialize, Serialize)]
#[serde(default)]
struct SQLStatement {
    schema: Option<serde_json::Map<String, Value>>,
    rows: Option<Vec<Option<Vec<Value>>>>,
    #[serde(deserialize_with = "crate::model::null_default")]
    total_duration_micros: i64,
    #[serde(deserialize_with = "crate::model::null_default")]
    stats: SQLStats,
}
#[derive(Default, Deserialize, Serialize)]
#[serde(default)]
struct SQLStats {
    #[serde(deserialize_with = "crate::model::null_default")]
    rows_inserted: i64,
    #[serde(deserialize_with = "crate::model::null_default")]
    rows_deleted: i64,
    #[serde(deserialize_with = "crate::model::null_default")]
    rows_updated: i64,
}
