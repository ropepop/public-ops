use regex::Regex;
mod release_binds;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs, io,
    io::Write,
    os::fd::AsRawFd,
    os::unix::fs::MetadataExt,
    path::{Component, Path, PathBuf},
    process::{self, Command},
    time::{SystemTime, UNIX_EPOCH},
};

type Result<T> = std::result::Result<T, String>;

struct Options {
    current: PathBuf,
    releases: PathBuf,
    state: PathBuf,
    grace: i64,
    cache_until: String,
    keep: usize,
    limit: usize,
    now: i64,
    dry_run: bool,
}

fn options() -> Options {
    let mut value = Options {
        current: "/etc/example.invalid/current".into(),
        releases: "/etc/example.invalid/releases".into(),
        state: "/etc/example.invalid/docker-gc/state.json".into(),
        grace: 604800,
        cache_until: "168h".into(),
        keep: 10,
        limit: 20,
        now: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64,
        dry_run: false,
    };
    let fail = |message: String| -> ! {
        eprintln!("docker_gc: {message}");
        process::exit(2)
    };
    let integer = Regex::new(r"^[+-]?[0-9]+(?:_[0-9]+)*$").unwrap();
    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        let (flag, inline) = arg
            .split_once('=')
            .map_or((arg.as_str(), None), |(k, v)| (k, Some(v)));
        if inline.is_none() {
            match flag {
                "-h" | "--help" => {
                    println!(
                        "Preview or apply the example.invalid Docker retention policy.\n\nOptions:\n  --current-link PATH\n  --releases-root PATH\n  --state-file PATH\n  --grace-seconds SECONDS     Default: 604800\n  --build-cache-until AGE    Default: 168h\n  --release-keep-per-family COUNT  Default: 10\n  --list-limit COUNT         Default: 20\n  --now UNIX_SECONDS\n  --dry-run                  No deletion, state writes or cache pruning"
                    );
                    process::exit(0);
                }
                "--dry-run" => {
                    value.dry_run = true;
                    continue;
                }
                _ => {}
            }
        }
        if !matches!(
            flag,
            "--current-link"
                | "--releases-root"
                | "--state-file"
                | "--grace-seconds"
                | "--build-cache-until"
                | "--release-keep-per-family"
                | "--list-limit"
                | "--now"
        ) {
            fail(format!("unrecognized argument: {arg}"));
        }
        let text = inline
            .map(str::to_owned)
            .or_else(|| args.next())
            .unwrap_or_else(|| fail(format!("{flag} requires a value")));
        if inline.is_none() && text != "-" && text.starts_with('-') && !integer.is_match(&text) {
            fail(format!("{flag} requires a value"));
        }
        let number = || {
            if !integer.is_match(text.trim()) {
                fail(format!("{flag}: invalid integer: {text}"));
            }
            text.trim()
                .replace('_', "")
                .parse::<i64>()
                .unwrap_or_else(|_| fail(format!("{flag}: integer exceeds supported range")))
        };
        let path = || PathBuf::from(if text.is_empty() { "." } else { &text });
        match flag {
            "--current-link" => value.current = path(),
            "--releases-root" => value.releases = path(),
            "--state-file" => value.state = path(),
            "--build-cache-until" => value.cache_until = text,
            "--grace-seconds" => value.grace = number().max(0),
            "--release-keep-per-family" => value.keep = number().max(0) as usize,
            "--list-limit" => value.limit = number().max(0) as usize,
            "--now" => value.now = number(),
            _ => unreachable!(),
        }
    }
    value
}

