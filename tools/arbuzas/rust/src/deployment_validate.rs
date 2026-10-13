//! Existing deployment checks; Docker, HTTP and root execution stay adapters.
#![recursion_limit = "256"]
mod deployment_artifacts;
mod deployment_inventory;
mod deployment_platform_validate;
mod deployment_service_plan;
mod deployment_source_admission;
mod docker_gc_automatic;
mod deployment_upload;
mod meshcentral_validate;
mod public_bundle_cleanup;
mod source_footprint;
use regex::Regex;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs,
    io::{self, Read},
    os::unix::fs::MetadataExt,
    path::Path,
};
type Result<T> = std::result::Result<T, String>;
const NULL: Value = Value::Null;
fn get<'a>(v: &'a Value, key: &str) -> &'a Value {
    v.get(key).unwrap_or(&NULL)
}
fn text(v: &Value) -> Result<&str> {
    v.as_str().ok_or_else(|| "invalid deployment string".into())
}
fn items(v: &Value) -> Result<&[Value]> {
    v.as_array()
        .map(Vec::as_slice)
        .ok_or_else(|| "invalid deployment array".into())
}
fn entries(v: &Value) -> Result<&serde_json::Map<String, Value>> {
    v.as_object()
        .ok_or_else(|| "invalid deployment object".into())
}
fn truth(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(v) => *v,
        Value::Number(v) => v.as_f64() != Some(0.0),
        Value::String(v) => !v.is_empty(),
        Value::Array(v) => !v.is_empty(),
        Value::Object(v) => !v.is_empty(),
    }
}
fn numeric(v: &Value) -> Option<f64> {
    match v {
        Value::Bool(v) => Some(u8::from(*v) as f64),
        _ => v.as_f64(),
    }
}
fn equal(a: &Value, b: &Value) -> bool {
    if let (Some(a), Some(b)) = (numeric(a), numeric(b)) {
        return a == b;
    }
    match (a, b) {
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| equal(a, b))
        }
        (Value::Object(a), Value::Object(b)) => {
            a.len() == b.len() && a.iter().all(|(k, v)| b.get(k).is_some_and(|b| equal(v, b)))
        }
        _ => a == b,
    }
}
fn py(v: &Value, repr: bool) -> String {
    match v {
        Value::Null => "None".into(),
        Value::Bool(true) => "True".into(),
        Value::Bool(false) => "False".into(),
        Value::String(s) if !repr => s.clone(),
        Value::String(s) => {
            let quote = if s.contains('\'') && !s.contains('"') {
                '"'
            } else {
                '\''
            };
            let mut out = String::from(quote);
            for c in s.chars() {
                match c {
                    '\\' => out.push_str("\\\\"),
                    '\n' => out.push_str("\\n"),
                    '\r' => out.push_str("\\r"),
                    '\t' => out.push_str("\\t"),
                    c if c == quote => {
                        out.push('\\');
                        out.push(c)
                    }
                    c => out.push(c),
                }
            }
            out.push(quote);
            out
        }
        Value::Array(a) => format!(
            "[{}]",
            a.iter().map(|v| py(v, true)).collect::<Vec<_>>().join(", ")
        ),
        Value::Object(a) => format!(
            "{{{}}}",
            a.iter()
                .map(|(k, v)| format!("{}: {}", py(&json!(k), true), py(v, true)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        _ => v.to_string(),
    }
}
fn require(ok: bool, message: impl Into<String>) -> Result<()> {
    if ok { Ok(()) } else { Err(message.into()) }
}
fn load(path: &str) -> Result<Value> {
    let mut raw = String::new();
    if path == "-" {
        io::stdin()
            .read_to_string(&mut raw)
            .map_err(|e| e.to_string())?;
    } else {
        raw = fs::read_to_string(path).map_err(|e| e.to_string())?;
    }
    serde_json::from_str(&raw).map_err(|_| "invalid deployment JSON".into())
}
fn first(v: &Value) -> Result<&Value> {
    items(v)?
        .first()
        .ok_or_else(|| "empty Docker inspection".into())
}
fn keys(v: &Value) -> Result<BTreeSet<String>> {
    if let Some(o) = v.as_object() {
        return Ok(o.keys().cloned().collect());
    }
    items(v)?
        .iter()
        .map(|v| text(v).map(str::to_owned))
        .collect::<Result<_>>()
}
fn contains(v: &Value, needle: &str) -> bool {
    if let Some(s) = v.as_str() {
        s.contains(needle)
    } else {
        v.as_array().is_some_and(|a| a.contains(&json!(needle)))
    }
}
fn mounts(container: &Value) -> Result<Value> {
    let mut out = serde_json::Map::new();
    for m in items(container.get("Mounts").unwrap_or(&json!([])))? {
        out.insert(
            text(get(m, "Destination"))?.into(),
            json!([get(m, "Source"), get(m, "RW")]),
        );
    }
    Ok(Value::Object(out))
}
fn object_equal(actual: &Value, expected: Value, message: &str) -> Result<()> {
    require(
        equal(actual, &expected),
        format!("{message}: {}", py(actual, true)),
    )
}
fn bounded(
    container: &Value,
    user: &str,
    pids: u64,
    expected_tmpfs: Value,
    memory: Option<u64>,
    cpu: Option<u64>,
) -> Result<()> {
    let host = get(container, "HostConfig");
    let config = get(container, "Config");
    require(
        get(config, "User") == &json!(user),
        format!(
            "{} runs as {}",
            py(
                get(get(config, "Labels"), "com.docker.compose.service"),
                false
            ),
            py(get(config, "User"), true)
        ),
    )?;
    require(
        get(host, "ReadonlyRootfs") == &json!(true) && get(host, "Privileged") == &json!(false),
        "container root filesystem or privilege policy is unsafe",
    )?;
    object_equal(
        get(host, "CapDrop"),
        json!(["ALL"]),
        "container capability policy is unsafe",
    )?;
    require(
        contains(get(host, "SecurityOpt"), "no-new-privileges:true"),
        format!(
            "container no-new-privileges policy is missing: {}",
            py(get(host, "SecurityOpt"), true)
        ),
    )?;
    require(
        equal(get(host, "PidsLimit"), &json!(pids)),
        format!(
            "container process limit is {}, expected {pids}",
            py(get(host, "PidsLimit"), true)
        ),
    )?;
    let log = get(host, "LogConfig");
    require(
        get(log, "Type") == &json!("local")
            && equal(
                get(log, "Config"),
                &json!({"max-file":"3","max-size":"10m"}),
            ),
        format!("container logging is not bounded: {}", py(log, true)),
    )?;
    let empty = json!({});
    let tmpfs = if truth(get(host, "Tmpfs")) {
        get(host, "Tmpfs")
    } else {
        &empty
    };
    require(
        keys(tmpfs)? == keys(&expected_tmpfs)?,
        "container tmpfs targets differ from expected",
    )?;
    for (target, options) in entries(tmpfs)? {
        let options = text(options)?;
        let parts: BTreeSet<_> = options.split(',').collect();
        require(
            ["rw", "noexec", "nosuid", "nodev"]
                .iter()
                .all(|v| parts.contains(v)),
            format!(
                "unsafe tmpfs options for {target}: {}",
                py(&json!(options), true)
            ),
        )?;
        let sizes: Vec<_> = parts
            .iter()
            .filter_map(|v| v.strip_prefix("size="))
            .collect();
        let parsed = sizes.first().and_then(|s| {
            let suffix = s.chars().last()?.to_ascii_lowercase();
            let (number, factor) = match suffix {
                'k' => (s.get(..s.len() - 1)?, 1024u64),
                'm' => (s.get(..s.len() - 1)?, 1024u64.pow(2)),
                'g' => (s.get(..s.len() - 1)?, 1024u64.pow(3)),
                _ => (*s, 1),
            };
            number.trim().parse::<u64>().ok()?.checked_mul(factor)
        });
        require(
            sizes.len() == 1 && parsed == expected_tmpfs[target].as_u64(),
            format!(
                "unsafe tmpfs size for {target}: {}",
                py(&json!(options), true)
            ),
        )?;
    }
    if let Some(memory) = memory {
        require(
            equal(get(host, "Memory"), &json!(memory)),
            format!(
                "container memory limit is {}, expected {memory}",
                py(get(host, "Memory"), true)
            ),
        )?;
        require(
            equal(get(host, "MemorySwap"), &json!(memory)),
            format!(
                "container memory plus swap limit is {}, expected {memory}",
                py(get(host, "MemorySwap"), true)
            ),
        )?;
    }
    if let Some(cpu) = cpu {
        require(
            equal(get(host, "NanoCpus"), &json!(cpu)),
            format!(
                "container CPU limit is {}, expected {cpu}",
                py(get(host, "NanoCpus"), true)
            ),
        )?;
    }
    Ok(())
}
const UNSET: &str = "CHAT_ID PHONE PASSWORD SESSION_FILE API_ID API_ID_FILE API_HASH API_HASH_FILE GOOGLE_API_KEY GOOGLE_API_KEY_FILE MODEL_API_KEY MODEL_API_KEY_FILE MODEL_PROVIDER MODEL_BASE_URL MODEL_NAME MODEL_TIMEOUT GOOGLE_MODEL_AUTO GOOGLE_MODELS_URL GOOGLE_MODEL_POLICY MODEL_NATIVE_OLLAMA MODEL_CALL_DELAY RETRY_BASE_DELAY RETRY_MAX_DELAY DRY_RUN PROCESS_START PROCESS_END POLL_INTERVAL PROCESS_INTERVAL COLLECTION_PAGE_SIZE BATCH_LIMIT MAX_MESSAGE_AGE MIN_CONFIDENCE";
fn public_container(
    payload: &Value,
    service: &str,
    tunnel_name: &str,
    network: &str,
) -> Result<()> {
    require(
        matches!(service, "train_bot" | "satiksme_bot"),
        "unsupported public application",
    )?;
    let mut containers = BTreeMap::new();
    for v in items(payload)? {
        containers.insert(
            text(get(
                get(get(v, "Config"), "Labels"),
                "com.docker.compose.service",
            ))?,
            v,
        );
    }
    let app = containers
        .get(service)
        .ok_or("missing inspected containers")?;
    let tunnel = containers
        .get(tunnel_name)
        .ok_or("missing inspected containers")?;
    let train = service == "train_bot";
    bounded(
        app,
        "1001:1001",
        128,
        if train {
            json!({"/tmp":33554432,"/srv/train-bot/run":8388608})
        } else {
            json!({"/tmp":16777216,"/srv/satiksme-bot/run":8388608})
        },
        train.then_some(536870912),
        train.then_some(1000000000),
    )?;
    bounded(tunnel, "501:50", 64, json!({"/tmp":8388608}), None, None)?;
    if let Some(analyzer) = containers.get("satiksme_analyzer") {
        bounded(analyzer, "0:0", 128, json!({"/tmp":16777216}), None, None)?;
        require(
            get(get(analyzer, "HostConfig"), "CapAdd") == &json!(["DAC_READ_SEARCH"]),
            "private analyzer has unexpected read capability policy",
        )?;
        require(
            keys(get(get(analyzer, "NetworkSettings"), "Networks"))?
                == BTreeSet::from(["arbuzas_satiksme_analyzer_egress".into()]),
            "private analyzer shares a public application network",
        )?;
        let ports = get(get(analyzer, "NetworkSettings"), "Ports");
        require(
            !truth(ports) || entries(ports)?.values().all(|v| !truth(v)),
            "private analyzer publishes host ports",
        )?;
        object_equal(
            &mounts(analyzer)?,
            json!({
                "/srv/satiksme-chat-analyzer/state":["/srv/example.invalid/satiksme-chat-analyzer/state",true],
                "/srv/satiksme-bot/data/catalog/generated":["/srv/example.invalid/satiksme-bot/data/catalog/generated",false],
                "/etc/example.invalid/env/satiksme-chat-analyzer.env":["/etc/example.invalid/env/satiksme-chat-analyzer.env",false],
                "/etc/example.invalid/secrets/satiksme-chat-analyzer":["/etc/example.invalid/secrets/satiksme-chat-analyzer",false],
                "/etc/example.invalid/secrets/satiksme-bot-spacetime.key":["/etc/example.invalid/secrets/satiksme-bot-spacetime.key",false]
            }),
            "private analyzer has unexpected mounts",
        )?;
        require(
            get(get(analyzer, "Config"), "Image") == get(get(app, "Config"), "Image"),
            "private analyzer does not share the verified application release",
        )?;
    }
    if !train {
        let mut configured: Vec<_> = items(get(get(app, "Config"), "Env"))?
            .iter()
            .map(text)
            .collect::<Result<_>>()?;
        configured.retain(|v| v.starts_with("SATIKSME_CHAT_ANALYZER_"));
        configured.sort();
        require(
            configured == ["SATIKSME_CHAT_ANALYZER_ENABLED=false"],
            "public Satiksme container receives analyzer configuration or credentials",
        )?;
        let command = items(get(get(app, "Config"), "Cmd"))?
            .iter()
            .map(text)
            .collect::<Result<Vec<_>>>()?
            .join("\n");
        for required in [
            "Satiksme chat analyzer must stay disabled in the public container",
            "export SATIKSME_CHAT_ANALYZER_ENABLED=\"false\"",
        ] {
            require(
                command.contains(required),
                format!("public Satiksme analyzer fail-closed command is missing: {required}"),
            )?;
        }
        let block = Regex::new(r"(?s)\bunset\s+(.*?)\bmkdir\s+-p\b").unwrap();
        let captures = block
            .captures(&command)
            .ok_or("public Satiksme analyzer fail-closed command has no bounded unset block")?;
        let variables = Regex::new(r"SATIKSME_CHAT_ANALYZER_[A-Z0-9_]+").unwrap();
        let actual: BTreeSet<_> = variables
            .find_iter(&captures[1])
            .map(|v| v.as_str().to_owned())
            .collect();
        let expected: BTreeSet<_> = UNSET
            .split_whitespace()
            .map(|v| format!("SATIKSME_CHAT_ANALYZER_{v}"))
            .collect();
        require(
            actual == expected,
            format!(
                "public Satiksme analyzer unset block mismatch: missing={} unexpected={}",
                py(
                    &json!(expected.difference(&actual).collect::<Vec<_>>()),
                    true
                ),
                py(
                    &json!(actual.difference(&expected).collect::<Vec<_>>()),
                    true
                )
            ),
        )?;
    }
    let mut expected = serde_json::Map::new();
    let prefix = if train { "train" } else { "satiksme" };
    let app_root = format!("/srv/{prefix}-bot");
    let host_root = format!("/srv/example.invalid/{prefix}-bot");
    for suffix in if train {
        vec!["state", "data/schedules", "data/public-bundles"]
    } else {
        vec![
            "state",
            "data/catalog/source",
            "data/catalog/generated",
            "data/public-bundles",
        ]
    } {
        expected.insert(
            format!("{app_root}/{suffix}"),
            json!([format!("{host_root}/{suffix}"), true]),
        );
    }
    expected.insert(
        format!("{app_root}/.env"),
        json!([format!("/etc/example.invalid/env/{prefix}-bot.env"), false]),
    );
    let mut secrets = vec![
        format!("{prefix}-bot-spacetime.key"),
        format!("{prefix}-bot-web-session-secret"),
    ];
    if !train {
        secrets.push("satiksme-telegram-client.secret".into());
    }
    for name in secrets {
        let path = format!("/etc/example.invalid/secrets/{name}");
        expected.insert(path.clone(), json!([path, false]));
    }
    object_equal(
        &mounts(app)?,
        Value::Object(expected),
        &format!("unexpected {service} mounts"),
    )?;
    let tunnel_mounts = mounts(tunnel)?;
    require(
        keys(&tunnel_mounts)?
            == BTreeSet::from([
                "/etc/cloudflared/config.yml".into(),
                "/run/example.invalid/cloudflared/credentials.json".into(),
            ])
            && entries(&tunnel_mounts)?.values().all(|v| !truth(&v[1])),
        format!(
            "unexpected {tunnel_name} mounts: {}",
            py(&tunnel_mounts, true)
        ),
    )?;
    require(
        tunnel_mounts["/run/example.invalid/cloudflared/credentials.json"][0]
            == json!(format!("/etc/example.invalid/cloudflared/{prefix}-bot.json")),
        format!("unexpected {tunnel_name} credential source"),
    )?;
    require(
        py(&tunnel_mounts["/etc/cloudflared/config.yml"][0], false)
            .ends_with(&format!("/generated/cloudflared/{prefix}-bot.yml")),
        format!("unexpected {tunnel_name} configuration source"),
    )?;
    for c in [*app, *tunnel] {
        require(
            keys(get(get(c, "NetworkSettings"), "Networks"))? == BTreeSet::from([network.into()]),
            "unexpected Docker networks",
        )?;
        let ports = get(get(c, "NetworkSettings"), "Ports");
        require(
            !truth(ports) || entries(ports)?.values().all(|v| !truth(v)),
            "container unexpectedly publishes host ports",
        )?;
    }
    require(
        get(get(tunnel, "Config"), "Image")
            == &json!(
                "cloudflare/cloudflared@sha256:12ff5c6992a9863db4da270746af7c244bcaee49353039af8104268a18d6c4f0"
            ),
        "tunnel image is not pinned as expected",
    )
}
fn qbit_inspect(app: &Value, house: &Value, internal: &str, web: &str, peer: &str) -> Result<()> {
    let app = first(app)?;
    let house = first(house)?;
    let host = get(app, "HostConfig");
    let other = get(house, "HostConfig");
    let ports = get(get(app, "NetworkSettings"), "Ports");
    for (key, want, label) in [
        ("Memory", 805306368, "memory limit"),
        ("MemoryReservation", 402653184, "memory reservation"),
        ("MemorySwap", 805306368, "memory+swap limit"),
    ] {
        require(
            equal(get(host, key), &json!(want)),
            format!(
                "unexpected qBittorrent {label}: {}",
                py(get(host, key), true)
            ),
        )?;
    }
    require(
        get(get(app, "State"), "OOMKilled") == &json!(false),
        "qBittorrent has recorded an out-of-memory kill",
    )?;
    for (key, label) in [
        ("Memory", "memory limit"),
        ("MemorySwap", "memory+swap limit"),
    ] {
        require(
            equal(get(other, key), &json!(134217728)),
            format!(
                "unexpected qBittorrent housekeeper {label}: {}",
                py(get(other, key), true)
            ),
        )?;
    }
    require(
        get(get(house, "State"), "OOMKilled") == &json!(false),
        "qBittorrent housekeeper has recorded an out-of-memory kill",
    )?;
    object_equal(
        get(ports, &format!("{internal}/tcp")),
        json!([{"HostIp":"127.0.0.1","HostPort":web}]),
        "unexpected qBittorrent WebUI publishing",
    )?;
    for protocol in ["tcp", "udp"] {
        let bindings = get(ports, &format!("{peer}/{protocol}"));
        require(
            truth(bindings),
            format!("missing public peer {protocol} binding"),
        )?;
        for binding in items(bindings)? {
            require(
                get(binding, "HostPort") == &json!(peer),
                format!("wrong public peer {protocol} port: {}", py(bindings, true)),
            )?;
            require(
                ![json!("127.0.0.1"), json!("::1")].contains(get(binding, "HostIp")),
                format!("peer {protocol} is loopback-only: {}", py(bindings, true)),
            )?;
        }
    }
    Ok(())
}
fn network(payload: &Value, jelly: bool) -> Result<()> {
    let network = first(payload)?;
    let subnet = if jelly {
        "192.0.2.1/28"
    } else {
        "192.0.2.1/28"
    };
    let gateway = if jelly {
        "192.0.2.1"
    } else {
        "192.0.2.1"
    };
    object_equal(
        get(get(network, "IPAM"), "Config"),
        json!([{"Subnet":subnet,"Gateway":gateway}]),
        "unexpected private network IPAM",
    )?;
    let containers = entries(get(network, "Containers"))?;
    if jelly {
        let members: Vec<_> = containers
            .values()
            .filter(|v| {
                get(v, "Name")
                    .as_str()
                    .is_some_and(|s| s.ends_with("-jellyfin-1"))
            })
            .collect();
        require(
            members.len() == 1,
            "unexpected Jellyfin private network membership",
        )?;
        require(
            get(members[0], "IPv4Address") == &json!("192.0.2.1/28"),
            "unexpected Jellyfin private network address",
        )?;
        require(
            get(
                get(network, "Options"),
                "com.docker.network.bridge.enable_icc",
            ) == &json!("false"),
            "unexpected Jellyfin private network isolation",
        )
    } else {
        for suffix in ["-qbittorrent-1", "-qbittorrent_housekeeper-1"] {
            require(
                containers
                    .values()
                    .any(|v| get(v, "Name").as_str().is_some_and(|s| s.ends_with(suffix))),
                "missing qBittorrent private network member",
            )?;
        }
        Ok(())
    }
}
fn qbit_policy(
    preferences: &Value,
    status: &Value,
    environment: &str,
    build: &Value,
    hostname: &str,
    internal: &str,
    peer: &str,
) -> Result<()> {
    require(
        py(build.get("libtorrent").unwrap_or(&json!("")), false).starts_with("2."),
        format!(
            "unexpected qBittorrent libtorrent build: {}",
            py(build, true)
        ),
    )?;
    let expected = json!({"async_io_threads":2,"checking_memory_use":8,"connection_speed":10,"disk_io_type":3,"disk_io_read_mode":0,"disk_io_write_mode":0,"disk_queue_size":1048576,"file_pool_size":32,"hashing_threads":1,"max_active_checking_torrents":1,"max_concurrent_http_announces":10,"max_connec":80,"max_connec_per_torrent":20,"max_uploads":12,"max_uploads_per_torrent":4,"queueing_enabled":false,"request_queue_size":50,"save_resume_data_interval":1,"send_buffer_low_watermark":16,"send_buffer_watermark":128,"send_buffer_watermark_factor":25,"socket_receive_buffer_size":65536,"socket_send_buffer_size":65536,"torrent_stop_condition":"MetadataReceived","bypass_local_auth":true,"bypass_auth_subnet_whitelist_enabled":true,"web_ui_reverse_proxy_enabled":true,"web_ui_reverse_proxies_list":"192.0.2.1","web_ui_domain_list":format!("{hostname};localhost;127.0.0.1;qbittorrent"),"alternative_webui_enabled":true,"alternative_webui_path":"/vuetorrent","web_ui_port":internal.parse::<u16>().map_err(|_|"invalid qBittorrent internal port")?,"web_ui_clickjacking_protection_enabled":true,"web_ui_csrf_protection_enabled":true,"web_ui_secure_cookie_enabled":true,"web_ui_host_header_validation_enabled":true,"web_ui_upnp":false,"use_https":false,"listen_port":peer.parse::<u16>().map_err(|_|"invalid qBittorrent peer port")?,"temp_path_enabled":true,"max_ratio_enabled":false,"max_ratio_act":0,"max_seeding_time_enabled":false,"max_inactive_seeding_time_enabled":false});
    for (key, want) in entries(&expected)? {
        let actual = get(preferences, key);
        require(
            equal(actual, want),
            format!(
                "qBittorrent preference {key}={}, expected {}",
                py(actual, true),
                py(want, true)
            ),
        )?;
    }
    for (key, want) in [
        ("save_path", "/downloads"),
        ("temp_path", "/downloads/.incomplete"),
    ] {
        let actual = py(preferences.get(key).unwrap_or(&json!("")), false)
            .trim_end_matches('/')
            .to_owned();
        require(
            actual == want,
            format!(
                "qBittorrent preference {key}={}, expected {}",
                py(&json!(actual), true),
                py(&json!(want), true)
            ),
        )?;
    }
    let subnets = text(
        preferences
            .get("bypass_auth_subnet_whitelist")
            .unwrap_or(&json!("")),
    )?
    .replace(',', "\n");
    let actual: BTreeSet<_> = subnets
        .split([
            '\n', '\r', '\u{b}', '\u{c}', '\u{1c}', '\u{1d}', '\u{1e}', '\u{85}', '\u{2028}',
            '\u{2029}',
        ])
        .map(|v| v.trim_matches(whitespace))
        .filter(|v| !v.is_empty())
        .collect();
    require(
        actual
            == BTreeSet::from([
                "127.0.0.1/32",
                "::1/128",
                "192.0.2.1/28",
                "192.0.2.1/10",
                "2001:db8::1/48",
            ]),
        "qBittorrent auth bypass subnets differ from expected",
    )?;
    require(
        get(status, "healthy") == &json!(true)
            && equal(get(status, "soft_cap_bytes"), &json!(25769803776u64)),
        format!("unexpected housekeeper status: {}", py(status, true)),
    )?;
    let normalized = environment.replace("\r\n", "\n").replace('\r', "\n");
    let env: BTreeMap<_, _> = normalized
        .split('\n')
        .filter_map(|line| line.split_once('='))
        .collect();
    let url = format!("http://qbittorrent:{internal}");
    for (key, want) in [
        ("QBITTORRENT_URL", url.as_str()),
        ("DOWNLOAD_PATH", "/downloads"),
        ("SOFT_CAP_BYTES", "25769803776"),
        ("MIN_COMPLETED_AGE", "168h"),
        ("MIN_RATIO", "1.0"),
    ] {
        require(
            env.get(key) == Some(&want),
            format!(
                "housekeeper {key}={}, expected {}",
                env.get(key).map_or("None".into(), |s| py(&json!(s), true)),
                py(&json!(want), true)
            ),
        )?;
    }
    require(
        !env.contains_key("QBITTORRENT_USERNAME") && !env.contains_key("QBITTORRENT_PASSWORD_FILE"),
        "housekeeper unexpectedly has qBittorrent login credentials",
    )
}
fn jelly_inspect(payload: &Value, user: &str, internal: &str, port: &str) -> Result<()> {
    let app = first(payload)?;
    let host = get(app, "HostConfig");
    let config = get(app, "Config");
    let ports = get(get(app, "NetworkSettings"), "Ports");
    for (key, want, label) in [
        ("Memory", 536870912, "memory limit"),
        ("MemoryReservation", 134217728, "memory reservation"),
        ("MemorySwap", 536870912, "memory plus swap limit"),
        ("NanoCpus", 750000000, "CPU limit"),
        ("PidsLimit", 256, "process limit"),
    ] {
        require(
            equal(get(host, key), &json!(want)),
            format!("unexpected Jellyfin {label}: {}", py(get(host, key), true)),
        )?;
    }
    require(
        get(host, "ReadonlyRootfs") == &json!(true),
        "Jellyfin root filesystem is not read-only",
    )?;
    require(
        get(host, "Privileged") == &json!(false),
        "Jellyfin is unexpectedly privileged",
    )?;
    object_equal(
        get(host, "CapDrop"),
        json!(["ALL"]),
        "unexpected Jellyfin capability policy",
    )?;
    require(
        contains(get(host, "SecurityOpt"), "no-new-privileges:true"),
        format!(
            "Jellyfin no-new-privileges is missing: {}",
            py(get(host, "SecurityOpt"), true)
        ),
    )?;
    require(
        get(host, "Tmpfs").is_null() || get(host, "Tmpfs") == &json!({}),
        format!(
            "Jellyfin unexpectedly uses RAM-backed tmpfs: {}",
            py(get(host, "Tmpfs"), true)
        ),
    )?;
    require(
        get(get(app, "State"), "OOMKilled") == &json!(false),
        "Jellyfin has recorded an out-of-memory kill",
    )?;
    require(
        get(config, "User") == &json!(user),
        format!(
            "Jellyfin runs as {}, expected {}",
            py(get(config, "User"), true),
            py(&json!(user), true)
        ),
    )?;
    let key = format!("{internal}/tcp");
    object_equal(
        get(ports, &key),
        json!([{"HostIp":"127.0.0.1","HostPort":port}]),
        "unexpected Jellyfin Web publishing",
    )?;
    for (p, v) in entries(ports)? {
        require(
            p == &key || !truth(v),
            format!("unexpected published Jellyfin port {p}: {}", py(v, true)),
        )?;
    }
    object_equal(
        &mounts(app)?,
        json!({"/config":["/srv/example.invalid/jellyfin/config",true],"/cache":["/srv/example.invalid/jellyfin/cache",true],"/tmp":["/srv/example.invalid/jellyfin/tmp",true],"/transcodes":["/srv/example.invalid/jellyfin/transcodes",true],"/media":["/srv/example.invalid/qbittorrent/storage/payload",false]}),
        "unexpected Jellyfin mounts",
    )?;
    require(
        keys(get(get(app, "NetworkSettings"), "Networks"))?
            == BTreeSet::from(["arbuzas_jellyfin_private".into()]),
        "unexpected Jellyfin Docker networks",
    )
}
fn whitespace(c: char) -> bool {
    c.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&c)
}
fn public_state(service: &str) -> Result<()> {
    let roots = match service {
        "train_bot" => vec![
            "/srv/example.invalid/train-bot/state",
            "/srv/example.invalid/train-bot/data/schedules",
            "/srv/example.invalid/train-bot/data/public-bundles",
        ],
        "satiksme_bot" => vec![
            "/srv/example.invalid/satiksme-bot/state",
            "/srv/example.invalid/satiksme-bot/data/catalog/source",
            "/srv/example.invalid/satiksme-bot/data/catalog/generated",
            "/srv/example.invalid/satiksme-bot/data/public-bundles",
        ],
        _ => return Err("unsupported public application".into()),
    };
    fn inspect(path: &Path) -> Result<()> {
        let meta = fs::symlink_metadata(path).map_err(|e| format!("{}: {e}", path.display()))?;
        require(
            !meta.file_type().is_symlink() && meta.uid() == 1001 && meta.gid() == 1001,
            format!("unsafe application state metadata: {}", path.display()),
        )?;
        if meta.is_dir() {
            for item in fs::read_dir(path).map_err(|e| e.to_string())? {
                inspect(&item.map_err(|e| e.to_string())?.path())?;
            }
        }
        Ok(())
    }
    for root in roots {
        let root = Path::new(root);
        let meta = fs::symlink_metadata(root).map_err(|e| e.to_string())?;
        require(
            meta.is_dir() && meta.mode() & 0o7777 == 0o750,
            format!("unsafe application state root: {}", root.display()),
        )?;
        inspect(root)?;
    }
    Ok(())
}
fn run() -> Result<()> {
    let args: Vec<_> = env::args().skip(1).collect();
    if args.first().is_some_and(|a| a.starts_with("artifact-")) {
        return deployment_artifacts::run(&args);
    }
    if args.first().is_some_and(|a| a == "private-log-inventory") {
        let default = args.get(1).ok_or("private-log-inventory requires classification file")?;
        std::process::exit(deployment_inventory::run(default, &args[2..]));
    }
    if args.first().is_some_and(|a| a == "source-footprint") {
        std::process::exit(source_footprint::run(&args[1..]));
    }
    if args.first().is_some_and(|a| a == "--help" || a == "-h") {
        println!(
            "artifact-compose-images MODEL [SERVICE...]; artifact-compose-programs MODEL [SERVICE...]; artifact-native FILE...; artifact-component-receipt COMPONENT DIRECTORY RELEASE SOURCE; artifact-component-check COMPONENT DIRECTORY [RELEASE SOURCE]; artifact-build-check METADATA INSPECT REF; artifact-images-receipt RELEASE SOURCE INSPECT ARCHIVE REFERENCES...; artifact-images-check RECEIPT INSPECT RELEASE SOURCE REFERENCES...; artifact-images-cache-check RECEIPT INSPECT RELEASE SOURCE REFERENCES..."
        );
        println!(
            "arbuzas-deployment-validate public-state SERVICE; public-container FILE SERVICE TUNNEL NETWORK; release-identity FILE; qbittorrent-inspect FILE HOUSEKEEPER INTERNAL WEB PEER; qbittorrent-policy PREFERENCES STATUS ENV BUILD HOST INTERNAL PEER; qbittorrent-network FILE; jellyfin-password FILE; jellyfin-inspect FILE USER INTERNAL WEB; jellyfin-network FILE; meshcentral-state; meshcentral-inspect FILE HOSTPORT; netdata-route-state FILE PORT; netdata-route-previous FILE PORT; netdata-route-post BEFORE AFTER PORT; tailnet-self-name; bundle-cleanup train|satiksme ABSOLUTE_ROOT ...; upload-finalize STAGING_DIR SOURCE DESTINATION LENGTH SHA256; upload-receipt FILE; service-plan PROFILE REQUEST...; release-source-admission PROFILE SOURCE_DIRTY ALLOW_DIRTY; automatic-gc-policy PHASE INPUTS...; automatic-gc-due STAMP_FILE NOW INTERVAL; private-log-inventory CLASSIFICATION_FILE OPTIONS..."
        );
        return Ok(());
    }
    if args.first().is_some_and(|a| a == "bundle-cleanup") {
        return public_bundle_cleanup::run(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "upload-receipt") {
        return deployment_upload::print_receipt(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "upload-finalize") {
        return deployment_upload::run(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "service-plan") {
        deployment_service_plan::run(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "release-source-admission") {
        return deployment_source_admission::run(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "automatic-gc-policy") {
        return docker_gc_automatic::policy(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "automatic-gc-due") {
        return docker_gc_automatic::due(&args[1..]);
    }
    match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["public-state", service] => public_state(service),
        ["public-container", path, service, tunnel, network] => {
            public_container(&load(path)?, service, tunnel, network)
        }
        ["release-identity", path] => {
            let payload = load(path)?;
            let version = get(&payload, "version");
            require(
                version.is_object(),
                "internal health is missing version object",
            )?;
            for (key, name) in [
                ("releaseId", "EXPECTED_RELEASE_ID"),
                ("commit", "EXPECTED_RELEASE_SOURCE_COMMIT"),
                ("dirty", "EXPECTED_RELEASE_SOURCE_DIRTY"),
                ("sourceSha256", "EXPECTED_RELEASE_SOURCE_SHA256"),
            ] {
                let want = env::var(name).map_err(|_| format!("missing {name}"))?;
                let got = py(version.get(key).unwrap_or(&json!("")), false);
                require(
                    got == want,
                    format!(
                        "version.{key}={}, expected {}",
                        py(&json!(got), true),
                        py(&json!(want), true)
                    ),
                )?;
            }
            Ok(())
        }
        ["qbittorrent-inspect", path, house, internal, web, peer] => {
            qbit_inspect(&load(path)?, &load(house)?, internal, web, peer)
        }
        [
            "qbittorrent-policy",
            prefs,
            status,
            environment,
            build,
            host,
            internal,
            peer,
        ] => qbit_policy(
            &load(prefs)?,
            &load(status)?,
            &fs::read_to_string(environment).map_err(|e| e.to_string())?,
            &load(build)?,
            host,
            internal,
            peer,
        ),
        ["qbittorrent-network", path] => network(&load(path)?, false),
        ["jellyfin-password", path] => {
            let raw = fs::read_to_string(path)
                .map_err(|_| "Jellyfin admin password file is empty, short, or malformed")?;
            let value = raw.trim_matches(whitespace);
            require(
                value.chars().count() >= 32 && !value.chars().any(whitespace),
                "Jellyfin admin password file is empty, short, or malformed",
            )
        }
        ["jellyfin-inspect", path, user, internal, web] => {
            jelly_inspect(&load(path)?, user, internal, web)
        }
        ["jellyfin-network", path] => network(&load(path)?, true),
        ["meshcentral-state"] => meshcentral_validate::state(),
        ["meshcentral-inspect", path, port] => meshcentral_validate::inspect(&load(path)?, port),
        _ => deployment_platform_validate::run(&args.iter().map(String::as_str).collect::<Vec<_>>())
            .unwrap_or_else(|| Err("invalid deployment validator arguments; use --help".into())),
    }
}
fn main() {
    if let Err(error) = run() {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
