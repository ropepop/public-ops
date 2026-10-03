use super::{Reply, error};
use crate::json_compat::{Fields, fold, go_json_text, go_lossy};
use axum::{
    body::Body,
    http::{HeaderMap, Request, Uri},
};
use http_body_util::BodyExt;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{collections::BTreeMap, net::SocketAddr};
pub struct RequestData {
    pub method: String,
    pub uri: Uri,
    pub path: String,
    pub query: BTreeMap<String, Vec<String>>,
    pub headers: HeaderMap,
    pub peer: SocketAddr,
    pub body: Body,
}
impl RequestData {
    pub fn new(req: Request<Body>, peer: SocketAddr) -> std::result::Result<Self, Reply> {
        let (parts, body) = req.into_parts();
        let raw = parts.uri.path();
        let path = decode(raw, false).ok_or_else(|| error(400, "bad path"))?;
        let lower = raw.to_lowercase();
        if lower.contains("%2f")
            || lower.contains("%5c")
            || [raw, path.as_str()].iter().any(|p| {
                p.contains("//") || p.contains('\\') || p.split('/').any(|v| v == "." || v == "..")
            })
        {
            return Err(error(400, "bad path"));
        }
        let query = query(parts.uri.query().unwrap_or_default());
        Ok(Self {
            method: parts.method.to_string(),
            uri: parts.uri,
            path,
            query,
            headers: parts.headers,
            peer,
            body,
        })
    }
    pub fn query(&self, key: &str) -> &str {
        self.query
            .get(key)
            .and_then(|v| v.first())
            .map(String::as_str)
            .unwrap_or_default()
    }
    pub fn header(&self, key: &str) -> &str {
        self.headers
            .get(key)
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default()
    }
    pub fn cookie(&self, name: &str) -> Option<String> {
        for header in self.headers.get_all("cookie") {
            if let Ok(raw) = header.to_str() {
                for field in raw.split(';') {
                    if let Some((key, value)) = field.trim().split_once('=')
                        && key.trim() == name
                    {
                        let value = value.trim();
                        let value = value
                            .strip_prefix('"')
                            .and_then(|s| s.strip_suffix('"'))
                            .unwrap_or(value);
                        if value.bytes().all(|b| {
                            (0x20..0x7f).contains(&b) && b != b'"' && b != b';' && b != b'\\'
                        }) {
                            return Some(value.into());
                        }
                    }
                }
            }
        }
        None
    }
    pub async fn json<T: for<'de> Deserialize<'de> + Serialize + Default>(
        &mut self,
        maximum: usize,
    ) -> std::result::Result<T, Reply> {
        let mut bytes = Vec::new();
        while let Some(frame) = self.body.frame().await {
            let frame = frame.map_err(|_| error(400, "invalid json"))?;
            let Ok(data) = frame.into_data() else {
                continue;
            };
            let limit = maximum.saturating_sub(bytes.len());
            let exceeded = data.len() > limit;
            bytes.extend_from_slice(&data[..data.len().min(limit)]);
            // Go Decode reads one value only, and ignores trailing data once it is complete.
            let first = serde_json::Deserializer::from_str(&go_json_text(&bytes))
                .into_iter::<Fields>()
                .next();
            match first {
                Some(Ok(value)) => {
                    let defaults = serde_json::to_value(T::default()).unwrap();
                    let mut fields = serde_json::Map::new();
                    for (key, value) in value.0 {
                        let Some(key) = defaults
                            .as_object()
                            .unwrap()
                            .keys()
                            .find(|candidate| **candidate == key)
                            .or_else(|| {
                                defaults
                                    .as_object()
                                    .unwrap()
                                    .keys()
                                    .find(|candidate| fold(candidate) == fold(&key))
                            })
                            .cloned()
                        else {
                            continue;
                        };
                        let value: Value = serde_json::from_str(value.get())
                            .map_err(|_| error(400, "invalid json"))?;
                        let default = &defaults[&key];
                        // Go records a field type error even if a later duplicate
                        // would overwrite it. Null leaves scalar fields unchanged,
                        // while optional pointer/map fields are cleared.
                        serde_json::from_value::<T>(serde_json::json!({key.clone():value.clone()}))
                            .map_err(|_| error(400, "invalid json"))?;
                        if !value.is_null() || default.is_null() {
                            fields.insert(key, value);
                        }
                    }
                    return serde_json::from_value(Value::Object(fields))
                        .map_err(|_| error(400, "invalid json"));
                }
                Some(Err(e)) if !e.is_eof() => return Err(error(400, "invalid json")),
                _ => {}
            }
            if exceeded {
                return Err(error(413, "request body too large"));
            }
        }
        Err(error(400, "invalid json"))
    }
    pub fn content_json(&self) -> bool {
        self.header("content-type")
            .split(';')
            .next()
            .unwrap_or_default()
            .trim()
            .eq_ignore_ascii_case("application/json")
    }
}

fn decode(raw: &str, plus: bool) -> Option<String> {
    let mut bytes = Vec::new();
    let raw = raw.as_bytes();
    let mut i = 0;
    while i < raw.len() {
        match raw[i] {
            b'%' => {
                let digits = std::str::from_utf8(raw.get(i + 1..i + 3)?).ok()?;
                bytes.push(u8::from_str_radix(digits, 16).ok()?);
                i += 3
            }
            b'+' if plus => {
                bytes.push(b' ');
                i += 1
            }
            v => {
                bytes.push(v);
                i += 1
            }
        }
    }
    Some(go_lossy(&bytes))
}
pub fn query(raw: &str) -> BTreeMap<String, Vec<String>> {
    let mut query = BTreeMap::new();
    for item in raw.split('&') {
        if item.is_empty() || item.contains(';') {
            continue;
        }
        let (key, value) = item.split_once('=').unwrap_or((item, ""));
        if let (Some(key), Some(value)) = (decode(key, true), decode(value, true)) {
            query.entry(key).or_insert_with(Vec::new).push(value)
        }
    }
    query
}
