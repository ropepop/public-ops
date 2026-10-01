mod atomic_file;
use regex::Regex;
use serde_json::Value;
use std::{
    collections::BTreeMap,
    env, fs,
    os::unix::fs::MetadataExt,
    path::{Component, Path, PathBuf},
    process,
};
type Result<T> = std::result::Result<T, String>;
fn whitespace(c: char) -> bool {
    c.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&c)
}
fn trim(value: &str) -> &str {
    value.trim_matches(whitespace)
}

fn resolve(path: &Path, links: usize) -> Result<PathBuf> {
    if links > 40 {
        return Err("symlink loop in config path".into());
    }
    let mut resolved = PathBuf::new();
    for part in env::current_dir()
        .map_err(|e| e.to_string())?
        .join(path)
        .components()
    {
        match part {
            Component::ParentDir => {
                resolved.pop();
            }
            Component::CurDir => (),
            part => {
                resolved.push(part);
                if fs::symlink_metadata(&resolved).is_ok_and(|m| m.file_type().is_symlink()) {
                    let target = fs::read_link(&resolved).map_err(|e| e.to_string())?;
                    resolved = resolve(&resolved.parent().unwrap().join(target), links + 1)?;
                }
            }
        }
    }
    Ok(resolved)
}

fn expand(path: &str) -> Result<PathBuf> {
    if let Some(rest) = path.strip_prefix('~') {
        let (user, suffix) = rest.split_once('/').map_or((rest, ""), |(u, s)| (u, s));
        let home = if user.is_empty() {
            env::var_os("HOME")
                .map(PathBuf::from)
                .ok_or("cannot determine home directory")?
        } else {
            let user = std::ffi::CString::new(user).map_err(|e| e.to_string())?;
            let entry = unsafe { libc::getpwnam(user.as_ptr()) };
            if entry.is_null() {
                return Err("cannot determine home directory".into());
            }
            PathBuf::from(
                unsafe { std::ffi::CStr::from_ptr((*entry).pw_dir) }
                    .to_str()
                    .map_err(|e| e.to_string())?,
            )
        };
        resolve(&home.join(suffix), 0)
    } else {
        resolve(Path::new(path), 0)
    }
}

fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(v) => *v,
        Value::Number(n) => n.as_f64() != Some(0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}
fn quoted(value: &str) -> String {
    let quote = if value.contains('\'') && !value.contains('"') {
        '"'
    } else {
        '\''
    };
    let mut output = String::from(quote);
    for c in value.chars() {
        match c {
            '\\' => output.push_str("\\\\"),
            '\n' => output.push_str("\\n"),
            '\r' => output.push_str("\\r"),
            '\t' => output.push_str("\\t"),
            c if c == quote => {
                output.push('\\');
                output.push(c);
            }
            c if c.is_control() => output.push_str(&format!("\\x{:02x}", c as u32)),
            c => output.push(c),
        }
    }
    output.push(quote);
    output
}
fn python_string(value: &Value, nested: bool) -> String {
    match value {
        Value::Null => "None".into(),
        Value::Bool(v) => if *v { "True" } else { "False" }.into(),
        Value::String(s) => {
            if nested {
                quoted(s)
            } else {
                s.clone()
            }
        }
        Value::Number(n) => n.to_string(),
        Value::Array(values) => format!(
            "[{}]",
            values
                .iter()
                .map(|v| python_string(v, true))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        Value::Object(values) => format!(
            "{{{}}}",
            values
                .iter()
                .map(|(k, v)| format!("{}: {}", quoted(k), python_string(v, true)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}
fn run() -> Result<()> {
    let mut options = BTreeMap::new();
    let mut args = env::args().skip(1);
    let negative_number = Regex::new(r"^-\d+$|^-\d*\.\d+$").unwrap();
    while let Some(arg) = args.next() {
        if matches!(arg.as_str(), "-h" | "--help") {
            println!(
                "Render an example.invalid Cloudflare tunnel config.\n--credentials-file PATH --hostname HOST --upstream URL --out PATH"
            );
            return Ok(());
        }
        let (flag, inline) = arg
            .split_once('=')
            .map_or((arg.as_str(), None), |(k, v)| (k, Some(v)));
        if !matches!(
            flag,
            "--credentials-file" | "--hostname" | "--upstream" | "--out"
        ) {
            usage_error(&format!("unrecognized argument: {arg}"));
        }
        let value = inline
            .map(str::to_owned)
            .or_else(|| args.next())
            .unwrap_or_else(|| usage_error(&format!("{flag} requires a value")));
        if inline.is_none()
            && value != "-"
            && value.starts_with('-')
            && !negative_number.is_match(&value)
        {
            usage_error(&format!("{flag} requires a value"));
        }
        options.insert(flag.to_string(), value);
    }
    for flag in ["--credentials-file", "--hostname", "--upstream", "--out"] {
        if !options.contains_key(flag) {
            usage_error(&format!("{flag} is required"));
        }
    }
    let credentials = expand(&options["--credentials-file"])?;
    let out = expand(&options["--out"])?;
    let payload: Value =
        serde_json::from_str(&fs::read_to_string(&credentials).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
    let object = payload
        .as_object()
        .ok_or("tunnel credentials must contain a JSON object")?;
    let id = object
        .get("TunnelID")
        .filter(|v| truthy(v))
        .or_else(|| object.get("tunnelID").filter(|v| truthy(v)))
        .map(|v| python_string(v, false))
        .unwrap_or_default();
    let id = trim(&id);
    if id.is_empty() {
        return Err(format!("missing TunnelID in {}", credentials.display()));
    }
    let text = format!(
        "tunnel: {id}\ncredentials-file: /run/example.invalid/cloudflared/credentials.json\ningress:\n  - hostname: {}\n    service: {}\n  - service: http_status:404\n",
        trim(&options["--hostname"]),
        trim(&options["--upstream"])
    );
    fs::create_dir_all(out.parent().ok_or("missing config parent")?).map_err(|e| e.to_string())?;
    let existing = match fs::metadata(&out) {
        Ok(m) => {
            // Preserve an existing target's actual write-permission denial.
            fs::OpenOptions::new()
                .write(true)
                .open(&out)
                .map_err(|e| e.to_string())?;
            Some(m)
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(e.to_string()),
    };
    atomic_file::write(
        &out,
        text.as_bytes(),
        existing.as_ref().map(|m| m.permissions()),
        existing.as_ref().map(|m| (m.uid(), m.gid())),
    )
    .map_err(|e| e.to_string())
}
fn usage_error(message: &str) -> ! {
    eprintln!("{message}");
    process::exit(2)
}
fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        process::exit(1);
    }
}
