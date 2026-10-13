//! Single-owner VPN deployment transactions. Output contains fixed labels only.
use base64::{Engine, engine::general_purpose::STANDARD};
use regex::Regex;
use rusqlite::{Connection, OpenFlags, backup::Backup, types::Value as SqlValue};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    env,
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    os::unix::{
        fs::{MetadataExt, OpenOptionsExt, PermissionsExt, symlink},
        process::CommandExt,
    },
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};
type Result<T> = std::result::Result<T, &'static str>;
const IMAGE: &str = "ghcr.io/mhsanaei/3x-ui@sha256:e0f90c10902e0e74f947d5a9efe017b273804477430233bbfc4918542ffe366c";
const CONTAINER: &str = "tiny-vless-3xui";
const DB: &str = "/opt/tiny-vless/db/x-ui.db";
const BACKUPS: &str = "/srv/example.invalid/tiny-vless/backups";
const PENDING: &str = "/srv/example.invalid/tiny-vless/pending-rollback.json";
const ENV: &str = "/etc/example.invalid/env/tiny-vless.env";
const SECRETS: &str = "/etc/example.invalid/secrets/tiny-vless";
const CERT: &str = "/etc/example.invalid/secrets/tiny-vless/cert";
const CAPABILITY: &str = "/etc/example.invalid/secrets/tiny-vless/capability.secret";
const LEGACY_ID: &str = "/etc/example.invalid/secrets/tiny-vless/legacy-subscription-id.secret";
const COMPOSE: &str = "/opt/tiny-vless/docker-compose.yml";
const NGINX_LIMITS: &str =
    "/etc/systemd/system/nginx.service.d/tiny-vless-clearnet-sub-limits.conf";
