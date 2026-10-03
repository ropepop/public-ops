//! Existing monitoring deployment predicates; upstream commands remain adapters.
use super::{equal, get, load, numeric, py, require, text, truth, whitespace, Result};
use regex::Regex;
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use unicode_general_category::{get_general_category, GeneralCategory as Category};

fn number(value: &Value) -> Result<f64> {
    numeric(value)
        .or_else(|| value.as_str().and_then(|v| v.trim().parse().ok()))
        .ok_or_else(|| "invalid monitoring number".into())
}
fn float(value: f64) -> String {
    if value.is_nan() {
        "nan".into()
    } else if value == 2001:db8::1INFINITY {
        "inf".into()
    } else if value == 2001:db8::1NEG_INFINITY {
        "-inf".into()
    } else {
        format!("{value:?}").replace("e", "e+").replace("e+-", "e-")
    }
}
fn memory(report: &Value) -> Result<()> {
    let keys = [
        "real_pressure_pct",
        "provider_like_pct",
        "reclaimable_cache_pct",
        "available_kb",
        "total_kb",
    ];
    let missing: Vec<_> = keys
        .into_iter()
        .filter(|key| report.get(key).is_none())
        .collect();
    require(
        missing.is_empty(),
        format!("memory report missing keys: {}", missing.join(", ")),
    )?;
    let real = number(get(report, "real_pressure_pct"))?;
    let provider = number(get(report, "provider_like_pct"))?;
    let cache = number(get(report, "reclaimable_cache_pct"))?;
    for (value, label) in [
        (real, "real pressure"),
        (provider, "provider-like memory"),
        (cache, "reclaimable cache"),
    ] {
        require(
            (0.0..=100.0).contains(&value),
            format!("{label} out of range: {}", float(value)),
        )?;
    }
    require(
        provider >= real,
        format!(
            "provider-like value {} is lower than real pressure {}",
            float(provider),
            float(real)
        ),
    )?;
    require(
        get(get(report, "formulas"), "real_pressure") == "(MemTotal - MemAvailable) / MemTotal",
        "real pressure formula must use MemAvailable",
    )?;
    require(
        get(get(report, "formulas"), "provider_like")
            == "(MemTotal - MemFree - Buffers) / MemTotal",
        "provider-like formula changed",
    )
}
fn fetch(base: &str, path: &str) -> Result<Vec<u8>> {
    let url = format!("{base}{path}");
    let output = transport("curl")
        .args([
            "--disable",
            "-fsSL",
            "--max-time",
            "30",
            "-H",
            "Accept: application/json",
            &url,
        ])
        .output()
        .map_err(|e| e.to_string())?;
    require(
        output.status.success(),
        format!("monitoring HTTP request failed: {path}"),
    )?;
    Ok(output.stdout)
}
fn transport(program: &str) -> Command {
    let command = Command::new(program);
    // Linux keeps the upstream read-only transport within this invocation's
    // lifetime, including SIGKILL; no supervisor or second signal owner.
    #[cfg(target_os = "linux")]
    {
        let mut command = command;
        use std::os::unix::process::CommandExt;
        let parent = std::process::id() as libc::pid_t;
        unsafe {
            command.pre_exec(move || {
                if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM) != 0 {
                    return Err(std::io::Error::last_os_error());
                }
                if libc::getppid() != parent {
                    libc::raise(libc::SIGTERM);
                }
                Ok(())
            });
        }
        command
    }
    #[cfg(not(target_os = "linux"))]
    command
}
fn fetch_json(base: &str, path: &str) -> Result<Value> {
    serde_json::from_slice(&fetch(base, path)?).map_err(|_| "invalid monitoring JSON".into())
}
fn now() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs_f64()
}
const QUERIES: [(&str, &str, &str); 11] = [
    ("cpu", "system.cpu", "user,system"),
    ("memory", "system.ram", "free,used,cached,buffers"),
    ("load", "system.load", "load1"),
    ("network", "system.net", "received,sent"),
    ("disk I/O", "disk.io&instances=disk.sda", "reads,writes"),
    (
        "disk utilization",
        "disk.util&instances=disk_util.sda",
        "utilization",
    ),
    (
        "disk space",
        "disk.space&instances=disk_space.%2F",
        "avail,used,reserved for root",
    ),
    ("uptime", "system.uptime", "uptime"),
    ("services", "systemd.service_unit_state", ""),
    ("container CPU", "cgroup.cpu", ""),
    ("container memory", "cgroup.mem_usage", ""),
];
fn api(base: &str) -> Result<()> {
    let nodes = fetch_json(base, "/api/v3/nodes")?;
    require(
        get(&nodes, "nodes")
            .as_array()
            .is_some_and(|a| a.first().is_some_and(|v| truth(get(v, "v")))),
        "dashboard nodes endpoint did not return the Netdata node and version",
    )?;
    require(
        get(&fetch_json(base, "/api/v1/alarms?active")?, "alarms").is_object(),
        "dashboard alarms endpoint did not return an alarms object",
    )?;
    for (name, context, required) in QUERIES {
        let recent = matches!(
            name,
            "disk space" | "uptime" | "services" | "container CPU" | "container memory"
        );
        let groups = if name == "services" {
            "instance,dimension"
        } else if name.starts_with("container ") {
            "instance"
        } else {
            "dimension"
        };
        let path = format!(
            "/api/v3/data?contexts={context}&after={}&points={}&time_group=avg&group_by={groups}",
            if recent { -60 } else { -900 },
            if recent { 1 } else { 60 }
        );
        metric(&fetch_json(base, &path)?, name, required, now())?;
    }
    Ok(())
}
fn metric(payload: &Value, name: &str, required: &str, clock: f64) -> Result<()> {
    let result = get(payload, "result");
    let labels = get(result, "labels").as_array();
    let rows = get(result, "data").as_array();
    require(
        labels.is_some_and(|a| a.first() == Some(&json!("time")))
            && rows.is_some_and(|a| !a.is_empty()),
        format!("dashboard {name} query returned no labeled data rows"),
    )?;
    let labels = labels.unwrap();
    let missing: std::collections::BTreeSet<_> = required
        .split(',')
        .filter(|s| !s.is_empty() && !labels.contains(&json!(s)))
        .collect();
    require(
        missing.is_empty(),
        format!(
            "dashboard {name} query is missing labels: {}",
            py(&json!(missing), true)
        ),
    )?;
    let mut newest: Option<f64> = None;
    for row in rows.unwrap() {
        if let Some(value) = row.as_array().and_then(|a| a.first()) {
            let value = number(value)?;
            if value.is_finite() {
                newest = Some(newest.map_or(value, |old| old.max(value)));
            }
        }
    }
    require(
        newest.is_some_and(|stamp| clock - stamp <= 120.0),
        format!("dashboard {name} query returned delayed metric samples"),
    )?;
    if name == "services" {
        for service in ["containerd", "docker", "netdata", "ssh", "tailscaled"] {
            require(
                labels
                    .iter()
                    .any(|v| py(v, false).contains(&format!("unit_{service}_service_state@"))),
                format!("dashboard services query is missing {service}.service"),
            )?;
        }
    } else if name == "container CPU" {
        require(
            labels.iter().any(|v| py(v, false).contains(".cpu@")),
            "dashboard container CPU query returned no container instances",
        )?;
    } else if name == "container memory" {
        require(
            labels.iter().any(|v| py(v, false).contains(".mem_usage@")),
            "dashboard container memory query returned no container instances",
        )?;
    }
    Ok(())
}
fn route(payload: &Value, status: &Value, port: &str) -> Result<()> {
    let dns_value = get(status, "Self")
        .get("DNSName")
        .unwrap_or(&json!(""))
        .clone();
    let dns = text(&dns_value)?.trim_end_matches('.');
    require(
        !dns.is_empty(),
        "missing Tailscale DNS name for Netdata HTTPS",
    )?;
    let tcp = get(get(payload, "TCP"), port);
    let filtered = |v: &Value| -> Value {
        v.as_object()
            .map(|o| {
                Value::Object(
                    o.iter()
                        .filter(|(k, _)| k.rsplit(':').next() == Some(port))
                        .map(|(k, v)| (k.clone(), v.clone()))
                        .collect(),
                )
            })
            .unwrap_or(json!({}))
    };
    let web = filtered(get(payload, "Web"));
    let allow = get(payload, "AllowFunnel");
    require(
        !truth(allow) || allow.is_object(),
        "unexpected Tailscale AllowFunnel shape",
    )?;
    let funnel = filtered(allow);
    let expected = json!({format!("{dns}:{port}"): {"Handlers": {"/": {"Proxy": format!("http://127.0.0.1:{port}")}}}});
    require(
        equal(tcp, &json!({"HTTPS": true})) && equal(&web, &expected) && !truth(&funnel),
        format!(
            "unexpected Netdata Serve route: tcp={}, web={}, funnel={}",
            py(tcp, true),
            py(&web, true),
            py(&funnel, true)
        ),
    )
}

