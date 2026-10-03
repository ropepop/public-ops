//! The immutable Ticket source contract; Git remains the blob/index adapter.
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    env, fs,
    path::{Component, Path, PathBuf},
    process::Command,
};

type Result<T> = std::result::Result<T, String>;
const DESCRIPTION: &str =
    "Measure Ticket first-party production source against immutable baselines.";
const USAGE: &str = "usage: source_footprint.py [-h] [--manifest MANIFEST] [--ops-repo OPS_REPO]\n                           [--pixel-repo PIXEL_REPO] [--json] [--list-files]\n                           [--check]\n";

#[derive(Clone, Copy, Default)]
struct Metrics {
    files: i64,
    lines: i64,
    bytes: i64,
}
impl Metrics {
    fn add(&mut self, bytes: &[u8]) {
        self.files += 1;
        self.bytes += bytes.len() as i64;
        let mut at = 0;
        while at < bytes.len() {
            self.lines += 1;
            while at < bytes.len() && bytes[at] != b'\n' && bytes[at] != b'\r' {
                at += 1;
            }
            if at < bytes.len() {
                let cr = bytes[at] == b'\r';
                at += 1;
                if cr && bytes.get(at) == Some(&b'\n') {
                    at += 1;
                }
            }
        }
    }
    fn value(self) -> Value {
        json!({"files":self.files,"lines":self.lines,"bytes":self.bytes})
    }
    fn repr(self) -> String {
        format!(
            "{{'files': {}, 'lines': {}, 'bytes': {}}}",
            self.files, self.lines, self.bytes
        )
    }
}
struct Options {
    manifest: PathBuf,
    ops: PathBuf,
    pixel: PathBuf,
    json: bool,
    files: bool,
    check: bool,
}

