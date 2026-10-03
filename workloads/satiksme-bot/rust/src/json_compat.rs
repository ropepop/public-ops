use serde::{
    Deserialize,
    2001:db8::1{MapAccess, Visitor},
};
use std::fmt;
pub(crate) fn go_json_text(bytes: &[u8]) -> String {
    // Go replaces each invalid UTF-8 byte and unpaired UTF-16 escape with U+FFFD.
    // Keep valid surrogate pairs and escaped backslashes for the JSON parser.
    let mut bytes = go_lossy(bytes).into_bytes();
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
pub(crate) fn go_lossy(mut bytes: &[u8]) -> String {
    let mut output = String::new();
    while !bytes.is_empty() {
        match std::str::from_utf8(bytes) {
            Ok(raw) => {
                output.push_str(raw);
                break;
            }
            Err(error) => {
                let valid = error.valid_up_to();
                output.push_str(std::str::from_utf8(&bytes[..valid]).unwrap());
                output.push('�');
                bytes = &bytes[valid + 1..];
            }
        }
    }
    output
}

pub(crate) fn pretty(raw: &str) -> Vec<u8> {
    let mut depth = 0usize;
    let mut quoted = false;
    let mut escape = false;
    let mut body = Vec::with_capacity(raw.len());
    let bytes = raw.as_bytes();
    for (index, &byte) in bytes.iter().enumerate() {
        if quoted {
            body.push(byte);
            if escape {
                escape = false;
            } else if byte == b'\\' {
                escape = true;
            } else if byte == b'"' {
                quoted = false;
            }
            continue;
        }
        match byte {
            b'"' => {
                quoted = true;
                body.push(byte);
            }
            b'{' | b'[' => {
                body.push(byte);
                depth += 1;
                if !matches!(bytes.get(index + 1), Some(b'}' | b']')) {
                    body.push(b'\n');
                    body.extend(std::iter::repeat_n(b' ', depth * 2));
                }
            }
            b'}' | b']' => {
                depth -= 1;
                if !matches!(bytes.get(index.wrapping_sub(1)), Some(b'{' | b'[')) {
                    body.push(b'\n');
                    body.extend(std::iter::repeat_n(b' ', depth * 2));
                }
                body.push(byte);
            }
            b',' => {
                body.extend_from_slice(b",\n");
                body.extend(std::iter::repeat_n(b' ', depth * 2));
            }
            b':' => body.extend_from_slice(b": "),
            _ => body.push(byte),
        }
    }
    body
}

pub(crate) struct Fields(pub Vec<(String, Box<serde_json::value::RawValue>)>);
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
                while let Some((key, value)) =
                    map.next_entry::<String, Box<serde_json::value::RawValue>>()?
                {
                    out.push((key, value));
                }
                Ok(Fields(out))
            }
        }
        d.deserialize_any(Object)
    }
}
pub(crate) fn fold(raw: &str) -> String {
    raw.chars()
        .map(|c| match c {
            'ſ' => 'S',
            'K' => 'K',
            _ => c.to_ascii_uppercase(),
        })
        .collect()
}
