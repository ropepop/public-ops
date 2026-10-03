use futures_util::StreamExt;
use reqwest::{Client, Method};
use serde_json::{Value, json};
use std::{os::unix::fs::PermissionsExt, path::Path, time::Duration};

const REQUEST_MAX: usize = 64 * 1024;
const RESPONSE_MAX: usize = 1024 * 1024;

#[derive(Debug)]
pub struct Error {
    pub status: Option<u16>,
    pub detail: String,
    retry: bool,
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.detail)
    }
}
impl std::error::Error for Error {}
impl Error {
    fn local(detail: impl Into<String>) -> Self {
        Self {
            status: None,
            detail: detail.into(),
            retry: false,
        }
    }
    pub fn code(&self) -> &str {
        let detail = self.detail.to_lowercase();
        for (needles, code) in [
            (&["invitation_token_reused"][..], "invitation_token_reused"),
            (
                &["invitation_unavailable", "invitation_invalid"][..],
                "invitation_unavailable",
            ),
            (
                &[
                    "invitation_takeover_required",
                    "invitation_session_changed",
                    "invitation_continue_here_required",
                ][..],
                "invitation_takeover_required",
            ),
            (
                &[
                    "invitation_trial_ended",
                    "invitation_registration_required",
                    "invitation_result_expired",
                ][..],
                "invitation_trial_ended",
            ),
            (&["not_member", "member_not_active"][..], "not_member"),
            (&["invalid_role"][..], "invalid_role"),
            (&["owner_protected"][..], "owner_protected"),
            (&["forbidden"][..], "forbidden"),
        ] {
            if needles.iter().any(|needle| detail.contains(needle)) {
                return code;
            }
        }
        "state_unavailable"
    }
}

/// The sidecar remains the only SDK/database connection owner. Requests keep the
/// existing byte limits, credentials, narrow reducer paths and retry behavior.
#[derive(Clone)]
pub struct Store {
    client: Client,
    stream_client: Client,
    base: String,
    token: String,
    ticket: String,
}
impl Store {
    pub fn ticket_id(&self) -> &str {
        &self.ticket
    }
    pub fn new(
        base: &str,
        token_file: &Path,
        ticket: &str,
        timeout: Duration,
    ) -> Result<Self, Error> {
        if base.trim().is_empty() {
            return Err(Error::local("Spacetime sidecar client URL is required"));
        }
        let metadata = std::fs::symlink_metadata(token_file)
            .map_err(|_| Error::local("read Spacetime sidecar write-token metadata"))?;
        if !metadata.is_file() || metadata.permissions().mode() & 0o077 != 0 {
            return Err(Error::local(
                "Spacetime sidecar write-token must be a private regular file",
            ));
        }
        let token = std::fs::read_to_string(token_file)
            .map_err(|_| Error::local("read Spacetime sidecar write-token"))?
            .trim()
            .to_owned();
        if !(32..=4096).contains(&token.len()) {
            return Err(Error::local(
                "Spacetime sidecar token must contain 32 to 4096 bytes",
            ));
        }
        Ok(Self {
            client: Client::builder()
                .timeout(timeout)
                .build()
                .map_err(|e| Error::local(e.to_string()))?,
            stream_client: Client::new(),
            base: base.trim().trim_end_matches('/').into(),
            token,
            ticket: ticket.into(),
        })
    }
    pub async fn get(&self, path: &str, query: &[(&str, &str)]) -> Result<Value, Error> {
        self.request(Method::GET, path, query, None).await
    }
    pub async fn post(&self, path: &str, body: Value) -> Result<Value, Error> {
        self.request(Method::POST, path, &[], Some(body)).await
    }
    pub async fn reducer(&self, name: &str, body: Value) -> Result<Value, Error> {
        if !matches!(
            name,
            "record-streaming-second"
                | "service-bootstrap"
                | "upsert-member"
                | "remove-member"
                | "update-phone"
                | "set-stream-desired-state"
                | "begin-cold-restart"
                | "advance-cold-restart"
                | "append-stream-command"
                | "update-relay-current-report"
                | "append-safe-operational-log"
                | "cancel-latest-ticket-reselect"
        ) {
            return Err(Error::local("unsupported Spacetime sidecar reducer"));
        }
        self.post(&format!("/internal/v1/reducers/{name}"), body)
            .await
    }
    pub async fn snapshot(&self) -> Result<Snapshot, Error> {
        let mut value = self.get("/snapshot", &[("ticketId", &self.ticket)]).await?;
        if text(&value["ticket"], "id").trim().is_empty() {
            value["ticket"]["id"] = json!(self.ticket);
        }
        if text(&value["ticket"], "displayName").trim().is_empty() {
            value["ticket"]["displayName"] = json!("ViVi timed ticket");
        }
        if text(&value, "stateBackend").trim().is_empty() {
            value["stateBackend"] = json!("spacetime");
        }
        Ok(Snapshot(value))
    }
    async fn request(
        &self,
        method: Method,
        path: &str,
        query: &[(&str, &str)],
        body: Option<Value>,
    ) -> Result<Value, Error> {
        let body = body.map(|v| serde_json::to_vec(&v).unwrap());
        if body.as_ref().is_some_and(|b| b.len() > REQUEST_MAX) {
            return Err(Error::local(
                "Spacetime sidecar request exceeded 65536 bytes",
            ));
        }
        for attempt in 0..4 {
            let result = self
                .once(method.clone(), path, query, body.as_deref())
                .await;
            match result {
                Err(ref error)
                    if error.retry
                        && attempt < 3
                        && path != "/internal/v1/reducers/record-streaming-second" =>
                {
                    tokio::time::sleep(Duration::from_millis((attempt + 1) * 100)).await
                }
                _ => return result,
            }
        }
        unreachable!()
    }
    async fn once(
        &self,
        method: Method,
        path: &str,
        query: &[(&str, &str)],
        body: Option<&[u8]>,
    ) -> Result<Value, Error> {
        let mut request = self
            .client
            .request(method, format!("{}{path}", self.base))
            .query(query)
            .bearer_auth(&self.token);
        if let Some(body) = body {
            request = request
                .header("content-type", "application/json")
                .body(body.to_vec());
        }
        let response = request.send().await.map_err(|e| Error {
            status: None,
            detail: "call Spacetime sidecar failed".into(),
            retry: !e.is_timeout(),
        })?;
        let status = response.status().as_u16();
        let mut chunks = response.bytes_stream();
        let mut bytes = Vec::new();
        while let Some(chunk) = chunks.next().await {
            let chunk = chunk.map_err(|_| Error::local("read Spacetime sidecar response"))?;
            if bytes.len() + chunk.len() > RESPONSE_MAX {
                return Err(Error::local(
                    "Spacetime sidecar response exceeded 1048576 bytes",
                ));
            }
            bytes.extend_from_slice(&chunk);
        }
        if !(200..300).contains(&status) {
            let detail = String::from_utf8_lossy(&bytes);
            let detail = detail
                .split("Stack backtrace:")
                .next()
                .unwrap_or("")
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ");
            let retry = status == 429
                || status >= 500
                || status == 401 && detail.contains("Error fetching public key");
            let detail = if detail.len() > 240 {
                format!("{}...", &detail[..detail.floor_char_boundary(240)].trim())
            } else {
                detail
            };
            return Err(Error {
                status: Some(status),
                detail,
                retry,
            });
        }
        if bytes.iter().all(u8::is_ascii_whitespace) {
            return Ok(Value::Null);
        }
        serde_json::from_slice(&bytes)
            .map_err(|_| Error::local("decode Spacetime sidecar response"))
    }
    pub async fn events(&self, path: &str) -> Result<reqwest::Response, Error> {
        let response = self
            .stream_client
            .get(format!("{}{path}", self.base))
            .bearer_auth(&self.token)
            .send()
            .await
            .map_err(|_| Error::local("sidecar subscription unavailable"))?;
        if response.status() != 200 {
            return Err(Error::local(format!(
                "sidecar subscription HTTP {}",
                response.status()
            )));
        }
        Ok(response)
    }
}

