//! Native collection owner. The narrow gotd adapter only transports Telegram RPCs.
use super::{ChatAnalyzerMessage, config::Options};
use crate::{
    Result,
    model::{nickname, stable_id},
    spacetime::Database,
    time::Time,
};
use chrono::{Duration as SignedDuration, TimeZone, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::BTreeMap, process::Stdio, time::Duration};
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    process::{Child, ChildStdin, ChildStdout, Command},
};
use tokio_util::sync::CancellationToken;

// Bound a wedged pipe peer without shortening gotd's 35s dial and bounded
// RPC retry waits. Each exchange is read-only; all partial pages are discarded
// before the worker can commit a checkpoint on a failed collection.
const ADAPTER_RESPONSE_TIMEOUT: Duration = Duration::from_secs(180);

#[derive(Clone, Default, Debug, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Message {
    pub id: i64,
    pub date: i64,
    pub sender_id: i64,
    pub reply_to_message_id: i64,
    pub text: String,
}
#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Collection {
    pub messages: Vec<ChatAnalyzerMessage>,
    pub checkpoint_message_ids: BTreeMap<String, i64>,
    pub skipped_stale: i64,
}
pub fn bounded_history_limit(limit: i64) -> i64 {
    if limit <= 0 { 25 } else { limit.min(100) }
}
pub fn peer_descriptor(raw: &str) -> Result<Value> {
    let raw = raw.trim();
    let lower = raw.to_lowercase();
    let integer = |value: &str, error: &'static str| {
        value
            .trim()
            .parse::<i64>()
            .ok()
            .filter(|id| *id != 0)
            .ok_or(error)
    };
    if lower.starts_with("chat:") {
        return Ok(
            json!({"kind":"chat","id":integer(&raw[5..], "invalid Telegram chat descriptor")?.wrapping_abs()}),
        );
    }
    if lower.starts_with("channel:") {
        let parts: Vec<_> = raw.split(':').collect();
        if parts.len() != 3 {
            return Err("channel descriptor must be channel:<id>:<accessHash>".into());
        }
        return Ok(
            json!({"kind":"channel","id":integer(parts[1], "invalid Telegram channel id")?.wrapping_abs(),"accessHash":integer(parts[2], "invalid Telegram channel access hash")?}),
        );
    }
    if raw.starts_with('@') || lower.contains("t.me/") {
        let mut username = raw;
        for prefix in ["https://t.me/", "http://t.me/", "t.me/", "@"] {
            username = username.strip_prefix(prefix).unwrap_or(username);
        }
        username = username.trim_matches('/');
        if username.is_empty() {
            return Err("telegram username is empty".into());
        }
        return Ok(json!({"kind":"username","username":username}));
    }
    let id = integer(raw, "unsupported Telegram chat descriptor")?;
    if id < -1_000_000_000_000 {
        return Err("telegram supergroup/channel numeric ids need channel:<id>:<accessHash> from the session setup command".into());
    }
    Ok(json!({"kind":"chat","id":id.wrapping_abs()}))
}
pub fn peer_checkpoint_key(response: &Value) -> Result<String> {
    let peer = &response["peer"];
    let kind = peer["kind"].as_str().unwrap_or_default();
    if matches!(kind, "chat" | "channel")
        && let Some(id) = peer["id"].as_i64()
    {
        return Ok(format!("{kind}:{id}"));
    }
    Err("Telegram adapter did not resolve checkpoint identity".into())
}
pub fn filter_messages(
    chat: &str,
    messages: &[Message],
    last: i64,
    now: Time,
    age: SignedDuration,
) -> Collection {
    let mut result = Collection::default();
    let mut max = last;
    for msg in messages {
        if msg.id <= last {
            continue;
        }
        max = max.max(msg.id);
        if msg.text.trim().is_empty() {
            continue;
        }
        let date = if msg.date <= 0 {
            now
        } else {
            Utc.timestamp_opt(msg.date, 0).unwrap().into()
        };
        if date < now - age {
            result.skipped_stale += 1;
            continue;
        }
        result.messages.push(ChatAnalyzerMessage {
            id: format!("{chat}:{}", msg.id),
            chat_id: chat.into(),
            message_id: msg.id,
            sender_id: msg.sender_id,
            sender_stable_id: stable_id(msg.sender_id),
            sender_nickname: nickname(msg.sender_id.max(0)),
            text: msg.text.clone(),
            message_date: date,
            received_at: now,
            reply_to_message_id: msg.reply_to_message_id,
            status: "pending".into(),
            ..Default::default()
        });
    }
    if max > last {
        result.checkpoint_message_ids.insert(chat.into(), max);
    }
    result.messages.sort_by_key(|m| m.message_id);
    result
}
#[allow(clippy::too_many_arguments)]
pub async fn collect_forward<F: AsyncFnMut(i64, i64) -> Result<Vec<Message>>>(
    chat: &str,
    last: i64,
    now: Time,
    age: SignedDuration,
    limit: i64,
    max_pages: i64,
    delay: Duration,
    stop: &CancellationToken,
    mut fetch: F,
) -> Result<Collection> {
    let mut result = Collection::default();
    let mut cursor = last;
    for page in 0..max_pages.max(1) {
        let messages = fetch(cursor, bounded_history_limit(limit)).await?;
        let partial = filter_messages(chat, &messages, cursor, now, age);
        let next = partial
            .checkpoint_message_ids
            .get(chat)
            .copied()
            .unwrap_or_default();
        let fresh = !partial.messages.is_empty();
        result.messages.extend(partial.messages);
        result.skipped_stale += partial.skipped_stale;
        if next > cursor {
            result.checkpoint_message_ids.insert(chat.into(), next);
        }
        if fresh || next <= cursor {
            break;
        }
        cursor = next;
        if page + 1 < max_pages.max(1) && !delay.is_zero() {
            tokio::select! {biased;_=stop.cancelled()=>return Err("context canceled".into()),_=tokio::time::sleep(delay)=>{}}
        }
    }
    Ok(result)
}
struct Transport {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
}
pub struct Collector {
    pub options: Options,
    pub executable: String,
    transport: Option<Transport>,
}
impl Collector {
    pub fn new(options: Options, executable: String) -> Self {
        Self {
            options,
            executable,
            transport: None,
        }
    }
    async fn request(&mut self, payload: Value, stop: &CancellationToken) -> Result<Value> {
        let transport = self
            .transport
            .as_mut()
            .ok_or("Telegram adapter unavailable")?;
        let exchange = async {
            transport
                .input
                .write_all(&serde_json::to_vec(&payload)?)
                .await?;
            transport.input.write_all(b"\n").await?;
            transport.input.flush().await?;
            let mut bytes = Vec::new();
            // Telegram text is bounded; reject a corrupt adapter before an unbounded allocation.
            let mut reader = (&mut transport.output).take(4 << 20);
            let count = reader.read_until(b'\n', &mut bytes).await?;
            if count == 0 || bytes.last() != Some(&b'\n') {
                return Err("Telegram adapter disconnected or response exceeded limit".into());
            }
            let value: Value = serde_json::from_slice(&bytes)?;
            if value.get("error").is_some() {
                return Err(match value["code"].as_str() {
                    Some("session_unauthorized") => "Telegram account session is not authorized",
                    Some("timeout") => "Telegram collection timeout",
                    Some("canceled") => "context canceled",
                    _ => "Telegram collection failed",
                }
                .into());
            }
            Ok(value)
        };
        tokio::select! {
            biased;
            _=stop.cancelled()=>Err("context canceled".into()),
            result=tokio::time::timeout(ADAPTER_RESPONSE_TIMEOUT,exchange)=>match result {
                Ok(result)=>result,
                Err(_)=>Err("Telegram adapter response deadline exceeded".into()),
            }
        }
    }
    async fn start(&mut self, stop: &CancellationToken) -> Result<()> {
        if self.transport.is_some() {
            return Ok(());
        }
        let mut child = Command::new(&self.executable)
            // The helper receives only its own configuration over stdin.
            // Model keys and database signing settings stay with the worker.
            .env_clear()
            .envs(
                ["PATH", "HOME", "TZ"]
                    .into_iter()
                    .filter_map(|key| std::env::var_os(key).map(|value| (key, value))),
            )
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .map_err(|e| format!("start Telegram adapter: {e}"))?;
        let input = child.stdin.take().unwrap();
        let output = BufReader::new(child.stdout.take().unwrap());
        self.transport = Some(Transport {
            child,
            input,
            output,
        });
        // A malformed descriptor is refused only after gotd checks authorization,
        // preserving the old authentication/error priority without Go parsing.
        let (peer, input_error) = match peer_descriptor(&self.options.chat_id) {
            Ok(peer) => (peer, String::new()),
            Err(error) => (json!({"kind":"invalid"}), error.to_string()),
        };
        let value=self.request(json!({"operation":"configure","apiId":self.options.api_id,"apiHash":self.options.api_hash,"sessionFile":self.options.session_file,"chatId":self.options.chat_id,"peer":peer,"inputError":input_error}),stop).await?;
        if value["configured"] != true {
            return Err("Telegram adapter configuration rejected".into());
        }
        Ok(())
    }
    pub async fn collect(
        &mut self,
        db: &Database,
        now: Time,
        stop: &CancellationToken,
    ) -> Result<Collection> {
        let result = self.collect_inner(db, now, stop).await;
        // No partial result or damaged stream survives a failed collect. A fresh
        // child retries the first uncommitted page, using the same saved session.
        if result.is_err() {
            self.shutdown().await;
        }
        result
    }
    async fn history(
        &mut self,
        min: i64,
        limit: i64,
        stop: &CancellationToken,
    ) -> Result<Vec<Message>> {
        let value = self
            .request(
                json!({"operation":"history","minId":min,"limit":bounded_history_limit(limit)}),
                stop,
            )
            .await?;
        Ok(serde_json::from_value(
            value
                .get("messages")
                .cloned()
                .ok_or("Telegram history response missing messages")?,
        )?)
    }
    async fn collect_inner(
        &mut self,
        db: &Database,
        now: Time,
        stop: &CancellationToken,
    ) -> Result<Collection> {
        self.start(stop).await?;
        let response = self.request(json!({"operation":"start"}), stop).await?;
        let chat = peer_checkpoint_key(&response)?;
        let (last, found) = db.analyzer_checkpoint(&chat).await?;
        let mut result = Collection::default();
        if !found {
            if let Some(id) = self
                .history(0, 1, stop)
                .await?
                .iter()
                .map(|m| m.id)
                .max()
                .filter(|id| *id > 0)
            {
                result.checkpoint_message_ids.insert(chat, id);
            }
        } else {
            let age = SignedDuration::nanoseconds(self.options.max_message_age);
            let limit = self.options.collection_page_size;
            result = collect_forward(
                &chat,
                last,
                now,
                age,
                limit,
                4,
                Duration::from_millis(250),
                stop,
                async |min, limit| self.history(min, limit, stop).await,
            )
            .await?;
        }
        let end = self.request(json!({"operation":"finish"}), stop).await?;
        if end["finished"] != true {
            return Err("Telegram adapter did not finish collection".into());
        }
        Ok(result)
    }
    pub async fn shutdown(&mut self) {
        if let Some(mut transport) = self.transport.take() {
            // Closing the private request pipe cancels gotd even during an RPC.
            let _ = transport.input.shutdown().await;
            drop(transport.input);
            if tokio::time::timeout(Duration::from_secs(5), transport.child.wait())
                .await
                .is_err()
            {
                let _ = transport.child.kill().await;
                let _ = transport.child.wait().await;
            }
        }
    }
}
