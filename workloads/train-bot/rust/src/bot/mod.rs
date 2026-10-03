mod checkin;

mod client;
pub mod i18n;
mod notifier;
mod service;
pub use client::{Callback, Chat, Client, Message, Update, User};
pub use notifier::{Notifier, RideAlertPayload};
use serde_json::{Value, json};
pub use service::Bot;

#[derive(Debug)]
pub struct CallbackData {
    pub scope: String,
    pub action: String,
    pub args: Vec<String>,
}
impl CallbackData {
    pub fn parse(raw: &str) -> crate::Result<Self> {
        let parts: Vec<_> = raw.split(':').collect();
        if parts.len() < 2 {
            return Err("invalid callback parts".into());
        }
        if parts[0].is_empty() || parts[1].is_empty() {
            return Err("empty scope/action".into());
        }
        Ok(Self {
            scope: parts[0].into(),
            action: parts[1].into(),
            args: parts[2..].iter().map(|v| (*v).into()).collect(),
        })
    }
    pub fn arg(&self, index: usize) -> &str {
        self.args.get(index).map(String::as_str).unwrap_or_default()
    }
}
pub fn callback(scope: &str, action: &str, args: &[&str]) -> String {
    std::iter::once(scope)
        .chain(std::iter::once(action))
        .chain(args.iter().copied())
        .collect::<Vec<_>>()
        .join(":")
}
pub fn button(text: impl Into<String>, callback: impl Into<String>) -> Value {
    json!({"text":text.into(),"callback_data":callback.into()})
}
pub fn web_button(text: impl Into<String>, url: impl Into<String>) -> Value {
    json!({"text":text.into(),"web_app":{"url":url.into()}})
}
pub fn url_button(text: impl Into<String>, url: impl Into<String>) -> Value {
    json!({"text":text.into(),"url":url.into()})
}
pub fn keyboard(rows: Vec<Vec<Value>>) -> Value {
    json!({"inline_keyboard":rows})
}
pub fn main_keyboard(lang: &str, app: &str, incidents: &str) -> Value {
    let catalog = i18n::Catalog;
    let t = |key| catalog.t(lang, key, &[]);
    let mut rows = Vec::new();
    if !app.is_empty() {
        rows.push(vec![web_button(t("btn_open_app"), app)]);
    }
    if !incidents.is_empty() {
        rows.push(vec![web_button(t("btn_open_incidents"), incidents)]);
    }
    rows.push(vec![
        json!({"text":t("btn_main_settings")}),
        json!({"text":t("btn_main_help")}),
    ]);
    json!({"keyboard":rows,"resize_keyboard":true,"is_persistent":true,"input_field_placeholder":t("main_input_placeholder")})
}

#[cfg(test)]
#[path = "../../tests/support/bot_probe.rs"]
mod tests;
