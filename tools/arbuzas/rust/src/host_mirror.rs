mod atomic_file;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    env,
    ffi::CString,
    fs::{self, File, FileTimes},
    io::{self, Read, Write},
    os::unix::{
        ffi::OsStrExt,
        fs::{MetadataExt, PermissionsExt},
        process::CommandExt,
    },
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::atomic::{AtomicI32, Ordering},
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;
static INTERRUPTED: AtomicI32 = AtomicI32::new(0);
extern "C" fn interrupted(signal: i32) {
    INTERRUPTED.store(signal, Ordering::Relaxed);
}
fn not_interrupted() -> Result {
    if INTERRUPTED.load(Ordering::Relaxed) != 0 {
        return Err("host mirror interrupted; audit before retrying an uncertain transfer".into());
    }
    Ok(())
}
fn wait_owned(mut child: Child) -> Result<std::process::ExitStatus> {
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(status);
        }
        if let Err(error) = not_interrupted() {
            // Transports and archives have an owned process group. Reap them
            // before private staging is removed; never advance the manifest.
            unsafe {
                libc::kill(-(child.id() as i32), libc::SIGKILL);
            }
            let _ = child.wait();
            return Err(error);
        }
        thread::sleep(Duration::from_millis(10));
    }
}
type Files = BTreeMap<String, Value>;
const MANIFEST: &str = ".host-mirror-manifest.json";
const SERVICE_ORDER: &[&str] = &[
    "train_bot",
    "train_tunnel",
    "satiksme_bot",
    "satiksme_analyzer",
    "satiksme_tunnel",
    "ticket_phone_bridge",
    "ticket_remote_spacetime_sidecar",
    "ticket_remote",
    "ticket_remote_tunnel",
    "meshcentral",
    "tiny_vless",
    "tuvuma",
];
#[derive(Clone)]
struct Entry {
    path: &'static str,
    tree: bool,
    pushable: bool,
}
fn entries(profile: &str) -> Vec<Entry> {
    let files: &[&str] = match profile {
        "ticket-recovery" => &[
            "etc/example.invalid/env/ticket-remote.env",
            "etc/example.invalid/env/train-bot.env",
            "etc/example.invalid/secrets/android-adb/adbkey",
            "etc/example.invalid/secrets/android-adb/adbkey.pub",
            "etc/example.invalid/secrets/android-adb/adb_known_hosts.pb",
            "etc/example.invalid/secrets/ticket-remote/spacetime-jwt-private-key.pem",
            "etc/example.invalid/secrets/ticket-remote/sidecar-write-token.secret",
            "etc/example.invalid/secrets/ticket-remote/web-push.secret",
            "etc/example.invalid/secrets/ticket-remote/turn.secret",
            "etc/example.invalid/secrets/train-bot-spacetime.key",
            "etc/example.invalid/secrets/train-bot-web-session-secret",
            "etc/example.invalid/secrets/train-bot-test-ticket.secret",
            "etc/example.invalid/cloudflared/ticket-remote.json",
            "etc/example.invalid/cloudflared/train-bot.json",
        ],
        "example.invalid" => {
            return vec![
                Entry {
                    path: "etc/example.invalid/env",
                    tree: true,
                    pushable: true,
                },
                Entry {
                    path: "etc/example.invalid/secrets",
                    tree: true,
                    pushable: true,
                },
                Entry {
                    path: "etc/example.invalid/cloudflared",
                    tree: true,
                    pushable: true,
                },
                Entry {
                    path: "etc/example.invalid/current/release.env",
                    tree: false,
                    pushable: false,
                },
            ];
        }
        "pixel" => {
            return vec![Entry {
                path: "data/local/pixel-stack/conf",
                tree: true,
                pushable: true,
            }];
        }
        _ => &[],
    };
    files
        .iter()
        .map(|path| Entry {
            path,
            tree: false,
            pushable: true,
        })
        .collect()
}
fn excludes(profile: &str) -> &'static [&'static str] {
    match profile {
        "example.invalid" => &[
            "etc/example.invalid/secrets/satiksme-chat-analyzer",
            "etc/example.invalid/secrets/meshcentral/webserver-cert-public.crt",
            "etc/example.invalid/secrets/meshcentral/webserver-cert-private.key",
        ],
        "pixel" => &[
            "data/local/pixel-stack/conf/runtime/artifacts",
            "data/local/pixel-stack/conf/apps/ticket-screen-vivi-login.env",
        ],
        _ => &[],
    }
}
fn history(rel: &str) -> bool {
    let rel = rel.trim_matches('/');
    let name = rel.rsplit('/').next().unwrap_or("");
    rel.starts_with("etc/example.invalid/env/")
        && (name.contains(".bak")
            || name.contains(".before-")
            || name.contains(".retired-")
            || name.ends_with('~'))
}
fn private_mode(rel: &str) -> Option<u32> {
    let rel = rel.trim_matches('/');
    if rel == "etc/example.invalid/current/release.env"
        || [
            "etc/example.invalid/env/",
            "etc/example.invalid/secrets/",
            "etc/example.invalid/cloudflared/",
        ]
        .iter()
        .any(|p| rel.starts_with(p))
    {
        Some(0o600)
    } else {
        None
    }
}
fn excluded(profile: &str, rel: &str) -> bool {
    let rel = rel.trim_matches('/');
    (matches!(profile, "example.invalid" | "ticket-recovery") && history(rel))
        || (profile == "pixel"
            && rel.starts_with("data/local/pixel-stack/conf/runtime/components/")
            && rel.split('/').any(|v| v == "artifacts"))
        || excludes(profile)
            .iter()
            .any(|p| rel == *p || rel.starts_with(&format!("{p}/")))
}
fn matching(profile: &str, rel: &str) -> Option<Entry> {
    let rel = rel.trim_matches('/');
    if rel == MANIFEST || excluded(profile, rel) {
        return None;
    }
    entries(profile)
        .into_iter()
        .find(|e| rel == e.path || (e.tree && rel.starts_with(&format!("{}/", e.path))))
}
fn allowed(profile: &str, rel: &str, push: bool) -> bool {
    matching(profile, rel).is_some_and(|e| !push || e.pushable)
}
fn pull_only(profile: &str, rel: &str) -> bool {
    matching(profile, rel).is_some_and(|e| !e.pushable)
}
fn walk(path: &Path, out: &mut Vec<PathBuf>) -> Result {
    if !path.exists() {
        return Ok(());
    }
    for entry in fs::read_dir(path)? {
        let p = entry?.path();
        let ty = fs::symlink_metadata(&p)?.file_type();
        out.push(p.clone());
        if ty.is_dir() {
            walk(&p, out)?;
        }
    }
    Ok(())
}
fn candidates(root: &Path, profile: &str) -> Result<Vec<PathBuf>> {
    let mut out = vec![];
    for e in entries(profile) {
        let base = root.join(e.path);
        if e.tree {
            if base.exists() {
                walk(&base, &mut out)?;
            }
        } else {
            out.push(base);
        }
    }
    Ok(out)
}
fn harden(root: &Path, profile: &str, all_private: bool) -> Result {
    if all_private && root.is_symlink() {
        return Err("permissions requires a non-symlink mirror root".into());
    }
    if !root.exists() {
        return Ok(());
    }
    let paths = if all_private {
        let mut paths = vec![];
        walk(root, &mut paths)?;
        paths
    } else {
        candidates(root, profile)?
    };
    for p in paths {
        if !p.is_file() || p.is_symlink() {
            continue;
        }
        let rel = p.strip_prefix(root)?.to_string_lossy();
        if (all_private || allowed(profile, &rel, false))
            && let Some(mode) = private_mode(&rel)
        {
            fs::set_permissions(&p, fs::Permissions::from_mode(mode))?;
        }
    }
    let manifest = root.join(MANIFEST);
    if manifest.is_file() && !manifest.is_symlink() {
        fs::set_permissions(manifest, fs::Permissions::from_mode(0o600))?;
    }
    Ok(())
}
fn file_hash(path: &Path) -> Result<String> {
    let mut hash = Sha256::new();
    let mut file = File::open(path)?;
    let mut buf = [0u8; 65536];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hash.update(&buf[..n]);
    }
    Ok(format!("{:x}", hash.finalize()))
}
fn local_snapshot(root: &Path) -> Result<BTreeMap<PathBuf, (u32, Vec<u8>)>> {
    let mut snapshot = BTreeMap::new();
    if !root.exists() {
        return Ok(snapshot);
    }
    let mut paths = vec![root.to_path_buf()];
    walk(root, &mut paths)?;
    for path in paths {
        not_interrupted()?;
        let meta = fs::symlink_metadata(&path)?;
        let content = if meta.is_symlink() {
            fs::read_link(&path)?.as_os_str().as_bytes().to_vec()
        } else if meta.is_file() {
            file_hash(&path)?.into_bytes()
        } else if meta.is_dir() {
            vec![]
        } else {
            return Err("mirror contains an unsupported filesystem object".into());
        };
        snapshot.insert(
            path.strip_prefix(root)?.to_path_buf(),
            (meta.mode(), content),
        );
    }
    Ok(snapshot)
}
fn scan(root: &Path, profile: &str, push: bool) -> Result<Files> {
    let mut out = Files::new();
    if !root.exists() {
        return Ok(out);
    }
    for p in candidates(root, profile)? {
        if !p.is_file() {
            continue;
        }
        let rel = p
            .strip_prefix(root)?
            .to_str()
            .ok_or("mirror path is not valid UTF-8")?;
        if !allowed(profile, rel, push) {
            continue;
        }
        let meta = fs::metadata(&p)?;
        out.insert(
            rel.into(),
            json!({"sha256":file_hash(&p)?,"mode":meta.mode()&0o7777,"size":meta.len()}),
        );
    }
    Ok(out)
}
fn load(root: &Path) -> Result<Option<Value>> {
    let path = root.join(MANIFEST);
    if !path.exists() {
        return Ok(None);
    }
    let value: Value = serde_json::from_slice(&fs::read(path)?)?;
    if value.is_null() {
        return Ok(None);
    }
    if !value.is_object() {
        return Err("host mirror manifest must be an object".into());
    }
    Ok(Some(value))
}
fn managed(manifest: &Value, profile: &str) -> Result<Files> {
    let files = &manifest["files"];
    if files.is_null()
        || files == false
        || files == 0
        || files == ""
        || files.as_array().is_some_and(Vec::is_empty)
    {
        return Ok(Files::new());
    }
    let files = files
        .as_object()
        .ok_or("host mirror manifest has an invalid files object")?;
    Ok(files
        .iter()
        .filter(|(k, v)| v.is_object() && allowed(profile, k, false))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect())
}
fn write_manifest(root: &Path, profile: &str, files: &Files) -> Result {
    fs::create_dir_all(root)?;
    let payload = json!({"profile":profile,"updatedEpochSeconds":SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs(),"files":files});
    let mut raw = serde_json::to_string_pretty(&payload)?;
    raw.push('\n');
    let path = root.join(MANIFEST);
    atomic_file::write(
        &path,
        raw.as_bytes(),
        Some(fs::Permissions::from_mode(0o600)),
        None,
    )?;
    Ok(())
}
fn fingerprint(meta: Option<&Value>, mode: bool) -> Option<(Value, Value)> {
    meta.map(|v| {
        (
            v["sha256"].clone(),
            if mode { v["mode"].clone() } else { Value::Null },
        )
    })
}
fn classify(
    base: &Files,
    local: &Files,
    remote: &Files,
    content_only: &BTreeSet<String>,
) -> (Vec<String>, Vec<String>, Vec<String>) {
    let (mut lc, mut rc, mut conflicts) = (vec![], vec![], vec![]);
    let all: BTreeSet<_> = base
        .keys()
        .chain(local.keys())
        .chain(remote.keys())
        .collect();
    for rel in all {
        let mode = !content_only.contains(rel);
        let (b, l, r) = (base.get(rel), local.get(rel), remote.get(rel));
        let (bf, lf, rf) = (
            fingerprint(b, mode),
            fingerprint(l, mode),
            fingerprint(r, mode),
        );
        let (lchanged, rchanged) = (lf != bf, rf != bf);
        if lchanged && rchanged && lf == rf {
            continue;
        }
        let mut conflict = false;
        if lchanged && rchanged && lf != rf {
            conflict = match (b, l, r) {
                (Some(b), Some(l), Some(r)) => {
                    (l["sha256"] != b["sha256"]
                        && r["sha256"] != b["sha256"]
                        && l["sha256"] != r["sha256"])
                        || (mode
                            && l["mode"] != b["mode"]
                            && r["mode"] != b["mode"]
                            && l["mode"] != r["mode"])
                }
                _ => true,
            };
        }
        if conflict {
            conflicts.push(rel.clone());
            continue;
        }
        let (mut remote_in_local, mut local_in_remote) = (false, false);
        if lchanged
            && rchanged
            && let (Some(b), Some(l), Some(r)) = (b, l, r)
        {
            remote_in_local = (r["sha256"] == b["sha256"] || l["sha256"] == r["sha256"])
                && (!mode || r["mode"] == b["mode"] || l["mode"] == r["mode"]);
            local_in_remote = (l["sha256"] == b["sha256"] || r["sha256"] == l["sha256"])
                && (!mode || l["mode"] == b["mode"] || r["mode"] == l["mode"]);
        }
        if lchanged && (!local_in_remote || remote_in_local) {
            lc.push(rel.clone());
        }
        if rchanged && !remote_in_local {
            rc.push(rel.clone());
        }
    }
    (lc, rc, conflicts)
}
fn content_only(profile: &str, sets: [&Files; 3]) -> BTreeSet<String> {
    sets.into_iter()
        .flat_map(|m| m.keys())
        .filter(|k| pull_only(profile, k))
        .cloned()
        .collect()
}
fn copy(src: &Path, dst: &Path) -> Result {
    not_interrupted()?;
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::copy(src, dst)?;
    let meta = fs::metadata(src)?;
    let times = FileTimes::new()
        .set_accessed(meta.accessed()?)
        .set_modified(meta.modified()?);
    File::open(dst)?.set_times(times)?;
    Ok(())
}
fn copy_tree(src: &Path, dst: &Path) -> Result {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let from = entry.path();
        let to = dst.join(entry.file_name());
        if from.is_dir() {
            copy_tree(&from, &to)?;
        } else {
            copy(&from, &to)?;
        }
    }
    fs::set_permissions(dst, fs::metadata(src)?.permissions())?;
    Ok(())
}
fn clone_mirror(src: &Path, dst: &Path) -> Result {
    not_interrupted()?;
    let meta = fs::symlink_metadata(src)?;
    if meta.is_dir() {
        fs::create_dir(dst)?;
        for entry in fs::read_dir(src)? {
            let entry = entry?;
            clone_mirror(&entry.path(), &dst.join(entry.file_name()))?;
        }
        fs::set_permissions(dst, meta.permissions())?;
    } else if meta.is_symlink() {
        std::os::unix::fs::symlink(fs::read_link(src)?, dst)?;
    } else if meta.is_file() {
        copy(src, dst)?;
    } else {
        return Err("mirror contains an unsupported filesystem object".into());
    }
    Ok(())
}
fn mirror_identity(path: &Path) -> Result<Option<(u64, u64)>> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_dir() => Ok(Some((meta.dev(), meta.ino()))),
        Ok(_) => Err("mirror root must be a regular directory, not a link".into()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}