fn tailscale_status() -> Result<Value> {
    let output = transport("tailscale")
        .args(["status", "--json"])
        .output()
        .map_err(|e| e.to_string())?;
    require(output.status.success(), "failed to read Tailscale status")?;
    serde_json::from_slice(&output.stdout).map_err(|_| "invalid Tailscale status JSON".into())
}

fn dns_name(status: &Value, trim: bool) -> Result<String> {
    let root = status
        .as_object()
        .ok_or("invalid Tailscale status object")?;
    let empty = json!({});
    let me = root
        .get("Self")
        .unwrap_or(&empty)
        .as_object()
        .ok_or("invalid Tailscale Self object")?;
    let dns = me.get("DNSName").map(text).transpose()?.unwrap_or("");
    Ok((if trim {
        dns.trim_matches(whitespace)
    } else {
        dns
    })
    .trim_end_matches('.')
    .to_owned())
}

fn route_map<'a>(
    payload: &'a Value,
    key: &str,
) -> Result<Option<&'a serde_json::Map<String, Value>>> {
    let root = payload
        .as_object()
        .ok_or("invalid Tailscale Serve object")?;
    root.get(key)
        .map(|v| {
            v.as_object()
                .ok_or_else(|| format!("invalid Tailscale {key} object"))
        })
        .transpose()
}

