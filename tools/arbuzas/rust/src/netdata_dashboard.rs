mod atomic_file;

use regex::Regex;
use serde_json::Value;
use std::{
    env, fs,
    io::{self, Write},
    os::unix::{
        ffi::OsStrExt,
        fs::{MetadataExt, PermissionsExt},
    },
    path::{Path, PathBuf},
    process,
};
use unicode_general_category::{GeneralCategory as Category, get_general_category};

const ENTRYPOINTS: [&str; 4] = [
    "index.html",
    "v3/agent.html",
    "v3/index.html",
    "v3/local-agent.html",
];
const START: &str = "<!-- arbuzas-native-mobile:start -->";
const END: &str = "<!-- arbuzas-native-mobile:end -->";
const VIEWPORT: &str = "width=device-width, initial-scale=1, viewport-fit=cover";

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

// Python's deployed Unicode 15.1 \w is letters/numbers/underscore, rather
// than regex's broader mark/connector set. 15.1 added only this CJK word range
// to the existing cached 15.0 category table.
fn word(c: char) -> bool {
    c == '_'
        || ('\u{2ebf0}'..='\u{2ee5d}').contains(&c)
        || matches!(
            get_general_category(c),
            Category::UppercaseLetter
                | Category::LowercaseLetter
                | Category::TitlecaseLetter
                | Category::ModifierLetter
                | Category::OtherLetter
                | Category::DecimalNumber
                | Category::LetterNumber
                | Category::OtherNumber
        )
}

fn boundary(text: &str, start: usize, end: usize) -> bool {
    text[..start].chars().next_back().is_none_or(|c| !word(c))
        && text[end..].chars().next().is_none_or(|c| !word(c))
}

struct Html {
    meta: Regex,
    name: Regex,
    content: Regex,
    width: Regex,
    head: Regex,
}

impl Html {
    fn new() -> Self {
        Self {
            meta: Regex::new(r"(?i)<meta([^>]*)>").unwrap(),
            name: Regex::new(
                r#"(?i)name[\s\x1c-\x1f]*=[\s\x1c-\x1f]*(?:'v[iİı]ewport'|"v[iİı]ewport")"#,
            )
            .unwrap(),
            content: Regex::new(
                r#"(?i)content[\s\x1c-\x1f]*=[\s\x1c-\x1f]*(?:'([^'"]*)'|"([^'"]*)")"#,
            )
            .unwrap(),
            width: Regex::new(r"(?i)w[iİı]dth[\s\x1c-\x1f]*=[\s\x1c-\x1f]*dev[iİı]ce-w[iİı]dth")
                .unwrap(),
            head: Regex::new(r"(?i)<head(?:[\s\x1c-\x1f][^>]*)?>").unwrap(),
        }
    }

    fn viewports<'a>(&self, document: &'a str) -> Vec<&'a str> {
        self.meta
            .captures_iter(document)
            .filter_map(|capture| {
                let attrs = capture.get(1).unwrap().as_str();
                if attrs.chars().next().is_some_and(word) {
                    return None;
                }
                self.name
                    .find_iter(attrs)
                    .any(|m| {
                        attrs[..m.start()]
                            .chars()
                            .next_back()
                            .is_none_or(|c| !word(c))
                    })
                    .then(|| capture.get(0).unwrap().as_str())
            })
            .collect()
    }

    fn responsive(&self, meta: &str) -> bool {
        self.content.captures_iter(meta).any(|capture| {
            let all = capture.get(0).unwrap();
            if meta[..all.start()].chars().next_back().is_some_and(word) {
                return false;
            }
            let value = capture.get(1).or_else(|| capture.get(2)).unwrap().as_str();
            self.width
                .find_iter(value)
                .any(|m| boundary(value, m.start(), m.end()))
        })
    }

    fn missing_viewport(&self, document: &str, path: &Path) -> io::Result<bool> {
        let metas = self.viewports(document);
        match metas.as_slice() {
            [] => Ok(true),
            [one] if self.responsive(one) => Ok(false),
            _ => Err(invalid(format!(
                "unsupported existing viewport declaration in {}",
                path.display()
            ))),
        }
    }
}