fn command(args: &[&str]) -> Result<String> {
    let output = Command::new("docker")
        .args(args)
        .output()
        .map_err(|e| e.to_string())?;
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    if output.status.success() {
        return Ok(stdout);
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    let detail = if !stderr.trim().is_empty() {
        stderr.trim().to_owned()
    } else if !stdout.trim().is_empty() {
        stdout.trim().to_owned()
    } else {
        format!("exit code {}", output.status.code().unwrap_or(-1))
    };
    Err(format!("docker {} failed: {detail}", args.join(" ")))
}

fn lines(text: &str) -> impl Iterator<Item = &str> {
    text.lines().map(str::trim).filter(|line| !line.is_empty())
}

fn image_ids(text: &str) -> BTreeSet<String> {
    lines(text)
        .filter(|line| !matches!(*line, "<none>" | "IMAGE ID"))
        .map(str::to_owned)
        .collect()
}

fn read_release_id(path: &Path) -> Result<String> {
    if !path.is_file() {
        return Ok(String::new());
    }
    let text = fs::read_to_string(path).map_err(|e| e.to_string())?;
    Ok(text
        .lines()
        .find_map(|line| {
            let (key, value) = line.trim().split_once('=')?;
            (key.trim() == "ARBUZAS_RELEASE_ID").then(|| value.trim().to_owned())
        })
        .unwrap_or_default())
}

fn name(path: &Path) -> String {
    path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

fn resolved(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|_| path.to_owned())
}

fn token(value: &str) -> bool {
    !value.is_empty()
        && !matches!(value, "." | "..")
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}

fn field<'a>(value: &'a Value, key: &str) -> Result<&'a str> {
    value
        .get(key)
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| format!("container inspection missing {key}"))
}

fn normal_suffix(path: &Path) -> Result<&Path> {
    if path.as_os_str().is_empty() || !path.components().all(|c| matches!(c, Component::Normal(_)))
    {
        return Err("invalid release bind suffix".into());
    }
    Ok(path)
}

fn bind_suffix<'a>(source: &'a Path, base: &Path) -> Result<Option<&'a Path>> {
    if let Ok(suffix) = source.strip_prefix(base) {
        return Ok(Some(suffix));
    }
    // Equivalent parent aliases must not hide an owned bind. Compare the parent
    // directory identity and leaf name without resolving the current pointer.
    let identity = match fs::metadata(base.parent().ok_or("invalid bind prefix")?) {
        Ok(value) => value,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("cannot inspect bind prefix: {e}")),
    };
    for ancestor in source.ancestors().skip(1) {
        if ancestor.file_name() == base.file_name()
            && ancestor
                .parent()
                .and_then(|p| fs::metadata(p).ok())
                .is_some_and(|m| (m.dev(), m.ino()) == (identity.dev(), identity.ino()))
        {
            return Ok(source.strip_prefix(ancestor).ok());
        }
    }
    Ok(None)
}

fn release_parts(relative: &Path) -> Result<(&str, &Path)> {
    let mut parts = relative.components();
    let id = match parts.next() {
        Some(Component::Normal(id)) => id.to_str().filter(|id| token(id)),
        _ => None,
    }
    .ok_or("invalid release bind")?;
    Ok((id, normal_suffix(parts.as_path())?))
}

fn mounted_release(
    text: &str,
    host_text: &str,
    destination: &Path,
    suffix: &Path,
    root: &Path,
    process_root: &Path,
) -> Result<String> {
    let actual = release_binds::source(
        text,
        host_text,
        destination
            .to_str()
            .ok_or("invalid bind destination encoding")?,
        root,
    )?;
    let (id, actual_suffix) = release_parts(
        actual
            .strip_prefix(root)
            .map_err(|_| "bind outside retained releases")?,
    )?;
    if actual_suffix != suffix {
        return Err("retained bind suffix disagrees".into());
    }
    let retained = fs::metadata(&actual).map_err(|e| format!("retained bind unavailable: {e}"))?;
    let mounted = fs::metadata(
        process_root.join(
            destination
                .strip_prefix("/")
                .map_err(|_| "invalid bind destination")?,
        ),
    )
    .map_err(|e| format!("container bind unavailable: {e}"))?;
    if (retained.dev(), retained.ino()) != (mounted.dev(), mounted.ino()) {
        return Err("retained bind inode disagrees".into());
    }
    Ok(id.to_owned())
}