fn checked_directory(root: &Path, relative: &Path) -> Result {
    let mut path = root.to_path_buf();
    for component in relative.components() {
        path.push(component);
        match fs::symlink_metadata(&path) {
            Ok(meta) if !meta.is_dir() => {
                return Err("refusing linked or non-directory mirror parent".into());
            }
            Ok(_) => {}
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(e.into()),
        }
    }
    Ok(())
}
fn exchange_directories(from: &Path, to: &Path) -> Result {
    let from = CString::new(from.as_os_str().as_bytes())?;
    let to = CString::new(to.as_os_str().as_bytes())?;
    #[cfg(target_os = "linux")]
    let status = unsafe {
        libc::renameat2(
            libc::AT_FDCWD,
            from.as_ptr(),
            libc::AT_FDCWD,
            to.as_ptr(),
            libc::RENAME_EXCHANGE,
        )
    };
    #[cfg(target_os = "macos")]
    let status = unsafe { libc::renamex_np(from.as_ptr(), to.as_ptr(), libc::RENAME_SWAP) };
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    let status = return Err("atomic mirror publication requires Linux or macOS".into());
    if status != 0 {
        return Err(format!(
            "atomic mirror publication failed; previous mirror retained: {}",
            io::Error::last_os_error()
        )
        .into());
    }
    Ok(())
}
fn remove_path(p: &Path) -> Result {
    if p.is_dir() && !p.is_symlink() {
        fs::remove_dir_all(p)?;
    } else if p.exists() || p.is_symlink() {
        fs::remove_file(p)?;
    }
    Ok(())
}
fn clean_empty(root: &Path) -> Result {
    let mut paths = vec![];
    walk(root, &mut paths)?;
    paths.sort();
    for p in paths.into_iter().rev() {
        if p.is_dir() {
            let _ = fs::remove_dir(p);
        }
    }
    Ok(())
}
fn quote(raw: &str) -> String {
    if !raw.is_empty()
        && raw
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"_@%+=:,./-".contains(&c))
    {
        raw.into()
    } else {
        format!("'{}'", raw.replace('\'', "'\"'\"'"))
    }
}
#[derive(Default)]
struct Args {
    command: String,
    profile: String,
    mirror: PathBuf,
    remote: Option<PathBuf>,
    ssh: String,
    port: String,
    known: String,
    changed: Option<PathBuf>,
}
impl Args {
    fn parse() -> std::result::Result<Self, String> {
        let mut out = Self::default();
        let mut args = env::args().skip(1);
        while let Some(raw) = args.next() {
            if raw == "--help" || raw == "-h" {
                println!(
                    "usage: arbuzas-host-mirror {{pull,audit,push,affected,permissions}} --profile {{example.invalid,pixel,ticket-recovery}} [--mirror-root PATH] [--remote-root PATH | --ssh-target TARGET] [--ssh-port PORT] [--ssh-known-hosts-file FILE] [--changed-paths-file FILE]"
                );
                std::process::exit(0);
            }
            if raw.starts_with("--") {
                let (k, v) = if let Some((k, v)) = raw.split_once('=') {
                    (k.to_string(), v.to_string())
                } else {
                    (
                        raw.clone(),
                        args.next()
                            .ok_or_else(|| format!("argument {raw}: expected one argument"))?,
                    )
                };
                match k.as_str() {
                    "--profile" => out.profile = v,
                    "--mirror-root" => out.mirror = v.into(),
                    "--remote-root" => {
                        out.remote = (!v.is_empty()).then(|| v.into());
                    }
                    "--ssh-target" => out.ssh = v,
                    "--ssh-port" => out.port = v,
                    "--ssh-known-hosts-file" => out.known = v,
                    "--changed-paths-file" => out.changed = (!v.is_empty()).then(|| v.into()),
                    _ => return Err(format!("unrecognized argument: {k}")),
                };
            } else if out.command.is_empty() {
                out.command = raw;
            } else {
                return Err(format!("unrecognized argument: {raw}"));
            }
        }
        if !["pull", "audit", "push", "affected", "permissions"].contains(&out.command.as_str()) {
            return Err("a command is required: pull, audit, push, affected, permissions".into());
        }
        if !["example.invalid", "pixel", "ticket-recovery"].contains(&out.profile.as_str()) {
            return Err("--profile must be example.invalid, pixel, or ticket-recovery".into());
        }
        if !out.known.is_empty() {
            let p = Path::new(&out.known);
            if !p.is_absolute() || !p.is_file() || File::open(p).is_err() {
                return Err("--ssh-known-hosts-file must name a readable absolute file".into());
            }
        }
        if out.command != "affected" && out.mirror.as_os_str().is_empty() {
            return Err("--mirror-root is required".into());
        }
        if out.command == "affected" && out.changed.is_none() {
            return Err("--changed-paths-file is required for affected".into());
        }
        Ok(out)
    }
    fn ssh(&self) -> Command {
        let mut c = Command::new("ssh");
        c.process_group(0);
        if !self.known.is_empty() {
            c.args([
                "-o",
                "StrictHostKeyChecking=yes",
                "-o",
                &format!("UserKnownHostsFile={}", self.known),
            ]);
        }
        if !self.port.is_empty() {
            c.args(["-p", &self.port]);
        }
        c.arg(&self.ssh);
        c
    }
}
fn remote_tar(profile: &str) -> String {
    let mut parts: Vec<String> = if env::var("ARBUZAS_HOST_MIRROR_PRIVILEGED").as_deref() == Ok("1")
    {
        vec!["sudo".into(), "-n".into()]
    } else {
        vec![]
    };
    parts.extend(["tar", "-C", "/", "--ignore-failed-read"].map(String::from));
    parts.extend(excludes(profile).iter().map(|v| format!("--exclude={v}")));
    if matches!(profile, "example.invalid" | "ticket-recovery") {
        parts.extend(
            [
                "etc/example.invalid/env/*.bak*",
                "etc/example.invalid/env/*.before-*",
                "etc/example.invalid/env/*.retired-*",
                "etc/example.invalid/env/*~",
            ]
            .map(|v| format!("--exclude={v}")),
        );
    }
    parts.extend(["-cf".into(), "-".into()]);
    parts.extend(entries(profile).iter().map(|v| v.path.into()));
    parts.iter().map(|v| quote(v)).collect::<Vec<_>>().join(" ")
}
fn fetch(a: &Args, dest: &Path) -> Result {
    fs::create_dir_all(dest)?;
    if let Some(root) = &a.remote {
        for e in entries(&a.profile) {
            let src = root.join(e.path);
            let dst = dest.join(e.path);
            if !src.exists() {
                continue;
            }
            if e.tree {
                copy_tree(&src, &dst)?;
            } else {
                copy(&src, &dst)?;
            }
        }
        for e in excludes(&a.profile) {
            remove_path(&dest.join(e))?;
        }
        return Ok(());
    }
    if a.ssh.is_empty() {
        return Err("--ssh-target or --remote-root is required".into());
    }
    let mut ssh = a
        .ssh()
        .arg(remote_tar(&a.profile))
        .stdout(Stdio::piped())
        .spawn()?;
    let stdout = ssh.stdout.take().ok_or("missing SSH output")?;
    let extraction = Command::new("tar")
        .process_group(0)
        .arg("-C")
        .arg(dest)
        .args(["-xf", "-"])
        .stdin(stdout)
        .spawn();
    let extraction = extraction.map_err(Into::into).and_then(wait_owned);
    let status = wait_owned(ssh)?;
    if !status.success() || !extraction?.success() {
        return Err("failed to fetch remote mirror files".into());
    }
    Ok(())
}
fn pull(a: &Args) -> Result<i32> {
    let identity = mirror_identity(&a.mirror)?;
    for entry in entries(&a.profile) {
        let path = Path::new(entry.path);
        checked_directory(
            &a.mirror,
            if entry.tree {
                path
            } else {
                path.parent().unwrap_or(Path::new(""))
            },
        )?;
    }
    let before = local_snapshot(&a.mirror)?;
    let temp = tempfile::Builder::new()
        .permissions(fs::Permissions::from_mode(0o700))
        .tempdir()?;
    let remote = temp.path().join("remote");
    fetch(a, &remote)?;
    let mut local = scan(&a.mirror, &a.profile, false)?;
    for (path, meta) in &mut local {
        if let Some(mode) = private_mode(path) {
            meta["mode"] = json!(mode);
        }
    }
    let files = scan(&remote, &a.profile, false)?;
    let manifest = load(&a.mirror)?;
    match &manifest {
        None if !local.is_empty() => return Err("local mirror already has files but no manifest; move it aside or run with a clean mirror".into()),
        None => {},
        Some(manifest) => {
            let base = managed(manifest, &a.profile)?;
            let (changed, _, conflicts) = classify(&base, &local, &files, &content_only(&a.profile, [&base, &local, &files]));
            if !conflicts.is_empty() {
                for path in conflicts { eprintln!("conflict: {path}"); }
                return Err("pull blocked by local and remote changes".into());
            }
            if !changed.is_empty() {
                for path in changed { eprintln!("local changed: {path}"); }
                return Err("pull blocked because local mirror has unpushed changes".into());
            }
        }
    }
    let absolute = std::path::absolute(&a.mirror)?;
    let parent = absolute.parent().ok_or("mirror root has no parent")?;
    fs::create_dir_all(parent)?;
    let staging = tempfile::Builder::new()
        .prefix(".host-mirror-pull.")
        .permissions(fs::Permissions::from_mode(0o700))
        .tempdir_in(parent)?;
    let next = staging.path().join("next");
    if identity.is_some() {
        clone_mirror(&a.mirror, &next)?;
    } else {
        fs::create_dir(&next)?;
    }
    for entry in entries(&a.profile) {
        let path = Path::new(entry.path);
        checked_directory(
            &next,
            if entry.tree {
                path
            } else {
                path.parent().unwrap_or(Path::new(""))
            },
        )?;
    }
    for path in local.keys().chain(files.keys()) {
        checked_directory(
            &next,
            Path::new(path)
                .parent()
                .ok_or("mirror file has no parent")?,
        )?;
    }
    harden(&next, &a.profile, false)?;
    if matches!(a.profile.as_str(), "example.invalid" | "ticket-recovery") {
        let dir = next.join("etc/example.invalid/env");
        if dir.is_dir() {
            for entry in fs::read_dir(dir)? {
                let p = entry?.path();
                if p.is_file() && history(p.strip_prefix(&next)?.to_str().ok_or("invalid path")?) {
                    fs::remove_file(p)?;
                }
            }
        }
    }
    for p in local.keys() {
        let p = next.join(p);
        if p.exists() || p.is_symlink() {
            fs::remove_file(p)?;
        }
    }
    for p in files.keys() {
        let dest = next.join(p);
        if dest.is_symlink() {
            fs::remove_file(&dest)?;
        }
        copy(&remote.join(p), &dest)?;
        if let Some(mode) = private_mode(p) {
            fs::set_permissions(dest, fs::Permissions::from_mode(mode))?;
        }
    }
    clean_empty(&next)?;
    let copied = scan(&next, &a.profile, false)?;
    write_manifest(&next, &a.profile, &files)?;
    not_interrupted()?;
    if mirror_identity(&a.mirror)? != identity || local_snapshot(&a.mirror)? != before {
        return Err("local mirror changed during pull; previous mirror retained".into());
    }
    // Files and their baseline become visible together, including after a hard interruption.
    if identity.is_some() {
        exchange_directories(&next, &a.mirror)?;
    } else {
        fs::rename(&next, &a.mirror)?;
    }
    if let Err(error) = staging.close() {
        eprintln!("mirror published; private staging cleanup failed: {error}");
    }
    println!("pulled {} files into {}", copied.len(), a.mirror.display());
    Ok(0)
}
fn audit(a: &Args) -> Result<i32> {
    harden(&a.mirror, &a.profile, false)?;
    let Some(manifest) = load(&a.mirror)? else {
        eprintln!("local mirror has no manifest; run mirror-pull first");
        return Ok(3);
    };
    let temp = tempfile::tempdir()?;
    let remote = temp.path().join("remote");
    fetch(a, &remote)?;
    let (base, local, files) = (
        managed(&manifest, &a.profile)?,
        scan(&a.mirror, &a.profile, false)?,
        scan(&remote, &a.profile, false)?,
    );
    let (l, r, c) = classify(
        &base,
        &local,
        &files,
        &content_only(&a.profile, [&base, &local, &files]),
    );
    for p in &c {
        eprintln!("conflict: {p}");
    }
    for p in &r {
        eprintln!("remote changed: {p}");
    }
    for p in &l {
        println!("local changed: {p}");
    }
    if !c.is_empty() || !r.is_empty() {
        return Ok(3);
    }
    println!(
        "{}",
        if l.is_empty() {
            "mirror audit clean"
        } else {
            "mirror audit has local changes ready to push"
        }
    );
    Ok(0)
}
fn changed_file(a: &Args, changed: &[String]) -> Result {
    if let Some(path) = &a.changed {
        fs::write(
            path,
            changed.iter().map(|s| format!("{s}\n")).collect::<String>(),
        )?;
    }
    Ok(())
}
fn local_push(root: &Path, mirror: &Path, changed: &[String], files: &Files) -> Result {
    for rel in changed {
        let dst = root.join(rel);
        if !files.contains_key(rel) {
            if dst.exists() {
                fs::remove_file(dst)?;
            }
        } else {
            copy(&mirror.join(rel), &dst)?;
        }
    }
    Ok(())
}
fn safe_relative(rel: &str) -> bool {
    !rel.is_empty()
        && !Path::new(rel).is_absolute()
        && Path::new(rel)
            .components()
            .all(|c| matches!(c, std::path::Component::Normal(_)))
}
fn checked(status: std::process::ExitStatus, operation: &str) -> Result {
    if !status.success() {
        return Err(format!("host mirror {operation} failed ({status})").into());
    }
    Ok(())
}
fn ssh_push(a: &Args, changed: &[String], files: &Files) -> Result {
    let temp = tempfile::tempdir()?;
    let tar = temp.path().join("host-mirror-push.tar");
    let list = temp.path().join("files");
    let mut names = Vec::new();
    for rel in changed {
        if !safe_relative(rel) || !allowed(&a.profile, rel, true) {
            return Err("refusing unsafe host mirror destination".into());
        }
        if files.contains_key(rel) {
            let mut current = a.mirror.clone();
            for component in Path::new(rel).components() {
                current.push(component);
                if fs::symlink_metadata(&current)?.file_type().is_symlink() {
                    return Err(format!("refusing symlink in host mirror SSH push: {rel}").into());
                }
            }
            names.extend_from_slice(rel.as_bytes());
            names.push(0);
        }
    }
    fs::write(&list, names)?;
    checked(
        wait_owned(
            Command::new("tar")
                .process_group(0)
                .env("COPYFILE_DISABLE", "1")
                .arg("-C")
                .arg(&a.mirror)
                .arg("-cf")
                .arg(&tar)
                .args(["--null", "-T"])
                .arg(&list)
                .spawn()?,
        )?,
        "archive",
    )?;
    fs::set_permissions(&tar, fs::Permissions::from_mode(0o600))?;
    let mut random = [0u8; 16];
    File::open("/dev/urandom")?.read_exact(&mut random)?;
    let token = random
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    let directory = format!("/tmp/host-mirror-push-{token}");
    let payload = format!("{directory}/payload.tar");
    let (dq, pq) = (quote(&directory), quote(&payload));
    let validation = "[ -d \"$staging_dir\" ] && [ ! -L \"$staging_dir\" ] && [ \"$(stat -c %a \"$staging_dir\")\" = 700 ] && [ -f \"$tar_path\" ] && [ ! -L \"$tar_path\" ] && [ \"$(stat -c %a \"$tar_path\")\" = 600 ] || { echo 'refusing unsafe host-mirror staging path' >&2; exit 1; }";
    let upload = format!(
        "set -eu\numask 077\nstaging_dir={dq}\ntar_path={pq}\nif [ -e \"$staging_dir\" ] || [ -L \"$staging_dir\" ]; then echo 'refusing existing host-mirror staging path' >&2; exit 1; fi\nmkdir -m 0700 -- \"$staging_dir\"\n: > \"$tar_path\"\nchmod 0600 \"$tar_path\"\ncat > \"$tar_path\"\n{validation}\n"
    );
    let cleanup = format!(
        "staging_dir={dq}; tar_path={pq}; if [ -d \"$staging_dir\" ] && [ ! -L \"$staging_dir\" ]; then rm -f -- \"$tar_path\"; rmdir -- \"$staging_dir\" 2>/dev/null || true; fi"
    );
    let result = (|| -> Result {
        checked(
            wait_owned(a.ssh().arg(upload).stdin(File::open(&tar)?).spawn()?)?,
            "upload",
        )?;
        let mut script = format!(
            "set -eu\nstaging_dir={dq}\ntar_path={pq}\n{validation}\ntmp=$(mktemp -d)\nchmod 0700 \"$tmp\"\ntrap 'rm -rf -- \"$tmp\"' EXIT\ntrap 'exit 130' INT\ntrap 'exit 143' HUP TERM\ntar -C \"$tmp\" -xf \"$tar_path\"\n"
        );
        // Paths and modes are generated from the validated local inventory, never parsed remotely.
        for rel in changed {
            if !files.contains_key(rel) {
                script.push_str(&format!("rm -f -- {}\n", quote(&format!("/{rel}"))));
            }
        }
        for rel in changed {
            if let Some(meta) = files.get(rel) {
                let dst = format!("/{rel}");
                let parent = Path::new(&dst)
                    .parent()
                    .ok_or("missing destination parent")?
                    .to_str()
                    .ok_or("invalid destination")?;
                let mode = meta["mode"].as_u64().ok_or("invalid file mode")?;
                script.push_str(&format!(
                    "mkdir -p -- {}\ncat -- \"$tmp\"/{} > {}\nchmod {:o} -- {}\n",
                    quote(parent),
                    quote(rel),
                    quote(&dst),
                    mode,
                    quote(&dst)
                ));
            }
        }
        let command = format!(
            "set -eu; staging_dir={dq}; tar_path={pq}; {validation}; if command -v sudo >/dev/null 2>&1 && sudo -n true >/dev/null 2>&1; then sudo -n sh -s; else sh -s; fi"
        );
        let mut child = a.ssh().arg(command).stdin(Stdio::piped()).spawn()?;
        let write = child
            .stdin
            .take()
            .ok_or("missing SSH input")?
            .write_all(script.as_bytes());
        let status = wait_owned(child)?;
        write?;
        checked(status, "apply")
    })();
    let _ = a
        .ssh()
        .arg(cleanup)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    result
}
fn push(a: &Args) -> Result<i32> {
    harden(&a.mirror, &a.profile, false)?;
    let Some(manifest) = load(&a.mirror)? else {
        eprintln!("local mirror has no manifest; run mirror-pull first");
        return Ok(3);
    };
    let base_all = managed(&manifest, &a.profile)?;
    let local_all = scan(&a.mirror, &a.profile, false)?;
    let edited: Vec<_> = base_all
        .keys()
        .chain(local_all.keys())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .filter(|r| {
            pull_only(&a.profile, r)
                && base_all.get(*r).map(|v| &v["sha256"]) != local_all.get(*r).map(|v| &v["sha256"])
        })
        .collect();
    if !edited.is_empty() {
        for rel in edited {
            eprintln!("pull-only local changed: {rel}");
        }
        eprintln!(
            "push blocked because pull-only migration snapshots cannot be written to the host"
        );
        return Ok(3);
    }
    let temp = tempfile::tempdir()?;
    let snapshot = temp.path().join("remote");
    fetch(a, &snapshot)?;
    let local = scan(&a.mirror, &a.profile, true)?;
    let remote = scan(&snapshot, &a.profile, true)?;
    let base = base_all
        .into_iter()
        .filter(|(k, _)| allowed(&a.profile, k, true))
        .collect();
    let (l, r, c) = classify(&base, &local, &remote, &BTreeSet::new());
    for rel in &c {
        eprintln!("conflict: {rel}");
    }
    for rel in &r {
        eprintln!("remote changed: {rel}");
    }
    if !c.is_empty() || !r.is_empty() {
        eprintln!(
            "push blocked; run mirror-pull or resolve conflicts before overwriting host files"
        );
        return Ok(3);
    }
    if l.is_empty() {
        changed_file(a, &[])?;
        println!("mirror push clean; no local changes");
        return Ok(0);
    }
    if let Some(root) = &a.remote {
        local_push(root, &a.mirror, &l, &local)?;
    } else {
        ssh_push(a, &l, &local)?;
    }
    write_manifest(&a.mirror, &a.profile, &local_all)?;
    changed_file(a, &l)?;
    for rel in l {
        println!("pushed: {rel}");
    }
    Ok(0)
}
fn affected(a: &Args) -> Result<i32> {
    if !matches!(a.profile.as_str(), "example.invalid" | "ticket-recovery") {
        return Ok(0);
    }
    let path = a.changed.as_ref().ok_or("missing changed paths")?;
    if !path.exists() {
        return Ok(0);
    }
    let mut selected = BTreeSet::new();
    for line in fs::read_to_string(path)?.lines() {
        let rel = line.trim();
        let services: &[&str] = match rel {
            "etc/example.invalid/env/tiny-vless.env" => &["tiny_vless"],
            r if r.starts_with("etc/example.invalid/secrets/tiny-vless/") => &["tiny_vless"],
            "etc/example.invalid/env/train-bot.env" => &["train_bot"],
            "etc/example.invalid/env/satiksme-bot.env" => &["satiksme_bot"],
            "etc/example.invalid/env/satiksme-chat-analyzer.env" => &["satiksme_analyzer"],
            "etc/example.invalid/env/tuvuma.env" => &["tuvuma"],
            "etc/example.invalid/env/ticket-remote.env"
            | "etc/example.invalid/secrets/ticket-remote/sidecar-write-token.secret" => {
                &["ticket_remote_spacetime_sidecar", "ticket_remote"]
            }
            "etc/example.invalid/secrets/ticket-remote/spacetime-jwt-private-key.pem" => {
                &["ticket_remote_spacetime_sidecar"]
            }
            "etc/example.invalid/secrets/ticket-remote/web-push.secret" => &["ticket_remote"],
            r if r.starts_with("etc/example.invalid/secrets/ticket-remote/") => {
                &["ticket_remote_spacetime_sidecar", "ticket_remote"]
            }
            r if r.starts_with("etc/example.invalid/secrets/android-adb/") => &["ticket_phone_bridge"],
            r if r.starts_with("etc/example.invalid/secrets/satiksme-chat-analyzer/") => {
                &["satiksme_analyzer"]
            }
            "etc/example.invalid/secrets/satiksme-bot-spacetime.key" => {
                &["satiksme_bot", "satiksme_analyzer"]
            }
            "etc/example.invalid/secrets/satiksme-bot-web-session-secret"
            | "etc/example.invalid/secrets/satiksme-telegram-client.secret" => &["satiksme_bot"],
            r if r.starts_with("etc/example.invalid/secrets/train-bot-") => &["train_bot"],
            r if r.starts_with("etc/example.invalid/secrets/meshcentral/") => &["meshcentral"],
            r if r.starts_with("etc/example.invalid/secrets/") => {
                &["train_bot", "satiksme_bot", "ticket_remote"]
            }
            "etc/example.invalid/env/meshcentral.env" | "etc/example.invalid/env/meshcentral-config.json" => {
                &["meshcentral"]
            }
            r if r.starts_with("etc/example.invalid/cloudflared/") => {
                match r.rsplit('/').next().unwrap_or("") {
                    "train-bot.json" => &["train_tunnel"],
                    "satiksme-bot.json" => &["satiksme_tunnel"],
                    "ticket-remote.json" => &["ticket_remote_tunnel"],
                    _ => &[],
                }
            }
            _ => &[],
        };
        selected.extend(services.iter().copied());
    }
    for s in SERVICE_ORDER {
        if selected.contains(s) {
            println!("{s}");
        }
    }
    Ok(0)
}
fn main() {
    unsafe {
        libc::signal(libc::SIGINT, interrupted as *const () as libc::sighandler_t);
        libc::signal(
            libc::SIGTERM,
            interrupted as *const () as libc::sighandler_t,
        );
        libc::signal(libc::SIGHUP, interrupted as *const () as libc::sighandler_t);
    }
    let a = Args::parse().unwrap_or_else(|e| {
        eprintln!("arbuzas-host-mirror: {e}");
        std::process::exit(2)
    });
    let result = match a.command.as_str() {
        "pull" => pull(&a),
        "audit" => audit(&a),
        "push" => push(&a),
        "affected" => affected(&a),
        "permissions" => harden(&a.mirror, &a.profile, true).map(|()| 0),
        _ => unreachable!(),
    };
    let signal = INTERRUPTED.load(Ordering::Relaxed);
    if signal != 0 {
        std::process::exit(128 + signal);
    }
    std::process::exit(match result {
        Ok(code) => code,
        Err(e) => {
            eprintln!("{e}");
            1
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exchange_publishes_whole_directory_and_failed_exchange_preserves_it() {
        let temp = tempfile::tempdir().unwrap();
        let old = temp.path().join("old");
        let new = temp.path().join("new");
        for (path, value) in [(&old, "old"), (&new, "new")] {
            fs::create_dir(path).unwrap();
            fs::write(path.join("config"), value).unwrap();
            fs::write(path.join(MANIFEST), value).unwrap();
        }
        exchange_directories(&new, &old).unwrap();
        assert_eq!(fs::read_to_string(old.join("config")).unwrap(), "new");
        assert_eq!(fs::read_to_string(old.join(MANIFEST)).unwrap(), "new");
        assert_eq!(fs::read_to_string(new.join("config")).unwrap(), "old");
        let nested = old.join("nested");
        fs::create_dir(&nested).unwrap();
        let before = local_snapshot(&old).unwrap();
        assert!(exchange_directories(&old, &nested).is_err());
        assert_eq!(local_snapshot(&old).unwrap(), before);
    }
}