struct Assets {
    script: String,
    stylesheet: String,
}

impl Assets {
    fn load(root: &Path, supplied: Option<&Path>) -> io::Result<Self> {
        let default = root.join("example.invalid/build.json");
        let path = supplied.unwrap_or(&default);
        if path.is_symlink() || !path.is_file() {
            return Err(invalid(format!(
                "missing or unsafe native mobile manifest: {}",
                path.display()
            )));
        }
        let manifest: Value = serde_json::from_str(&fs::read_to_string(path)?).map_err(|_| {
            invalid(format!(
                "invalid native mobile manifest: {}",
                path.display()
            ))
        })?;
        if !manifest.is_object() {
            return Err(io::Error::other("native mobile manifest is not an object"));
        }
        let native = manifest
            .get("nativeMobile")
            .and_then(Value::as_object)
            .ok_or_else(|| {
                invalid(format!(
                    "manifest has no nativeMobile contract: {}",
                    path.display()
                ))
            })?;
        let script = native
            .get("script")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let stylesheet = native
            .get("stylesheet")
            .and_then(Value::as_str)
            .unwrap_or_default();
        for (name, suffix) in [(script, "js"), (stylesheet, "css")] {
            if !Regex::new(&format!(r"\Anative-mobile\.[A-Z0-9]{{8}}\.{suffix}\z"))
                .unwrap()
                .is_match(name)
            {
                return Err(invalid(format!(
                    "manifest has an unsafe native mobile asset: {name:?}"
                )));
            }
        }
        if native.get("viewport").and_then(Value::as_str) != Some(VIEWPORT) {
            return Err(invalid("manifest has an unexpected native mobile viewport"));
        }
        let assets = manifest
            .get("assets")
            .and_then(Value::as_array)
            .ok_or_else(|| {
                invalid("manifest native mobile files are absent from its asset list")
            })?;
        for name in [script, stylesheet] {
            if !assets.iter().any(|v| v.as_str() == Some(name)) {
                return Err(invalid(
                    "manifest native mobile files are absent from its asset list",
                ));
            }
            let asset = path.parent().unwrap_or(Path::new(".")).join(name);
            if asset.is_symlink() || !asset.is_file() || fs::metadata(&asset)?.len() == 0 {
                return Err(invalid(format!(
                    "missing or unsafe native mobile asset: {}",
                    asset.display()
                )));
            }
        }
        Ok(Self {
            script: script.into(),
            stylesheet: stylesheet.into(),
        })
    }

