//! Local session admission and promotion; gotd retains Telegram/key handling.
use crate::{Result, config::clean_path};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    env, fs,
    io::Write,
    os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    process::Stdio,
    sync::{
        Arc,
        atomic::{AtomicI32, Ordering},
    },
    time::Duration,
};
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    process::Command,
};
use tokio_util::sync::CancellationToken;

fn setting(key: &str, fallback: &str) -> String {
    env::var(key)
        .ok()
        .map(|v| v.trim().to_owned())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| fallback.into())
}
fn integer(value: &str) -> Option<i64> {
    let (negative, value) = if let Some(v) = value.strip_prefix('-') {
        (true, v)
    } else {
        (false, value.strip_prefix('+').unwrap_or(value))
    };
    let (base, digits, prefix) = match value.as_bytes() {
        [b'0', b'x' | b'X', ..] => (16, &value[2..], true),
        [b'0', b'o' | b'O', ..] => (8, &value[2..], true),
        [b'0', b'b' | b'B', ..] => (2, &value[2..], true),
        [b'0', ..] => (8, value, false),
        _ => (10, value, false),
    };
    let mut previous = prefix;
    let mut seen = false;
    let mut magnitude = 0u64;
    for byte in digits.bytes() {
        if byte == b'_' {
            if !previous {
                return None;
            }
            previous = false;
            continue;
        }
        let digit = (byte as char).to_digit(base)?;
        magnitude = magnitude
            .checked_mul(base as u64)?
            .checked_add(digit as u64)?;
        previous = true;
        seen = true;
    }
    if !previous || !seen {
        return None;
    }
    i64::try_from(if negative {
        -(magnitude as i128)
    } else {
        magnitude as i128
    })
    .ok()
}
fn options(
    args: &[String],
) -> std::result::Result<Option<BTreeMap<String, String>>, (i32, String)> {
    let mut values = BTreeMap::from([
        (
            "api-id".into(),
            setting("SATIKSME_CHAT_ANALYZER_API_ID", "")
                .trim()
                .parse::<i64>()
                .unwrap_or(0)
                .to_string(),
        ),
        (
            "api-hash".into(),
            env::var("SATIKSME_CHAT_ANALYZER_API_HASH").unwrap_or_default(),
        ),
        (
            "session-file".into(),
            setting(
                "SATIKSME_CHAT_ANALYZER_SESSION_FILE",
                "./state/chat-analyzer.session",
            ),
        ),
        (
            "phone".into(),
            env::var("SATIKSME_CHAT_ANALYZER_PHONE").unwrap_or_default(),
        ),
        (
            "password".into(),
            env::var("SATIKSME_CHAT_ANALYZER_PASSWORD").unwrap_or_default(),
        ),
        ("validate-only".into(), "false".into()),
        ("list-dialogs".into(), "false".into()),
        ("dialogs-limit".into(), "100".into()),
    ]);
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        if arg == "--" || arg == "-" || !arg.starts_with('-') {
            break;
        }
        let arg = arg
            .strip_prefix("--")
            .or_else(|| arg.strip_prefix('-'))
            .unwrap();
        let (name, value) = arg
            .split_once('=')
            .map_or((arg, None), |(k, v)| (k, Some(v)));
        if matches!(name, "h" | "help") {
            eprintln!("Usage of satiksme-analyzer session:");
            for (name, description) in [
                ("api-id int", "Telegram API ID"),
                ("api-hash string", "Telegram API hash"),
                ("session-file string", "MTProto session file"),
                ("phone string", "Telegram phone number"),
                ("password string", "Telegram 2FA password, if needed"),
                (
                    "validate-only",
                    "Validate the existing session without changing it or starting login",
                ),
                (
                    "list-dialogs",
                    "Print chat descriptors after login or validation",
                ),
                (
                    "dialogs-limit int",
                    "Maximum dialogs to print (default 100)",
                ),
            ] {
                eprintln!("  -{name}\n        {description}");
            }
            return Ok(None);
        }
        if !values.contains_key(name) {
            return Err((2, format!("flag provided but not defined: -{name}")));
        }
        let boolean = matches!(name, "validate-only" | "list-dialogs");
        let value = if boolean {
            value.unwrap_or("true")
        } else {
            value
                .or_else(|| args.next().map(String::as_str))
                .ok_or_else(|| (2, format!("flag needs an argument: -{name}")))?
        };
        let value = if boolean {
            match value {
                "1" | "t" | "T" | "TRUE" | "true" | "True" => "true",
                "0" | "f" | "F" | "FALSE" | "false" | "False" => "false",
                _ => return Err((2, format!("invalid boolean for flag -{name}"))),
            }
            .into()
        } else if matches!(name, "api-id" | "dialogs-limit") {
            integer(value)
                .ok_or_else(|| (2, format!("invalid integer for flag -{name}")))?
                .to_string()
        } else {
            value.into()
        };
        values.insert(name.into(), value);
    }
    for (name, key) in [
        ("api-id", "SATIKSME_CHAT_ANALYZER_API_ID_FILE"),
        ("api-hash", "SATIKSME_CHAT_ANALYZER_API_HASH_FILE"),
    ] {
        let needed = if name == "api-id" {
            values[name].parse::<i64>().unwrap() <= 0
        } else {
            values[name].trim().is_empty()
        };
        if needed && let Some(path) = env::var(key).ok().filter(|v| !v.trim().is_empty()) {
            let secret = (|| -> Result<String> {
                let info = fs::symlink_metadata(path.trim())?;
                if !info.is_file() {
                    return Err(format!("{key} must point to a regular file").into());
                }
                if info.permissions().mode() & 0o077 != 0 {
                    return Err(format!("{key} must not be accessible by group or others").into());
                }
                let value = fs::read_to_string(path.trim())?.trim().to_owned();
                if value.is_empty() {
                    return Err(format!("{key} is empty").into());
                }
                Ok(value)
            })();
            let value = secret.map_err(|e| {
                (
                    2,
                    format!(
                        "load Telegram {}: {e}",
                        if name == "api-id" {
                            "API ID"
                        } else {
                            "API hash"
                        }
                    ),
                )
            })?;
            if name == "api-id" {
                let id = value.parse::<i64>().map_err(|_| {
                    (
                        2,
                        "Telegram API ID secret file must contain an integer".into(),
                    )
                })?;
                values.insert(name.into(), id.to_string());
            } else {
                values.insert(name.into(), value);
            }
        }
    }
    if values["api-id"].parse::<i64>().unwrap() <= 0
        || values["api-hash"].trim().is_empty()
        || values["session-file"].trim().is_empty()
    {
        return Err((2, "api-id, api-hash, and session-file are required".into()));
    }
    Ok(Some(values))
}
fn parent(path: &Path) -> &Path {
    path.parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
}
struct Staged(PathBuf);
impl Drop for Staged {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}
fn stage(target: &Path) -> Result<Staged> {
    if target == Path::new(".") || target == Path::new("/") {
        return Err("invalid session file path".into());
    }
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(parent(target))?;
    let random = telegramweb::signing::random_bytes::<16>()?;
    let suffix: String = random.iter().map(|b| format!("{b:02x}")).collect();
    let staged = Staged(parent(target).join(format!(".chat-analyzer-session-{suffix}")));
    let mut output = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&staged.0)?;
    match fs::File::open(target) {
        Ok(mut source) => {
            std::io::copy(&mut source, &mut output)?;
            output.sync_all()?;
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            drop(output);
            fs::remove_file(&staged.0)?;
        }
        Err(e) => return Err(e.into()),
    };
    Ok(staged)
}
fn promote(staged: &Staged, target: &Path) -> Result<()> {
    let info = fs::metadata(&staged.0)?;
    if !info.is_file() || info.len() == 0 {
        return Err("authorized session was not persisted".into());
    }
    fs::set_permissions(&staged.0, fs::Permissions::from_mode(0o600))?;
    fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(&staged.0)?
        .sync_all()?;
    fs::rename(&staged.0, target)?;
    fs::File::open(parent(target))?.sync_all()?;
    Ok(())
}
async fn provider(
    config: &BTreeMap<String, String>,
    mut payload: Value,
    stop: &CancellationToken,
    deadline: tokio::time::Instant,
) -> Result<Value> {
    payload["apiId"] = json!(config["api-id"].parse::<i64>()?);
    payload["apiHash"] = json!(config["api-hash"].trim());
    let executable =
        env::var("SATIKSME_MTPROTO_EXECUTABLE").unwrap_or_else(|_| "satiksme-mtproto".into());
    let mut child = Command::new(executable)
        .env_clear()
        .envs(
            ["PATH", "HOME", "TZ"]
                .into_iter()
                .filter_map(|k| env::var_os(k).map(|v| (k, v))),
        )
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()?;
    let mut input = child.stdin.take().unwrap();
    let mut output = BufReader::new(child.stdout.take().unwrap());
    let mut terminal = BufReader::new(tokio::io::stdin());
    let exchange = async {
        input.write_all(&serde_json::to_vec(&payload)?).await?;
        input.write_all(b"\n").await?;
        input.flush().await?;
        loop {
            let mut line = Vec::new();
            let count = (&mut output)
                .take(4 << 20)
                .read_until(b'\n', &mut line)
                .await?;
            if count == 0 || line.last() != Some(&b'\n') {
                return Err(
                    "Telegram session adapter disconnected or response exceeded limit".into(),
                );
            }
            let reply: Value = serde_json::from_slice(&line)?;
            if let Some(prompt) = reply["prompt"].as_str() {
                let (label, key) = match prompt {
                    "phone" => ("Telegram phone: ", "phone"),
                    "code" => ("Telegram code: ", ""),
                    "password" => ("Telegram 2FA password: ", "password"),
                    _ => return Err("invalid Telegram session prompt".into()),
                };
                let preset = config.get(key).map(|v| v.trim()).filter(|v| !v.is_empty());
                let answer = if let Some(value) = preset {
                    json!({"operation":"session-input","value":value})
                } else {
                    print!("{label}");
                    std::io::stdout().flush()?;
                    let mut answer = Vec::new();
                    let count = (&mut terminal)
                        .take(65536)
                        .read_until(b'\n', &mut answer)
                        .await?;
                    if count == 0 || count == 65536 && answer.last() != Some(&b'\n') {
                        json!({"operation":"session-input","inputError":"not_entered"})
                    } else {
                        json!({"operation":"session-input","value":String::from_utf8(answer)?.trim()})
                    }
                };
                input.write_all(&serde_json::to_vec(&answer)?).await?;
                input.write_all(b"\n").await?;
                input.flush().await?;
                continue;
            }
            if reply.get("error").is_some() {
                return Err(match reply["code"].as_str() {
                    Some("session_unauthorized") => "Telegram account session is not authorized",
                    Some("timeout") => "Telegram session operation deadline exceeded",
                    Some("canceled") => "Telegram session operation canceled",
                    _ => "Telegram session provider failed",
                }
                .into());
            }
            if reply["authorized"] != true {
                return Err("Telegram session was not authorized".into());
            }
            return Ok(reply);
        }
    };
    let result = tokio::select! {biased;_=stop.cancelled()=>Err("context canceled".into()),result=tokio::time::timeout_at(deadline,exchange)=>result.unwrap_or_else(|_|Err("Telegram session operation deadline exceeded".into()))};
    let _ = input.shutdown().await;
    drop(input);
    if tokio::time::timeout(Duration::from_secs(5), child.wait())
        .await
        .is_err()
    {
        let _ = child.kill().await;
        let _ = child.wait().await;
    }
    result
}
async fn validate(
    config: &BTreeMap<String, String>,
    target: &Path,
    stop: &CancellationToken,
    deadline: tokio::time::Instant,
) -> Result<()> {
    let data = fs::read(target).map_err(|e| format!("read session: {e}"))?;
    let limit = config["dialogs-limit"].parse::<i64>()?;
    let reply=provider(config,json!({"operation":"session-status","sessionData":STANDARD.encode(data),"listDialogs":config["list-dialogs"]=="true","limit":if limit <= 0 {100} else {limit}}),stop,deadline).await?;
    if config["list-dialogs"] == "true" {
        print!("{}", dialogs(&reply)?);
    }
    Ok(())
}
fn dialogs(reply: &Value) -> Result<String> {
    let mut text = "Use one of these descriptors as SATIKSME_CHAT_ANALYZER_CHAT_ID:\n".to_owned();
    for row in reply["dialogs"]
        .as_array()
        .ok_or("Telegram dialog response missing dialogs")?
    {
        if row["left"] == true {
            continue;
        }
        let id = row["id"].as_i64().ok_or("Telegram dialog ID missing")?;
        let title = row["title"].as_str().unwrap_or_default();
        match row["kind"].as_str() {
            Some("chat") if row["deactivated"] != true => {
                text.push_str(&format!("chat:{id}\t{title}\n"))
            }
            Some("channel") => {
                let user = row["username"].as_str().unwrap_or_default();
                let hash = row["accessHash"].as_i64().unwrap_or_default();
                if hash != 0 {
                    text.push_str(&format!(
                        "channel:{id}:{hash}\t{title}{}\n",
                        if user.is_empty() {
                            String::new()
                        } else {
                            format!(" @{user}")
                        }
                    ));
                } else if !user.is_empty() {
                    text.push_str(&format!("@{user}\t{title}\n"));
                }
            }
            _ => {}
        }
    }
    Ok(text)
}
pub async fn run(args: &[String]) -> i32 {
    let config = match options(args) {
        Ok(Some(c)) => c,
        Ok(None) => return 0,
        Err((code, error)) => {
            eprintln!("{error}");
            return code;
        }
    };
    let target = PathBuf::from(clean_path(&config["session-file"]));
    if let Err(error) = fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(parent(&target))
    {
        eprintln!("create session directory: {error}");
        return 1;
    }
    let stop = CancellationToken::new();
    let signal = stop.clone();
    let received_signal = Arc::new(AtomicI32::new(0));
    let received = received_signal.clone();
    let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        .expect("SIGTERM handler");
    let mut interrupt = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::interrupt())
        .expect("SIGINT handler");
    let signals = tokio::spawn(async move {
        let code = tokio::select! {_=term.recv()=>143,_=interrupt.recv()=>130};
        received.store(code, Ordering::Relaxed);
        signal.cancel();
    });
    let deadline = tokio::time::Instant::now() + Duration::from_secs(300);
    let result = if config["validate-only"] == "true" {
        validate(&config, &target, &stop, deadline)
            .await
            .map(|_| println!("Telegram session is authorized"))
            .map_err(|e| format!("telegram session validation failed: {e}"))
    } else {
        let target = PathBuf::from(clean_path(config["session-file"].trim()));
        let setup = async {
            let staged = stage(&target)?;
            provider(
                &config,
                json!({"operation":"session-auth","sessionFile":staged.0}),
                &stop,
                deadline,
            )
            .await?;
            promote(&staged, &target)?;
            println!("Authorized Telegram session");
            Ok::<_, crate::Error>(())
        }
        .await
        .map_err(|e| format!("telegram session setup failed: {e}"));
        match setup {
            Err(e) => Err(e),
            Ok(()) if config["list-dialogs"] == "true" => {
                validate(&config, &target, &stop, deadline)
                    .await
                    .map_err(|e| {
                        format!("authorized session saved, but dialog listing failed: {e}")
                    })
            }
            Ok(()) => Ok(()),
        }
    };
    signals.abort();
    match result {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("{error}");
            received_signal.load(Ordering::Relaxed).max(1)
        }
    }
}