fn container_protection(
    ids: &[&str],
    root: &Path,
    current: &Path,
) -> Result<(BTreeSet<String>, BTreeSet<String>)> {
    let mut used = BTreeSet::new();
    let mut releases = BTreeSet::new();
    if ids.is_empty() {
        return Ok((used, releases));
    }
    // Docker reports absolute host paths; CLI callers may supply relative roots.
    let cwd = env::current_dir().map_err(|e| e.to_string())?;
    let root = cwd.join(root);
    let current = cwd.join(current);
    let expected: BTreeSet<_> = ids.iter().copied().collect();
    if expected.len() != ids.len() {
        return Err("duplicate container inventory".into());
    }
    let mut args = vec!["inspect"];
    args.extend_from_slice(ids);
    let payload: Value = serde_json::from_str(&command(&args)?)
        .map_err(|e| format!("invalid container inspection: {e}"))?;
    let containers = payload
        .as_array()
        .filter(|v| v.len() == ids.len())
        .ok_or("incomplete container inspection")?;
    let mut seen = BTreeSet::new();
    let mut host_mountinfo = None;
    for container in containers {
        let id = field(container, "Id")?;
        if !expected.contains(id) || !seen.insert(id) {
            return Err("container inspection inventory disagrees".into());
        }
        used.insert(field(container, "Image")?.to_owned());
        let original = field(&container["Config"], "Image")?;
        if original.starts_with("example.invalid/") {
            let (repository, tag) = original
                .rsplit_once(':')
                .ok_or("owned image has no release tag")?;
            if repository.contains('@') || !token(tag) {
                return Err("invalid owned image release tag".into());
            }
            releases.insert(tag.to_owned());
        }
        let labels = container["Config"]
            .get("Labels")
            .ok_or("container inspection missing Labels")?;
        if !labels.is_null() && !labels.is_object() {
            return Err("invalid container labels".into());
        }
        if let Some(origin) = labels.get("id.lv.jolkins.compose-rollback.origin") {
            let origin = origin
                .as_str()
                .filter(|v| token(v))
                .ok_or("invalid rollback origin")?;
            releases.insert(origin.to_owned());
        }
        let mounts = container["Mounts"]
            .as_array()
            .ok_or("container inspection missing Mounts")?;
        let pid = container["State"]["Pid"]
            .as_u64()
            .ok_or("container inspection missing State.Pid")?;
        let running = container["State"]["Running"]
            .as_bool()
            .ok_or("container inspection missing State.Running")?;
        let mut mountinfo = None;
        for mount in mounts {
            if field(mount, "Type")? != "bind" {
                continue;
            }
            let source = Path::new(field(mount, "Source")?);
            let destination = Path::new(field(mount, "Destination")?);
            if !source.is_absolute()
                || !destination.is_absolute()
                || !source
                    .components()
                    .skip(1)
                    .all(|c| matches!(c, Component::Normal(_)))
                || !destination
                    .components()
                    .skip(1)
                    .all(|c| matches!(c, Component::Normal(_)))
            {
                return Err("invalid container bind path".into());
            }
            let (explicit, suffix) = if let Some(suffix) = bind_suffix(source, &current)? {
                (None, normal_suffix(suffix)?)
            } else if let Some(relative) = bind_suffix(source, &root)? {
                let (id, suffix) = release_parts(relative)?;
                (Some(id), suffix)
            } else {
                continue;
            };
            if !running && pid == 0 {
                let id =
                    explicit.ok_or("cannot prove retained binds of a stopped current alias")?;
                fs::metadata(source)
                    .map_err(|e| format!("stopped retained bind unavailable: {e}"))?;
                releases.insert(id.to_owned());
                continue;
            }
            if !running || pid == 0 {
                return Err("container bind process state disagrees".into());
            }
            if mountinfo.is_none() {
                mountinfo = Some(
                    fs::read_to_string(format!("/proc/{pid}/mountinfo"))
                        .map_err(|e| format!("cannot inspect container bind mounts: {e}"))?,
                );
            }
            if host_mountinfo.is_none() {
                host_mountinfo = Some(
                    fs::read_to_string("/proc/self/mountinfo")
                        .map_err(|e| format!("cannot inspect host bind mounts: {e}"))?,
                );
            }
            let actual = mounted_release(
                mountinfo.as_deref().unwrap(),
                host_mountinfo.as_deref().unwrap(),
                destination,
                suffix,
                &fs::canonicalize(&root).map_err(|e| format!("retained root unavailable: {e}"))?,
                &PathBuf::from(format!("/proc/{pid}/root")),
            )?;
            if explicit.is_some_and(|id| id != actual) {
                return Err("explicit retained bind origin disagrees".into());
            }
            releases.insert(actual);
        }
    }
    Ok((used, releases))
}

