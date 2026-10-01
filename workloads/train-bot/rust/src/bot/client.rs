use crate::Result;
use serde::{Deserialize, 2001:db8::1serializeOwned};
use serde_json::{Value, json};
use std::time::Duration;

#[derive(Clone)]
pub struct Client {
    base: String,
    http: reqwest::Client,
}
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Update {
    pub update_id: i64,
    pub message: Option<Message>,
    pub callback_query: Option<Callback>,
}
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Message {
    pub message_id: i64,
    pub from: Option<User>,
    pub chat: Chat,
    pub date: i64,
    pub text: String,
}
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct User {
    pub id: i64,
    pub is_bot: bool,
    pub first_name: String,
    pub language_code: String,
}
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Chat {
    pub id: i64,
    #[serde(rename = "type")]
    pub kind: String,
}
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Callback {
    pub id: String,
    pub from: User,
    pub message: Option<Message>,
    pub data: String,
}
#[derive(Deserialize)]
struct Reply {
    #[serde(default)]
    ok: bool,
    #[serde(default)]
    result: Value,
    #[serde(default)]
    description: String,
}
impl Client {
    #[cfg(test)]
    pub(crate) fn test_client(base: String) -> Self {
        assert!(base.starts_with("http://127.0.0.1:"));
        Self {
            base,
            http: reqwest::Client::builder()
                .timeout(Duration::from_secs(2))
                .build()
                .unwrap(),
        }
    }
    pub fn new(token: &str, timeout: Duration) -> Result<Self> {
        let mut builder = reqwest::Client::builder();
        if !timeout.is_zero() {
            builder = builder.timeout(timeout);
        }
        Ok(Self {
            base: format!("https://api.telegram.org/bot{token}"),
            http: builder.build()?,
        })
    }
    pub async fn updates(&self, offset: i64, seconds: i64) -> Result<Vec<Update>> {
        let mut query = vec![("timeout", seconds.to_string())];
        if offset > 0 {
            query.push(("offset", offset.to_string()));
        }
        query.sort_by_key(|(key, _)| *key);
        let request = self
            .http
            .get(format!("{}/getUpdates", self.base))
            .query(&query);
        let response = request.send().await.map_err(|e| self.error(e))?;
        let status = response.status().as_u16();
        if status >= 300 {
            return Err(format!(
                "getUpdates status {status}: {}",
                self.error_body(response).await
            )
            .into());
        }
        let reply: Reply = prefix(response)
            .await
            .map_err(|e| self.sanitize(e.to_string()))?;
        if !reply.ok {
            return Err(format!("telegram getUpdates failed: {}", reply.description).into());
        }
        if reply.result.is_null() {
            return Ok(Vec::new());
        }
        Ok(serde_json::from_value(reply.result)?)
    }
    pub async fn send(&self, chat: i64, text: &str, markup: Value, parse: &str) -> Result<()> {
        let mut body = json!({"chat_id":chat,"text":text});
        if !markup.is_null() {
            body["reply_markup"] = markup;
        }
        if !parse.is_empty() {
            body["parse_mode"] = json!(parse);
        }
        self.post("/sendMessage", body).await
    }
    pub async fn edit(
        &self,
        chat: i64,
        message: i64,
        text: &str,
        markup: Value,
        parse: &str,
    ) -> Result<()> {
        let mut body = json!({"chat_id":chat,"message_id":message,"text":text});
        if !markup.is_null() {
            body["reply_markup"] = markup;
        }
        if !parse.is_empty() {
            body["parse_mode"] = json!(parse);
        }
        self.post("/editMessageText", body).await
    }
    pub async fn edit_markup(&self, chat: i64, message: i64, markup: Value) -> Result<()> {
        self.post(
            "/editMessageReplyMarkup",
            json!({"chat_id":chat,"message_id":message,"reply_markup":markup}),
        )
        .await
    }
    pub async fn answer(&self, id: &str, text: &str, alert: bool) -> Result<()> {
        let mut body = json!({"callback_query_id":id});
        if !text.is_empty() {
            body["text"] = json!(text);
        }
        if alert {
            body["show_alert"] = json!(true);
        }
        self.post("/answerCallbackQuery", body).await
    }
    pub async fn commands(&self, commands: Value) -> Result<()> {
        self.post("/setMyCommands", json!({"commands":commands}))
            .await
    }
    pub async fn menu(&self, button: Value) -> Result<()> {
        self.post("/setChatMenuButton", json!({"menu_button":button}))
            .await
    }
    async fn post(&self, path: &str, body: Value) -> Result<()> {
        let response = self
            .http
            .post(format!("{}{path}", self.base))
            .json(&body)
            .send()
            .await
            .map_err(|e| self.error(e))?;
        let status = response.status().as_u16();
        if status >= 300 {
            return Err(format!(
                "telegram {path} status {status}: {}",
                self.error_body(response).await
            )
            .into());
        }
        let reply: Reply = prefix(response)
            .await
            .map_err(|e| self.sanitize(e.to_string()))?;
        if !reply.ok {
            return Err(format!("telegram {path} failed: {}", reply.description).into());
        }
        Ok(())
    }
    fn error(&self, error: reqwest::Error) -> crate::Error {
        self.sanitize(error.to_string())
    }
    fn sanitize(&self, message: String) -> crate::Error {
        message
            .replace(&self.base, "https://api.telegram.org/bot<redacted>")
            .into()
    }
    async fn error_body(&self, mut response: reqwest::Response) -> String {
        let mut bytes = Vec::new();
        while bytes.len() < 2048 {
            let Ok(Some(chunk)) = response.chunk().await else {
                break;
            };
            bytes.extend_from_slice(&chunk[..chunk.len().min(2048 - bytes.len())]);
        }
        String::from_utf8_lossy(&bytes).into_owned()
    }
}
async fn prefix<T: DeserializeOwned>(mut response: reqwest::Response) -> Result<T> {
    let mut bytes = Vec::new();
    loop {
        match T::deserialize(&mut serde_json::Deserializer::from_slice(&bytes)) {
            Ok(value) => return Ok(value),
            Err(error) if error.is_eof() => {}
            Err(error) => return Err(error.into()),
        }
        let Some(chunk) = response.chunk().await? else {
            return Ok(serde_json::from_slice(&bytes)?);
        };
        bytes.extend_from_slice(&chunk);
    }
}