#[derive(Clone, Debug)]
pub struct Snapshot(pub Value);
pub fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value[key].as_str().unwrap_or("")
}
pub fn normalize_email(value: &str) -> String {
    value.trim().to_lowercase()
}
impl Snapshot {
    pub fn member(&self, email: &str) -> Option<&Value> {
        let email = normalize_email(email);
        self.0["members"]
            .as_array()?
            .iter()
            .find(|m| m["active"] == true && normalize_email(text(m, "email")) == email)
    }
    pub fn admin(&self, email: &str) -> bool {
        self.member(email)
            .is_some_and(|m| matches!(text(m, "role"), "admin" | "owner"))
    }
    pub fn owner(&self, email: &str) -> bool {
        self.member(email)
            .is_some_and(|m| text(m, "role") == "owner")
    }
    pub fn public(&self, email: &str) -> Value {
        let mut result = json!({"ticket":self.0["ticket"],"serverTime":text(&self.0,"serverTime"),"stateBackend":text(&self.0,"stateBackend")});
        if self.admin(email) {
            let viewers: Vec<Value> = self.0["viewers"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|v| v["connected"] == true)
                .map(|v| json!({"label":normalize_email(text(v,"email"))}))
                .collect();
            result["viewerCount"] = json!(viewers.len());
            if !viewers.is_empty() {
                result["viewerPresence"] = json!(viewers);
            }
        }
        let phone = &self.0["phone"];
        if !phone.is_null() {
            result["phone"] = json!({"id":text(phone,"id"),"attachName":text(phone,"attachName"),"desiredState":text(phone,"desiredState")});
            if !text(phone, "lastSeenAt").is_empty() {
                result["phone"]["lastSeenAt"] = phone["lastSeenAt"].clone();
            }
        }
        result
    }
}