fn children(root: &Path, include_symlinks: bool) -> Result<Vec<(PathBuf, SystemTime)>> {
    if !root.is_dir() {
        return Ok(Vec::new());
    }
    fs::read_dir(root)
        .map_err(|e| e.to_string())?
        .filter_map(|entry| {
            let path = match entry {
                Ok(entry) => entry.path(),
                Err(error) => return Some(Err(error.to_string())),
            };
            if (!include_symlinks && path.is_symlink()) || !path.is_dir() {
                return None;
            }
            Some(
                fs::metadata(&path)
                    .and_then(|m| m.modified())
                    .map(|mtime| (path, mtime))
                    .map_err(|e| e.to_string()),
            )
        })
        .collect()
}

fn selected_releases(
    root: &Path,
    current: Option<&Path>,
    current_id: &str,
    rollback: Option<&Path>,
    keep: usize,
    container_releases: &BTreeSet<String>,
) -> Result<Vec<PathBuf>> {
    let patterns: Vec<_> = [
        r"^\d{8}T\d{6}Z(?:-.+)?(?:\n)?$",
        r"^(.+?)-\d{8}(?:T\d{4,6}Z?)?(?:-.+)?(?:\n)?$",
        r"^(.+?)-\d{4}-\d{2}-\d{2}(?:-.+)?(?:\n)?$",
    ]
    .iter()
    .map(|p| Regex::new(p).unwrap())
    .collect();
    let mut dirs = children(root, false)?;
    let mut families: BTreeMap<String, Vec<(PathBuf, SystemTime)>> = BTreeMap::new();
    for (path, mtime) in &dirs {
        let id = name(path);
        let family = if patterns[0].is_match(&id) {
            "timestamped".to_owned()
        } else if let Some(capture) = patterns[1..].iter().find_map(|p| p.captures(&id)) {
            let prefix = capture[1].trim_matches('-');
            if prefix.is_empty() {
                id
            } else {
                prefix.to_owned()
            }
        } else {
            "legacy".to_owned()
        };
        families
            .entry(family)
            .or_default()
            .push((path.clone(), *mtime));
    }
    let mut retained = BTreeSet::new();
    for values in families.values_mut() {
        values.sort_by(|a, b| b.1.cmp(&a.1));
        for (path, _) in values.iter().take(keep) {
            retained.insert(path.clone());
            retained.insert(resolved(path));
        }
    }
    let mut protected: BTreeSet<_> = current
        .into_iter()
        .chain(rollback)
        .map(Path::to_owned)
        .collect();
    for id in container_releases {
        let path = root.join(id);
        protected.insert(resolved(&path));
        protected.insert(path);
    }
    let rollback_id = rollback.map(name).unwrap_or_default();
    dirs.sort_by_key(|(_, mtime)| *mtime);
    Ok(dirs
        .into_iter()
        .map(|(path, _)| path)
        .filter(|path| {
            let id = name(path);
            let target = resolved(path);
            id != current_id
                && id != rollback_id
                && !container_releases.contains(&id)
                && !protected.contains(path)
                && !protected.contains(&target)
                && !retained.contains(path)
                && !retained.contains(&target)
        })
        .collect())
}