    fn block(&self, viewport: bool) -> String {
        let meta = if viewport {
            format!(r#"<meta name="viewport" content="{VIEWPORT}">"#)
        } else {
            String::new()
        };
        format!(
            r#"{START}{meta}<link rel="stylesheet" href="/example.invalid/{}" data-kitty-netdata-mobile="stylesheet"><script defer src="/example.invalid/{}" data-kitty-netdata-mobile="script"></script>{END}"#,
            self.stylesheet, self.script
        )
    }
}

fn read_regular(path: &Path) -> io::Result<(String, fs::Metadata)> {
    let metadata = fs::symlink_metadata(path).map_err(|e| {
        if e.kind() == io::ErrorKind::NotFound {
            invalid(format!("missing Netdata entrypoint: {}", path.display()))
        } else {
            e
        }
    })?;
    if !metadata.file_type().is_file() {
        return Err(invalid(format!(
            "refusing non-regular Netdata entrypoint: {}",
            path.display()
        )));
    }
    let text = fs::read_to_string(path)?
        .replace("\r\n", "\n")
        .replace('\r', "\n");
    Ok((text, metadata))
}

fn span(document: &str, path: &Path) -> io::Result<Option<(usize, usize)>> {
    let starts = document.matches(START).count();
    let ends = document.matches(END).count();
    if starts == 0 && ends == 0 {
        return Ok(None);
    }
    if starts != 1 || ends != 1 {
        return Err(invalid(format!(
            "malformed managed viewport markers in {}",
            path.display()
        )));
    }
    let start = document.find(START).unwrap();
    let end = document[start..].find(END).ok_or_else(|| {
        invalid(format!(
            "reversed managed viewport markers in {}",
            path.display()
        ))
    })? + start
        + END.len();
    Ok(Some((start, end)))
}

struct Change {
    path: PathBuf,
    original: String,
    updated: String,
    status: &'static str,
}

fn plan(action: &str, path: PathBuf, assets: Option<&Assets>, html: &Html) -> io::Result<Change> {
    let (original, _) = read_regular(&path)?;
    let mut updated = original.clone();
    let status = match (action, span(&original, &path)?) {
        ("remove", None) => "unchanged",
        ("remove", Some((start, end))) => {
            updated.replace_range(start..end, "");
            "removed"
        }
        ("check", None) => {
            return Err(invalid(format!(
                "Netdata entrypoint has no managed native mobile assets: {}",
                path.display()
            )));
        }
        (_, Some((start, end))) => {
            let outside = format!("{}{}", &original[..start], &original[end..]);
            let block = assets
                .unwrap()
                .block(html.missing_viewport(&outside, &path)?);
            if action == "check" {
                if original[start..end] != block {
                    return Err(invalid(format!(
                        "stale managed viewport block in {}",
                        path.display()
                    )));
                }
                if html.viewports(&original).len() != 1
                    || original
                        .matches("data-kitty-netdata-mobile=\"stylesheet\"")
                        .count()
                        != 1
                    || original
                        .matches("data-kitty-netdata-mobile=\"script\"")
                        .count()
                        != 1
                {
                    return Err(invalid(format!(
                        "managed entrypoint has duplicate or missing declarations: {}",
                        path.display()
                    )));
                }
                "managed-responsive"
            } else {
                updated.replace_range(start..end, &block);
                if html.viewports(&updated).len() != 1 {
                    return Err(invalid(format!(
                        "managed entrypoint has duplicate viewport declarations: {}",
                        path.display()
                    )));
                }
                if updated == original {
                    "unchanged"
                } else {
                    "refreshed"
                }
            }
        }
        (_, None) => {
            let block = assets
                .unwrap()
                .block(html.missing_viewport(&original, &path)?);
            let heads: Vec<_> = html.head.find_iter(&original).collect();
            if heads.len() != 1 {
                return Err(invalid(format!(
                    "expected exactly one HTML head in {}",
                    path.display()
                )));
            }
            updated.insert_str(heads[0].end(), &block);
            "injected"
        }
    };
    Ok(Change {
        path,
        original,
        updated,
        status,
    })
}

fn execute(
    action: &str,
    root: &Path,
    manifest: Option<&Path>,
    best_effort: bool,
) -> io::Result<()> {
    let assets = if action == "remove" {
        None
    } else {
        match Assets::load(root, manifest) {
            Ok(assets) => Some(assets),
            Err(e) if best_effort && e.kind() == io::ErrorKind::InvalidData => {
                eprintln!("warning: {e}");
                return Ok(());
            }
            Err(e) => return Err(e),
        }
    };
    let html = Html::new();
    let mut changes = Vec::new();
    let mut errors = Vec::new();
    for relative in ENTRYPOINTS {
        match plan(action, root.join(relative), assets.as_ref(), &html) {
            Ok(change) => changes.push(change),
            Err(e) if e.kind() == io::ErrorKind::InvalidData => errors.push(e.to_string()),
            Err(e) => return Err(e),
        }
    }
    if !best_effort && !errors.is_empty() {
        return Err(invalid(errors.join("; ")));
    }
    if action != "check" {
        for change in &changes {
            if change.original == change.updated {
                continue;
            }
            let (_, metadata) = read_regular(&change.path)?;
            let mut mode = metadata.mode() & 0o7777;
            mode &= !0o4000;
            if cfg!(not(target_os = "linux")) || mode & 0o010 != 0 {
                mode &= !0o2000;
            }
            atomic_file::write(
                &change.path,
                change.updated.as_bytes(),
                Some(fs::Permissions::from_mode(mode)),
                Some((metadata.uid(), metadata.gid())),
            )?;
        }
    }
    let mut stdout = io::stdout().lock();
    for change in changes {
        write!(stdout, "{}: ", change.status)?;
        stdout.write_all(change.path.as_os_str().as_bytes())?;
        stdout.write_all(b"\n")?;
    }
    for error in errors {
        eprintln!("warning: {error}");
    }
    Ok(())
}

fn active_assets(path: &Path) -> io::Result<()> {
    let payload: Value =
        serde_json::from_slice(&fs::read(path)?).map_err(|e| invalid(e.to_string()))?;
    let root = payload
        .as_object()
        .ok_or_else(|| invalid("invalid Netdata asset manifest"))?;
    let empty = Value::Array(Vec::new());
    let assets = root.get("assets").unwrap_or(&empty);
    let names: Vec<&str> = match assets {
        Value::Array(items) => items.iter().filter_map(Value::as_str).collect(),
        Value::Object(items) => items.keys().map(String::as_str).collect(),
        Value::String(_) => Vec::new(),
        _ => return Err(invalid("invalid Netdata assets iterable")),
    };
    let pattern = Regex::new(r"\A(?:app|native-mobile)\.[A-Z0-9]{8}\.(?:js|css)\z").unwrap();
    for name in names {
        if pattern.is_match(name) {
            println!("{name}");
        }
    }
    Ok(())
}

fn main() {
    let args: Vec<_> = env::args_os().skip(1).collect();
    if let [action, path] = args.as_slice()
        && action == "active-assets"
    {
        if let Err(e) = active_assets(Path::new(path)) {
            eprintln!("error: {e}");
            process::exit(1);
        }
        return;
    }
    let usage = "Usage: arbuzas-netdata-dashboard {apply|remove|check} [--web-root PATH] [--manifest PATH] [--best-effort]";
    let mut action = None;
    let mut root = PathBuf::from("/usr/share/netdata/web");
    let mut manifest = None;
    let mut best_effort = false;
    let mut positional = false;
    let mut i = 0;
    while i < args.len() {
        let bytes = args[i].as_bytes();
        let equal = bytes.iter().position(|&b| b == b'=');
        let flag = std::str::from_utf8(&bytes[..equal.unwrap_or(bytes.len())]).unwrap_or("");
        let option = if !positional && flag.starts_with("--") && flag.len() > 2 {
            ["--help", "--best-effort", "--web-root", "--manifest"]
                .into_iter()
                .find(|full| full.starts_with(flag))
        } else if !positional && flag == "-h" {
            Some("--help")
        } else {
            None
        };
        if !positional && flag == "--" {
            positional = true;
        } else if option == Some("--help") && equal.is_none() {
            println!("{usage}");
            return;
        } else if option == Some("--best-effort") && equal.is_none() {
            best_effort = true;
        } else if matches!(option, Some("--web-root" | "--manifest")) {
            let value = if let Some(offset) = equal {
                std::ffi::OsStr::from_bytes(&bytes[offset + 1..])
            } else {
                i += 1;
                if i == args.len()
                    || (args[i].as_bytes().starts_with(b"-")
                        && args[i] != "-"
                        && args[i]
                            .to_str()
                            .and_then(|s| s.parse::<f64>().ok())
                            .is_none())
                {
                    eprintln!("{usage}");
                    process::exit(2);
                }
                &args[i]
            };
            if option == Some("--web-root") {
                root = PathBuf::from(value);
            } else {
                manifest = Some(PathBuf::from(value));
            }
        } else if action.is_none() && ["apply", "remove", "check"].iter().any(|a| args[i] == *a) {
            action = args[i].to_str();
        } else {
            eprintln!("{usage}");
            process::exit(2);
        }
        i += 1;
    }
    let Some(action) = action else {
        eprintln!("{usage}");
        process::exit(2);
    };
    unsafe {
        libc::signal(libc::SIGXFSZ, libc::SIG_IGN);
    }
    if let Err(e) = execute(action, &root, manifest.as_deref(), best_effort) {
        eprintln!("error: {e}");
        process::exit(1);
    }
}
