//! Executable-only access releases. The existing Android mutation owner owns the transaction.
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{self, Read, Write},
    os::unix::fs::{PermissionsExt, symlink},
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
fn hash(path: &Path) -> Result<String> {
    let mut input = fs::File::open(path)?;
    let mut digest = Sha256::new();
    let mut buffer = [0; 65536];
    loop {
        let n = input.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        digest.update(&buffer[..n]);
    }
    Ok(format!("{:x}", digest.finalize()))
}
fn binaries(component: &str) -> Result<&'static [&'static str]> {
    match component {
        "ssh" => Ok(&["dropbearmulti"]),
        "vpn" => Ok(&["tailscale", "tailscaled"]),
        _ => Err("unsupported access component".into()),
    }
}
fn entries(component: &str) -> Result<&'static [&'static str]> {
    match component {
        "ssh" => Ok(&["dropbearmulti", "dropbear", "dropbearkey", "dbclient"]),
        "vpn" => binaries(component),
        _ => Err("unsupported access component".into()),
    }
}
fn sync_dir(path: &Path) -> Result<()> {
    fs::File::open(path)?.sync_all()?;
    Ok(())
}
fn directory(path: &Path) -> Result<()> {
    if !fs::symlink_metadata(path)?.file_type().is_dir() {
        return Err("access directory must not be a symlink".into());
    }
    Ok(())
}
fn owner_live(record: &Value) -> Result<bool> {
    let pid = u32::try_from(record["pid"].as_u64().ok_or("invalid owner PID")?)?;
    let lock = Path::new(record["lock"].as_str().ok_or("missing mutation lock")?);
    if !lock.is_absolute() || record["lockOwner"].as_str().is_none() {
        return Err("invalid mutation lock".into());
    }
    let read_identity = match identity(pid) {
        Ok(value) => Some(value),
        Err(error)
            if error
                .downcast_ref::<io::Error>()
                .is_some_and(|e| e.kind() == io::ErrorKind::NotFound) =>
        {
            None
        }
        Err(error) => return Err(error),
    };
    let lock_owner = match fs::read_to_string(lock.join("owner")) {
        Ok(value) => Some(value),
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(error) => return Err(error.into()),
    };
    Ok(read_identity.as_deref() == record["owner"].as_str()
        && lock_owner.as_deref() == record["lockOwner"].as_str())
}
fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    let parent = path.parent().ok_or("missing parent")?;
    let mut temporary = tempfile::NamedTempFile::new_in(parent)?;
    temporary.write_all(bytes)?;
    temporary.as_file().sync_all()?;
    temporary.persist(path)?;
    sync_dir(parent)
}
fn link_atomic(path: &Path, target: &Path) -> Result<()> {
    let parent = path.parent().ok_or("missing parent")?;
    let temporary = tempfile::Builder::new()
        .prefix(".link-")
        .tempdir_in(parent)?;
    let link = temporary.path().join("link");
    symlink(target, &link)?;
    fs::rename(link, path)?;
    sync_dir(parent)
}
fn target(root: &Path, name: &str) -> Result<Option<String>> {
    match fs::read_link(root.join(name)) {
        Ok(path) => {
            let text = path.to_str().ok_or("invalid release path")?;
            let id = text
                .strip_prefix("releases/")
                .ok_or("release outside owned directory")?;
            if id.is_empty() || !id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
                return Err("invalid release identity".into());
            }
            Ok(Some(text.into()))
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}
fn identity(pid: u32) -> Result<String> {
    #[cfg(target_os = "macos")]
    {
        let output = Command::new("ps")
            .args(["-p", &pid.to_string(), "-o", "lstart="])
            .output()?;
        if !output.status.success() || output.stdout.is_empty() {
            return Err(io::Error::new(io::ErrorKind::NotFound, "owner unavailable").into());
        }
        Ok(format!(
            "{pid}:{}",
            String::from_utf8(output.stdout)?.trim()
        ))
    }
    #[cfg(not(target_os = "macos"))]
    {
        let stat = fs::read_to_string(format!("/proc/{pid}/stat"))?;
        let fields: Vec<_> = stat
            .rsplit_once(") ")
            .ok_or("invalid owner identity")?
            .1
            .split_whitespace()
            .collect();
        if fields.first() == Some(&"Z") {
            return Err(io::Error::new(io::ErrorKind::NotFound, "owner stopped").into());
        }
        let start = fields.get(19).ok_or("missing owner start")?;
        Ok(format!(
            "{pid}:{start}:{}",
            fs::read_to_string("/proc/sys/kernel/random/boot_id")?.trim()
        ))
    }
}
fn journal(root: &Path) -> Result<Option<Value>> {
    if let Ok(meta) = fs::symlink_metadata(root.join("access-update.json")) {
        if !meta.is_file() {
            return Err("update journal must be a regular file".into());
        }
    }
    match fs::read(root.join("access-update.json")) {
        Ok(bytes) => {
            let value: Value = serde_json::from_slice(&bytes)?;
            for key in ["previous", "candidate"] {
                let text = value[key].as_str().ok_or("invalid update journal")?;
                let id = text
                    .strip_prefix("releases/")
                    .ok_or("invalid update target")?;
                if id.is_empty() || !id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
                    return Err("invalid update target".into());
                }
            }
            if value["owner"].as_str().is_none() || value["pid"].as_u64().is_none() {
                return Err("invalid update owner".into());
            }
            Ok(Some(value))
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}
fn validate(root: &Path, generation: &str, component: &str) -> Result<()> {
    let dir = root.join(generation);
    for path in [
        root.to_path_buf(),
        root.join("releases"),
        dir.clone(),
        dir.join("bin"),
    ] {
        directory(&path)?;
    }
    let manifest_path = dir.join("executables.json");
    if !fs::symlink_metadata(&manifest_path)?.is_file() {
        return Err("release manifest must be a regular file".into());
    }
    let manifest: Value = serde_json::from_slice(&fs::read(manifest_path)?)?;
    for name in binaries(component)? {
        let path = dir.join("bin").join(name);
        let meta = fs::symlink_metadata(&path)?;
        if !meta.is_file()
            || meta.len() == 0
            || meta.permissions().mode() & 0o111 == 0
            || manifest[*name].as_str() != Some(&hash(&path)?)
        {
            return Err("incomplete access generation".into());
        }
    }
    if component == "ssh" {
        for name in ["dropbear", "dropbearkey", "dbclient"] {
            if fs::read_link(dir.join("bin").join(name))? != Path::new("dropbearmulti") {
                return Err("invalid Dropbear alias".into());
            }
        }
    }
    Ok(())
}
fn finish_generation(stage: &Path, component: &str) -> Result<()> {
    fs::set_permissions(stage, fs::Permissions::from_mode(0o755))?;
    let mut manifest = json!({});
    for name in binaries(component)? {
        let path = stage.join("bin").join(name);
        if fs::metadata(&path)?.len() == 0 {
            return Err("empty access executable".into());
        }
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755))?;
        fs::File::open(&path)?.sync_all()?;
        manifest[*name] = json!(hash(&path)?);
        #[cfg(target_os = "android")]
        {
            let _ = Command::new("chcon")
                .args(["u:object_r:shell_data_file:s0"])
                .arg(&path)
                .status();
        }
    }
    if component == "ssh" {
        for name in ["dropbear", "dropbearkey", "dbclient"] {
            symlink("dropbearmulti", stage.join("bin").join(name))?;
        }
    }
    write_atomic(
        &stage.join("executables.json"),
        &serde_json::to_vec(&manifest)?,
    )?;
    sync_dir(&stage.join("bin"))?;
    sync_dir(stage)
}
fn legacy(root: &Path, component: &str) -> Result<String> {
    if let Some(current) = target(root, "current")? {
        validate(root, &current, component)?;
        return Ok(current);
    }
    let stage = tempfile::Builder::new()
        .prefix(".stage-")
        .tempdir_in(root.join("releases"))?;
    fs::create_dir(stage.path().join("bin"))?;
    for name in binaries(component)? {
        fs::copy(
            root.join("bin").join(name),
            stage.path().join("bin").join(name),
        )?;
    }
    finish_generation(stage.path(), component)?;
    let generation = format!(
        "releases/legacy-{}",
        hash(&stage.path().join("executables.json"))?
    );
    if !root.join(&generation).exists() {
        fs::rename(stage.path(), root.join(&generation))?;
        sync_dir(&root.join("releases"))?;
    }
    validate(root, &generation, component)?;
    link_atomic(&root.join("current"), Path::new(&generation))?;
    Ok(generation)
}
fn clear_journal(root: &Path) -> Result<()> {
    fs::remove_file(root.join("access-update.json"))?;
    sync_dir(root)
}
fn pending(root: &Path) -> Result<bool> {
    let Some(record) = journal(root)? else {
        return Ok(false);
    };
    Ok(target(root, "confirmed")?.as_deref() != record["candidate"].as_str())
}
fn recover(root: &Path, component: &str, force: bool) -> Result<()> {
    let Some(record) = journal(root)? else {
        return Ok(());
    };
    let candidate = record["candidate"].as_str().unwrap();
    if target(root, "confirmed")?.as_deref() == Some(candidate) {
        validate(root, candidate, component)?;
        return clear_journal(root);
    }
    let live = owner_live(&record)?;
    if force && !live {
        return Err("rollback no longer owns the access update".into());
    }
    if !force && live {
        return Ok(());
    }
    let previous = record["previous"].as_str().unwrap();
    validate(root, previous, component)?;
    link_atomic(&root.join("current"), Path::new(previous))?;
    clear_journal(root)
}
fn install(
    root: &Path,
    component: &str,
    archive: &Path,
    expected: &str,
    owner_pid: u32,
    lock: &str,
    activate: bool,
) -> Result<()> {
    if expected.len() != 64
        || !expected.bytes().all(|b| b.is_ascii_hexdigit())
        || hash(archive)? != expected
    {
        return Err("access artifact checksum mismatch".into());
    }
    let owner = identity(owner_pid)?;
    let lock_owner = fs::read_to_string(Path::new(lock).join("owner"))?;
    if lock_owner.trim().is_empty() {
        return Err("missing mutation owner".into());
    }
    fs::create_dir_all(root)?;
    directory(root)?;
    for name in ["releases", "bin"] {
        let path = root.join(name);
        if fs::symlink_metadata(&path).is_err() {
            fs::create_dir(&path)?;
        }
        directory(&path)?;
    }
    recover(root, component, false)?;
    if journal(root)?.is_some() {
        return Err("access update already active".into());
    }
    let candidate = format!("releases/{expected}");
    if !root.join(&candidate).exists() {
        let stage = tempfile::Builder::new()
            .prefix(".stage-")
            .tempdir_in(root.join("releases"))?;
        fs::create_dir(stage.path().join("bin"))?;
        // Extract only named executable bytes: archive links and paths never reach the filesystem.
        let listing = Command::new("tar").arg("-tf").arg(archive).output()?;
        if !listing.status.success() {
            return Err("invalid access archive".into());
        }
        let listing = String::from_utf8(listing.stdout)?;
        for name in binaries(component)? {
            let plain = format!("bin/{name}");
            let dotted = format!("./{plain}");
            let matches: Vec<_> = listing
                .lines()
                .filter(|line| *line == plain || *line == dotted)
                .collect();
            if matches.len() != 1 {
                return Err("missing or duplicate access executable".into());
            }
            let output = fs::File::create(stage.path().join(&plain))?;
            let status = Command::new("tar")
                .arg("-xOf")
                .arg(archive)
                .arg(matches[0])
                .stdout(output)
                .stderr(Stdio::null())
                .status()?;
            if !status.success() {
                return Err("access extraction failed".into());
            }
        }
        finish_generation(stage.path(), component)?;
        for name in binaries(component)? {
            let mut probe = Command::new(stage.path().join("bin").join(name));
            if component == "ssh" {
                probe.args(["dropbear", "-V"]);
            } else if *name == "tailscale" {
                probe.arg("version");
            } else {
                probe.arg("--version");
            }
            if !probe
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()?
                .success()
            {
                return Err("candidate executable rejected".into());
            }
        }
        fs::rename(stage.path(), root.join(&candidate))?;
        sync_dir(&root.join("releases"))?;
    }
    validate(root, &candidate, component)?;
    if !activate {
        link_atomic(&root.join("staged"), Path::new(&candidate))?;
        println!(
            "__PIXEL_RELEASE_META__ current_path={} previous_target= installed_target={}",
            root.join("current").display(),
            root.join(&candidate).display()
        );
        return Ok(());
    }
    // A fresh bootstrap has no old access to preserve; its complete candidate is the baseline.
    let previous = if let Some(current) = target(root, "current")? {
        validate(root, &current, component)?;
        current
    } else if binaries(component)?
        .iter()
        .all(|name| root.join("bin").join(name).exists())
    {
        legacy(root, component)?
    } else if target(root, "current")?.is_none()
        && entries(component)?
            .iter()
            .all(|name| fs::symlink_metadata(root.join("bin").join(name)).is_err())
    {
        link_atomic(&root.join("current"), Path::new(&candidate))?;
        candidate.clone()
    } else {
        return Err("incomplete existing access installation".into());
    };
    if target(root, "confirmed")?.is_none() {
        link_atomic(&root.join("confirmed"), Path::new(&previous))?;
    }
    if target(root, "confirmed")?.as_deref() != Some(&previous) {
        return Err("current generation is not confirmed".into());
    }
    for name in entries(component)? {
        link_atomic(
            &root.join("bin").join(name),
            Path::new(&format!("../current/bin/{name}")),
        )?;
        if hash(&root.join("bin").join(name))?
            != hash(&root.join(&previous).join("bin").join(name))?
        {
            return Err("stable access path mismatch".into());
        }
    }
    if candidate != previous {
        write_atomic(
            &root.join("access-update.json"),
            &serde_json::to_vec(
                &json!({"previous":previous,"candidate":candidate,"pid":owner_pid,"owner":owner,"lock":lock,"lockOwner":lock_owner}),
            )?,
        )?;
        if let Err(error) = link_atomic(&root.join("current"), Path::new(&candidate)) {
            recover(root, component, true)?;
            return Err(error);
        }
    }
    println!(
        "__PIXEL_RELEASE_META__ current_path={} previous_target={} installed_target={}",
        root.join("current").display(),
        root.join(previous).display(),
        root.join(candidate).display()
    );
    Ok(())
}
fn confirm(root: &Path, component: &str) -> Result<()> {
    if let Some(record) = journal(root)? {
        if !owner_live(&record)? {
            return Err("access update owner changed before confirmation".into());
        }
        let candidate = record["candidate"].as_str().unwrap();
        if target(root, "current")?.as_deref() != Some(candidate) {
            return Err("candidate changed before confirmation".into());
        }
        validate(root, candidate, component)?;
        link_atomic(
            &root.join("previous"),
            Path::new(record["previous"].as_str().unwrap()),
        )?;
        link_atomic(&root.join("confirmed"), Path::new(candidate))?;
        clear_journal(root)?;
    }
    Ok(())
}
fn prune(root: &Path, component: &str, process_root: &Path) -> Result<()> {
    if journal(root)?.is_some() {
        return Ok(());
    }
    let retained = [
        target(root, "current")?,
        target(root, "confirmed")?,
        target(root, "previous")?,
        target(root, "staged")?,
    ];
    // Without process-inode evidence, retaining an old generation is safer than deleting it.
    let Ok(processes) = fs::read_dir(process_root) else {
        return Ok(());
    };
    let mut executing = Vec::new();
    for process in processes {
        let Ok(process) = process else {
            return Ok(());
        };
        if !process
            .file_name()
            .to_string_lossy()
            .bytes()
            .all(|b| b.is_ascii_digit())
        {
            continue;
        }
        match fs::read_link(process.path().join("exe")) {
            Ok(path) => executing.push(path),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(_) => return Ok(()),
        }
    }
    for entry in fs::read_dir(root.join("releases"))? {
        let entry = entry?;
        if !entry.file_type()?.is_dir() {
            continue;
        }
        let generation = format!("releases/{}", entry.file_name().to_string_lossy());
        if retained.iter().flatten().any(|x| *x == generation)
            || executing.iter().any(|p| p.starts_with(entry.path()))
        {
            continue;
        }
        if entry.file_name().to_string_lossy().starts_with(".stage-")
            || validate(root, &generation, component).is_ok()
        {
            fs::remove_dir_all(entry.path())?;
        }
    }
    sync_dir(&root.join("releases"))
}
pub fn main() -> i32 {
    let argv: Vec<_> = std::env::args().skip(2).collect();
    let result = (|| -> Result<()> {
        let operation = argv.first().ok_or("missing access operation")?;
        let root = PathBuf::from(argv.get(1).ok_or("missing access root")?);
        if !root.is_absolute()
            || root
                .components()
                .any(|c| matches!(c, std::path::Component::ParentDir))
        {
            return Err("access root must be an absolute owned path".into());
        }
        let component = argv.get(2).ok_or("missing access component")?;
        binaries(component)?;
        if matches!(operation.as_str(), "install" | "stage") && !root.exists() {
            fs::create_dir_all(&root)?;
        }
        directory(&root)?;
        let root = fs::canonicalize(root)?;
        match operation.as_str() {
            "install" | "stage" if argv.len() == 7 => install(
                &root,
                component,
                Path::new(&argv[3]),
                &argv[4],
                argv[5].parse()?,
                &argv[6],
                operation == "install",
            ),
            "recover" if argv.len() == 3 => recover(&root, component, false),
            "rollback" if argv.len() == 3 => {
                let active = journal(&root)?.is_some_and(|record| {
                    target(&root, "current").ok().flatten().as_deref()
                        == record["candidate"].as_str()
                        && target(&root, "confirmed").ok().flatten().as_deref()
                            != record["candidate"].as_str()
                });
                recover(&root, component, true)?;
                println!("restart_required={active}");
                Ok(())
            }
            "confirm" if argv.len() == 3 => confirm(&root, component),
            "pending" if argv.len() == 3 => {
                println!("pending={}", pending(&root)?);
                Ok(())
            }
            "prune" if argv.len() == 3 => prune(&root, component, Path::new("/proc")),
            _ => Err("invalid access operation".into()),
        }
    })();
    match result {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("Access release failed: {error}");
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{finish_generation, prune, validate};
    use std::{
        fs,
        io::ErrorKind,
        path::{Path, PathBuf},
        sync::atomic::{AtomicU64, Ordering},
    };

    static NEXT: AtomicU64 = AtomicU64::new(0);

    struct Scratch {
        base: PathBuf,
        root: PathBuf,
        processes: PathBuf,
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.base);
        }
    }

    fn scratch() -> Scratch {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let base =
            std::env::temp_dir().join(format!("ops-access-prune-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(base.join("vpn/releases")).unwrap();
        fs::create_dir_all(base.join("vpn/bin")).unwrap();
        fs::create_dir_all(base.join("proc")).unwrap();
        let base = fs::canonicalize(base).unwrap();
        Scratch {
            root: base.join("vpn"),
            processes: base.join("proc"),
            base,
        }
    }

    fn eligible(root: &Path, name: &str) -> PathBuf {
        let dir = root.join("releases").join(name);
        fs::create_dir_all(dir.join("bin")).unwrap();
        for bin in ["tailscale", "tailscaled"] {
            fs::write(dir.join("bin").join(bin), format!("{name}:{bin}")).unwrap();
        }
        finish_generation(&dir, "vpn").unwrap();
        validate(root, &format!("releases/{name}"), "vpn").unwrap();
        dir
    }

    fn protect(root: &Path, link: &str, name: &str) {
        std::os::unix::fs::symlink(format!("releases/{name}"), root.join(link)).unwrap();
    }

    fn hold(processes: &Path, pid: &str, binary: &Path) {
        let dir = processes.join(pid);
        fs::create_dir_all(&dir).unwrap();
        std::os::unix::fs::symlink(fs::canonicalize(binary).unwrap(), dir.join("exe")).unwrap();
    }

    #[test]
    fn complete_view_deletes_eligible_generation() {
        let scratch = scratch();
        let old = eligible(&scratch.root, "gen-old");
        prune(&scratch.root, "vpn", &scratch.processes).unwrap();
        assert!(!old.exists());
    }

    #[test]
    fn held_exe_retains_generation_until_the_entry_is_removed() {
        let scratch = scratch();
        let held = eligible(&scratch.root, "gen-held");
        let old = eligible(&scratch.root, "gen-old");
        hold(&scratch.processes, "100", &held.join("bin/tailscaled"));
        prune(&scratch.root, "vpn", &scratch.processes).unwrap();
        assert!(held.exists());
        assert!(!old.exists());
        fs::remove_dir_all(scratch.processes.join("100")).unwrap();
        prune(&scratch.root, "vpn", &scratch.processes).unwrap();
        assert!(!held.exists());
    }

    #[test]
    fn missing_exe_enoent_still_deletes_eligible_generation() {
        let scratch = scratch();
        let old = eligible(&scratch.root, "gen-old");
        fs::create_dir(scratch.processes.join("50")).unwrap();
        assert_eq!(
            fs::read_link(scratch.processes.join("50/exe"))
                .unwrap_err()
                .kind(),
            ErrorKind::NotFound
        );
        prune(&scratch.root, "vpn", &scratch.processes).unwrap();
        assert!(!old.exists());
    }

    #[test]
    fn missing_process_root_retains_every_generation() {
        let scratch = scratch();
        let old = eligible(&scratch.root, "gen-old");
        let other = eligible(&scratch.root, "gen-other");
        prune(&scratch.root, "vpn", &scratch.base.join("missing-proc")).unwrap();
        assert!(old.exists());
        assert!(other.exists());
    }

    #[test]
    fn regular_file_exe_retains_every_generation() {
        let scratch = scratch();
        let held = eligible(&scratch.root, "gen-held");
        let old = eligible(&scratch.root, "gen-old");
        hold(&scratch.processes, "100", &held.join("bin/tailscaled"));
        fs::create_dir(scratch.processes.join("9")).unwrap();
        fs::write(scratch.processes.join("9/exe"), b"regular").unwrap();
        assert_eq!(
            fs::read_link(scratch.processes.join("9/exe"))
                .unwrap_err()
                .kind(),
            ErrorKind::InvalidInput
        );
        prune(&scratch.root, "vpn", &scratch.processes).unwrap();
        assert!(held.exists());
        assert!(old.exists());
    }

    #[test]
    fn four_named_targets_stay_while_unlinked_generation_deletes() {
        let scratch = scratch();
        let protected = [
            ("current", "keep-current"),
            ("confirmed", "keep-confirmed"),
            ("previous", "keep-previous"),
            ("staged", "keep-staged"),
        ];
        let dirs: Vec<_> = protected
            .iter()
            .map(|(link, name)| {
                let dir = eligible(&scratch.root, name);
                protect(&scratch.root, link, name);
                dir
            })
            .collect();
        let old = eligible(&scratch.root, "gen-old");
        prune(&scratch.root, "vpn", &scratch.processes).unwrap();
        assert!(dirs.iter().all(|dir| dir.exists()));
        assert!(!old.exists());
    }
}
