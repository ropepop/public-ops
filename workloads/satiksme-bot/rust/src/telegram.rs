//! Existing Bot API transport; each outbound message is one bounded request.
use crate::{Result, json_compat::go_json_text, runtime::Runtime, time::Time};
use serde::{Deserialize, 2001:db8::1serializeOwned};
use serde_json::{Value, json};
use std::sync::{Arc, RwLock};
use tokio_util::sync::CancellationToken;

// The Bot API uses Go's object decoder contract: case-insensitive names,
// ordered duplicate updates, ignored scalar nulls and merged nested objects.
#[derive(Default)]
pub struct Update {
    pub update_id: i64,
    pub message: Option<Message>,
}
#[derive(Default)]
pub struct Message {
    pub message_id: i64,
    pub from: Option<User>,
    pub chat: Chat,
    pub date: i64,
    pub text: String,
}
#[derive(Default)]
pub struct User {
    pub id: i64,
    pub is_bot: bool,
    pub first_name: String,
    pub language_code: String,
}
#[derive(Default)]
pub struct Chat {
    pub id: i64,
    pub kind: String,
}
#[derive(Default)]
struct Response<T: Default> {
    ok: bool,
    result: T,
    description: String,
}

#[derive(Debug)]
pub struct TelegramError {
    message: String,
    pub retry_after_seconds: i64,
    pub permanent: bool,
}
impl std::fmt::Display for TelegramError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}
impl std::error::Error for TelegramError {}