const NGINX_SITE: &str = "/etc/nginx/sites-available/tiny-vless-clearnet-sub.conf";
const NGINX_ENABLED: &str = "/etc/nginx/sites-enabled/tiny-vless-clearnet-sub.conf";
const POLICY: &str = "/usr/local/libexec/tiny-vless-host-policy";
const RATE: &str = "/usr/local/sbin/tiny-vless-rate-limit";
const UNITS: [&str; 3] = [
    "tiny-vless-abuse-blocks.service",
    "tiny-vless-rate-limit.service",
    "tiny-vless-rate-limit.timer",
];
const LINKS: [(&str, &str); 4] = [
    ("/opt/tiny-vless/.env", ENV),
    ("/etc/tiny-vless-clearnet-sub/capability.secret", CAPABILITY),
    (
        "/etc/tiny-vless-clearnet-sub/legacy-subscription-id.secret",
        LEGACY_ID,
    ),
    ("/opt/tiny-vless/cert", CERT),
];
const FILES: [(&str, &str, u32); 8] = [
    ("docker-compose.yml", COMPOSE, 0o644),
    (
        "clearnet-sub/nginx.conf.template",
        "/opt/tiny-vless/clearnet-sub/nginx.conf.template",
        0o644,
    ),
    (
        "clearnet-sub/nginx.service-limits.conf",
        NGINX_LIMITS,
        0o644,
    ),
    (
        "host/tiny-vless-abuse-blocks",
        "/usr/local/sbin/tiny-vless-abuse-blocks",
        0o755,
    ),
    ("host/tiny-vless-rate-limit", RATE, 0o755),
    (
        "host/tiny-vless-abuse-blocks.service",
        "/etc/systemd/system/tiny-vless-abuse-blocks.service",
        0o644,
    ),
    (
        "host/tiny-vless-rate-limit.service",
        "/etc/systemd/system/tiny-vless-rate-limit.service",
        0o644,
    ),
    (
        "host/tiny-vless-rate-limit.timer",
        "/etc/systemd/system/tiny-vless-rate-limit.timer",
        0o644,
    ),
];
const ENDPOINTS: [(&str, i64); 5] = [
    ("hysteria", 8447),
    ("vless", 8443),
    ("vless", 8446),
    ("vless", 18448),
    ("wireguard", 51820),
];
const RESERVED: [&str; 14] = [
    "0.0.0.0/8",
    "192.0.2.1/8",
    "192.0.2.1/10",
    "127.0.0.0/8",
    "192.0.2.1/16",
    "192.0.2.1/12",
    "192.0.2.1/24",
    "192.0.2.0/24",
    "192.0.2.1/16",
    "192.0.2.1/15",
    "198.51.100.0/24",
    "203.0.113.0/24",
    "192.0.2.1/4",
    "192.0.2.1/4",
];
fn io<T>(value: std::io::Result<T>) -> Result<T> {
    value.map_err(|_| "unexpected_failure")
}
fn sql<T>(value: rusqlite::Result<T>) -> Result<T> {
    value.map_err(|_| "unexpected_failure")
}
fn require(ok: bool, error: &'static str) -> Result<()> {
    if ok { Ok(()) } else { Err(error) }
}
fn matches(pattern: &str, value: &str) -> bool {
    Regex::new(pattern).unwrap().is_match(value)
}
fn exists(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok()
}
fn regular(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.is_file())
}
fn read(path: impl AsRef<Path>) -> Result<Vec<u8>> {
    io(fs::read(path))
}
fn text(path: impl AsRef<Path>) -> Result<String> {
    io(fs::read_to_string(path))
}
fn hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn mode(path: &Path, permissions: u32) -> Result<()> {
    io(fs::set_permissions(
        path,
        fs::Permissions::from_mode(permissions),
    ))
}
fn owner(path: &Path, uid: u32, gid: u32, follow: bool) -> Result<()> {
    use std::os::unix::ffi::OsStrExt;
    let name =
        std::ffi::CString::new(path.as_os_str().as_bytes()).map_err(|_| "unexpected_failure")?;
    let result = unsafe {
        if follow {
            libc::chown(name.as_ptr(), uid, gid)
        } else {
            libc::lchown(name.as_ptr(), uid, gid)
        }
    };
    require(result == 0, "unexpected_failure")
}
fn random_hex(bytes: usize) -> Result<String> {
    let mut value = vec![0u8; bytes];
    io(File::open("/dev/urandom"))?
        .read_exact(&mut value)
        .map_err(|_| "unexpected_failure")?;
    Ok(value.iter().map(|b| format!("{b:02x}")).collect())
}
struct Temporary(PathBuf);
impl Drop for Temporary {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}
fn temporary(parent: &Path, prefix: &str) -> Result<(Temporary, File)> {
    io(fs::create_dir_all(parent))?;
    for _ in 0..20 {
        let path = parent.join(format!("{prefix}{}", random_hex(16)?));
        match OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&path)
        {
            Ok(file) => return Ok((Temporary(path), file)),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(_) => return Err("unexpected_failure"),
        }
    }
    Err("unexpected_failure")
}
fn atomic(path: &Path, bytes: &[u8], permissions: u32, uid: u32, gid: u32) -> Result<()> {
    let (temporary, mut file) = temporary(
        path.parent().ok_or("unexpected_failure")?,
        &format!(".{}.", path.file_name().unwrap().to_string_lossy()),
    )?;
    mode(&temporary.0, permissions)?;
    io(file.write_all(bytes))?;
    io(file.sync_all())?;
    owner(&temporary.0, uid, gid, true)?;
    drop(file);
    io(fs::rename(&temporary.0, path))?;
    mode(path, permissions)
}
fn command(argv: &[&str], capture: bool, check: bool, seconds: u64) -> Result<String> {
    let mut cmd = Command::new(argv[0]);
    cmd.args(&argv[1..])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(if capture {
            Stdio::piped()
        } else {
            Stdio::null()
        });
    #[cfg(target_os = "linux")]
    let parent = unsafe { libc::getpid() };
    unsafe {
        cmd.pre_exec(move || {
            if libc::setsid() < 0 {
                return Err(std::io::Error::last_os_error());
            }
            #[cfg(target_os = "linux")]
            {
                if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM) != 0 {
                    return Err(std::io::Error::last_os_error());
                }
                if libc::getppid() != parent {
                    libc::_exit(143);
                }
            }
            Ok(())
        });
    }
    let mut child = cmd.spawn().map_err(|_| "command_unavailable")?;
    let reader = child.stdout.take().map(|mut stdout| {
        thread::spawn(move || {
            let mut bytes = Vec::new();
            stdout.read_to_end(&mut bytes).map(|_| bytes)
        })
    });
    let deadline = Instant::now() + Duration::from_secs(seconds);
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(10)),
            _ => {
                unsafe {
                    libc::kill(-(child.id() as i32), libc::SIGKILL);
                }
                let _ = child.wait();
                if let Some(reader) = reader {
                    let _ = reader.join();
                }
                return Err("command_unavailable");
            }
        }
    };
    let bytes = match reader {
        Some(reader) => reader
            .join()
            .map_err(|_| "command_unavailable")?
            .map_err(|_| "command_unavailable")?,
        None => Vec::new(),
    };
    require(!check || status.success(), "command_failed")?;
    String::from_utf8(bytes).map_err(|_| "command_unavailable")
}
fn run(argv: &[&str]) -> Result<()> {
    command(argv, false, true, 120).map(|_| ())
}
fn output(argv: &[&str]) -> Result<String> {
    command(argv, true, true, 120)
}
fn succeeds(argv: &[&str]) -> bool {
    command(argv, false, true, 30).is_ok()
}
#[derive(Clone)]
struct Snapshot {
    kind: String,
    payload: Option<String>,
    encoding: String,
    mode: Option<u32>,
    uid: Option<u32>,
    gid: Option<u32>,
}
impl Snapshot {
    fn json(&self) -> Value {
        json!({"kind":self.kind,"payload":self.payload,"payload_encoding":self.encoding,"mode":self.mode,"uid":self.uid,"gid":self.gid})
    }
    fn parse(value: &Value) -> Result<Self> {
        require(value.is_object(), "pending_rollback_invalid")?;
        let kind = value["kind"].as_str().ok_or("pending_rollback_invalid")?;
        let encoding = value["payload_encoding"].as_str().unwrap_or("");
        let payload = match kind {
            "file" => {
                require(encoding == "base64", "pending_rollback_invalid")?;
                let s = value["payload"]
                    .as_str()
                    .ok_or("pending_rollback_invalid")?;
                STANDARD.decode(s).map_err(|_| "pending_rollback_invalid")?;
                Some(s.to_owned())
            }
            "symlink" => {
                require(encoding == "text", "pending_rollback_invalid")?;
                Some(
                    value["payload"]
                        .as_str()
                        .ok_or("pending_rollback_invalid")?
                        .into(),
                )
            }
            "missing" => None,
            _ => return Err("pending_rollback_invalid"),
        };
        let integer = |key: &str| -> Result<Option<u32>> {
            if value[key].is_null() {
                Ok(None)
            } else {
                Ok(Some(
                    u32::try_from(value[key].as_u64().ok_or("pending_rollback_invalid")?)
                        .map_err(|_| "pending_rollback_invalid")?,
                ))
            }
        };
        Ok(Self {
            kind: kind.into(),
            payload,
            encoding: encoding.into(),
            mode: integer("mode")?,
            uid: integer("uid")?,
            gid: integer("gid")?,
        })
    }
}
fn snapshot(path: &Path) -> Result<Snapshot> {
    match fs::symlink_metadata(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Snapshot {
            kind: "missing".into(),
            payload: None,
            encoding: "text".into(),
            mode: None,
            uid: None,
            gid: None,
        }),
        Err(_) => Err("unexpected_failure"),
        Ok(meta) => {
            let (kind, payload, encoding, permissions) = if meta.is_symlink() {
                (
                    "symlink",
                    io(fs::read_link(path))?
                        .to_str()
                        .ok_or("unexpected_failure")?
                        .into(),
                    "text",
                    None,
                )
            } else {
                require(meta.is_file(), "managed_path_not_file")?;
                (
                    "file",
                    STANDARD.encode(read(path)?),
                    "base64",
                    Some(meta.mode() & 0o7777),
                )
            };
            Ok(Snapshot {
                kind: kind.into(),
                payload: Some(payload),
                encoding: encoding.into(),
                mode: permissions,
                uid: Some(meta.uid()),
                gid: Some(meta.gid()),
            })
        }
    }
}
fn remove(path: &Path) -> Result<()> {
    if exists(path) {
        let m = io(fs::symlink_metadata(path))?;
        if m.is_dir() {
            io(fs::remove_dir_all(path))
        } else {
            io(fs::remove_file(path))
        }
    } else {
        Ok(())
    }
}
fn restore(path: &Path, s: &Snapshot) -> Result<()> {
    if exists(path) {
        require(
            !io(fs::symlink_metadata(path))?.is_dir(),
            "rollback_path_not_file",
        )?;
        io(fs::remove_file(path))?;
    }
    match s.kind.as_str() {
        "missing" => Ok(()),
        "symlink" => {
            io(fs::create_dir_all(path.parent().unwrap()))?;
            io(symlink(
                s.payload.as_ref().ok_or("rollback_snapshot_invalid")?,
                path,
            ))?;
            if let (Some(uid), Some(gid)) = (s.uid, s.gid) {
                owner(path, uid, gid, false)?;
            }
            Ok(())
        }
        "file" => atomic(
            path,
            &STANDARD
                .decode(s.payload.as_ref().ok_or("rollback_snapshot_invalid")?)
                .map_err(|_| "rollback_snapshot_invalid")?,
            s.mode.ok_or("rollback_snapshot_invalid")?,
            s.uid.unwrap_or(0),
            s.gid.unwrap_or(0),
        ),
        _ => Err("rollback_snapshot_invalid"),
    }
}
type Snapshots = Vec<(PathBuf, Snapshot)>;
fn restore_managed(snapshots: &Snapshots) -> Result<()> {
    for (path, s) in snapshots.iter().rev() {
        restore(path, s)?;
    }
    Ok(())
}
fn stage(source: &Path) -> Result<(Snapshots, BTreeSet<String>)> {
    let mut snapshots = Vec::new();
    let mut changed = BTreeSet::new();
    let result = (|| {
        let mut files = managed_files(source)?;
        files.sort_by_key(|(_, dest, _)| dest != Path::new(POLICY));
        for (origin, dest, permissions) in files {
            let path = dest.as_path();
            let s = snapshot(path)?;
            snapshots.push((path.into(), s.clone()));
            let bytes = read(origin)?;
            if s.kind != "file"
                || s.payload != Some(STANDARD.encode(&bytes))
                || s.mode != Some(permissions)
                || s.uid != Some(0)
                || s.gid != Some(0)
            {
                changed.insert(dest.to_string_lossy().into_owned());
                atomic(path, &bytes, permissions, 0, 0)?;
            }
        }
        Ok(())
    })();
    if let Err(e) = result {
        restore_managed(&snapshots)?;
        return Err(e);
    }
    Ok((snapshots, changed))
}
fn native_launcher(action: &str) -> String {
    format!("#!/bin/sh\nexec /usr/local/libexec/tiny-vless-host-policy {action} \"$@\"\n")
}
fn native_source(source: &Path) -> Result<bool> {
    Ok(text(source.join("host/tiny-vless-rate-limit"))? == native_launcher("rate-limit"))
}
fn managed_files(source: &Path) -> Result<Vec<(PathBuf, PathBuf, u32)>> {
    let mut files = FILES
        .iter()
        .map(|(name, dest, mode)| (source.join(name), PathBuf::from(dest), *mode))
        .collect::<Vec<_>>();
    if native_source(source)? {
        let release = source
            .ancestors()
            .nth(3)
            .ok_or("source_native_artifact_invalid")?;
        files.push((
            release.join("generated/native/tiny-vless-host-policy"),
            PathBuf::from(POLICY),
            0o755,
        ));
    }
    Ok(files)
}
fn allowed_snapshot_paths(paths: BTreeSet<&str>) -> bool {
    let mut old: BTreeSet<_> = FILES.iter().map(|(_, p, _)| *p).collect();
    if paths == old {
        return true;
    }
    old.insert(POLICY);
    paths == old
}
fn validate_source(source: &Path) -> Result<()> {
    for name in FILES
        .iter()
        .map(|(name, _, _)| *name)
        .chain(["env.example"])
    {
        require(regular(&source.join(name)), "source_bundle_incomplete")?;
    }
    let compose = text(source.join("docker-compose.yml"))?;
    for needle in [
        format!("image: {IMAGE}"),
        "container_name: tiny-vless-3xui".into(),
        "- /opt/tiny-vless/db:/etc/x-ui".into(),
        "- /etc/example.invalid/secrets/tiny-vless/cert:/root/cert".into(),
        "ipv4_address: 192.0.2.1".into(),
        "cpuset: \"0-1\"".into(),
        "cpus: \"1.50\"".into(),
        "mem_limit: 1g".into(),
        "memswap_limit: 1g".into(),
        "pids_limit: 256".into(),
        "0.0.0.0:8447:8447/udp".into(),
        "${PUBLIC_VLESS_ADDRESS:-192.0.2.1}:18448:18448/tcp".into(),
    ] {
        require(
            compose.contains(&needle),
            "source_compose_contract_mismatch",
        )?;
    }
    require(
        !compose.contains(":443:443/tcp") && !compose.contains(":443:443/udp"),
        "source_standard_vpn_port_present",
    )?;
    require(
        !compose.contains(":8444:8444/udp") && !compose.contains(":8445:8445/udp"),
        "source_retired_vpn_port_present",
    )?;
    require(
        !compose.contains("./db:/etc/x-ui") && !compose.contains("./cert:/root/cert"),
        "source_compose_uses_relative_state",
    )?;
    let unit = text(source.join("host/tiny-vless-rate-limit.service"))?;
    require(
        !unit.contains("RemainAfterExit") && unit.contains("Type=oneshot"),
        "source_rate_unit_not_recurring",
    )?;
    let rate = text(source.join("host/tiny-vless-rate-limit"))?;
    if native_source(source)? {
        require(
            text(source.join("host/tiny-vless-abuse-blocks"))? == native_launcher("abuse-blocks"),
            "source_abuse_script_contract_mismatch",
        )?;
        let artifact = managed_files(source)?.last().unwrap().0.clone();
        require(
            regular(&artifact) && fs::metadata(&artifact).is_ok_and(|m| m.mode() & 0o777 == 0o755),
            "source_native_artifact_invalid",
        )?;
        let bytes = read(&artifact)?;
        require(
            bytes.len() >= 64 && &bytes[..6] == b"\x7fELF\x02\x01" && bytes[18..20] == [0x3e, 0],
            "source_native_artifact_invalid",
        )?;
    } else {
        for needle in [
            "RATE=\"${RATE:-100mbit}\"",
            "BURST=\"${BURST:-2mb}\"",
            "LATENCY=\"${LATENCY:-50ms}\"",
            "SYS_CLASS_NET_ROOT=\"${SYS_CLASS_NET_ROOT:-/sys/class/net}\"",
            "healthy_configuration()",
            "tc -j filter show dev \"${host_veth}\" parent ffff:",
            "tc qdisc change dev \"${device}\" root tbf",
            "if healthy_configuration; then",
        ] {
            require(
                rate.contains(needle),
                "source_rate_script_contract_mismatch",
            )?;
        }
    }
    let timer = text(source.join("host/tiny-vless-rate-limit.timer"))?;
    require(
        timer.contains("OnBootSec=45s") && timer.contains("OnUnitActiveSec=2min"),
        "source_rate_timer_mismatch",
    )?;
    let mut names = BTreeSet::new();
    for line in text(source.join("env.example"))?
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        let (name, value) = line
            .split_once('=')
            .ok_or("source_env_example_contains_value")?;
        require(value.is_empty(), "source_env_example_contains_value")?;
        names.insert(name.to_owned());
    }
    require(
        names
            == [
                "XUI_INIT_WEB_BASE_PATH",
                "XUI_WEB_BASE_PATH",
                "XUI_USERNAME",
                "XUI_PASSWORD",
                "XUI_API_TOKEN",
                "LOCAL_PANEL_PORT",
                "PUBLIC_VLESS_PORT",
                "PUBLIC_VLESS_ADDRESS",
            ]
            .map(str::to_owned)
            .into(),
        "source_env_example_mismatch",
    )
}
fn load_env() -> Result<BTreeMap<String, String>> {
    require(regular(Path::new(ENV)), "canonical_environment_missing")?;
    let mut values: BTreeMap<String, String> = BTreeMap::new();
    for raw in text(ENV)?.lines() {
        let mut line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(rest) = line.strip_prefix("export ") {
            line = rest.trim_start();
        }
        let (name, value) = line
            .split_once('=')
            .ok_or("canonical_environment_invalid")?;
        let name = name.trim();
        require(
            matches(r"\A[A-Za-z_][A-Za-z0-9_]*\z", name),
            "canonical_environment_invalid",
        )?;
        let mut value = value.trim();
        if value.len() >= 2
            && (value.starts_with('"') && value.ends_with('"')
                || value.starts_with('\'') && value.ends_with('\''))
        {
            value = &value[1..value.len() - 1];
        }
        values.insert(name.into(), value.into());
    }
    require(
        [
            "XUI_INIT_WEB_BASE_PATH",
            "XUI_WEB_BASE_PATH",
            "XUI_USERNAME",
            "XUI_PASSWORD",
            "XUI_API_TOKEN",
            "LOCAL_PANEL_PORT",
            "PUBLIC_VLESS_PORT",
        ]
        .iter()
        .all(|name| values.get(*name).is_some_and(|v| !v.is_empty())),
        "canonical_environment_incomplete",
    )?;
    Ok(values)
}
fn certificate_manifest(path: &Path) -> Result<BTreeMap<PathBuf, Vec<u8>>> {
    let root = if path.is_symlink() {
        io(fs::canonicalize(path))?
    } else {
        path.into()
    };
    require(root.is_dir(), "legacy_certificate_directory_missing")?;
    fn walk(root: &Path, path: &Path, values: &mut BTreeMap<PathBuf, Vec<u8>>) -> Result<()> {
        for entry in io(fs::read_dir(path))? {
            let entry = io(entry)?;
            let p = entry.path();
            let m = io(fs::symlink_metadata(&p))?;
            require(!m.is_symlink(), "certificate_tree_contains_symlink")?;
            if m.is_dir() {
                walk(root, &p, values)?;
            } else {
                require(m.is_file(), "certificate_tree_contains_special_file")?;
                values.insert(p.strip_prefix(root).unwrap().into(), read(&p)?);
            }
        }
        Ok(())
    }
    let mut values = BTreeMap::new();
    walk(&root, &root, &mut values)?;
    require(
        !values.is_empty() && values.values().all(|v| !v.is_empty()),
        "certificate_tree_empty",
    )?;
    Ok(values)
}
fn harden_tree(path: &Path) -> Result<()> {
    owner(path, 0, 0, true)?;
    mode(path, 0o700)?;
    for entry in io(fs::read_dir(path))? {
        let p = io(entry)?.path();
        let m = io(fs::symlink_metadata(&p))?;
        if m.is_dir() {
            harden_tree(&p)?;
        } else if m.is_file() {
            owner(&p, 0, 0, true)?;
            mode(&p, 0o600)?;
        }
    }
    Ok(())
}
fn canonical_ready() -> Result<()> {
    load_env()?;
    require(
        io(fs::metadata(ENV))?.mode() & 0o7777 == 0o600,
        "canonical_environment_mode_invalid",
    )?;
    for secret in [CAPABILITY, LEGACY_ID] {
        let p = Path::new(secret);
        require(
            regular(p) && !read(p)?.is_empty(),
            "canonical_secret_missing",
        )?;
        require(
            io(fs::metadata(p))?.mode() & 0o7777 == 0o600,
            "canonical_secret_mode_invalid",
        )?;
    }
    for relative in certificate_manifest(Path::new(CERT))?.keys() {
        require(
            io(fs::metadata(Path::new(CERT).join(relative)))?.mode() & 0o7777 == 0o600,
            "canonical_certificate_mode_invalid",
        )?;
    }
    Ok(())
}
fn links_valid() -> bool {
    LINKS.iter().all(|(a, b)| {
        Path::new(a).is_symlink()
            && fs::canonicalize(a)
                .ok()
                .zip(fs::canonicalize(b).ok())
                .is_some_and(|(a, b)| a == b)
    })
}
fn copy_secret(source: &Path, dest: &Path) -> Result<bool> {
    require(source.is_file(), "legacy_secret_missing")?;
    let bytes = read(source)?;
    require(!bytes.is_empty(), "legacy_secret_empty")?;
    require(!dest.is_symlink(), "canonical_secret_is_symlink")?;
    if exists(dest) {
        require(
            dest.is_file() && read(dest)? == bytes,
            "canonical_secret_conflict",
        )?;
        owner(dest, 0, 0, true)?;
        mode(dest, 0o600)?;
        Ok(false)
    } else {
        atomic(dest, &bytes, 0o600, 0, 0)?;
        Ok(true)
    }
}
fn copy_cert(source: &Path, dest: &Path) -> Result<bool> {
    let manifest = certificate_manifest(source)?;
    require(!dest.is_symlink(), "canonical_certificate_is_symlink")?;
    if exists(dest) {
        require(
            certificate_manifest(dest)? == manifest,
            "canonical_certificate_conflict",
        )?;
        harden_tree(dest)?;
        return Ok(false);
    }
    let staging = dest
        .parent()
        .unwrap()
        .join(format!(".cert.{}", random_hex(16)?));
    io(fs::create_dir(&staging))?;
    let result = (|| {
        for (relative, bytes) in manifest {
            atomic(&staging.join(relative), &bytes, 0o600, 0, 0)?;
        }
        harden_tree(&staging)?;
        io(fs::rename(&staging, dest))?;
        Ok(true)
    })();
    if exists(&staging) {
        let _ = fs::remove_dir_all(staging);
    }
    result
}
struct Swap {
    path: PathBuf,
    backup: Option<PathBuf>,
    changed: bool,
}
impl Swap {
    fn begin(path: &Path, target: &Path) -> Result<Self> {
        io(fs::create_dir_all(path.parent().unwrap()))?;
        if path.is_symlink()
            && fs::canonicalize(path)
                .ok()
                .zip(fs::canonicalize(target).ok())
                .is_some_and(|(a, b)| a == b)
        {
            return Ok(Self {
                path: path.into(),
                backup: None,
                changed: false,
            });
        }
        let backup = if exists(path) {
            let b = path.parent().unwrap().join(format!(
                ".{}.arbuzas-pre-adopt-{}",
                path.file_name().unwrap().to_string_lossy(),
                random_hex(16)?
            ));
            io(fs::rename(path, &b))?;
            Some(b)
        } else {
            None
        };
        if let Err(e) = io(symlink(target, path)).and_then(|_| owner(path, 0, 0, false)) {
            let _ = remove(path);
            if let Some(b) = &backup {
                let _ = fs::rename(b, path);
            }
            return Err(e);
        }
        Ok(Self {
            path: path.into(),
            backup,
            changed: true,
        })
    }
    fn rollback(&self) -> Result<()> {
        if !self.changed {
            return Ok(());
        }
        remove(&self.path)?;
        if let Some(b) = &self.backup {
            io(fs::rename(b, &self.path))?;
        }
        Ok(())
    }
    fn commit(&mut self) -> Result<()> {
        if let Some(b) = &self.backup {
            remove(b)?;
        }
        self.backup = None;
        Ok(())
    }
}
fn connection(path: &Path) -> Result<Connection> {
    let c = sql(Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY,
    ))?;
    sql(c.busy_timeout(Duration::from_secs(30)))?;
    Ok(c)
}
fn backup_database() -> Result<PathBuf> {
    require(regular(Path::new(DB)), "database_missing")?;
    io(fs::create_dir_all(BACKUPS))?;
    owner(Path::new(BACKUPS), 0, 0, true)?;
    mode(Path::new(BACKUPS), 0o700)?;
    let timestamp = output(&["date", "-u", "+%Y%m%dT%H%M%S%6NZ"])?;
    let dest = Path::new(BACKUPS).join(format!("x-ui-umbrella-{}.db", timestamp.trim()));
    io(OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&dest))?;
    let result = (|| {
        let source = connection(Path::new(DB))?;
        let mut target = sql(Connection::open(&dest))?;
        sql(target.busy_timeout(Duration::from_secs(30)))?;
        {
            let backup = sql(Backup::new(&source, &mut target))?;
            sql(backup.run_to_completion(100, Duration::from_millis(250), None))?;
        }
        let integrity: String = sql(target.query_row("PRAGMA integrity_check", [], |r| r.get(0)))?;
        require(integrity == "ok", "database_backup_integrity_failed")?;
        owner(&dest, 0, 0, true)?;
        mode(&dest, 0o600)?;
        Ok(())
    })();
    if let Err(error) = result {
        let _ = fs::remove_file(&dest);
        return Err(error);
    }
    Ok(dest)
}
#[derive(Clone, Copy)]
struct UnitState {
    enabled: bool,
    active: bool,
}
type Units = BTreeMap<String, UnitState>;
fn capture_units() -> Units {
    UNITS
        .iter()
        .map(|unit| {
            (
                unit.to_string(),
                UnitState {
                    enabled: succeeds(&["systemctl", "is-enabled", "--quiet", unit]),
                    active: succeeds(&["systemctl", "is-active", "--quiet", unit]),
                },
            )
        })
        .collect()
}
fn restore_units(units: &Units) -> Result<()> {
    run(&["systemctl", "daemon-reload"])?;
    for (unit, state) in units {
        if state.enabled {
            run(&["systemctl", "enable", unit])?;
        } else {
            command(&["systemctl", "disable", unit], false, false, 120)?;
        }
        command(
            &[
                "systemctl",
                if state.active { "restart" } else { "stop" },
                unit,
            ],
            false,
            false,
            if state.active { 180 } else { 120 },
        )?;
    }
    Ok(())
}
fn activate_policies() -> Result<()> {
    for args in [
        vec!["systemctl", "daemon-reload"],
        vec!["systemctl", "enable", UNITS[0]],
        vec!["systemctl", "enable", UNITS[2]],
        vec!["systemctl", "restart", UNITS[0]],
        vec!["systemctl", "restart", UNITS[2]],
    ] {
        run(&args)?;
    }
    command(&["systemctl", "restart", UNITS[1]], false, true, 180)?;
    Ok(())
}
fn refresh_nginx(changed: bool) -> Result<()> {
    run(&["systemctl", "daemon-reload"])?;
    if changed {
        run(&["nginx", "-t"])?;
        run(&["systemctl", "restart", "nginx.service"])?;
    }
    require(
        succeeds(&["systemctl", "is-active", "--quiet", "nginx.service"]),
        "nginx_inactive",
    )
}
fn restore_nginx() -> Result<()> {
    run(&["systemctl", "daemon-reload"])?;
    run(&["nginx", "-t"])?;
    run(&["systemctl", "restart", "nginx.service"])
}
fn inspect() -> Result<Value> {
    let value: Value = serde_json::from_str(&output(&["docker", "inspect", CONTAINER])?)
        .map_err(|_| "container_inspect_invalid")?;
    require(
        value
            .as_array()
            .is_some_and(|a| a.len() == 1 && a[0].is_object()),
        "container_inspect_invalid",
    )?;
    Ok(value[0].clone())
}
fn compose(arguments: &[&str], override_file: Option<&Path>) -> Result<()> {
    let mut argv = vec![
        "docker",
        "compose",
        "--project-name",
        "tiny-vless",
        "--env-file",
        ENV,
        "-f",
        COMPOSE,
    ];
    if let Some(path) = override_file {
        argv.extend(["-f", path.to_str().ok_or("unexpected_failure")?]);
    }
    argv.extend(arguments);
    command(&argv, false, true, 300)?;
    Ok(())
}
fn recreate(override_file: Option<&Path>) -> Result<()> {
    let mut args = vec![
        "up",
        "-d",
        "--no-build",
        "--pull",
        "never",
        "--force-recreate",
        "--no-deps",
    ];
    args.push("3xui");
    compose(&args, override_file)
}
fn wait_running(image: Option<&str>) -> Result<()> {
    for _ in 0..60 {
        if inspect()
            .is_ok_and(|v| v["State"]["Running"] == true && image.is_none_or(|id| v["Image"] == id))
        {
            return Ok(());
        }
        thread::sleep(Duration::from_secs(1));
    }
    Err("container_not_running")
}
fn valid_image(id: &str) -> bool {
    matches(r"\Asha256:[0-9a-f]{64}\z", id)
}
fn valid_reference(reference: &str) -> bool {
    !reference.is_empty() && reference.len() <= 512 && !reference.contains(['\r', '\n', '\0'])
}
fn rollback_container(image: &str, reference: &str) -> Result<()> {
    require(valid_image(image), "rollback_image_invalid")?;
    require(
        valid_reference(reference),
        "rollback_image_reference_invalid",
    )?;
    let (override_file, mut file) = temporary(Path::new("/run"), "tiny-vless-rollback-")?;
    io(file.write_all(
        format!(
            "services:\n  3xui:\n    image: {}\n",
            serde_json::to_string(reference).unwrap()
        )
        .as_bytes(),
    ))?;
    io(file.sync_all())?;
    recreate(Some(&override_file.0))?;
    wait_running(Some(image))
}
fn write_pending(
    image: &str,
    reference: &str,
    snapshots: &Snapshots,
    units: &Units,
    backup: &Path,
) -> Result<()> {
    require(!exists(Path::new(PENDING)), "pending_rollback_exists")?;
    require(valid_image(image), "rollback_image_invalid")?;
    require(
        valid_reference(reference),
        "rollback_image_reference_invalid",
    )?;
    require(
        allowed_snapshot_paths(snapshots.iter().map(|(p, _)| p.to_str().unwrap()).collect()),
        "pending_rollback_snapshot_incomplete",
    )?;
    require(
        units.keys().map(String::as_str).collect::<BTreeSet<_>>() == UNITS.into(),
        "pending_rollback_unit_state_incomplete",
    )?;
    let files: BTreeMap<_, _> = snapshots
        .iter()
        .map(|(p, s)| (p.to_str().unwrap(), s.json()))
        .collect();
    let states: BTreeMap<_, _> = units
        .iter()
        .map(|(unit, s)| (unit, json!({"enabled":s.enabled,"active":s.active})))
        .collect();
    let payload = json!({"version":1,"database_backup":backup,"previous_image_id":image,"previous_image_reference":reference,"files":files,"units":states});
    let parent = Path::new(PENDING).parent().unwrap();
    io(fs::create_dir_all(parent))?;
    owner(parent, 0, 0, true)?;
    mode(parent, 0o700)?;
    atomic(
        Path::new(PENDING),
        format!("{payload}\n").as_bytes(),
        0o600,
        0,
        0,
    )
}
struct Pending {
    image: String,
    reference: String,
    snapshots: Snapshots,
    units: Units,
    backup: PathBuf,
}
fn load_pending() -> Result<Pending> {
    let path = Path::new(PENDING);
    require(regular(path), "pending_rollback_missing")?;
    require(
        io(fs::metadata(path))?.mode() & 0o7777 == 0o600,
        "pending_rollback_mode_invalid",
    )?;
    let v: Value = serde_json::from_slice(&read(path)?).map_err(|_| "pending_rollback_invalid")?;
    require(
        v.is_object() && v["version"] == 1,
        "pending_rollback_invalid",
    )?;
    let backup = PathBuf::from(v["database_backup"].as_str().unwrap_or(""));
    require(
        backup.parent() == Some(Path::new(BACKUPS))
            && regular(&backup)
            && fs::metadata(&backup).is_ok_and(|m| m.uid() == 0 && m.mode() & 0o7777 == 0o600),
        "pending_rollback_database_invalid",
    )?;
    let image = v["previous_image_id"]
        .as_str()
        .filter(|s| valid_image(s))
        .ok_or("pending_rollback_invalid")?
        .to_owned();
    let reference = v["previous_image_reference"]
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or("pending_rollback_invalid")?
        .to_owned();
    let files = v["files"].as_object().ok_or("pending_rollback_invalid")?;
    require(
        allowed_snapshot_paths(files.keys().map(String::as_str).collect()),
        "pending_rollback_invalid",
    )?;
    let snapshots = files
        .iter()
        .map(|(p, v)| Ok((PathBuf::from(p), Snapshot::parse(v)?)))
        .collect::<Result<_>>()?;
    let raw_units = v["units"].as_object().ok_or("pending_rollback_invalid")?;
    require(
        raw_units
            .keys()
            .map(String::as_str)
            .collect::<BTreeSet<_>>()
            == UNITS.into(),
        "pending_rollback_invalid",
    )?;
    let units = raw_units
        .iter()
        .map(|(name, v)| {
            Ok((
                name.clone(),
                UnitState {
                    enabled: v["enabled"].as_bool().ok_or("pending_rollback_invalid")?,
                    active: v["active"].as_bool().ok_or("pending_rollback_invalid")?,
                },
            ))
        })
        .collect::<Result<_>>()?;
    Ok(Pending {
        image,
        reference,
        snapshots,
        units,
        backup,
    })
}
fn clear_pending() -> Result<()> {
    require(!Path::new(PENDING).is_symlink(), "pending_rollback_invalid")?;
    if exists(Path::new(PENDING)) {
        io(fs::remove_file(PENDING))?;
    }
    Ok(())
}
fn rollback() -> Result<()> {
    let pending = load_pending()?;
    run(&["docker", "stop", "--time", "30", CONTAINER])?;
    for suffix in ["-wal", "-shm"] {
        let p = PathBuf::from(format!("{DB}{suffix}"));
        if exists(&p) {
            io(fs::remove_file(p))?;
        }
    }
    atomic(Path::new(DB), &read(&pending.backup)?, 0o600, 0, 0)?;
    restore_managed(&pending.snapshots)?;
    restore_nginx()?;
    rollback_container(&pending.image, &pending.reference)?;
    let timer = pending.units[UNITS[2]];
    if timer.enabled || timer.active {
        command(&[RATE], false, true, 180)?;
    }
    restore_units(&pending.units)?;
    clear_pending()
}
fn validate_database() -> Result<BTreeMap<String, i64>> {
    require(regular(Path::new(DB)), "database_missing")?;
    let c = connection(Path::new(DB))?;
    require(
        sql(c.query_row::<String, _, _>("PRAGMA integrity_check", [], |r| r.get(0)))? == "ok",
        "database_integrity_failed",
    )?;
    let mut query = sql(c.prepare("SELECT protocol, port, remark FROM inbounds WHERE enable = 1"))?;
    let rows = sql(query.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, i64>(1)?,
            r.get::<_, SqlValue>(2)?,
        ))
    }))?
    .collect::<rusqlite::Result<Vec<_>>>()
    .map_err(|_| "unexpected_failure")?;
    require(rows.len() == 5, "enabled_inbound_count_mismatch")?;
    let remarks: BTreeSet<_> = rows.iter().map(|(_, _, r)| format!("{r:?}")).collect();
    require(remarks.len() == 5, "inbound_names_not_unique")?;
    let mut protocols = BTreeMap::new();
    let mut endpoints = Vec::new();
    for (p, port, _) in rows {
        let p = p.to_lowercase();
        *protocols.entry(p.clone()).or_insert(0i64) += 1;
        endpoints.push((p, port));
    }
    require(
        protocols
            == BTreeMap::from([
                ("hysteria".into(), 1),
                ("vless".into(), 3),
                ("wireguard".into(), 1),
            ]),
        "protocol_class_count_mismatch",
    )?;
    endpoints.sort();
    require(
        endpoints == ENDPOINTS.map(|(p, port)| (p.into(), port)),
        "profile_endpoint_mismatch",
    )?;
    let (clients,identities):(i64,i64)=sql(c.query_row("SELECT COUNT(*), COUNT(DISTINCT sub_id) FROM clients WHERE enable = 1 AND sub_id IS NOT NULL AND sub_id != ''",[],|r|Ok((r.get(0)?,r.get(1)?))))?;
    let all: i64 = sql(
        c.query_row("SELECT COUNT(*) FROM clients WHERE enable = 1", [], |r| {
            r.get(0)
        }),
    )?;
    require(clients == 5, "enabled_client_count_mismatch")?;
    require(all == clients, "enabled_client_without_subscription")?;
    require(identities == 1, "subscription_identity_count_mismatch")?;
    let attachments:(i64,i64,i64)=sql(c.query_row("SELECT COUNT(*), COUNT(DISTINCT ci.client_id), COUNT(DISTINCT ci.inbound_id) FROM client_inbounds AS ci JOIN clients AS c ON c.id = ci.client_id JOIN inbounds AS i ON i.id = ci.inbound_id WHERE c.enable = 1 AND i.enable = 1",[],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))))?;
    require(
        attachments == (5, 5, 5),
        "enabled_client_attachment_mismatch",
    )?;
    Ok(BTreeMap::from([
        ("enabled_inbounds".into(), 5),
        ("enabled_clients".into(), 5),
        ("subscription_identities".into(), 1),
        ("protocol_hysteria".into(), 1),
        ("protocol_vless".into(), 3),
        ("protocol_wireguard".into(), 1),
    ]))
}
fn semantic_fingerprint(baseline: &Path) -> Result<String> {
    require(regular(Path::new(DB)), "database_missing")?;
    let c = connection(Path::new(DB))?;
    let schema = connection(baseline)?;
    let mut tables = Vec::new();
    for table in ["inbounds", "clients"] {
        let mut query = sql(schema.prepare(&format!("PRAGMA table_info({table})")))?;
        let columns = sql(query.query_map([], |r| r.get::<_, String>(1)))?
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(|_| "unexpected_failure")?
            .into_iter()
            .filter(|column| {
                !matches!(
                    column.to_lowercase().as_str(),
                    "up" | "down" | "last_traffic_reset_time" | "last_online"
                ) && matches(r"\A[A-Za-z_][A-Za-z0-9_]*\z", column)
            })
            .collect::<Vec<_>>();
        require(
            !columns.is_empty() && columns.iter().any(|c| c == "id"),
            "database_semantic_schema_invalid",
        )?;
        let mut query = sql(c.prepare(&format!(
            "SELECT {} FROM \"{table}\" ORDER BY \"id\"",
            columns
                .iter()
                .map(|c| format!("\"{c}\""))
                .collect::<Vec<_>>()
                .join(", ")
        )))?;
        let rows = sql(query.query_map([], |r| {
            (0..columns.len())
                .map(|i| r.get::<_, SqlValue>(i))
                .collect::<rusqlite::Result<Vec<_>>>()
        }))?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|_| "unexpected_failure")?;
        // Fingerprints never leave the transaction; compare all original typed values.
        tables.push(format!("{table:?}{columns:?}{rows:?}"));
    }
    Ok(hash(tables.join("\n").as_bytes()))
}
fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64() != Some(0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}
fn preserve_floor() -> Result<()> {
    let version = output(&[
        "docker",
        "exec",
        CONTAINER,
        "/app/bin/xray-linux-amd64",
        "version",
    ])?;
    if !version.starts_with("Xray 26.7.11 ") {
        return Ok(());
    }
    run(&["docker", "stop", "--time", "30", CONTAINER])?;
    let mut c = sql(Connection::open(DB))?;
    sql(c.busy_timeout(Duration::from_secs(30)))?;
    let transaction = sql(c.transaction())?;
    let rows = {
        let mut q = sql(transaction
            .prepare("SELECT id, stream_settings FROM inbounds WHERE protocol = 'vless'"))?;
        sql(q.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))))?
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(|_| "unexpected_failure")?
    };
    for (id, value) in rows {
        let mut stream: Value = serde_json::from_str(&value).map_err(|_| "unexpected_failure")?;
        if let Some(reality) = stream
            .get_mut("realitySettings")
            .and_then(Value::as_object_mut)
            && !reality.get("minClientVer").is_some_and(truthy)
        {
            reality.insert("minClientVer".into(), json!("26.3.27"));
            sql(transaction.execute(
                "UPDATE inbounds SET stream_settings = ? WHERE id = ?",
                (&stream.to_string(), id),
            ))?;
        }
    }
    sql(transaction.commit())
}
fn environment_map(inspect: &Value) -> BTreeMap<String, String> {
    inspect["Config"]["Env"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| {
            v.as_str()?
                .split_once('=')
                .map(|(n, v)| (n.into(), v.into()))
        })
        .collect()
}
fn validate_container() -> Result<()> {
    let env = load_env()?;
    require(
        env["LOCAL_PANEL_PORT"] == "12053" && env["PUBLIC_VLESS_PORT"] == "8443",
        "canonical_port_value_mismatch",
    )?;
    let address = env
        .get("PUBLIC_VLESS_ADDRESS")
        .map(String::as_str)
        .unwrap_or("192.0.2.1");
    require(
        matches(r"\A(?:[0-9]{1,3}\.){3}[0-9]{1,3}\z", address),
        "canonical_public_address_invalid",
    )?;
    let v = inspect()?;
    for key in ["State", "Config", "HostConfig", "NetworkSettings"] {
        require(v[key].is_object(), "container_inspect_incomplete")?;
    }
    require(v["State"]["Running"] == true, "container_not_running")?;
    require(
        v["Config"]["Labels"]["com.docker.compose.project"] == "tiny-vless",
        "container_project_mismatch",
    )?;
    require(
        v["Config"]["Labels"]["com.docker.compose.service"] == "3xui",
        "container_service_mismatch",
    )?;
    require(v["Config"]["Image"] == IMAGE, "container_image_mismatch")?;
    let host = &v["HostConfig"];
    require(
        host["NanoCpus"] == 1_500_000_000i64,
        "container_cpu_limit_mismatch",
    )?;
    require(
        host["Memory"] == 1_073_741_824i64 && host["MemorySwap"] == 1_073_741_824i64,
        "container_memory_limit_mismatch",
    )?;
    require(
        host["PidsLimit"] == 256 && host["CpusetCpus"] == "0-1",
        "container_process_limit_mismatch",
    )?;
    let caps = host["CapAdd"].as_array();
    require(
        caps.is_some_and(|a| a.contains(&json!("NET_ADMIN")) && a.contains(&json!("NET_RAW"))),
        "container_capability_mismatch",
    )?;
    require(
        host["SecurityOpt"]
            .as_array()
            .is_some_and(|a| a.contains(&json!("no-new-privileges:true"))),
        "container_security_option_mismatch",
    )?;
    require(
        v["NetworkSettings"]["Networks"]
            .as_object()
            .is_some_and(|n| n.len() == 1),
        "container_network_mismatch",
    )?;
    require(
        v["NetworkSettings"]["Networks"]
            .as_object()
            .unwrap()
            .values()
            .next()
            .unwrap()["IPAddress"]
            == "192.0.2.1",
        "container_fixed_ip_mismatch",
    )?;
    for (destination, source, label) in [
        (
            "/etc/x-ui",
            "/opt/tiny-vless/db",
            "container_database_mount_mismatch",
        ),
        ("/root/cert", CERT, "container_certificate_mount_mismatch"),
    ] {
        let item = v["Mounts"]
            .as_array()
            .and_then(|a| a.iter().find(|m| m["Destination"] == destination))
            .ok_or(label)?;
        require(
            item["RW"] == true
                && item["Source"]
                    .as_str()
                    .and_then(|s| fs::canonicalize(s).ok())
                    .zip(fs::canonicalize(source).ok())
                    .is_some_and(|(a, b)| a == b),
            label,
        )?;
    }
    let expected = BTreeMap::from([
        ("2053/tcp", ("127.0.0.1", "12053")),
        ("2096/tcp", ("127.0.0.1", "12096")),
        ("8443/tcp", ("0.0.0.0", "8443")),
        ("8446/tcp", ("0.0.0.0", "8446")),
        ("18448/tcp", (address, "18448")),
        ("8447/udp", ("0.0.0.0", "8447")),
        ("51820/udp", ("0.0.0.0", "51820")),
    ]);
    let bindings = host["PortBindings"]
        .as_object()
        .ok_or("container_port_binding_mismatch")?;
    require(
        bindings.keys().map(String::as_str).collect::<BTreeSet<_>>()
            == expected.keys().copied().collect(),
        "container_port_binding_mismatch",
    )?;
    for (port, (address, value)) in expected {
        let a = bindings[port]
            .as_array()
            .ok_or("container_port_binding_mismatch")?;
        let mut normalized = a
            .iter()
            .filter(|v| v.is_object())
            .map(|v| {
                (
                    v["HostIp"]
                        .as_str()
                        .filter(|s| !s.is_empty())
                        .unwrap_or("0.0.0.0"),
                    v["HostPort"].as_str().unwrap_or(""),
                )
            })
            .collect::<Vec<_>>();
        normalized.sort();
        require(
            normalized == [(address, value)],
            "container_port_binding_mismatch",
        )?;
    }
    let live = environment_map(&v);
    for name in [
        "XUI_INIT_WEB_BASE_PATH",
        "XUI_WEB_BASE_PATH",
        "XUI_USERNAME",
        "XUI_PASSWORD",
        "XUI_API_TOKEN",
    ] {
        require(
            live.get(name) == env.get(name),
            "container_environment_mismatch",
        )?;
    }
    Ok(())
}
fn validate_managed(source: &Path) -> Result<BTreeMap<String, String>> {
    let mut hashes = BTreeMap::new();
    for (index, (origin, dest, permissions)) in managed_files(source)?.iter().enumerate() {
        let path = dest.as_path();
        require(regular(path), "managed_file_missing")?;
        let bytes = read(origin)?;
        require(read(path)? == bytes, "managed_file_drift")?;
        let m = io(fs::metadata(path))?;
        require(
            m.mode() & 0o7777 == *permissions && m.uid() == 0 && m.gid() == 0,
            "managed_file_mode_mismatch",
        )?;
        hashes.insert(format!("managed_{}_sha256", index + 1), hash(&bytes));
    }
    Ok(hashes)
}
fn listeners(port: u16) -> Result<()> {
    let env = load_env()?;
    let address = env
        .get("PUBLIC_VLESS_ADDRESS")
        .map(String::as_str)
        .unwrap_or("192.0.2.1");
    let tcp = output(&["ss", "-H", "-lnt"])?;
    for value in [
        "127.0.0.1:12053".into(),
        "127.0.0.1:12096".into(),
        "0.0.0.0:8443".into(),
        "0.0.0.0:8446".into(),
        format!("{address}:18448"),
        format!("{address}:{port}"),
    ] {
        require(tcp.contains(&value), "tcp_listener_mismatch")?;
    }
    let udp = output(&["ss", "-H", "-lun"])?;
    let mut observed = BTreeSet::new();
    for line in udp.lines() {
        let cols = line.split_whitespace().collect::<Vec<_>>();
        if cols.len() < 5 {
            continue;
        }
        if let Some((_, p)) = cols[cols.len() - 2].rsplit_once(':')
            && let Ok(p) = p.parse::<u16>()
        {
            observed.insert(p);
        }
    }
    require(
        observed.contains(&8447) && observed.contains(&51820),
        "udp_listener_mismatch",
    )?;
    require(
        !observed.contains(&8444) && !observed.contains(&8445),
        "retired_vpn_listener_present",
    )?;
    require(
        !observed.contains(&443),
        "standard_hysteria_listener_present",
    )
}
fn subscription_route() -> Result<(String, String)> {
    let c = connection(Path::new(DB))?;
    let mut q = sql(c.prepare("SELECT key, value FROM settings"))?;
    let settings = sql(q.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))))?
        .collect::<rusqlite::Result<BTreeMap<_, _>>>()
        .map_err(|_| "unexpected_failure")?;
    let route = format!(
        "/{}/",
        settings
            .get("subPath")
            .map(String::as_str)
            .unwrap_or("")
            .trim_matches('/')
    );
    require(
        route != "//" && matches(r"\A/[0-9A-Za-z._~/-]+/\z", &route),
        "subscription_route_invalid",
    )?;
    let id = text(LEGACY_ID)?.trim().to_owned();
    require(
        matches(
            r"\A(?:[0-9a-z]{16}|[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12})\z",
            &id,
        ),
        "subscription_identity_invalid",
    )?;
    Ok((route, id))
}
fn curl_string(value: &str) -> String {
    format!(
        "\"{}\"",
        value
            .replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('\r', "\\r")
            .replace('\n', "\\n")
    )
}
fn http_probe(
    address: &str,
    port: u16,
    path: &str,
    method: &str,
) -> Result<(u16, BTreeMap<String, String>, Vec<u8>)> {
    let config = format!(
        "url = {}\nrequest = {}\nheader = {}\nheader = {}\nheader = {}\nheader = {}\nuser-agent = {}\n",
        curl_string(&format!("http://{address}:{port}{path}")),
        curl_string(method),
        curl_string(&format!("Host: {address}")),
        curl_string("Accept: text/plain, application/octet-stream"),
        curl_string("Accept-Encoding;"),
        curl_string("Connection: close"),
        curl_string("arbuzas-tiny-vless-validation/1")
    );
    let mut cmd = Command::new("curl");
    cmd.args([
        "--disable",
        "--silent",
        "--config",
        "-",
        "--max-time",
        "10",
        "--connect-timeout",
        "10",
        "--noproxy",
        "*",
        "--proto",
        "=http",
        "--path-as-is",
        "--http1.1",
        "--include",
        "--write-out",
        "\n%{http_code}",
    ])
    .stdin(Stdio::piped())
    .stdout(Stdio::piped())
    .stderr(Stdio::null());
    #[cfg(target_os = "linux")]
    unsafe {
        let parent = libc::getpid();
        cmd.pre_exec(move || {
            if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM) != 0 {
                return Err(std::io::Error::last_os_error());
            }
            if libc::getppid() != parent {
                libc::_exit(143);
            }
            Ok(())
        });
    }
    let mut child = cmd.spawn().map_err(|_| "subscription_http_probe_failed")?;
    if child
        .stdin
        .take()
        .unwrap()
        .write_all(config.as_bytes())
        .is_err()
    {
        let _ = child.kill();
        let _ = child.wait();
        return Err("subscription_http_probe_failed");
    }
    let response = child
        .wait_with_output()
        .map_err(|_| "subscription_http_probe_failed")?;
    require(response.status.success(), "subscription_http_probe_failed")?;
    let split = response
        .stdout
        .iter()
        .rposition(|b| *b == b'\n')
        .ok_or("subscription_http_probe_failed")?;
    let status = std::str::from_utf8(&response.stdout[split + 1..])
        .ok()
        .and_then(|s| s.parse::<u16>().ok())
        .ok_or("subscription_http_probe_failed")?;
    let mut values = BTreeMap::new();
    let mut payload = &response.stdout[..split];
    loop {
        let end = payload
            .windows(4)
            .position(|v| v == b"\r\n\r\n")
            .ok_or("subscription_http_probe_failed")?;
        let headers: String = payload[..end].iter().map(|b| char::from(*b)).collect();
        payload = &payload[end + 4..];
        if headers
            .lines()
            .next()
            .is_some_and(|line| line.starts_with("HTTP/1.1 100 "))
        {
            continue;
        }
        for line in headers.lines().skip(1) {
            if let Some((key, value)) = line.split_once(':') {
                values.insert(key.to_lowercase(), value.trim().into());
            }
        }
        break;
    }
    Ok((status, values, payload.to_vec()))
}
fn validate_response(address: &str, port: u16) -> Result<()> {
    let (route, id) = subscription_route()?;
    let cap = text(CAPABILITY)?.trim().to_owned();
    require(
        matches(r"\A[0-9a-f]{64}\z", &cap),
        "capability_shape_invalid",
    )?;
    let upstream = http_probe("127.0.0.1", 12096, &format!("{route}{id}"), "GET")?;
    let legacy = http_probe(address, port, &format!("/{cap}.dat"), "GET")?;
    let canonical = format!("/{cap}/raw/{id}");
    let public = http_probe(address, port, &canonical, "GET")?;
    let wrong = http_probe(address, port, &format!("/{}.dat", random_hex(32)?), "GET")?;
    let query = http_probe(address, port, &format!("{canonical}?view=html"), "GET")?;
    let post = http_probe(address, port, &canonical, "POST")?;
    require(
        upstream.0 == 200 && !upstream.2.is_empty(),
        "subscription_upstream_invalid",
    )?;
    require(
        legacy.0 == 200 && public.0 == 200,
        "subscription_public_status_invalid",
    )?;
    require(
        legacy.2 == upstream.2 && public.2 == upstream.2,
        "subscription_public_body_mismatch",
    )?;
    require(
        wrong.0 == 404 && query.0 == 404 && post.0 == 404,
        "subscription_concealment_invalid",
    )?;
    let h = public.1;
    require(
        h.get("cache-control")
            .is_some_and(|v| v.to_lowercase().contains("no-store"))
            && h.get("referrer-policy")
                .is_some_and(|v| v.to_lowercase() == "no-referrer")
            && h.get("x-robots-tag")
                .is_some_and(|v| v.to_lowercase().contains("noindex"))
            && !h.contains_key("set-cookie")
            && !h.contains_key("profile-web-page-url"),
        "subscription_headers_invalid",
    )
}
fn validate_nginx(requested: u16) -> Result<u16> {
    let env = load_env()?;
    let address = env
        .get("PUBLIC_VLESS_ADDRESS")
        .map(String::as_str)
        .unwrap_or("192.0.2.1");
    require(regular(Path::new(NGINX_SITE)), "nginx_site_missing")?;
    let rendered = text(NGINX_SITE)?;
    let regex = Regex::new(&format!(
        r"(?m)^\s*listen\s+{}:(\d+)\s+default_server;",
        regex::escape(address)
    ))
    .unwrap();
    let port = regex
        .captures(&rendered)
        .and_then(|c| c[1].parse::<u16>().ok())
        .filter(|p| *p > 0)
        .ok_or("nginx_listener_not_detected")?;
    require(port == requested, "nginx_listener_port_mismatch")?;
    let cap = text(CAPABILITY)?.trim().to_owned();
    let id = text(LEGACY_ID)?.trim().to_owned();
    require(!cap.is_empty() && !id.is_empty(), "canonical_secret_empty")?;
    require(
        rendered.contains(&cap) && rendered.contains(&id) && !rendered.contains("__"),
        "nginx_rendered_config_mismatch",
    )?;
    require(
        io(fs::metadata(NGINX_SITE))?.mode() & 0o7777 == 0o600,
        "nginx_site_mode_mismatch",
    )?;
    require(
        Path::new(NGINX_ENABLED).is_symlink()
            && fs::canonicalize(NGINX_ENABLED)
                .ok()
                .zip(fs::canonicalize(NGINX_SITE).ok())
                .is_some_and(|(a, b)| a == b),
        "nginx_site_not_enabled",
    )?;
    require(succeeds(&["nginx", "-t"]), "nginx_config_invalid")?;
    require(
        succeeds(&["systemctl", "is-active", "--quiet", "nginx.service"]),
        "nginx_inactive",
    )?;
    let properties = output(&[
        "systemctl",
        "show",
        "nginx.service",
        "--property=CPUQuotaPerSecUSec",
        "--property=MemoryHigh",
        "--property=MemoryMax",
        "--property=TasksMax",
    ])?;
    let values: BTreeMap<_, _> = properties
        .lines()
        .filter_map(|line| line.split_once('='))
        .collect();
    require(
        values
            .get("CPUQuotaPerSecUSec")
            .is_some_and(|v| ["100ms", "100000us"].contains(v)),
        "nginx_cpu_limit_mismatch",
    )?;
    require(
        values
            .get("MemoryHigh")
            .is_some_and(|v| ["33554432", "32M"].contains(v))
            && values
                .get("MemoryMax")
                .is_some_and(|v| ["67108864", "64M"].contains(v)),
        "nginx_memory_limit_mismatch",
    )?;
    require(
        values.get("TasksMax") == Some(&"32"),
        "nginx_task_limit_mismatch",
    )?;
    validate_response(address, port)?;
    Ok(port)
}
fn validate_firewall() -> Result<()> {
    require(
        succeeds(&[
            "iptables",
            "-w",
            "-C",
            "DOCKER-USER",
            "-j",
            "TINYVLESS-FILTER",
        ]),
        "firewall_jump_missing",
    )?;
    require(
        output(&["iptables", "-w", "-S", "DOCKER-USER"])?
            .lines()
            .filter(|l| *l == "-A DOCKER-USER -j TINYVLESS-FILTER")
            .count()
            == 1,
        "firewall_jump_count_mismatch",
    )?;
    require(
        succeeds(&[
            "iptables",
            "-w",
            "-C",
            "TINYVLESS-FILTER",
            "-s",
            "192.0.2.1/32",
            "-p",
            "tcp",
            "-m",
            "multiport",
            "--dports",
            "25,465,587",
            "-j",
            "REJECT",
            "--reject-with",
            "tcp-reset",
        ]),
        "firewall_mail_block_missing",
    )?;
    for destination in RESERVED {
        require(
            succeeds(&[
                "iptables",
                "-w",
                "-C",
                "TINYVLESS-FILTER",
                "-s",
                "192.0.2.1/32",
                "-d",
                destination,
                "-j",
                "REJECT",
            ]),
            "firewall_reserved_block_missing",
        )?;
    }
    require(
        output(&["iptables", "-w", "-S", "TINYVLESS-FILTER"])?
            .lines()
            .rfind(|l| !l.trim().is_empty())
            == Some("-A TINYVLESS-FILTER -j RETURN"),
        "firewall_return_missing",
    )
}
fn resolve_veth() -> Result<String> {
    require(
        inspect()?["State"]["Pid"].as_i64().is_some_and(|p| p > 0),
        "container_pid_invalid",
    )?;
    let iflink = output(&[
        "docker",
        "exec",
        CONTAINER,
        "sh",
        "-c",
        "cat /sys/class/net/eth0/iflink",
    ])?;
    let iflink = iflink.trim();
    require(matches(r"\A[0-9]+\z", iflink), "container_iflink_invalid")?;
    let found = io(fs::read_dir("/sys/class/net"))?
        .filter_map(|entry| entry.ok())
        .filter(|entry| {
            fs::read_to_string(entry.path().join("ifindex")).is_ok_and(|s| s.trim() == iflink)
        })
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect::<Vec<_>>();
    require(found.len() == 1, "container_veth_not_found")?;
    let interface = found[0].clone();
    require(
        !["", "eth0", "tailscale0", "lo", "ifb-tinyvless"].contains(&interface.as_str())
            && matches(r"\A[A-Za-z0-9_.-]+\z", &interface),
        "container_veth_unsafe",
    )?;
    Ok(interface)
}
fn tbf_expected(output: &str) -> bool {
    output.to_lowercase().lines().any(|line| {
        let line = line.split_whitespace().collect::<Vec<_>>().join(" ");
        line.contains("qdisc tbf")
            && format!(" {line} ").contains(" root ")
            && line.contains("rate 100mbit")
            && line.contains("burst 2mb")
            && line.contains("lat 50ms")
    })
}
fn filter_expected(output: &str) -> bool {
    let Ok(v) = serde_json::from_str::<Value>(output) else {
        return false;
    };
    let Some(a) = v.as_array().filter(|a| a.len() == 2) else {
        return false;
    };
    let mut detailed = Vec::new();
    for item in a {
        if !item.is_object()
            || item["protocol"] != "all"
            || item["pref"] != 1
            || item["kind"] != "matchall"
            || item["chain"] != 0
        {
            return false;
        }
        if item["options"].is_object() {
            detailed.push(item);
        }
    }
    if detailed.len() != 1 {
        return false;
    }
    let Some(actions) = detailed[0]["options"]["actions"]
        .as_array()
        .filter(|a| a.len() == 1)
    else {
        return false;
    };
    let a = &actions[0];
    a.is_object()
        && a["order"] == 1
        && a["kind"] == "mirred"
        && a["mirred_action"] == "redirect"
        && a["direction"] == "egress"
        && a["to_dev"] == "ifb-tinyvless"
        && a["control_action"]["type"] == "stolen"
}
fn validate_rate() -> Result<()> {
    let interface = resolve_veth()?;
    let qdisc = output(&["tc", "qdisc", "show", "dev", &interface])?;
    require(
        tbf_expected(&qdisc) && qdisc.to_lowercase().contains("qdisc ingress ffff:"),
        "rate_limit_host_qdisc_mismatch",
    )?;
    require(
        filter_expected(&output(&[
            "tc", "-j", "filter", "show", "dev", &interface, "parent", "ffff:",
        ])?),
        "rate_limit_redirect_missing",
    )?;
    require(
        tbf_expected(&output(&["tc", "qdisc", "show", "dev", "ifb-tinyvless"])?),
        "rate_limit_ifb_qdisc_mismatch",
    )?;
    require(
        succeeds(&["ip", "link", "show", "dev", "ifb-tinyvless"]),
        "rate_limit_ifb_missing",
    )?;
    require(
        succeeds(&["systemctl", "is-enabled", "--quiet", UNITS[2]])
            && succeeds(&["systemctl", "is-active", "--quiet", UNITS[2]]),
        "rate_limit_timer_inactive",
    )?;
    let timers = output(&[
        "systemctl",
        "list-timers",
        "--all",
        "--no-legend",
        "--no-pager",
        UNITS[2],
    ])?;
    let timers = timers.trim();
    require(
        !timers.is_empty() && !timers.starts_with("- -") && !matches(r"(?i)\bn/a\s+n/a\b", timers),
        "rate_limit_timer_unscheduled",
    )
}
fn flatten<'a>(v: &'a Value, path: String, out: &mut Vec<(String, &'a Value)>) {
    match v {
        Value::Object(o) => {
            for (k, v) in o {
                flatten(v, format!("{path}/{k}"), out);
            }
        }
        Value::Array(a) => {
            for (i, v) in a.iter().enumerate() {
                flatten(v, format!("{path}/{i}"), out);
            }
        }
        _ => out.push((path, v)),
    }
}
fn validate_tailscale() -> Result<()> {
    let v: Value = serde_json::from_str(&output(&["tailscale", "serve", "status", "--json"])?)
        .map_err(|_| "tailscale_status_invalid")?;
    let mut rows = Vec::new();
    flatten(&v, String::new(), &mut rows);
    let target = |exposed: u16, target: u16| {
        rows.iter().any(|(path, value)| {
            path.contains(&format!(":{exposed}"))
                && value
                    .as_str()
                    .is_some_and(|v| v.contains(&format!("127.0.0.1:{target}")))
        })
    };
    require(
        target(10000, 12053) && target(443, 12096),
        "tailscale_target_route_missing",
    )?;
    let serialized = v.to_string();
    require(
        [19999, 24680, 29096]
            .iter()
            .all(|p| serialized.contains(&format!(":{p}"))),
        "tailscale_non_target_route_missing",
    )?;
    require(
        rows.iter().any(|(path, value)| {
            path.to_lowercase().contains("allowfunnel")
                && (path.contains(":443") || value.as_bool() == Some(true))
        }),
        "tailscale_funnel_not_enabled",
    )
}
type Validation = (BTreeMap<String, i64>, BTreeMap<String, String>, Option<u16>);
fn validate_component(source: &Path, level: &str, requested: u16) -> Result<Validation> {
    validate_source(source)?;
    canonical_ready()?;
    require(links_valid(), "compatibility_links_invalid")?;
    let counts = validate_database()?;
    let hashes = validate_managed(source)?;
    validate_container()?;
    let port = if level == "standard" || level == "full" {
        let port = validate_nginx(requested)?;
        listeners(port)?;
        validate_firewall()?;
        validate_rate()?;
        Some(port)
    } else {
        None
    };
    if level == "full" {
        validate_tailscale()?;
    }
    Ok((counts, hashes, port))
}
fn require_root() -> Result<()> {
    require(unsafe { libc::geteuid() } == 0, "root_required")
}
fn action_error(error: &'static str, code: &'static str) -> &'static str {
    if error == "unexpected_failure" {
        code
    } else {
        error
    }
}
fn adopt(source: &Path) -> Result<()> {
    require_root()?;
    validate_source(source)?;
    io(fs::create_dir_all(SECRETS))?;
    owner(Path::new(SECRETS), 0, 0, true)?;
    mode(Path::new(SECRETS), 0o700)?;
    io(fs::create_dir_all(Path::new(ENV).parent().unwrap()))?;
    let mut created = Vec::new();
    let mut swaps = Vec::new();
    let mut snapshots = Vec::new();
    let units = capture_units();
    let result = (|| {
        for (legacy, canonical) in LINKS {
            let made = if canonical == CERT {
                copy_cert(Path::new(legacy), Path::new(canonical))?
            } else {
                copy_secret(Path::new(legacy), Path::new(canonical))?
            };
            if made {
                created.push(PathBuf::from(canonical));
            }
        }
        for (legacy, canonical) in LINKS {
            swaps.push(Swap::begin(Path::new(legacy), Path::new(canonical))?);
        }
        backup_database()?;
        let (saved, changed) = stage(source)?;
        snapshots = saved;
        refresh_nginx(changed.contains(NGINX_LIMITS))?;
        activate_policies()?;
        canonical_ready()?;
        require(links_valid(), "compatibility_links_invalid")?;
        for swap in &mut swaps {
            swap.commit()?;
        }
        Ok(())
    })();
    if let Err(error) = result {
        let restoration: Result<()> = (|| {
            restore_managed(&snapshots)?;
            for swap in swaps.iter().rev() {
                swap.rollback()?;
            }
            for path in created.iter().rev() {
                remove(path)?;
            }
            restore_units(&units)?;
            if snapshots.iter().any(|(p, _)| p == Path::new(NGINX_LIMITS)) {
                restore_nginx()?;
            }
            Ok(())
        })();
        if restoration.is_err() {
            return Err("adopt_rollback_failed");
        }
        return Err(action_error(error, "adopt_failed"));
    }
    println!(
        "tiny_vless_adopted=true\ncanonical_items_created={}\ncompatibility_links_ready=true\ndatabase_backup_created=true\ncontainer_recreated=false\nmanaged_file_count={}\nfirewall_unit_enabled=true\nrate_limit_timer_enabled=true",
        created.len(),
        managed_files(source)?.len()
    );
    Ok(())
}
fn deploy(source: &Path, requested: u16, defer: bool) -> Result<()> {
    require_root()?;
    validate_source(source)?;
    canonical_ready()?;
    require(links_valid(), "compatibility_links_invalid")?;
    let previous = inspect()?;
    require(
        previous["State"]["Running"] == true,
        "predeploy_container_not_running",
    )?;
    require(
        previous["Config"].is_object(),
        "predeploy_container_invalid",
    )?;
    require(
        previous["Config"]["Labels"]["com.docker.compose.project"] == "tiny-vless",
        "predeploy_project_mismatch",
    )?;
    let image = previous["Image"].as_str().unwrap_or("");
    require(valid_image(image), "predeploy_image_invalid")?;
    let reference = previous["Config"]["Image"].as_str().unwrap_or("");
    require(!reference.is_empty(), "predeploy_image_reference_invalid")?;
    run(&["docker", "image", "inspect", IMAGE])?;
    command(
        &[
            "docker",
            "compose",
            "--project-name",
            "tiny-vless",
            "--env-file",
            ENV,
            "-f",
            source
                .join("docker-compose.yml")
                .to_str()
                .ok_or("unexpected_failure")?,
            "config",
            "--quiet",
        ],
        false,
        true,
        300,
    )?;
    let units = capture_units();
    let mut snapshots = Vec::new();
    let mut recreated = false;
    let mut pending_written = false;
    let result = (|| {
        let backup = backup_database()?;
        let (saved, changed) = stage(source)?;
        snapshots = saved;
        write_pending(image, reference, &snapshots, &units, &backup)?;
        pending_written = true;
        preserve_floor()?;
        let before = semantic_fingerprint(&backup)?;
        refresh_nginx(changed.contains(NGINX_LIMITS))?;
        compose(&["config", "--quiet"], None)?;
        recreated = true;
        recreate(None)?;
        wait_running(None)?;
        activate_policies()?;
        validate_component(source, "standard", requested)?;
        require(
            semantic_fingerprint(&backup)? == before,
            "profile_state_changed",
        )?;
        Ok(())
    })();
    if let Err(error) = result {
        let restoration: Result<()> = (|| {
            if pending_written {
                if !defer {
                    rollback()?;
                }
            } else if !snapshots.is_empty() {
                restore_managed(&snapshots)?;
                restore_nginx()?;
                restore_units(&units)?;
                if recreated {
                    rollback_container(image, reference)?;
                    activate_policies()?;
                }
            }
            Ok(())
        })();
        if restoration.is_err() {
            return Err("deploy_rollback_failed");
        }
        return Err(action_error(error, "deploy_failed"));
    }
    println!(
        "tiny_vless_deployed=true\ndatabase_backup_created=true\ncontainer_recreated=true\nrollback_used=false\nfirewall_reapplied=true\nrate_limit_reapplied=true\nprofile_state_preserved=true\npending_rollback_ready=true\nstandard_validation_passed=true"
    );
    Ok(())
}
fn validate_action(source: &Path, level: &str, port: u16) -> Result<()> {
    require_root()?;
    let (counts, hashes, detected) = validate_component(source, level, port)?;
    println!("tiny_vless_valid=true\nvalidation_level={level}\ndatabase_integrity=true");
    for (key, value) in counts {
        println!("{key}={value}");
    }
    println!(
        "container_project_valid=true\ncontainer_identity_valid=true\ncontainer_resources_valid=true\ncontainer_mounts_valid=true\ncontainer_listeners_valid=true\ncompatibility_links_valid=true"
    );
    for (key, value) in hashes {
        println!("{key}={value}");
    }
    if level != "fast" {
        println!(
            "nginx_config_valid=true\nnginx_limits_valid=true\nclearnet_listener_detected=true\nsubscription_response_valid=true\nsubscription_concealment_valid=true\nfirewall_valid=true\nbidirectional_100mbit_limit_valid=true\nrate_limit_timer_scheduled=true\nclearnet_port_matches_request={}",
            detected == Some(port)
        );
    }
    if level == "full" {
        println!("tailscale_target_routes_valid=true\ntailscale_non_target_routes_present=true");
    }
    Ok(())
}
struct Args {
    action: String,
    source: PathBuf,
    port: i64,
    level: String,
    defer: bool,
}
fn usage() -> ! {
    eprintln!(
        "usage: tiny-vless-manager {{adopt,deploy,validate,rollback,abort,commit}} [--source-dir PATH] [--clearnet-port PORT] [--level {{fast,standard,full}}] [--defer-rollback]"
    );
    std::process::exit(2)
}
fn args() -> Args {
    let mut words = env::args().skip(1);
    let Some(action) = words.next() else {
        usage();
    };
    if action == "--help" || action == "-h" {
        println!(
            "Manage the Tiny VLESS component without exposing private configuration.\nActions: adopt deploy validate rollback abort commit\nOptions: --source-dir PATH, --clearnet-port PORT (default 18081), validate --level fast|standard|full, deploy --defer-rollback"
        );
        std::process::exit(0);
    }
    if !["adopt", "deploy", "validate", "rollback", "abort", "commit"].contains(&action.as_str()) {
        usage();
    }
    let source = env::current_exe()
        .ok()
        .and_then(|p| {
            p.ancestors()
                .nth(3)
                .map(|p| p.join("infra/example.invalid/tiny-vless"))
        })
        .unwrap_or_else(|| PathBuf::from("."));
    let mut args = Args {
        action,
        source,
        port: 18081,
        level: "standard".into(),
        defer: false,
    };
    while let Some(word) = words.next() {
        if word == "--help" || word == "-h" {
            println!(
                "Options: --source-dir PATH, --clearnet-port PORT (default 18081), validate --level fast|standard|full, deploy --defer-rollback"
            );
            std::process::exit(0);
        }
        let (key, inline) = word
            .split_once('=')
            .map_or((word.as_str(), None), |(k, v)| (k, Some(v.to_owned())));
        if key == "--defer-rollback" && args.action == "deploy" && inline.is_none() {
            args.defer = true;
            continue;
        }
        let value = match inline {
            Some(value) => value,
            None => {
                let value = words.next().unwrap_or_else(|| usage());
                if value.starts_with('-')
                    && !(key == "--clearnet-port" && value.parse::<i64>().is_ok())
                {
                    usage();
                }
                value
            }
        };
        match key {
            "--source-dir" => args.source = value.into(),
            "--clearnet-port" => args.port = value.parse().unwrap_or_else(|_| usage()),
            "--level"
                if args.action == "validate"
                    && ["fast", "standard", "full"].contains(&value.as_str()) =>
            {
                args.level = value
            }
            _ => usage(),
        }
    }
    args
}
fn execute(args: &Args) -> Result<()> {
    require((1..=65535).contains(&args.port), "clearnet_port_invalid")?;
    let source = io(fs::canonicalize(&args.source))?;
    let lock_path = Path::new("/run/lock/arbuzas-tiny-vless.lock");
    io(fs::create_dir_all(lock_path.parent().unwrap()))?;
    let lock = io(OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .open(lock_path))?;
    mode(lock_path, 0o600)?;
    use std::os::fd::AsRawFd;
    require(
        unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX) } == 0,
        "unexpected_failure",
    )?;
    match args.action.as_str() {
        "adopt" => adopt(&source),
        "deploy" => deploy(&source, args.port as u16, args.defer),
        "validate" => validate_action(&source, &args.level, args.port as u16),
        "rollback" => {
            require_root()?;
            rollback()?;
            println!("tiny_vless_rolled_back=true\npending_rollback_cleared=true");
            Ok(())
        }
        "commit" => {
            require_root()?;
            load_pending()?;
            clear_pending()?;
            println!("tiny_vless_committed=true\npending_rollback_cleared=true");
            Ok(())
        }
        "abort" => {
            require_root()?;
            let applied = if regular(Path::new(PENDING)) {
                rollback()?;
                true
            } else {
                require(!exists(Path::new(PENDING)), "pending_rollback_invalid")?;
                false
            };
            println!("tiny_vless_aborted=true\nrollback_applied={applied}");
            Ok(())
        }
        _ => Err("action_invalid"),
    }
}
fn main() {
    let args = args();
    if let Err(error) = execute(&args) {
        eprintln!("tiny_vless_{}=false error={error}", args.action);
        std::process::exit(1);
    }
}
