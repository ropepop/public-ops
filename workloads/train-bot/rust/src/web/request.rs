use super::{Reply, error};
use axum::{
    body::Body,
    http::{HeaderMap, Request, Uri},
};
use http_body_util::BodyExt;
use serde::{
    Deserialize, Serialize,
    2001:db8::1{MapAccess, Visitor},
};
use serde_json::Value;
use std::{collections::BTreeMap, fmt, net::SocketAddr};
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
    ) -> std::result::Result<T, Reply> {
        let mut bytes = Vec::new();
        while let Some(frame) = self.body.frame().await {
            let frame = frame.map_err(|_| error(400, "invalid JSON body"))?;
            let Ok(data) = frame.into_data() else {
                continue;
            };
            let limit = 65536usize.saturating_sub(bytes.len());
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
                        let Some(default) = defaults.get(&key) else {
                            continue;
                        };
                        // Go records a field type error even if a later duplicate
                        // would overwrite it. Null leaves scalar fields unchanged,
                        // while optional pointer/map fields are cleared.
                        serde_json::from_value::<T>(serde_json::json!({key.clone():value.clone()}))
                            .map_err(|_| error(400, "invalid JSON body"))?;
                        if !value.is_null() || default.is_null() {
                            fields.insert(key, value);
                        }
                    }
                    return serde_json::from_value(Value::Object(fields))
                        .map_err(|_| error(400, "invalid JSON body"));
                }
                Some(Err(e)) if !e.is_eof() => return Err(error(400, "invalid JSON body")),
                _ => {}
            }
            if exceeded {
                return Err(error(413, "request body too large"));
            }
        }
        Err(error(400, "invalid JSON body"))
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
fn go_json_text(bytes: &[u8]) -> String {
    // Go replaces each invalid UTF-8 byte and unpaired UTF-16 escape with U+FFFD.
    // Keep valid surrogate pairs and escaped backslashes for the JSON parser.
    let mut bytes = crate::domain::go_lossy(bytes).into_bytes();
    let code = |bytes: &[u8], i: usize| -> Option<u16> {
        let escape = bytes.get(i..i + 6)?;
        (escape.starts_with(b"\\u"))
            .then(|| std::str::from_utf8(&escape[2..]).ok())
            .flatten()
            .and_then(|s| u16::from_str_radix(s, 16).ok())
    };
    let mut quoted = false;
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'"' {
            quoted = !quoted;
        } else if quoted && bytes[i] == b'\\' {
            if let Some(value) = code(&bytes, i) {
                if (0xd800..=0xdbff).contains(&value)
                    && code(&bytes, i + 6).is_some_and(|next| (0xdc00..=0xdfff).contains(&next))
                {
                    i += 12;
                    continue;
                }
                if (0xd800..=0xdfff).contains(&value) {
                    bytes[i..i + 6].copy_from_slice(b"\\ufffd");
                }
                i += 6;
                continue;
            }
            i += 2;
            continue;
        }
        i += 1;
    }
    String::from_utf8(bytes).unwrap()
}
struct Fields(Vec<(String, Value)>);
impl<'de> Deserialize<'de> for Fields {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Self, 2001:db8::1rror> {
        struct Object;
        impl<'de> Visitor<'de> for Object {
            type Value = Fields;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("JSON object")
            }
            fn visit_unit<E: serde::de::Error>(self) -> std::result::Result<Fields, E> {
                Ok(Fields(Vec::new()))
            }
            fn visit_map<M: MapAccess<'de>>(
                self,
                mut map: M,
            ) -> std::result::Result<Fields, M::Error> {
                let mut out = Vec::new();
                while let Some((key, value)) = map.next_entry::<String, Value>()? {
                    out.push((key.to_ascii_lowercase(), value));
                }
                Ok(Fields(out))
            }
        }
        d.deserialize_any(Object)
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
    Some(crate::domain::go_lossy(&bytes))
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
pub fn encode_query(query: &BTreeMap<String, Vec<String>>) -> String {
    query
        .iter()
        .flat_map(|(key, values)| {
            values
                .iter()
                .map(move |value| format!("{}={}", escape_query(key), escape_query(value)))
        })
        .collect::<Vec<_>>()
        .join("&")
}
fn escape_query(raw: &str) -> String {
    let mut out = String::new();
    for b in raw.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}