fn api_error(message: String, status: Option<u16>, bytes: &[u8]) -> crate::Error {
    let payload = serde_json::Deserializer::from_str(&go_json_text(bytes))
        .into_iter::<Value>()
        .next()
        .and_then(std::result::Result::ok)
        .unwrap_or(Value::Null);
    let code = payload["error_code"]
        .as_u64()
        .and_then(|v| u16::try_from(v).ok());
    let verified = payload["ok"] == false
        && code.is_some()
        && status.is_none_or(|status| Some(status) == code);
    let retry_after_seconds = if verified && code == Some(429) {
        payload["parameters"]["retry_after"]
            .as_i64()
            .filter(|seconds| *seconds > 0)
            .filter(|seconds| {
                chrono::Duration::try_seconds(*seconds)
                    .is_some_and(|duration| Time::now().0.checked_add_signed(duration).is_some())
            })
            .unwrap_or(0)
    } else {
        0
    };
    let permanent = verified
        && matches!(code, Some(400 | 403))
        && matches!(
            payload["description"].as_str(),
            Some(
                "Bad Request: chat not found"
                    | "Forbidden: bot was blocked by the user"
                    | "Forbidden: user is deactivated"
                    | "Forbidden: bot was kicked from the group chat"
                    | "Forbidden: bot was kicked from the supergroup chat"
                    | "Forbidden: bot was kicked from the channel chat"
            )
        );
    Box::new(TelegramError {
        message,
        retry_after_seconds,
        permanent,
    })
}
trait MergeObject: Default {
    fn merge(
        &mut self,
        fields: crate::json_compat::Fields,
    ) -> std::result::Result<(), serde_json::Error>;
}
fn scalar<T: DeserializeOwned>(
    target: &mut T,
    value: &str,
) -> std::result::Result<(), serde_json::Error> {
    if value != "null" {
        *target = serde_json::from_str(value)?;
    }
    Ok(())
}
fn object<T: MergeObject>(
    target: &mut T,
    value: &str,
) -> std::result::Result<(), serde_json::Error> {
    target.merge(serde_json::from_str(value)?)
}
fn pointer<T: MergeObject>(
    target: &mut Option<T>,
    value: &str,
) -> std::result::Result<(), serde_json::Error> {
    if value == "null" {
        *target = None;
        Ok(())
    } else {
        object(target.get_or_insert_with(T::default), value)
    }
}
macro_rules! decode_object {($($kind:ty),*)=>{$(impl<'de> Deserialize<'de> for $kind {fn deserialize<D:serde::Deserializer<'de>>(d:D)->std::result::Result<Self,2001:db8::1rror>{let fields=crate::json_compat::Fields::deserialize(d)?;let mut out=Self::default();out.merge(fields).map_err(serde::de::Error::custom)?;Ok(out)}})*};}
decode_object!(Update, Message, User, Chat);
impl MergeObject for Update {
    fn merge(
        &mut self,
        fields: crate::json_compat::Fields,
    ) -> std::result::Result<(), serde_json::Error> {
        for (k, v) in fields.0 {
            match crate::json_compat::fold(&k).as_str() {
                "UPDATE_ID" => scalar(&mut self.update_id, v.get())?,
                "MESSAGE" => pointer(&mut self.message, v.get())?,
                _ => {}
            }
        }
        Ok(())
    }
}
impl MergeObject for Message {
    fn merge(
        &mut self,
        fields: crate::json_compat::Fields,
    ) -> std::result::Result<(), serde_json::Error> {
        for (k, v) in fields.0 {
            match crate::json_compat::fold(&k).as_str() {
                "MESSAGE_ID" => scalar(&mut self.message_id, v.get())?,
                "FROM" => pointer(&mut self.from, v.get())?,
                "CHAT" => object(&mut self.chat, v.get())?,
                "DATE" => scalar(&mut self.date, v.get())?,
                "TEXT" => scalar(&mut self.text, v.get())?,
                _ => {}
            }
        }
        Ok(())
    }
}
impl MergeObject for User {
    fn merge(
        &mut self,
        fields: crate::json_compat::Fields,
    ) -> std::result::Result<(), serde_json::Error> {
        for (k, v) in fields.0 {
            match crate::json_compat::fold(&k).as_str() {
                "ID" => scalar(&mut self.id, v.get())?,
                "IS_BOT" => scalar(&mut self.is_bot, v.get())?,
                "FIRST_NAME" => scalar(&mut self.first_name, v.get())?,
                "LANGUAGE_CODE" => scalar(&mut self.language_code, v.get())?,
                _ => {}
            }
        }
        Ok(())
    }
}
impl MergeObject for Chat {
    fn merge(
        &mut self,
        fields: crate::json_compat::Fields,
    ) -> std::result::Result<(), serde_json::Error> {
        for (k, v) in fields.0 {
            match crate::json_compat::fold(&k).as_str() {
                "ID" => scalar(&mut self.id, v.get())?,
                "TYPE" => scalar(&mut self.kind, v.get())?,
                _ => {}
            }
        }
        Ok(())
    }
}
impl<'de, T: Default + DeserializeOwned> Deserialize<'de> for Response<T> {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Self, 2001:db8::1rror> {
        let fields = crate::json_compat::Fields::deserialize(d)?;
        let mut out = Self::default();
        for (k, v) in fields.0 {
            let result = match crate::json_compat::fold(&k).as_str() {
                "OK" => scalar(&mut out.ok, v.get()),
                "DESCRIPTION" => scalar(&mut out.description, v.get()),
                "RESULT" => serde_json::from_str(v.get()).map(|value| out.result = value),
                _ => Ok(()),
            };
            result.map_err(serde::de::Error::custom)?;
        }
        Ok(out)
    }
}
#[derive(Clone)]
pub struct Client {
    base: String,
    client: reqwest::Client,
}
impl Client {
    pub fn new(token: &str, client: reqwest::Client) -> Self {
        Self {
            base: format!("https://api.telegram.org/bot{token}"),
            client,
        }
    }
    async fn request<T: Default + DeserializeOwned>(
        &self,
        request: reqwest::RequestBuilder,
        label: &str,
        stop: &CancellationToken,
    ) -> Result<T> {
        let task = async {
            let mut response = request.send().await.map_err(|e| {
                e.to_string()
                    .replace(&self.base, "https://api.telegram.org/bot<redacted>")
            })?;
            let status = response.status().as_u16();
            let mut bytes = Vec::new();
            if status >= 300 {
                while bytes.len() < 2048 {
                    match response.chunk().await {
                        Ok(Some(chunk)) => {
                            bytes.extend_from_slice(&chunk[..chunk.len().min(2048 - bytes.len())])
                        }
                        _ => break,
                    }
                }
                return Err(api_error(
                    format!(
                        "telegram {label} status {status}: {}",
                        crate::json_compat::go_lossy(&bytes)
                    ),
                    Some(status),
                    &bytes,
                ));
            }
            // A streaming decoder preserves Go's first-value contract and does not wait for unrelated trailing bytes.
            loop {
                match response.chunk().await? {
                    Some(chunk) => bytes.extend_from_slice(&chunk),
                    None => {
                        let payload = serde_json::Deserializer::from_str(&go_json_text(&bytes))
                            .into_iter::<Option<Response<T>>>()
                            .next()
                            .ok_or("EOF")??
                            .unwrap_or_default();
                        return if payload.ok {
                            Ok(payload.result)
                        } else {
                            Err(api_error(
                                format!("telegram {label} failed: {}", payload.description),
                                None,
                                &bytes,
                            ))
                        };
                    }
                }
                match serde_json::Deserializer::from_str(&go_json_text(&bytes))
                    .into_iter::<Option<Response<T>>>()
                    .next()
                {
                    Some(Ok(payload)) => {
                        let payload = payload.unwrap_or_default();
                        return if payload.ok {
                            Ok(payload.result)
                        } else {
                            Err(api_error(
                                format!("telegram {label} failed: {}", payload.description),
                                None,
                                &bytes,
                            ))
                        };
                    }
                    Some(Err(e)) if !e.is_eof() => return Err(e.into()),
                    _ => {}
                }
            }
        };
        tokio::select! {biased;_=stop.cancelled()=>Err("context canceled".into()),result=task=>result}
    }
    pub async fn updates(
        &self,
        offset: i64,
        timeout: i64,
        stop: &CancellationToken,
    ) -> Result<Vec<Update>> {
        let query = if offset > 0 {
            format!("offset={offset}&timeout={timeout}")
        } else {
            format!("timeout={timeout}")
        };
        Ok(self
            .request::<Option<Vec<Update>>>(
                self.client.get(format!("{}/getUpdates?{query}", self.base)),
                "getUpdates",
                stop,
            )
            .await?
            .unwrap_or_default())
    }
    pub async fn post(&self, method: &str, payload: Value, stop: &CancellationToken) -> Result<()> {
        self.request::<Option<Box<serde_json::value::RawValue>>>(
            self.client
                .post(format!("{}{method}", self.base))
                .header("Content-Type", "application/json")
                .body(telegramweb::signing::go_json(&payload)?),
            method,
            stop,
        )
        .await
        .map(|_| ())
    }
    pub async fn send(
        &self,
        chat: Value,
        text: &str,
        markup: Option<Value>,
        stop: &CancellationToken,
    ) -> Result<()> {
        let mut payload = json!({"chat_id":chat,"text":text});
        if let Some(markup) = markup {
            payload["reply_markup"] = markup;
        }
        self.post("/sendMessage", payload, stop).await
    }
    pub async fn run(
        &self,
        url: &str,
        poll_timeout: i64,
        runtime: Arc<RwLock<Runtime>>,
        stop: CancellationToken,
    ) -> Result<()> {
        let url = url.trim();
        let mut configuration = vec![(
            "/setMyCommands",
            json!({"commands":[{"command":"start","description":"Atvērt Kontroli"},{"command":"menu","description":"Parādīt saites"}]}),
        )];
        if !url.is_empty() {
            configuration.push(("/setChatMenuButton",json!({"menu_button":{"type":"web_app","text":"Atvērt Kontroli","web_app":{"url":url}}})));
        }
        configuration.extend([("/setMyName",json!({"name":"Kontrole"})),("/setMyShortDescription",json!({"short_description":"Satiksmes karte un kontroles ziņojumi Rīgā."})),("/setMyDescription",json!({"description":"Kontrole parāda Rīgas satiksmes karti, aktīvo transportu un kontroles ziņojumus. Telegram sesija ļauj anonīmi ziņot, balsot un komentēt."}))]);
        for (method, payload) in configuration {
            if let Err(e) = self.post(method, payload, &stop).await {
                eprintln!("telegram {} error: {e}", &method[1..]);
            }
        }
        let mut text="Kontrole — satiksmes karte un kontroles ziņojumi Rīgā.\nAtver Kontroli, lai redzētu pieturas, aktīvo transportu un ziņojumus vienuviet.".to_string();
        let markup = if url.is_empty() {
            json!({"keyboard":[],"resize_keyboard":true})
        } else {
            text.push_str(&format!("\nKontrole: {url}"));
            json!({"inline_keyboard":[[{"text":"Atvērt Kontroli","web_app":{"url":url}}]]})
        };
        let mut offset = 0;
        let mut backoff = 2;
        while !stop.is_cancelled() {
            match self.updates(offset, poll_timeout, &stop).await {
                Err(error) => {
                    eprintln!("telegram getUpdates error: {error}");
                    runtime
                        .write()
                        .unwrap()
                        .telegram_error(Time::now(), error.to_string());
                    let jitter = telegramweb::signing::random_bytes::<8>()
                        .map(|bytes| u64::from_le_bytes(bytes) % 250_000_000)
                        .unwrap_or_default();
                    tokio::select! {_=stop.cancelled()=>{},_=tokio::time::sleep(std::time::Duration::from_secs(backoff)+std::time::Duration::from_nanos(jitter))=>{}}
                    backoff = (backoff * 2).min(30);
                }
                Ok(updates) => {
                    backoff = 2;
                    for update in updates {
                        if update.update_id >= offset {
                            offset = update.update_id.wrapping_add(1);
                        }
                        if let Some(message) = update.message
                            && message.from.is_some()
                            && let Err(error) = self
                                .send(json!(message.chat.id), &text, Some(markup.clone()), &stop)
                                .await
                        {
                            eprintln!("handle message {} error: {error}", message.message_id);
                        }
                    }
                    runtime
                        .write()
                        .unwrap()
                        .telegram_success(Time::now(), offset.wrapping_sub(1));
                }
            }
        }
        Ok(())
    }
}
