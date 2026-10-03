//! Schema-only private logging inventory; Spacetime CLI remains the auth adapter.
use super::{Result, equal, json, py, require};
use regex::Regex;
use serde_json::Value;
#[cfg(target_os = "linux")]
use std::os::unix::process::CommandExt;
use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs,
    io::Read,
    path::PathBuf,
    process::{Command, Stdio},
    sync::atomic::{AtomicI32, Ordering},
    thread,
    time::{Duration, Instant},
};

static INTERRUPTED: AtomicI32 = AtomicI32::new(0);
extern "C" fn interrupted(signal: i32) {
    INTERRUPTED.store(signal, Ordering::Relaxed);
}

struct Options {
    server: String,
    executable: String,
    root: String,
    classification: String,
    timeout: i64,
    incomplete: bool,
}
#[derive(Clone)]
struct Entry {
    database: String,
    table: String,
    access: String,
    kind: String,
    note: String,
}
type Classes = BTreeMap<(String, String), (String, String, String)>;
fn regex(pattern: &str) -> Regex {
    Regex::new(pattern).unwrap()
}
fn length(value: &str) -> usize {
    value.chars().count()
}
fn whitespace(c: char) -> bool {
    c.is_whitespace() || matches!(c, '\u{1c}'..='\u{1f}')
}
fn decimal(value: &str) -> Option<i64> {
    let value = value.trim();
    if !regex(r"\A[+-]?\p{Nd}+(?:_\p{Nd}+)*\z").is_match(value) {
        return None;
    }
    // The current former interpreters use Python's default 4300-digit limit.
    if value
        .chars()
        .filter(|c| !matches!(c, '+' | '-' | '_'))
        .count()
        > 4300
    {
        return None;
    }
    let digit = regex(r"\A\p{Nd}\z");
    let mut total = 0i64;
    for character in value.chars().filter(|c| !matches!(c, '+' | '-' | '_')) {
        let mut zero = character as u32;
        while char::from_u32(zero - 1).is_some_and(|c| digit.is_match(&c.to_string())) {
            zero -= 1;
        }
        total = total
            .saturating_mul(10)
            .saturating_add(((character as u32 - zero) % 10) as i64);
    }
    Some(if value.starts_with('-') {
        -total
    } else {
        total
    })
}
fn named(value: &str, pattern: &str, error: &str) -> Result<()> {
    require(regex(pattern).is_match(value), error)
}
fn string<'a>(object: &'a Value, key: &str, error: &str) -> Result<&'a str> {
    object.get(key).and_then(Value::as_str).ok_or(error.into())
}
fn executable(name: &str) -> Option<PathBuf> {
    if name.contains('/') {
        let path = PathBuf::from(name);
        return path.is_file().then_some(path);
    }
    use std::os::unix::fs::PermissionsExt;
    env::split_paths(&env::var_os("PATH").unwrap_or_default())
        .map(|parent| parent.join(name))
        .find(|path| {
            path.is_file()
                && path
                    .metadata()
                    .is_ok_and(|m| m.permissions().mode() & 0o111 != 0)
        })
}
fn validate(options: &mut Options) -> Result<()> {
    require(
        !options.server.is_empty()
            && length(&options.server) <= 240
            && !options.server.chars().any(whitespace),
        "server must be a bounded nickname or URL",
    )?;
    require(
        (5..=300).contains(&options.timeout),
        "timeout must be between 5 and 300 seconds",
    )?;
    require(
        length(&options.root) <= 1024,
        "Spacetime root path is too long",
    )?;
    options.executable = executable(&options.executable)
        .ok_or("Spacetime CLI is unavailable")?
        .to_string_lossy()
        .into();
    Ok(())
}
fn capture(options: &Options, arguments: &[&str]) -> Result<(bool, String, String)> {
    require(
        INTERRUPTED.load(Ordering::Relaxed) == 0,
        "Spacetime CLI command did not complete",
    )?;
    let mut command = Command::new(&options.executable);
    if !options.root.is_empty() {
        command.args(["--root-dir", &options.root]);
    }
    command
        .args(arguments)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(target_os = "linux")]
    {
        let parent = unsafe { libc::getpid() };
        unsafe {
            command.pre_exec(move || {
                if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM) != 0 {
                    return Err(std::io::Error::last_os_error());
                }
                if libc::getppid() != parent {
                    libc::_exit(1);
                }
                Ok(())
            });
        }
    }
    let mut child = command
        .spawn()
        .map_err(|_| "Spacetime CLI command did not complete")?;
    let mut stdout = child.stdout.take().unwrap();
    let mut stderr = child.stderr.take().unwrap();
    let output = thread::spawn(move || {
        let mut bytes = Vec::new();
        stdout.read_to_end(&mut bytes).map(|_| bytes)
    });
    let errors = thread::spawn(move || {
        let mut bytes = Vec::new();
        stderr.read_to_end(&mut bytes).map(|_| bytes)
    });
    let deadline = Instant::now() + Duration::from_secs(options.timeout as u64);
    let status = loop {
        if INTERRUPTED.load(Ordering::Relaxed) != 0 {
            let _ = child.kill();
            let _ = child.wait();
            break None;
        }
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(10)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
        }
    };
    let output = output
        .join()
        .ok()
        .and_then(|r| r.ok())
        .ok_or("Spacetime CLI command did not complete")?;
    let errors = errors
        .join()
        .ok()
        .and_then(|r| r.ok())
        .ok_or("Spacetime CLI command did not complete")?;
    let status = status.ok_or("Spacetime CLI command did not complete")?;
    Ok((
        status.success(),
        String::from_utf8(output).map_err(|_| "Spacetime CLI command did not complete")?,
        String::from_utf8(errors).map_err(|_| "Spacetime CLI command did not complete")?,
    ))
}
fn classes(path: &str) -> Result<Classes> {
    let raw = fs::read(path).map_err(|_| "classification file is unreadable")?;
    let payload: Value =
        serde_json::from_slice(&raw).map_err(|_| "classification file is unreadable")?;
    require(
        payload.is_object()
            && payload
                .get("schemaVersion")
                .is_some_and(|v| equal(v, &json!(1))),
        "classification file has an unsupported schema",
    )?;
    let entries = payload
        .get("classifications")
        .and_then(Value::as_array)
        .ok_or("classification file has no classifications")?;
    let mut result = Classes::new();
    for entry in entries {
        require(entry.is_object(), "classification entry is invalid")?;
        let database = string(entry, "database", "classification database name is invalid")?;
        named(
            database,
            r"\A[A-Za-z0-9][A-Za-z0-9_-]{0,119}\z",
            "classification database name is invalid",
        )?;
        let table = string(entry, "table", "classification table name is invalid")?;
        named(
            table,
            r"\A[A-Za-z0-9_]{1,160}\z",
            "classification table name is invalid",
        )?;
        let kind = string(entry, "kind", "classification kind is invalid")?;
        require(
            matches!(
                kind,
                "canonical_log" | "legacy_log_source" | "application_state"
            ),
            "classification kind is invalid",
        )?;
        let note = string(entry, "note", "classification note is invalid")?;
        require(
            !note.is_empty() && length(note) <= 200 && !note.contains('\n'),
            "classification note is invalid",
        )?;
        let access = entry
            .get("expectedAccess")
            .map_or(Some(""), Value::as_str)
            .ok_or("classification expected access is invalid")?;
        require(
            matches!(access, "" | "private" | "public"),
            "classification expected access is invalid",
        )?;
        require(
            result
                .insert(
                    (database.into(), table.into()),
                    (kind.into(), note.into(), access.into()),
                )
                .is_none(),
            "classification contains a duplicate table",
        )?;
    }
    Ok(result)
}
fn databases(raw: &str) -> Result<Vec<(String, String)>> {
    require(
        regex(r"Associated databases for user [0-9a-fA-F]{64}").is_match(raw),
        "authenticated database list output was not recognized",
    )?;
    let row = regex(r"^\s*(.*?)\s*\|\s*([0-9a-fA-F]{64})\s*$");
    let name = regex(r"\A[A-Za-z0-9][A-Za-z0-9_-]{0,119}\z");
    let mut result = Vec::new();
    let mut seen = BTreeSet::new();
    for line in raw.split_terminator(|c| {
        matches!(
            c,
            '\n' | '\r' | '\u{b}' | '\u{c}' | '\u{1c}'
                ..='\u{1e}' | '\u{85}' | '\u{2028}' | '\u{2029}'
        )
    }) {
        let Some(m) = row.captures(line) else {
            continue;
        };
        let identity = m[2].to_ascii_lowercase();
        let alias = m[1]
            .split(',')
            .map(|part| part.trim_matches(whitespace))
            .find(|part| name.is_match(part))
            .ok_or("an associated database has no safe usable name")?;
        require(
            seen.insert(identity.clone()),
            "database list contained a duplicate identity",
        )?;
        result.push((alias.into(), identity));
    }
    result.sort();
    Ok(result)
}
fn tables(raw: &str) -> Result<Vec<(String, String)>> {
    let value: Value =
        serde_json::from_str(raw).map_err(|_| "database schema output was not valid JSON")?;
    let tables = value
        .get("tables")
        .and_then(Value::as_array)
        .filter(|_| value.is_object())
        .ok_or("database schema output had an unsupported shape")?;
    let mut result = Vec::new();
    for table in tables {
        require(
            table.is_object(),
            "database schema contained an invalid table",
        )?;
        let name = string(
            table,
            "name",
            "database schema contained an unsafe table name",
        )?;
        named(
            name,
            r"\A[A-Za-z0-9_]{1,160}\z",
            "database schema contained an unsafe table name",
        )?;
        let access = table.get("table_access").and_then(Value::as_object);
        let access = if access.is_some_and(|v| v.contains_key("Private")) {
            "private"
        } else if access.is_some_and(|v| v.contains_key("Public")) {
            "public"
        } else {
            "unknown"
        };
        result.push((name.into(), access.into()));
    }
    Ok(result)
}
fn inventory(mut options: Options) -> Result<i32> {
    validate(&mut options)?;
    let classes = classes(&options.classification)?;
    let (success, stdout, _) = capture(&options, &["list", "--server", &options.server, "--yes"])?;
    require(success, "authenticated private database list failed")?;
    let databases = databases(&stdout)?;
    let token = regex(
        r"(?i)(?:^|_)(?:log(?:ging|s)?|trace(?:s)?|audit(?:s)?|event(?:s)?|attempt(?:s)?|histor(?:y|ies)|batch(?:es)?|phase(?:s)?|run(?:s)?|telemetr(?:y|ies)|observabilit(?:y|ies)|diagnostic(?:s)?|breadcrumb(?:s)?|metric(?:s)?|activit(?:y|ies))(?:_|$)",
    );
    let (mut candidates, mut unknown, mut paused, mut uninspectable) = (
        Vec::<Entry>::new(),
        Vec::<Entry>::new(),
        Vec::new(),
        Vec::new(),
    );
    let mut described = 0;
    for (database, identity) in &databases {
        let (success, stdout, stderr) = capture(
            &options,
            &["describe", "--server", &options.server, "--json", identity],
        )?;
        if !success {
            if regex(r"(?i)database is paused").is_match(&stderr) {
                paused.push(database.clone());
            } else {
                uninspectable.push(database.clone());
            }
            continue;
        }
        let tables = tables(&stdout)?;
        described += 1;
        for (table, access) in tables {
            if !token.is_match(&table) {
                continue;
            }
            if let Some((kind, note, expected)) = classes.get(&(database.clone(), table.clone())) {
                candidates.push(Entry {
                    database: database.clone(),
                    table: table.clone(),
                    access: access.clone(),
                    kind: kind.clone(),
                    note: note.clone(),
                });
                if !expected.is_empty() && expected != &access {
                    unknown.push(Entry {
                        database: database.clone(),
                        table,
                        access,
                        kind: "access_mismatch".into(),
                        note: format!("expected {expected} access"),
                    });
                }
            } else {
                unknown.push(Entry {
                    database: database.clone(),
                    table,
                    access,
                    kind: "unclassified".into(),
                    note: "review required".into(),
                });
            }
        }
    }
    let canonical = candidates
        .iter()
        .filter(|e| e.kind == "canonical_log")
        .count();
    let private = candidates
        .iter()
        .filter(|e| e.kind == "canonical_log" && e.access == "private")
        .count();
    let valid = canonical == 1 && private == 1;
    let incomplete = !paused.is_empty() || !uninspectable.is_empty();
    let keys: BTreeSet<_> = candidates
        .iter()
        .chain(&unknown)
        .map(|e| (&e.database, &e.table))
        .collect();
    println!(
        "status={}\nassociated_databases={}\ndescribed_databases={described}\npaused_databases={}\nuninspectable_databases={}\ncandidate_surfaces={}\ncanonical_log_tables={canonical}\nprivate_canonical_log_tables={private}\ncanonical_log_data_contract={}\nlegacy_log_sources={}\napplication_state_candidates={}\nunclassified_candidates={}",
        if !unknown.is_empty() || incomplete || !valid {
            "attention"
        } else {
            "ok"
        },
        databases.len(),
        paused.len(),
        uninspectable.len(),
        keys.len(),
        if valid { "ok" } else { "violation" },
        candidates
            .iter()
            .filter(|e| e.kind == "legacy_log_source")
            .count(),
        candidates
            .iter()
            .filter(|e| e.kind == "application_state")
            .count(),
        unknown.len()
    );
    candidates
        .sort_by(|a, b| (&a.kind, &a.database, &a.table).cmp(&(&b.kind, &b.database, &b.table)));
    unknown.sort_by(|a, b| (&a.database, &a.table, &a.kind).cmp(&(&b.database, &b.table, &b.kind)));
    for (label, entries) in [("classification", &candidates), ("attention", &unknown)] {
        for entry in entries {
            println!(
                "{label}={} database={} table={} access={} note={}",
                entry.kind, entry.database, entry.table, entry.access, entry.note
            );
        }
    }
    if !valid {
        println!(
            "attention=canonical_log_data_contract observed={canonical} private={private} required=exactly_one_private"
        );
    }
    paused.sort();
    uninspectable.sort();
    for name in paused {
        println!("attention=paused_database database={name}");
    }
    for name in uninspectable {
        println!("attention=uninspectable_database database={name}");
    }
    Ok(if !unknown.is_empty() || !valid {
        2
    } else if incomplete && !options.incomplete {
        3
    } else {
        0
    })
}
pub(super) fn run(default_classification: &str, arguments: &[String]) -> i32 {
    let mut options = Options {
        server: "https://maincloud.spacetimedb.com".into(),
        executable: "spacetime".into(),
        root: String::new(),
        classification: default_classification.into(),
        timeout: 60,
        incomplete: false,
    };
    let usage = "usage: inventory-private-log-sources.py [-h] [--server SERVER]\n                                        [--spacetime SPACETIME]\n                                        [--spacetime-root SPACETIME_ROOT]\n                                        [--classification-file CLASSIFICATION_FILE]\n                                        [--timeout-seconds TIMEOUT_SECONDS]\n                                        [--allow-incomplete]";
    let error = |text: String| {
        eprintln!("{usage}\ninventory-private-log-sources.py: error: {text}");
        2
    };
    let flags = [
        "--help",
        "--server",
        "--spacetime",
        "--spacetime-root",
        "--classification-file",
        "--timeout-seconds",
        "--allow-incomplete",
    ];
    let (mut index, mut ended) = (0, false);
    let mut unknown = Vec::new();
    while index < arguments.len() {
        let argument = &arguments[index];
        index += 1;
        if ended || argument == "--" {
            ended = true;
            unknown.push(argument.as_str());
            continue;
        }
        let (name, value) = argument
            .split_once('=')
            .map_or((argument.as_str(), None), |(n, v)| (n, Some(v)));
        let help = name.starts_with("-h") && !name.starts_with("--");
        let value = if help && name.len() > 2 { None } else { value };
        let matching: Vec<_> = flags
            .iter()
            .filter(|flag| {
                if flags.contains(&name) {
                    **flag == name
                } else {
                    name.starts_with("--") && name.len() > 2 && flag.starts_with(name)
                }
            })
            .collect();
        if matching.len() > 1 {
            return error(format!(
                "ambiguous option: {name} could match {}",
                matching.iter().map(|n| **n).collect::<Vec<_>>().join(", ")
            ));
        }
        let flag = if help {
            "--help"
        } else if matching.len() == 1 {
            *matching[0]
        } else {
            unknown.push(argument.as_str());
            continue;
        };
        if matches!(flag, "--help" | "--allow-incomplete") {
            if let Some(value) = value {
                return error(format!(
                    "argument {}: ignored explicit argument {}",
                    if flag == "--help" { "-h/--help" } else { flag },
                    py(&json!(value), true)
                ));
            }
            if flag == "--help" {
                println!(
                    "{usage}\n\nSchema-only inventory of associated private log-like tables.\n\noptions:\n  -h, --help            show this help message and exit\n  --server SERVER\n  --spacetime SPACETIME\n  --spacetime-root SPACETIME_ROOT\n  --classification-file CLASSIFICATION_FILE\n  --timeout-seconds TIMEOUT_SECONDS\n  --allow-incomplete    Return success when databases are paused or otherwise\n                        uninspectable."
                );
                return 0;
            }
            options.incomplete = true;
            continue;
        }
        let value = if let Some(value) = value {
            value
        } else {
            // Freeze the actual argparse admission of each current operator:
            // Linux Python 3.13 requires a full match; Mac 3.14 accepts a prefix.
            let negative = if cfg!(target_os = "linux") {
                r"\A-\d+\n?\z|\A-\d*\.\d+\n?\z"
            } else {
                r"\A-\d+|\A-\d*\.\d+\z"
            };
            let Some(value) = arguments.get(index).filter(|value| {
                !value.starts_with('-') || value.contains(' ') || regex(negative).is_match(value)
            }) else {
                return error(format!("argument {flag}: expected one argument"));
            };
            index += 1;
            value
        };
        match flag {
            "--server" => options.server = value.into(),
            "--spacetime" => options.executable = value.into(),
            "--spacetime-root" => options.root = value.into(),
            "--classification-file" => options.classification = value.into(),
            "--timeout-seconds" => match decimal(value) {
                Some(number) => options.timeout = number,
                None => {
                    return error(format!(
                        "argument --timeout-seconds: invalid int value: {}",
                        py(&json!(value), true)
                    ));
                }
            },
            _ => unreachable!(),
        }
    }
    if !unknown.is_empty() {
        return error(format!("unrecognized arguments: {}", unknown.join(" ")));
    }
    unsafe {
        libc::signal(
            libc::SIGTERM,
            interrupted as *const () as libc::sighandler_t,
        );
        libc::signal(libc::SIGINT, interrupted as *const () as libc::sighandler_t);
    }
    let result = inventory(options);
    let signal = INTERRUPTED.load(Ordering::Relaxed);
    if signal != 0 {
        // The owned CLI and both pipe readers are gone before retaining the
        // caller's normal signal status. This mode alone installs the handlers.
        unsafe {
            libc::signal(signal, libc::SIG_DFL);
            libc::raise(signal);
        }
        return 128 + signal;
    }
    match result {
        Ok(code) => code,
        Err(error) => {
            eprintln!("private log-source inventory: {error}");
            4
        }
    }
}