fn load_state(path: &Path) -> BTreeMap<String, i64> {
    if !path.exists() {
        return BTreeMap::new();
    }
    let payload: Value = match fs::read_to_string(path)
        .map_err(|e| e.to_string())
        .and_then(|s| serde_json::from_str(&s).map_err(|e| e.to_string()))
    {
        Ok(value) => value,
        Err(error) => {
            eprintln!(
                "docker_gc: state reset because {} is unreadable: {error}",
                path.display()
            );
            return BTreeMap::new();
        }
    };
    let Some(images) = payload.get("images").and_then(Value::as_object) else {
        eprintln!(
            "docker_gc: state reset because {} does not contain an images object",
            path.display()
        );
        return BTreeMap::new();
    };
    images
        .iter()
        .filter_map(|(id, value)| {
            let first = value.get("first_seen_unused_at")?;
            let timestamp = first
                .as_i64()
                .or_else(|| first.as_bool().map(i64::from))
                .or_else(|| {
                    first
                        .as_f64()
                        .filter(|v| v.is_finite() && *v >= 0.0 && *v < i64::MAX as f64)
                        .map(|v| v as i64)
                })?;
            (timestamp >= 0).then(|| (id.clone(), timestamp))
        })
        .collect()
}

fn write_state(path: &Path, state: &BTreeMap<String, i64>, now: i64) -> io::Result<()> {
    // Keep the last complete age ledger if a write is interrupted or disk fills.
    // Follow an existing state symlink, preserving its established target.
    let target = if path.is_symlink() {
        fs::canonicalize(path)?
    } else {
        path.to_owned()
    };
    let path = target.as_path();
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(parent)?;
    let images: BTreeMap<_, _> = state
        .iter()
        .map(|(id, time)| (id, json!({"first_seen_unused_at":time})))
        .collect();
    let payload = json!({"version":1,"updated_at":now,"images":images});
    let content = format!("{}\n", serde_json::to_string_pretty(&payload)?);
    let metadata = fs::metadata(path).ok();
    let temporary = parent.join(format!(
        ".{}.{}-{}.tmp",
        name(path),
        process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)?;
    let result = (|| {
        file.write_all(content.as_bytes())?;
        if let Some(metadata) = metadata {
            // Existing host state may be user-owned even when cleanup uses sudo.
            if unsafe { libc::fchown(file.as_raw_fd(), metadata.uid(), metadata.gid()) } != 0 {
                return Err(io::Error::last_os_error());
            }
            file.set_permissions(metadata.permissions())?;
        }
        file.sync_all()?;
        fs::rename(&temporary, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

fn print_list(label: &str, mut values: Vec<String>, limit: usize) {
    values.sort();
    let shown = values.len().min(limit);
    if shown > 0 {
        println!("docker_gc: {label}={}", values[..shown].join(","));
    }
    if shown < values.len() {
        println!("docker_gc: {label}_omitted={}", values.len() - shown);
    }
}

fn run(o: Options) -> Result<bool> {
    let current = fs::canonicalize(&o.current).ok();
    let mut current_id = read_release_id(&o.current.join("release.env"))?;
    if current_id.is_empty() {
        current_id = current.as_deref().map(name).unwrap_or_default();
    }
    let mut candidates = children(&o.releases, true)?;
    candidates.retain(|(path, _)| {
        current.as_deref() != Some(resolved(path).as_path())
            && (current_id.is_empty() || name(path) != current_id)
    });
    candidates.sort_by(|a, b| b.1.cmp(&a.1));
    let rollback = candidates.first().map(|(path, _)| path.as_path());
    let rollback_id = rollback.map(name).unwrap_or_default();
    let mut releases: BTreeSet<_> = [&current_id, &rollback_id]
        .into_iter()
        .filter(|id| !id.is_empty())
        .cloned()
        .collect();
    let all = image_ids(&command(&[
        "image",
        "ls",
        "--all",
        "--no-trunc",
        "--format",
        "{{.ID}}",
    ])?);
    let container_output = command(&["ps", "-aq", "--no-trunc"])?;
    let containers: Vec<_> = lines(&container_output).collect();
    let (used, container_releases) = container_protection(&containers, &o.releases, &o.current)?;
    releases.extend(container_releases.iter().cloned());
    let mut protected = BTreeSet::new();
    if !releases.is_empty() {
        let output = command(&[
            "image",
            "ls",
            "--all",
            "--no-trunc",
            "--format",
            "{{.Repository}}|{{.Tag}}|{{.ID}}",
        ])?;
        for line in lines(&output) {
            let Some((repository, rest)) = line.split_once('|') else {
                continue;
            };
            let Some((tag, image)) = rest.split_once('|') else {
                continue;
            };
            if repository.starts_with("example.invalid/")
                && releases.contains(tag)
                && !image.trim().is_empty()
            {
                protected.insert(image.trim().to_owned());
            }
        }
    }
    let eligible: Vec<_> = all
        .difference(&used)
        .filter(|id| !protected.contains(*id))
        .cloned()
        .collect();
    let existing = load_state(&o.state);
    let selected_paths = selected_releases(
        &o.releases,
        current.as_deref(),
        &current_id,
        rollback,
        o.keep,
        &container_releases,
    )?;
    let selected_release_ids: Vec<_> = selected_paths.iter().map(|p| name(p)).collect();
    let mut deleted_release_ids = Vec::new();
    let mut errors = Vec::new();
    if !o.dry_run {
        for path in selected_paths {
            match fs::remove_dir_all(&path) {
                Ok(()) => deleted_release_ids.push(name(&path)),
                Err(error) => errors.push(format!(
                    "failed to remove release bundle {}: {error}",
                    path.display()
                )),
            }
        }
    }
    let mut next = BTreeMap::new();
    let mut deleted = Vec::new();
    let mut selected = Vec::new();
    let mut newly_tracked = Vec::new();
    for id in &eligible {
        let first = *existing.get(id).unwrap_or(&o.now);
        let age = o.now.saturating_sub(first).max(0);
        if !existing.contains_key(id) {
            newly_tracked.push(id.clone());
        }
        if existing.contains_key(id) && age >= o.grace {
            selected.push(id.clone());
            if o.dry_run {
                continue;
            }
            match command(&["image", "rm", "--force", id]) {
                Ok(_) => deleted.push(id.clone()),
                Err(error) => {
                    errors.push(error);
                    next.insert(id.clone(), first);
                }
            }
        } else {
            next.insert(id.clone(), first);
        }
    }
    if !o.dry_run {
        if let Err(error) = write_state(&o.state, &next, o.now) {
            errors.push(format!(
                "failed to write state file {}: {error}",
                o.state.display()
            ));
        }
        if let Err(error) = command(&[
            "builder",
            "prune",
            "-af",
            "--filter",
            &format!("until={}", o.cache_until),
        ]) {
            errors.push(error);
        }
    }
    println!(
        "docker_gc: mode={} current_release={} rollback_release={} used_images={} protected_images={} eligible_images={} tracked_images={} selected_image_count={} deleted_images={} release_keep_per_family={} selected_release_count={} deleted_releases={}",
        if o.dry_run { "preview" } else { "apply" },
        if current_id.is_empty() {
            "-"
        } else {
            &current_id
        },
        if rollback_id.is_empty() {
            "-"
        } else {
            &rollback_id
        },
        used.len(),
        protected.len(),
        eligible.len(),
        next.len(),
        selected.len(),
        deleted.len(),
        o.keep,
        selected_release_ids.len(),
        deleted_release_ids.len()
    );
    for (label, values) in [
        ("newly_tracked", newly_tracked),
        ("deleted", deleted),
        ("selected_images", selected),
        ("selected_releases", selected_release_ids),
        ("deleted_releases", deleted_release_ids),
    ] {
        print_list(label, values, o.limit);
    }
    println!(
        "docker_gc: build_cache_{}=until={}",
        if o.dry_run { "preview" } else { "pruned" },
        o.cache_until
    );
    for error in &errors {
        eprintln!("docker_gc: {error}");
    }
    Ok(errors.is_empty())
}

fn main() {
    match run(options()) {
        Ok(true) => {}
        Ok(false) => process::exit(1),
        Err(error) => {
            eprintln!("docker_gc: {error}");
            process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn escaped(path: &Path) -> String {
        path.to_str()
            .unwrap()
            .replace('\\', "\\134")
            .replace(' ', "\\040")
            .replace('\t', "\\011")
            .replace('\n', "\\012")
    }

    fn line(device: &str, root: &Path, destination: &Path) -> String {
        format!(
            "1 0 {device} {} {} rw - ext4 /dev/fixture rw\n",
            escaped(root),
            escaped(destination)
        )
    }

    #[test]
    fn retained_mount_identity_across_host_filesystems_and_replacement() {
        let temp = tempfile::tempdir().unwrap();
        let host = temp.path().join("host space");
        let releases = host.join("releases");
        let actual = releases.join("old/config\twith\\escape\n");
        fs::create_dir_all(actual.parent().unwrap()).unwrap();
        fs::write(&actual, "retained").unwrap();
        let process_root = temp.path().join("process");
        fs::create_dir_all(process_root.join("app")).unwrap();
        // A hard link models the mounted inode surviving replacement of its path.
        fs::hard_link(&actual, process_root.join("app/config")).unwrap();
        let suffix = Path::new("config\twith\\escape\n");
        let destination = Path::new("/app/config");
        let container = line(
            "8:2",
            Path::new("/releases/old").join(suffix).as_path(),
            destination,
        );
        let host_info = line("8:2", Path::new("/"), &host);
        assert_eq!(
            mounted_release(
                &container,
                &host_info,
                destination,
                suffix,
                &releases,
                &process_root
            )
            .unwrap(),
            "old"
        );
        // The ordinary root-filesystem mapping has the same retained identity.
        assert_eq!(
            mounted_release(
                &line("8:1", &actual, destination),
                &line("8:1", Path::new("/"), Path::new("/")),
                destination,
                suffix,
                &releases,
                &process_root
            )
            .unwrap(),
            "old"
        );
        fs::rename(&actual, actual.with_extension("unlinked")).unwrap();
        fs::write(&actual, "replacement").unwrap();
        assert!(
            mounted_release(
                &container,
                &host_info,
                destination,
                suffix,
                &releases,
                &process_root
            )
            .unwrap_err()
            .contains("inode")
        );
        fs::remove_file(&actual).unwrap();
        assert!(
            mounted_release(
                &container,
                &host_info,
                destination,
                suffix,
                &releases,
                &process_root
            )
            .unwrap_err()
            .contains("unavailable")
        );
    }

    #[test]
    fn unproved_mount_information_never_selects_a_release() {
        let temp = tempfile::tempdir().unwrap();
        let releases = temp.path().join("releases");
        let actual = releases.join("old/config");
        fs::create_dir_all(actual.parent().unwrap()).unwrap();
        fs::write(&actual, "retained").unwrap();
        let process_root = temp.path().join("process");
        fs::create_dir_all(process_root.join("app")).unwrap();
        fs::hard_link(&actual, process_root.join("app/config")).unwrap();
        let destination = Path::new("/app/config");
        let suffix = Path::new("config");
        let valid = line("8:1", &actual, destination);
        let host = line("8:1", Path::new("/"), Path::new("/"));
        for (container, host_info, wanted) in [
            (String::new(), host.clone(), suffix),
            (valid.repeat(2), host.clone(), suffix),
            (
                valid.clone(),
                line("8:2", Path::new("/"), Path::new("/")),
                suffix,
            ),
            (valid.clone(), host.clone(), Path::new("wrong")),
            (
                line("8:1", Path::new("/outside/config"), destination),
                host.clone(),
                suffix,
            ),
            (valid.clone(), "malformed\n".into(), suffix),
            (
                valid.replace("/app/config", "/app/config\\099"),
                host.clone(),
                suffix,
            ),
        ] {
            assert!(
                mounted_release(
                    &container,
                    &host_info,
                    destination,
                    wanted,
                    &releases,
                    &process_root
                )
                .is_err()
            );
        }
        // Prefix matches must stop at path components, and multiple host aliases fail closed.
        assert!(
            mounted_release(
                &valid,
                &line("8:1", &releases.join("old-other"), temp.path()),
                destination,
                suffix,
                &releases,
                &process_root
            )
            .is_err()
        );
        let alias = releases.join("other/config");
        let second = line("8:1", &actual, &alias);
        assert!(
            mounted_release(
                &valid,
                &(host + &second),
                destination,
                suffix,
                &releases,
                &process_root
            )
            .is_err()
        );
    }
}