fn managed_web(payload: &Value, port: &str) -> Result<Value> {
    Ok(Value::Object(
        route_map(payload, "Web")?
            .into_iter()
            .flatten()
            .filter(|(key, _)| key.rsplit(':').next() == Some(port))
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect(),
    ))
}

fn route_state(
    payload: &Value,
    status: &Value,
    port: &str,
    previous: bool,
) -> Result<&'static str> {
    let dns = dns_name(status, false)?;
    require(
        previous || !dns.is_empty(),
        "missing Tailscale DNS name for Netdata HTTPS",
    )?;
    let tcp = route_map(payload, "TCP")?
        .and_then(|map| map.get(port))
        .unwrap_or(&Value::Null);
    let web = managed_web(payload, port)?;
    let allow = get(payload, "AllowFunnel");
    if truth(allow) && !allow.is_object() {
        return if previous {
            Ok("conflict")
        } else {
            Err("unexpected Tailscale AllowFunnel shape".into())
        };
    }
    if allow
        .as_object()
        .is_some_and(|map| map.keys().any(|key| key.rsplit(':').next() == Some(port)))
    {
        return Ok("conflict");
    }
    Ok(if tcp.is_null() && !truth(&web) {
        "absent"
    } else if equal(tcp, &json!({"TCPForward": format!("127.0.0.1:{port}")})) && !truth(&web) {
        "legacy_tcp"
    } else if equal(tcp, &json!({"HTTPS": true}))
        && equal(
            &web,
            &json!({format!("{dns}:{port}"): {"Handlers": {"/": {"Proxy": format!("http://127.0.0.1:{port}")}}}}),
        )
    {
        "exact"
    } else {
        "conflict"
    })
}

