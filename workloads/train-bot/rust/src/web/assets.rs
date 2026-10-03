use crate::Result;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
include!(concat!(env!("OUT_DIR"), "/assets.rs"));
pub struct Assets {
    pub files: BTreeMap<String, Vec<u8>>,
    pub hashes: BTreeMap<String, String>,
    pub instance: String,
}
impl Assets {
    pub fn new() -> Result<Self> {
        let mut files = BTreeMap::new();
        let mut hashes = BTreeMap::new();
        for (name, bytes) in ASSETS {
            let bytes = if *name == "app.js" {
                strip_harness(std::str::from_utf8(bytes)?)?.into_bytes()
            } else {
                bytes.to_vec()
            };
            hashes.insert(
                (*name).into(),
                Sha256::digest(&bytes)
                    .iter()
                    .map(|b| format!("{b:02x}"))
                    .collect(),
            );
            files.insert((*name).into(), bytes);
        }
        Ok(Self {
            files,
            hashes,
            instance: format!(
                "{}-{}",
                chrono::Utc::now().format("%Y%m%dT%H%M%SZ"),
                telegramweb::signing::random_bytes::<8>()?
                    .iter()
                    .map(|b| format!("{b:02x}"))
                    .collect::<String>()
            ),
        })
    }
    pub fn hash(&self, name: &str) -> &str {
        self.hashes
            .get(name)
            .map(String::as_str)
            .unwrap_or_default()
    }
    pub fn url(&self, base: &str, name: &str) -> String {
        let hash = self.hash(name);
        let suffix = if hash.is_empty() {
            String::new()
        } else {
            format!("?v={hash}")
        };
        format!("{}/assets/{name}{suffix}", base.trim_end_matches('/'))
    }
}
fn strip_harness(source: &str) -> Result<String> {
    let start = source
        .find("\n  function resetStateForTest(")
        .ok_or("function resetStateForTest marker not found")?;
    let open = start
        + source[start..]
            .find('{')
            .ok_or("function resetStateForTest opening brace not found")?;
    let mut depth = 0;
    let mut end = None;
    for (offset, byte) in source.as_bytes()[open..].iter().enumerate() {
        match byte {
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    let mut index = open + offset + 1;
                    if source.as_bytes().get(index) == Some(&b'\n') {
                        index += 1
                    }
                    end = Some(index);
                    break;
                }
            }
            _ => {}
        }
    }
    let end = end.ok_or("function resetStateForTest closing brace not found")?;
    let source = format!("{}{}", &source[..start], &source[end..]);
    let start = source.find(
        "\n  if (typeof module === \"object\" && module.exports) {\n    const exported = {};",
    );
    let end = source.rfind("\n    module.exports = exported;\n  }\n})();");
    match (start, end) {
        (Some(start), Some(end)) if end > start => Ok(format!("{}\n}})();\n", &source[..start])),
        _ => Err("train app test harness markers not found".into()),
    }
}
pub fn excluded(name: &str) -> bool {
    let name = name.rsplit('/').next().unwrap_or_default().to_lowercase();
    name == ".bundle-publication.lock"
        || name.ends_with(".test.js")
        || name.ends_with(".test.css")
        || name.ends_with(".map")
}