fn resolve(path: &Path) -> PathBuf {
    let absolute = if path.is_absolute() {
        path.to_owned()
    } else {
        env::current_dir().unwrap_or_default().join(path)
    };
    let mut out = PathBuf::new();
    for part in absolute.components() {
        match part {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            part => {
                out.push(part.as_os_str());
                if let Ok(real) = fs::canonicalize(&out) {
                    out = real;
                }
            }
        }
    }
    out
}
fn parse(arguments: &[String]) -> std::result::Result<Option<Options>, String> {
    let script = env::var_os("SOURCE_FOOTPRINT_SCRIPT_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| env::current_dir().unwrap_or_default().join("tools/ticket"));
    let ops = script
        .parent()
        .and_then(Path::parent)
        .unwrap_or(Path::new("."));
    let mut options = Options {
        manifest: script.join("source_manifest.json"),
        ops: ops.to_owned(),
        pixel: ops.join("pixel"),
        json: false,
        files: false,
        check: false,
    };
    let names = [
        "--manifest",
        "--ops-repo",
        "--pixel-repo",
        "--json",
        "--list-files",
        "--check",
        "--help",
    ];
    let mut unknown = Vec::new();
    let mut at = 0;
    while at < arguments.len() {
        let raw = &arguments[at];
        at += 1;
        if raw == "--" {
            unknown.push(raw.clone());
            unknown.extend(arguments[at..].iter().cloned());
            break;
        }
        let (prefix, explicit) = raw
            .split_once('=')
            .map_or((raw.as_str(), None), |(a, b)| (a, Some(b)));
        let matches: Vec<_> = names
            .iter()
            .filter(|name| name.starts_with(prefix))
            .collect();
        let name = if prefix.starts_with("-h") {
            "--help"
        } else if prefix.starts_with("--") && matches.len() == 1 {
            *matches[0]
        } else if prefix.starts_with("--") && matches.len() > 1 {
            return Err(format!(
                "ambiguous option: {prefix} could match {}",
                matches
                    .iter()
                    .map(|s| s.to_string())
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        } else {
            unknown.push(raw.clone());
            continue;
        };
        if ["--help", "--json", "--list-files", "--check"].contains(&name) {
            if let Some(value) = explicit {
                let argument = if name == "--help" { "-h/--help" } else { name };
                return Err(format!(
                    "argument {argument}: ignored explicit argument {}",
                    super::py(&json!(value), true)
                ));
            }
            match name {
                "--help" => return Ok(None),
                "--json" => options.json = true,
                "--list-files" => options.files = true,
                _ => options.check = true,
            }
            continue;
        }
        let value = if let Some(value) = explicit {
            value.to_owned()
        } else {
            let Some(value) = arguments.get(at) else {
                return Err(format!("argument {name}: expected one argument"));
            };
            if value.starts_with('-') && !value.parse::<f64>().is_ok_and(|v| v.is_finite()) {
                return Err(format!("argument {name}: expected one argument"));
            }
            at += 1;
            value.clone()
        };
        match name {
            "--manifest" => options.manifest = value.into(),
            "--ops-repo" => options.ops = value.into(),
            _ => options.pixel = value.into(),
        }
    }
    if !unknown.is_empty() {
        return Err(format!("unrecognized arguments: {}", unknown.join(" ")));
    }
    options.manifest = resolve(&options.manifest);
    options.ops = resolve(&options.ops);
    options.pixel = resolve(&options.pixel);
    Ok(Some(options))
}
fn help() {
    print!(
        "{USAGE}\n{DESCRIPTION}\n\noptions:\n  -h, --help            show this help message and exit\n  --manifest MANIFEST\n  --ops-repo OPS_REPO\n  --pixel-repo PIXEL_REPO\n  --json                emit machine-readable JSON\n  --list-files          include selected file/category maps in JSON\n  --check               exit non-zero until every reduction threshold passes\n"
    );
}
fn io_detail(path: &Path, error: &std::io::Error) -> String {
    let reason = error
        .to_string()
        .split(" (os error")
        .next()
        .unwrap_or("")
        .to_owned();
    format!(
        "[Errno {}] {reason}: {}",
        error.raw_os_error().unwrap_or(0),
        super::py(&json!(path.to_string_lossy()), true)
    )
}
fn json_detail(raw: &str, error: &serde_json::Error) -> String {
    let message = error.to_string();
    let mut offset = raw
        .lines()
        .take(error.line().saturating_sub(1))
        .map(|line| line.len() + 1)
        .sum::<usize>()
        + error.column().saturating_sub(1);
    let label = if message.starts_with("trailing comma") {
        offset = offset.saturating_sub(1);
        if raw.trim_end().ends_with(']') {
            "Illegal trailing comma before end of array"
        } else {
            "Illegal trailing comma before end of object"
        }
    } else if message.starts_with("key must be a string")
        || (error.is_eof() && raw.trim_end().ends_with('{'))
    {
        "Expecting property name enclosed in double quotes"
    } else if message.starts_with("trailing characters") {
        "Extra data"
    } else if message.starts_with("expected `:`") {
        "Expecting ':' delimiter"
    } else if message.starts_with("expected `,`") {
        "Expecting ',' delimiter"
    } else {
        "Expecting value"
    };
    if error.is_eof() {
        offset = raw.len();
    }
    offset = offset.min(raw.len());
    while !raw.is_char_boundary(offset) {
        offset -= 1;
    }
    let before = &raw[..offset];
    let line = before.bytes().filter(|b| *b == b'\n').count() + 1;
    let column = before.rsplit('\n').next().unwrap_or("").chars().count() + 1;
    format!(
        "{label}: line {line} column {column} (char {})",
        before.chars().count()
    )
}
fn manifest(path: &Path) -> Result<Value> {
    let raw = fs::read_to_string(path).map_err(|e| {
        format!(
            "cannot read manifest {}: {}",
            path.display(),
            io_detail(path, &e)
        )
    })?;
    let value: Value = serde_json::from_str(&raw).map_err(|e| {
        format!(
            "cannot read manifest {}: {}",
            path.display(),
            json_detail(&raw, &e)
        )
    })?;
    if !super::equal(&value["schema_version"], &json!(1)) {
        return Err(format!("unsupported manifest schema in {}", path.display()));
    }
    Ok(value)
}
fn git(repo: &Path, arguments: &[String]) -> Result<Vec<u8>> {
    let output = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(arguments)
        .output();
    match output {
        Ok(output) if output.status.success() => Ok(output.stdout),
        other => {
            let detail = other
                .ok()
                .map(|o| String::from_utf8_lossy(&o.stderr).trim().to_owned())
                .unwrap_or_default();
            Err(format!(
                "git {} failed in {}: {detail}",
                arguments.join(" "),
                repo.display()
            ))
        }
    }
}
fn strings(value: &Value) -> impl Iterator<Item = &str> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
}
fn selected(paths: impl IntoIterator<Item = String>, spec: &Value) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for path in paths {
        if strings(&spec["exclude_files"]).any(|v| v == path)
            || strings(&spec["exclude_prefixes"]).any(|v| path.starts_with(v))
            || strings(&spec["exclude_suffixes"]).any(|v| path.ends_with(v))
            || strings(&spec["exclude_path_parts"]).any(|v| path.split('/').any(|part| part == v))
        {
            continue;
        }
        for rule in spec["rules"].as_array().into_iter().flatten() {
            let matches = if !rule["files"].is_null() {
                strings(&rule["files"]).any(|v| v == path)
            } else {
                let prefix = rule["prefix"].as_str().unwrap_or("");
                let contains = rule["name_contains"].as_str().unwrap_or("");
                let extensions: Vec<_> = strings(&rule["extensions"]).collect();
                (prefix.is_empty() || path.starts_with(prefix))
                    && (contains.is_empty()
                        || path
                            .rsplit('/')
                            .next()
                            .unwrap_or("")
                            .to_lowercase()
                            .contains(&contains.to_lowercase()))
                    && (extensions.is_empty()
                        || extensions.iter().any(|suffix| path.ends_with(suffix)))
            };
            if matches {
                out.insert(
                    path.clone(),
                    rule["label"].as_str().unwrap_or("").to_owned(),
                );
                break;
            }
        }
    }
    out
}
fn decode(bytes: Vec<u8>) -> Result<String> {
    // The original Git text adapter used universal newline decoding, even for
    // NUL-delimited names; blob bytes deliberately bypass this conversion.
    String::from_utf8(bytes)
        .map(|s| s.replace("\r\n", "\n").replace('\r', "\n"))
        .map_err(|e| e.to_string())
}
fn read(path: &Path) -> Result<Vec<u8>> {
    fs::read(path).map_err(|e| io_detail(path, &e))
}
struct Measurement {
    baseline: Metrics,
    current: Metrics,
    baseline_files: BTreeMap<String, String>,
    current_files: BTreeMap<String, String>,
    protected: Value,
}
fn logical_path(path: &str, mapping: &Value) -> String {
    if let Some(old) = mapping["files"][path].as_str() {
        return old.to_owned();
    }
    if let Some(prefixes) = mapping["prefixes"].as_object() {
        for (prefix, old) in prefixes {
            if let Some(suffix) = path.strip_prefix(prefix)
                && let Some(old) = old.as_str()
            {
                return format!("{old}{suffix}");
            }
        }
    }
    path.to_owned()
}
fn physical_path(path: &str, mapping: &Value) -> String {
    for (new, old) in mapping["files"].as_object().into_iter().flatten() {
        if old.as_str() == Some(path) {
            return new.to_owned();
        }
    }
    for (new, old) in mapping["prefixes"].as_object().into_iter().flatten() {
        if let Some(suffix) = old.as_str().and_then(|old| path.strip_prefix(old)) {
            return format!("{new}{suffix}");
        }
    }
    path.to_owned()
}
fn measure(repo: &Path, spec: &Value, mapping: &Value, exclude_pixel: bool) -> Result<Measurement> {
    let commit = spec["baseline_commit"]
        .as_str()
        .ok_or("missing baseline_commit")?;
    let paths = decode(git(
        repo,
        &[
            "ls-tree".into(),
            "-r".into(),
            "--full-tree".into(),
            "--name-only".into(),
            commit.into(),
        ],
    )?)?;
    let baseline_files = selected(
        paths.lines().filter(|p| !p.is_empty()).map(str::to_owned),
        spec,
    );
    let paths = decode(git(
        repo,
        &[
            "ls-files".into(),
            "--cached".into(),
            "--others".into(),
            "--exclude-standard".into(),
            "-z".into(),
        ],
    )?)?;
    let physical_files: BTreeMap<_, _> = paths
        .split('\0')
        .filter(|p| {
            !p.is_empty() && repo.join(p).is_file() && !(exclude_pixel && p.starts_with("pixel/"))
        })
        .map(|p| (logical_path(p, mapping), p.to_owned()))
        .collect();
    let current_files = selected(physical_files.keys().cloned(), spec);
    let blob = |path: &str| git(repo, &["show".into(), format!("{commit}:{path}")]);
    let mut baseline = Metrics::default();
    for path in baseline_files.keys() {
        baseline.add(&blob(path)?);
    }
    let mut current = Metrics::default();
    for path in current_files.keys() {
        current.add(&read(&repo.join(&physical_files[path]))?);
    }
    let mut changed = Vec::new();
    let mut total = 0;
    for path in strings(&spec["protected_files"]) {
        total += 1;
        let current_path = repo.join(
            physical_files
                .get(path)
                .cloned()
                .unwrap_or_else(|| physical_path(path, mapping)),
        );
        if !current_path.is_file() || read(&current_path)? != blob(path)? {
            changed.push(path);
        }
    }
    Ok(Measurement {
        baseline,
        current,
        baseline_files,
        current_files,
        protected: json!({"total":total,"unchanged":total-changed.len(),"changed":changed}),
    })
}
fn integer(value: &Value) -> i64 {
    if let Some(v) = value.as_bool() {
        return i64::from(v);
    }
    value
        .as_i64()
        .or_else(|| value.as_str().and_then(|s| s.parse().ok()))
        .unwrap_or_else(|| value.as_f64().unwrap_or(0.0) as i64)
}
fn float(value: &Value) -> f64 {
    if let Some(v) = value.as_bool() {
        return 2001:db8::1rom(u8::from(v));
    }
    value
        .as_f64()
        .or_else(|| value.as_str().and_then(|s| s.parse().ok()))
        .unwrap_or(0.0)
}
fn cut(baseline: i64, current: i64) -> f64 {
    if baseline <= 0 {
        0.0
    } else {
        (baseline - current) as f64 * 100.0 / baseline as f64
    }
}
fn check(name: &str, actual: Value, required: Value, passed: bool) -> Value {
    json!({"name":name,"passed":passed,"actual":actual,"required":required})
}
fn payload(options: &Options, manifest: &Value) -> Result<Value> {
    let script = env::var_os("SOURCE_FOOTPRINT_SCRIPT_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| env::current_dir().unwrap_or_default().join("tools/ticket"));
    let mapping: Value = serde_json::from_slice(&read(&script.join("pixel_paths.json"))?)
        .map_err(|e| e.to_string())?;
    let mut measurements = BTreeMap::new();
    for (name, repo) in [("ops", &options.ops), ("pixel", &options.pixel)] {
        let inside = git(repo, &["rev-parse".into(), "--is-inside-work-tree".into()])
            .is_ok_and(|out| out == b"true\n");
        if !inside && !repo.join(".git").exists() {
            return Err(format!("{name} repository not found at {}", repo.display()));
        }
        measurements.insert(
            name,
            measure(
                repo,
                &manifest["repositories"][name],
                if name == "pixel" {
                    &mapping
                } else {
                    &Value::Null
                },
                name == "ops",
            )?,
        );
    }
    for name in ["ops", "pixel"] {
        let expected = &manifest["repositories"][name]["expected_baseline"];
        let actual = measurements[name].baseline;
        if !super::equal(&actual.value(), expected) {
            let expected_repr = format!(
                "{{'files': {}, 'lines': {}, 'bytes': {}}}",
                expected["files"], expected["lines"], expected["bytes"]
            );
            return Err(format!(
                "{name} baseline manifest drift: expected {expected_repr}, measured {}",
                actual.repr()
            ));
        }
    }
    let contract = &manifest["contract"];
    let ops = &measurements["ops"];
    let pixel = &measurements["pixel"];
    let bl = ops.baseline.lines + pixel.baseline.lines;
    let cl = ops.current.lines + pixel.current.lines;
    let bb = ops.baseline.bytes + pixel.baseline.bytes;
    let cb = ops.current.bytes + pixel.current.bytes;
    let minimum_repo = float(&contract["minimum_repo_line_reduction_percent"]);
    let minimum_bytes = float(&contract["minimum_combined_byte_reduction_percent"]);
    let mut checks = vec![check(
        "audited baseline",
        json!(bl),
        json!(integer(&contract["baseline_lines"])),
        bl == integer(&contract["baseline_lines"]),
    )];
    for (name, current) in [
        ("ops", ops.current.lines),
        ("pixel", pixel.current.lines),
        ("combined", cl),
    ] {
        let required = integer(&contract["maximum_lines"][name]);
        checks.push(check(
            &format!("{name} line cap"),
            json!(current),
            json!(required),
            current <= required,
        ));
    }
    let required = integer(&contract["minimum_line_reduction"]);
    checks.push(check(
        "combined line reduction",
        json!(bl - cl),
        json!(required),
        bl - cl >= required,
    ));
    for (name, m) in [("ops", ops), ("pixel", pixel)] {
        let actual = cut(m.baseline.lines, m.current.lines);
        checks.push(check(
            &format!("{name} line reduction percent"),
            json!(actual),
            json!(minimum_repo),
            actual >= minimum_repo,
        ));
    }
    let actual = cut(bb, cb);
    checks.push(check(
        "combined byte reduction percent",
        json!(actual),
        json!(minimum_bytes),
        actual >= minimum_bytes,
    ));
    let mut protected = serde_json::Map::new();
    let mut repositories = serde_json::Map::new();
    for (name, repo) in [("ops", &options.ops), ("pixel", &options.pixel)] {
        let m = &measurements[name];
        let status = &m.protected;
        if integer(&status["total"]) != 0 {
            checks.push(check(
                &format!("{name} protected files unchanged"),
                status["unchanged"].clone(),
                status["total"].clone(),
                status["unchanged"] == status["total"],
            ));
        }
        protected.insert(name.into(), status.clone());
        let mut value = json!({"path":repo,"baseline_commit":manifest["repositories"][name]["baseline_commit"],"baseline":m.baseline.value(),"current":m.current.value(),
            "line_reduction":m.baseline.lines-m.current.lines,"line_reduction_percent":cut(m.baseline.lines,m.current.lines),
            "byte_reduction":m.baseline.bytes-m.current.bytes,"byte_reduction_percent":cut(m.baseline.bytes,m.current.bytes)});
        if options.files {
            value["baseline_files"] = json!(m.baseline_files);
            value["current_files"] = json!(m.current_files);
        }
        repositories.insert(name.into(), value);
    }
    Ok(
        json!({"manifest":options.manifest,"repositories":repositories,"protected_files":protected,"passed":checks.iter().all(|c|c["passed"]==true),"checks":checks,
        "combined":{"baseline":{"lines":bl,"bytes":bb},"current":{"lines":cl,"bytes":cb},"line_reduction":bl-cl,"line_reduction_percent":cut(bl,cl),"byte_reduction":bb-cb,"byte_reduction_percent":cut(bb,cb)}}),
    )
}
fn commas(number: i64) -> String {
    let raw = number.unsigned_abs().to_string();
    let mut out = String::new();
    if number < 0 {
        out.push('-');
    }
    for (at, c) in raw.chars().enumerate() {
        if at != 0 && (raw.len() - at).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}
fn human(value: &Value) {
    println!(
        "Ticket production source footprint\nManifest: {}\n",
        value["manifest"].as_str().unwrap_or("")
    );
    println!(
        "{:<12} {:>14} {:>13} {:>10} {:>15} {:>14} {:>9}",
        "Repository",
        "Baseline lines",
        "Current lines",
        "Line cut",
        "Baseline bytes",
        "Current bytes",
        "Byte cut"
    );
    for name in ["ops", "pixel", "combined"] {
        let v = if name == "combined" {
            &value["combined"]
        } else {
            &value["repositories"][name]
        };
        println!(
            "{name:<12} {:>14} {:>13} {:>9.2}% {:>15} {:>14} {:>8.2}%",
            commas(integer(&v["baseline"]["lines"])),
            commas(integer(&v["current"]["lines"])),
            float(&v["line_reduction_percent"]),
            commas(integer(&v["baseline"]["bytes"])),
            commas(integer(&v["current"]["bytes"])),
            float(&v["byte_reduction_percent"])
        );
    }
    println!("\nAcceptance");
    for c in value["checks"].as_array().into_iter().flatten() {
        let actual = &c["actual"];
        let required = &c["required"];
        let (actual, required) = if actual.is_f64() {
            (
                format!("{:.2}%", float(actual)),
                format!("{:.2}%", float(required)),
            )
        } else {
            (actual.to_string(), required.to_string())
        };
        println!(
            "[{}] {}: {actual} (threshold {required})",
            if c["passed"] == true { "PASS" } else { "FAIL" },
            c["name"].as_str().unwrap_or("")
        );
    }
    println!(
        "\nRESULT: {}",
        if value["passed"] == true {
            "PASS"
        } else {
            "NOT YET AT TARGET"
        }
    );
}

pub fn run(arguments: &[String]) -> i32 {
    let options = match parse(arguments) {
        Ok(Some(v)) => v,
        Ok(None) => {
            help();
            return 0;
        }
        Err(e) => {
            eprint!("{USAGE}");
            eprintln!("source_footprint.py: error: {e}");
            return 2;
        }
    };
    let result = manifest(&options.manifest).and_then(|m| payload(&options, &m));
    let value = match result {
        Ok(v) => v,
        Err(e) => {
            eprintln!("source-footprint error: {e}");
            return 2;
        }
    };
    if options.json {
        let raw = serde_json::to_string_pretty(&value).expect("bounded JSON values");
        let mut escaped = String::new();
        for c in raw.chars() {
            if c.is_ascii() {
                escaped.push(c);
            } else {
                for u in c.encode_utf16(&mut [0; 2]) {
                    escaped.push_str(&format!("\\u{u:04x}"));
                }
            }
        }
        println!("{escaped}");
    } else {
        human(&value);
    }
    i32::from(options.check && value["passed"] != true)
}