fn without_netdata_route(payload: &Value, port: &str) -> Result<Value> {
    // Keep missing maps missing: normalizing them to empty maps would hide an
    // unrelated raw-document change that the deployed caller rejects.
    route_map(payload, "TCP")?;
    route_map(payload, "Web")?;
    let mut result = payload.clone();
    if let Some(map) = result.get_mut("TCP").and_then(Value::as_object_mut) {
        map.remove(port);
    }
    if let Some(map) = result.get_mut("Web").and_then(Value::as_object_mut) {
        map.retain(|key, _| key.rsplit(':').next() != Some(port));
    }
    Ok(result)
}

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
fn boundary(s: &str, start: usize, end: usize) -> bool {
    s[..start].chars().next_back().is_none_or(|c| !word(c))
        && s[end..].chars().next().is_none_or(|c| !word(c))
}
fn read(path: &Path) -> Result<String> {
    fs::read_to_string(path)
        .map(|s| s.replace("\r\n", "\n").replace('\r', "\n"))
        .map_err(|e| e.to_string())
}
fn responsive(document: &str) -> bool {
    let meta = Regex::new(r"(?i)<meta([^>]*)>").unwrap();
    let name = Regex::new(r#"(?i)name[\s\x1c-\x1f]*=[\s\x1c-\x1f]*["']v[iİı]ewport["']"#).unwrap();
    let width =
        Regex::new(r"(?i)w[iİı]dth[\s\x1c-\x1f]*=[\s\x1c-\x1f]*dev[iİı]ce-w[iİı]dth").unwrap();
    let matches: Vec<_> = meta
        .captures_iter(document)
        .filter(|capture| {
            let attrs = capture.get(1).unwrap().as_str();
            attrs.chars().next().is_none_or(|c| !word(c))
                && name.find_iter(attrs).any(|m| {
                    attrs[..m.start()]
                        .chars()
                        .next_back()
                        .is_none_or(|c| !word(c))
                })
        })
        .map(|capture| capture.get(0).unwrap().as_str())
        .collect();
    matches.len() == 1
        && width
            .find_iter(matches[0])
            .any(|m| boundary(matches[0], m.start(), m.end()))
}
fn count(s: &str, token: &str) -> usize {
    s.matches(token).count()
}
fn native_html(root: &str, verify: &str, base: &str) -> Result<()> {
    let root = Path::new(root);
    let manifest = load(
        root.join("example.invalid/build.json")
            .to_str()
            .ok_or("invalid dashboard path")?,
    )?;
    let native = get(&manifest, "nativeMobile");
    let script = get(native, "script").as_str();
    let style = get(native, "stylesheet").as_str();
    require(
        script.is_some() && style.is_some(),
        "native mobile manifest is missing its script or stylesheet",
    )?;
    let style_tag = format!("<link rel=\"stylesheet\" href=\"/example.invalid/{}\" data-kitty-netdata-mobile=\"stylesheet\">", style.unwrap());
    let script_tag = format!(
        "<script defer src=\"/example.invalid/{}\" data-kitty-netdata-mobile=\"script\"></script>",
        script.unwrap()
    );
    let mut managed = BTreeSet::new();
    for name in [
        "index.html",
        "v3/agent.html",
        "v3/index.html",
        "v3/local-agent.html",
    ] {
        let path = root.join(name);
        require(
            !path.is_symlink() && path.is_file(),
            format!(
                "native Netdata entrypoint is missing or unsafe: {}",
                path.display()
            ),
        )?;
        let details = fs::metadata(&path).map_err(|e| e.to_string())?;
        require(
            details.uid() == 0 && details.gid() == 0,
            format!(
                "native Netdata entrypoint is not root-owned: {}",
                path.display()
            ),
        )?;
        require(
            details.mode() & 0o7777 == 0o644,
            format!(
                "native Netdata entrypoint mode is not 0644: {}",
                path.display()
            ),
        )?;
        let document = read(&path)?;
        require(
            responsive(&document),
            format!(
                "native Netdata entrypoint has no unique responsive viewport: {}",
                path.display()
            ),
        )?;
        require(
            count(&document, "<!-- arbuzas-native-mobile:start -->") == 1,
            format!(
                "native Netdata entrypoint has no unique managed block: {}",
                path.display()
            ),
        )?;
        require(
            count(&document, &style_tag) == 1 && count(&document, &script_tag) == 1,
            format!(
                "native Netdata entrypoint does not reference the current mobile assets: {}",
                path.display()
            ),
        )?;
        managed.insert(path.to_string_lossy().into_owned());
    }
    let reported: BTreeSet<_> = read(Path::new(verify))?
        .lines()
        .filter_map(|line| {
            line.split(whitespace)
                .rfind(|s| !s.is_empty())
                .map(str::to_owned)
        })
        .collect();
    let unexpected: Vec<_> = reported.difference(&managed).collect();
    let missing: Vec<_> = managed.difference(&reported).collect();
    require(
        unexpected.is_empty(),
        format!(
            "unexpected modified netdata-dashboard package files: {}",
            py(&json!(unexpected), true)
        ),
    )?;
    require(
        missing.is_empty(),
        format!(
            "dpkg did not report the managed native HTML changes: {}",
            py(&json!(missing), true)
        ),
    )?;
    for path in ["/", "/v3/agent.html", "/v3/", "/v3/local-agent.html"] {
        let served = String::from_utf8(fetch(base, path)?).map_err(|e| e.to_string())?;
        require(
            count(&served, &style_tag) == 1 && count(&served, &script_tag) == 1,
            format!("Netdata did not serve the current native mobile assets at {path}"),
        )?;
    }
    Ok(())
}
fn contains_all(document: &str, markers: &[&str], prefix: &str) -> Result<()> {
    for marker in markers {
        require(document.contains(marker), format!("{prefix}: {marker}"))?;
    }
    Ok(())
}
fn headers_fetch(url: &str) -> Result<(String, BTreeMap<String, String>)> {
    let headers = tempfile::NamedTempFile::new().map_err(|e| e.to_string())?;
    let output = transport("curl")
        .args(["--disable", "-fsSL", "--max-time", "30", "-D"])
        .arg(headers.path())
        .arg(url)
        .output()
        .map_err(|e| e.to_string())?;
    require(
        output.status.success(),
        "monitoring dashboard HTTP request failed",
    )?;
    let mut values = BTreeMap::new();
    for line in read(headers.path())?.lines() {
        if line.starts_with("HTTP/") {
            values.clear();
        } else if let Some((key, value)) = line.split_once(':') {
            values
                .entry(key.to_ascii_lowercase())
                .or_insert_with(|| value.trim().to_owned());
        }
    }
    Ok((
        String::from_utf8(output.stdout).map_err(|e| e.to_string())?,
        values,
    ))
}
fn date(value: &str) -> Result<f64> {
    let raw = std::ffi::CString::new(value).map_err(|_| "invalid dashboard Expires header")?;
    for pattern in [
        "%a, %d %b %Y %H:%M:%S %z",
        "%d %b %Y %H:%M:%S %z",
        "%a, %d %b %Y %H:%M:%S GMT",
        "%d %b %Y %H:%M:%S GMT",
    ] {
        let mut time: libc::tm = unsafe { std::mem::zeroed() };
        let pattern = std::ffi::CString::new(pattern).unwrap();
        let end = unsafe { libc::strptime(raw.as_ptr(), pattern.as_ptr(), &mut time) };
        if !end.is_null() && unsafe { *end } == 0 {
            let offset = time.tm_gmtoff;
            return Ok((unsafe { libc::timegm(&mut time) } - offset) as f64);
        }
    }
    Err("invalid dashboard Expires header".into())
}
fn dashboard(root: &str, url: &str) -> Result<()> {
    let root = Path::new(root);
    require(
        root.is_dir() && !root.is_symlink(),
        "managed example.invalid dashboard directory is missing or unsafe",
    )?;
    let manifest = load(
        root.join("build.json")
            .to_str()
            .ok_or("invalid dashboard path")?,
    )?;
    require(
        get(&manifest, "dashboard") == "example.invalid Operations",
        "unexpected example.invalid dashboard manifest name",
    )?;
    require(
        get(&manifest, "ui") == "arrow" && get(&manifest, "api") == "netdata-v3",
        "example.invalid dashboard manifest is missing its UI or API contract",
    )?;
    let assets = get(&manifest, "assets").as_array();
    require(
        assets.is_some_and(|a| a.len() == 4),
        "example.invalid dashboard manifest must list four hashed assets",
    )?;
    let assets = assets.unwrap();
    let native = get(&manifest, "nativeMobile");
    let keys: BTreeSet<_> = native
        .as_object()
        .map(|o| o.keys().map(String::as_str).collect())
        .unwrap_or_default();
    require(
        native.is_object() && keys == BTreeSet::from(["script", "stylesheet", "viewport"]),
        "example.invalid dashboard manifest is missing its exact nativeMobile contract",
    )?;
    let safe_script = Regex::new(r"^native-mobile\.[A-Z0-9]{8}\.js$").unwrap();
    let safe_style = Regex::new(r"^native-mobile\.[A-Z0-9]{8}\.css$").unwrap();
    let script_name = py(get(native, "script"), false);
    let style_name = py(get(native, "stylesheet"), false);
    require(
        safe_script.is_match(&script_name),
        "native Netdata mobile JavaScript is not safely content-hashed",
    )?;
    require(
        safe_style.is_match(&style_name),
        "native Netdata mobile stylesheet is not safely content-hashed",
    )?;
    require(
        get(native, "viewport") == "width=device-width, initial-scale=1, viewport-fit=cover",
        "native Netdata mobile viewport is unexpected",
    )?;
    require(
        assets.contains(&json!(script_name)) && assets.contains(&json!(style_name)),
        "native Netdata mobile assets are absent from the manifest asset list",
    )?;
    let names: Vec<_> = assets.iter().map(text).collect::<Result<_>>()?;
    let mut expected: BTreeSet<_> = names.iter().map(|s| (*s).to_owned()).collect();
    require(
        expected.len() == names.len(),
        "example.invalid dashboard manifest repeats an asset",
    )?;
    expected.extend(["index.html".into(), "build.json".into()]);
    let entries: Vec<PathBuf> = fs::read_dir(root)
        .map_err(|e| e.to_string())?
        .map(|e| e.map(|e| e.path()).map_err(|e| e.to_string()))
        .collect::<Result<_>>()?;
    require(
        entries.iter().all(|p| !p.is_symlink() && p.is_file()),
        "dashboard directory contains a symlink or non-file entry",
    )?;
    let actual: BTreeSet<_> = entries
        .iter()
        .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    let missing: Vec<_> = expected.difference(&actual).collect();
    require(
        missing.is_empty(),
        format!(
            "example.invalid dashboard is missing current files: {}",
            py(&json!(missing), true)
        ),
    )?;
    let safe = Regex::new(r"^(?:app|native-mobile)\.[A-Z0-9]{8}\.(?:js|css)$").unwrap();
    let invalid: Vec<_> = actual
        .difference(&expected)
        .filter(|s| !safe.is_match(s))
        .collect();
    require(
        invalid.is_empty(),
        format!(
            "dashboard contains invalid retained assets: {}",
            py(&json!(invalid), true)
        ),
    )?;
    for path in std::iter::once(root).chain(entries.iter().map(PathBuf::as_path)) {
        let details = fs::metadata(path).map_err(|e| e.to_string())?;
        require(
            details.uid() == 0,
            format!("dashboard path is not root-owned: {}", path.display()),
        )?;
        require(
            details.mode() & 0o7777 == if path.is_dir() { 0o755 } else { 0o644 },
            format!(
                "dashboard {} mode is not {}: {}",
                if path.is_dir() { "directory" } else { "file" },
                if path.is_dir() { "0755" } else { "0644" },
                path.display()
            ),
        )?;
        require(
            !path.is_symlink(),
            format!("dashboard path must not be a symlink: {}", path.display()),
        )?;
    }
    let index = read(&root.join("index.html"))?;
    require(
        index.contains("example.invalid Operations") && index.contains("data-dashboard-build="),
        "example.invalid dashboard index is missing its visible title or build marker",
    )?;
    for name in &names {
        require(
            !name.starts_with("app.") || index.contains(&format!("./{name}")),
            format!("dashboard index does not reference {name}"),
        )?;
        require(
            safe.is_match(name),
            format!("unsafe dashboard asset name: {name}"),
        )?;
    }
    let app_script = names
        .iter()
        .find(|n| n.starts_with("app.") && n.ends_with(".js"));
    let app_style = names
        .iter()
        .find(|n| n.starts_with("app.") && n.ends_with(".css"));
    require(
        app_script.is_some() && app_style.is_some(),
        "dashboard manifest is missing its app JavaScript or CSS",
    )?;
    contains_all(
        &read(&root.join(app_script.unwrap()))?,
        &[
            "netdataDashboardUi",
            "/api/v3/data?contexts=system.cpu",
            "/api/v3/data?contexts=cgroup.cpu",
            "Containers by memory",
            "Core control plane",
        ],
        "dashboard JavaScript is missing marker",
    )?;
    let style = read(&root.join(app_style.unwrap()))?;
    require(
        style.contains(".summary-grid") && style.contains("@media(max-width:720px)"),
        "dashboard stylesheet is missing desktop or phone layout rules",
    )?;
    contains_all(
        &read(&root.join(&script_name))?,
        &[
            "#main > [data-testid=\"collapsible\"]",
            "[data-testid=\"sidebar-tabs\"]",
            "[data-testid=\"sidebarHeader-icon\"]",
            "requestAnimationFrame",
            "MutationObserver",
            "kittyNetdataMobileShim",
        ],
        "native Netdata mobile JavaScript is missing marker",
    )?;
    contains_all(
        &read(&root.join(&style_name))?,
        &[
            "@media(max-width:700px)",
            "[data-testid=dashboard-list]",
            "[data-menuid]",
            "scroll-snap-type:x mandatory",
            "[data-testid=chart][data-chartid]",
        ],
        "native Netdata mobile stylesheet is missing marker",
    )?;
    let (served, headers) = headers_fetch(url)?;
    require(
        served.contains("example.invalid Operations"),
        "Netdata did not serve the managed example.invalid dashboard",
    )?;
    if headers
        .get("cache-control")
        .is_some_and(|v| v.trim().eq_ignore_ascii_case("public"))
    {
        let expires = headers
            .get("expires")
            .filter(|v| !v.trim().is_empty())
            .ok_or("cacheable dashboard index is missing an Expires header")?;
        let seconds = date(expires)? - now();
        require(
            (82_000.0..=88_000.0).contains(&seconds),
            format!("unexpected dashboard index cache lifetime: {seconds:.0} seconds"),
        )?;
    }
    for name in names {
        require(
            !fetch(url, name)?.is_empty(),
            format!("Netdata served an empty dashboard asset: {name}"),
        )?;
    }
    Ok(())
}
fn charts(info_url: &str, charts_url: &str, containers: &str) -> Result<()> {
    let info = fetch_json(info_url, "")?;
    let labels = get(&info, "host_labels");
    let hostname = get(labels, "_hostname");
    require(
        hostname == "example.invalid",
        format!("unexpected Netdata hostname: {}", py(hostname, true)),
    )?;
    let expected = [
        ("environment", "production"),
        ("role", "application-host"),
        ("stack", "example.invalid"),
        ("access", "tailscale-private"),
    ];
    let missing: Vec<_> = expected
        .into_iter()
        .filter(|(key, value)| get(labels, key) != value)
        .collect();
    let rendered = missing
        .iter()
        .map(|(key, value)| format!("{}: {}", py(&json!(key), true), py(&json!(value), true)))
        .collect::<Vec<_>>()
        .join(", ");
    require(
        missing.is_empty(),
        format!("missing expected Netdata host labels: {{{rendered}}}"),
    )?;
    let containers: Vec<_> = containers.split(',').filter(|s| !s.is_empty()).collect();
    require(
        !containers.is_empty(),
        "no running example.invalid containers were available for Netdata validation",
    )?;
    let services = ["containerd", "docker", "netdata", "ssh", "tailscaled"]
        .map(|name| format!("systemdunits_kitty-gration-core.unit_{name}_service_state"));
    let deadline = Instant::now() + Duration::from_secs(90);
    let mut retained = Value::Null;
    let mut missing_checks = Vec::new();
    let mut missing_containers = Vec::new();
    let mut missing_services = Vec::new();
    while Instant::now() < deadline {
        retained = fetch_json(charts_url, "")?;
        let charts = get(&retained, "charts")
            .as_object()
            .ok_or("invalid Netdata charts object")?;
        let descriptors: Vec<_> = charts
            .iter()
            .map(|(id, chart)| {
                std::iter::once(id.clone())
                    .chain(
                        ["name", "family", "context", "title", "type"]
                            .map(|key| py(chart.get(key).unwrap_or(&json!("")), false)),
                    )
                    .collect::<Vec<_>>()
                    .join(" ")
                    .to_lowercase()
            })
            .collect();
        let has = |matches: fn(&str) -> bool| descriptors.iter().any(|d| matches(d));
        missing_containers = containers
            .iter()
            .filter(|name| !charts.contains_key(&format!("cgroup_{name}.cpu")))
            .copied()
            .collect();
        missing_services = services
            .iter()
            .filter(|name| !charts.contains_key(*name))
            .collect();
        missing_services.sort();
        missing_checks = [
            (
                "cpu",
                has(|d| d.contains("system.cpu") || d.contains("cpu utilization")),
            ),
            (
                "memory",
                has(|d| d.contains("system.ram") || d.contains("ram utilization")),
            ),
            (
                "filesystem",
                has(|d| d.contains("disk_space") || d.contains("disk space")),
            ),
            (
                "disk_io",
                has(|d| {
                    d.starts_with("disk.")
                        || d.contains("disk i/o")
                        || d.contains("disk throughput")
                }),
            ),
            ("containers", missing_containers.is_empty()),
            ("core_services", missing_services.is_empty()),
        ]
        .into_iter()
        .filter_map(|(name, pass)| (!pass).then_some(name))
        .collect();
        if missing_checks.is_empty() {
            break;
        }
        std::thread::sleep(Duration::from_secs(5));
    }
    if !missing_checks.is_empty() {
        let mut message = format!(
            "missing expected Netdata charts: {}",
            missing_checks.join(", ")
        );
        if !missing_containers.is_empty() {
            message += &format!(
                "\nmissing example.invalid container CPU charts: {}",
                missing_containers.join(", ")
            );
        }
        if !missing_services.is_empty() {
            message += &format!(
                "\nmissing core service charts: {}",
                missing_services
                    .iter()
                    .map(|s| s.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            );
        }
        if let Some(charts) = get(&retained, "charts")
            .as_object()
            .filter(|v| !v.is_empty())
        {
            message += &format!(
                "\n{}",
                charts
                    .keys()
                    .take(80)
                    .map(String::as_str)
                    .collect::<Vec<_>>()
                    .join("\n")
            );
        }
        return Err(message);
    }
    let charts = get(&retained, "charts")
        .as_object()
        .ok_or("invalid Netdata charts object")?;
    let docker: Vec<_> = charts
        .iter()
        .filter(|(id, v)| {
            id.starts_with("docker.")
                || py(v.get("context").unwrap_or(&json!("")), false).starts_with("docker.")
        })
        .map(|(id, _)| id.as_str())
        .collect();
    require(
        docker.is_empty(),
        format!(
            "unexpected Docker charts still enabled: {}",
            docker
                .iter()
                .take(20)
                .copied()
                .collect::<Vec<_>>()
                .join(", ")
        ),
    )?;
    let sensors: Vec<_> = charts
        .iter()
        .filter(|(id, v)| {
            let context = py(v.get("context").unwrap_or(&json!("")), false).to_lowercase();
            let id = id.to_lowercase();
            ["temperature", "fan"]
                .iter()
                .any(|needle| id.contains(needle) || context.contains(needle))
        })
        .map(|(id, _)| id.as_str())
        .collect();
    if sensors.is_empty() {
        println!("optional hardware sensor charts unavailable on this VPS");
    } else {
        println!(
            "optional hardware sensor charts: {}",
            sensors
                .iter()
                .take(20)
                .copied()
                .collect::<Vec<_>>()
                .join(", ")
        );
    }
    Ok(())
}

pub(super) fn run(args: &[&str]) -> Option<Result<()>> {
    Some(match args {
        ["memory-report", path] => load(path).and_then(|v| memory(&v)),
        ["netdata-api", base] => api(base),
        ["netdata-route", path, port] => {
            load(path).and_then(|v| route(&v, &tailscale_status()?, port))
        }
        ["netdata-route-state", path, port] | ["netdata-route-previous", path, port] => load(path)
            .and_then(|v| {
                println!(
                    "{}",
                    route_state(
                        &v,
                        &tailscale_status()?,
                        port,
                        args[0] == "netdata-route-previous"
                    )?
                );
                Ok(())
            }),
        ["netdata-route-post", before, after, port] => load(before).and_then(|before| {
            let after = load(after)?;
            let status = tailscale_status()?;
            require(
                !dns_name(&status, false)?.is_empty(),
                "missing Tailscale DNS name for Netdata HTTPS",
            )?;
            // The install owner requires the complete managed Web map, not
            // merely a matching '/' handler alongside unknown handlers.
            require(
                route_state(&after, &status, port, false)? == "exact",
                "unexpected Netdata Serve route",
            )?;
            require(
                equal(
                    &without_netdata_route(&before, port)?,
                    &without_netdata_route(&after, port)?,
                ),
                "unrelated Tailscale Serve routes changed while adding Netdata",
            )
        }),
        ["tailnet-self-name"] => tailscale_status().and_then(|status| {
            let name = dns_name(&status, true)?;
            require(!name.is_empty(), "missing example.invalid Tailscale DNS name")?;
            println!("{name}");
            Ok(())
        }),
        ["netdata-native", root, verify, base] => native_html(root, verify, base),
        ["netdata-dashboard", root, url] => dashboard(root, url),
        ["netdata-charts", info, charts_url, containers] => charts(info, charts_url, containers),
        _ => return None,
    })
}