pub fn serve(
    assets: &Assets,
    bundles: &crate::bundles::Store,
    request: &super::request::RequestData,
    name: &str,
) -> super::Reply {
    use super::*;
    if let Some(reply) = methods(&request.method, &["GET", "HEAD"]) {
        return reply;
    }
    let allowed_query = request.uri.query().unwrap_or_default().is_empty()
        || (request.query.len() == 1
            && request.query.get("v").is_some_and(|v| {
                v.len() == 1 && !v[0].trim().is_empty() && v[0].trim() == assets.hash(name)
            }));
    if name == "live-client.js" || excluded(name) || !allowed_query {
        return not_found();
    }
    let mut modified = None;
    let (bytes, immutable, range) = if let Some(relative) = name.strip_prefix("bundles/") {
        if bundles.directory.as_os_str().is_empty()
            || relative.is_empty()
            || relative == "."
            || relative.starts_with("..")
            || excluded(relative)
        {
            return not_found();
        }
        let path = bundles.directory.join(relative);
        let Ok(info) = std::fs::metadata(&path) else {
            return not_found();
        };
        if info.is_dir() {
            return not_found();
        }
        let Ok(bytes) = std::fs::read(path) else {
            return not_found();
        };
        modified = info.modified().ok();
        (bytes, relative != "active.json", true)
    } else {
        let Some(bytes) = assets.files.get(name) else {
            return not_found();
        };
        let immutable =
            !request.query("v").trim().is_empty() && request.query("v").trim() == assets.hash(name);
        (bytes.clone(), immutable, immutable)
    };
    let content_type = match name
        .rsplit('.')
        .next()
        .unwrap_or_default()
        .to_lowercase()
        .as_str()
    {
        "js" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" => "application/json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "ico" => "image/vnd.microsoft.icon",
        "html" => "text/html; charset=utf-8",
        "txt" => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    };
    let mut reply = response(200, content_type, bytes.clone());
    let h = reply.headers_mut();
    no_index(h);
    header(h, "vary", "Accept-Encoding");
    if immutable {
        let value = "public, max-age=31536000, immutable";
        for key in [
            "cache-control",
            "cdn-cache-control",
            "cloudflare-cdn-cache-control",
        ] {
            header(h, key, value)
        }
    } else {
        no_store(h)
    }
    if let Some(time) = modified {
        header(h, "last-modified", &httpdate::fmt_http_date(time));
    }
    let date_matches = |name: &str| {
        modified
            .zip(httpdate::parse_http_date(request.header(name)).ok())
            .is_some_and(|(a, b)| {
                a.duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs()
                    <= b.duration_since(std::time::UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_secs()
            })
    };
    if (!request.header("if-match").is_empty() && request.header("if-match") != "*")
        || (request.header("if-match").is_empty()
            && !request.header("if-unmodified-since").is_empty()
            && modified.is_some()
            && !date_matches("if-unmodified-since"))
    {
        *reply.status_mut() = axum::http::StatusCode::PRECONDITION_FAILED;
        reply.headers_mut().remove("content-type");
        *reply.body_mut() = axum::body::Body::empty();
        return reply;
    }
    if request.header("if-none-match").trim() == "*"
        || (request.header("if-none-match").is_empty() && date_matches("if-modified-since"))
    {
        *reply.status_mut() = axum::http::StatusCode::NOT_MODIFIED;
        reply.headers_mut().remove("content-type");
        *reply.body_mut() = axum::body::Body::empty();
        return reply;
    }
    let range = if range && (request.header("if-range").is_empty() || date_matches("if-range")) {
        request.header("range")
    } else {
        ""
    };
    if !range.is_empty() {
        match ranges(range, bytes.len()) {
            Err(message) => {
                *reply.status_mut() = axum::http::StatusCode::RANGE_NOT_SATISFIABLE;
                reply.headers_mut().remove("cache-control");
                reply.headers_mut().remove("last-modified");
                header(
                    reply.headers_mut(),
                    "content-type",
                    "text/plain; charset=utf-8",
                );
                if message == "invalid range: failed to overlap" {
                    header(
                        reply.headers_mut(),
                        "content-range",
                        &format!("bytes */{}", bytes.len()),
                    )
                }
                *reply.body_mut() = format!("{message}\n").into();
                return reply;
            }
            Ok(items) if items.iter().map(|r| r.1 - r.0).sum::<usize>() <= bytes.len() => {
                header(reply.headers_mut(), "accept-ranges", "bytes");
                if items.len() == 1 {
                    let (start, end) = items[0];
                    *reply.status_mut() = axum::http::StatusCode::PARTIAL_CONTENT;
                    header(
                        reply.headers_mut(),
                        "content-range",
                        &format!("bytes {start}-{}/{}", end - 1, bytes.len()),
                    );
                    header(
                        reply.headers_mut(),
                        "content-length",
                        &(end - start).to_string(),
                    );
                    *reply.body_mut() = bytes[start..end].to_vec().into();
                    return reply;
                }
                if !items.is_empty() {
                    let boundary = telegramweb::signing::random_hex::<30>("multipart");
                    let mut body = Vec::new();
                    for (start, end) in items {
                        body.extend_from_slice(format!("--{boundary}\r\nContent-Range: bytes {start}-{}/{}\r\nContent-Type: {content_type}\r\n\r\n",end-1,bytes.len()).as_bytes());
                        body.extend_from_slice(&bytes[start..end]);
                        body.extend_from_slice(b"\r\n");
                    }
                    body.extend_from_slice(format!("--{boundary}--\r\n").as_bytes());
                    *reply.status_mut() = axum::http::StatusCode::PARTIAL_CONTENT;
                    header(
                        reply.headers_mut(),
                        "content-type",
                        &format!("multipart/byteranges; boundary={boundary}"),
                    );
                    header(
                        reply.headers_mut(),
                        "content-length",
                        &body.len().to_string(),
                    );
                    *reply.body_mut() = body.into();
                    return reply;
                }
            }
            _ => {}
        }
    }
    header(reply.headers_mut(), "accept-ranges", "bytes");
    header(
        reply.headers_mut(),
        "content-length",
        &bytes.len().to_string(),
    );
    reply
}
fn ranges(raw: &str, size: usize) -> std::result::Result<Vec<(usize, usize)>, &'static str> {
    let Some(raw) = raw.strip_prefix("bytes=") else {
        return Err("invalid range");
    };
    let mut result = Vec::new();
    let mut no_overlap = false;
    for part in raw.split(',') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        let Some((start, end)) = part.split_once('-') else {
            return Err("invalid range");
        };
        let start = start.trim();
        let end = end.trim();
        let pair = if start.is_empty() {
            let count = end.parse::<usize>().map_err(|_| "invalid range")?;
            (size.saturating_sub(count), size)
        } else {
            let start = start.parse::<usize>().map_err(|_| "invalid range")?;
            if start >= size {
                no_overlap = true;
                continue;
            }
            let end = if end.is_empty() {
                size
            } else {
                end.parse::<usize>()
                    .map_err(|_| "invalid range")?
                    .saturating_add(1)
                    .min(size)
            };
            if end <= start {
                return Err("invalid range");
            }
            (start, end)
        };
        result.push(pair)
    }
    if result.is_empty() && no_overlap && size > 0 {
        return Err("invalid range: failed to overlap");
    }
    Ok(result)
}
