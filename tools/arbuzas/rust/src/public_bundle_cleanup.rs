//! Delete superseded public bundles after full deployment validation.
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
};

type Result<T = ()> = std::result::Result<T, String>;

fn safe_directory(path: &Path) -> Result<bool> {
    for parent in path.ancestors() {
        match fs::symlink_metadata(parent) {
            Ok(meta) if !meta.is_dir() || meta.file_type().is_symlink() => {
                return Err(format!("unsafe bundle directory: {}", parent.display()));
            }
            Ok(_) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("read bundle directory {}: {e}", parent.display())),
        }
    }
    Ok(path.is_dir())
}

fn directories(root: &Path) -> Result<Vec<PathBuf>> {
    if !safe_directory(root)? {
        return Ok(Vec::new());
    }
    let mut entries = Vec::new();
    for entry in fs::read_dir(root).map_err(|e| format!("read bundle versions: {e}"))? {
        let entry = entry.map_err(|e| format!("read bundle version: {e}"))?;
        let meta = entry
            .file_type()
            .map_err(|e| format!("read bundle version type: {e}"))?;
        if meta.is_symlink() {
            // The former shutil owner refuses directory symlinks. Refuse them
            // before any deletion, including dangling links with unknown state.
            return Err(format!(
                "unsafe bundle version link: {}",
                entry.path().display()
            ));
        }
        if meta.is_dir() {
            entries.push(entry.path());
        }
    }
    entries.sort();
    Ok(entries)
}

fn cleanup(workload: &str, root: &Path) -> Result {
    let name = format!("{workload}_bot");
    let versions = if workload == "satiksme" {
        root.join("bundles")
    } else {
        root.to_owned()
    };
    if !safe_directory(root)? {
        println!(
            "public bundle cleanup target={name} result=skipped reason=missing-active-no-versions"
        );
        return Ok(());
    }
    let _publication =
        publication_lock(root).map_err(|e| format!("acquire bundle cleanup lock: {e}"))?;
    let active = root.join("active.json");
    let meta = match fs::symlink_metadata(&active) {
        Ok(meta) => Some(meta),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => {
            return Err(format!(
                "public bundle cleanup target={name} failed to read active version: {e}"
            ));
        }
    };
    if meta
        .as_ref()
        .is_some_and(|m| !m.is_file() || m.file_type().is_symlink())
    {
        return Err(format!(
            "public bundle cleanup target={name} failed: unsafe active pointer"
        ));
    }
    let entries = directories(&versions)?;
    let absent = if meta.is_none() {
        Some("missing")
    } else {
        None
    };
    let bytes = if absent.is_none() {
        fs::read(&active).map_err(|e| {
            format!("public bundle cleanup target={name} failed to read active version: {e}")
        })?
    } else {
        Vec::new()
    };
    let version = if absent.is_some() {
        String::new()
    } else {
        let value: Value = serde_json::from_slice(&bytes).map_err(|e| {
            format!("public bundle cleanup target={name} failed to read active version: {e}")
        })?;
        let object = value.as_object().ok_or_else(|| {
            format!(
                "public bundle cleanup target={name} failed to read active version: not an object"
            )
        })?;
        match object.get("version") {
            None => String::new(),
            Some(Value::String(s)) => s.trim().to_owned(),
            // Existing pointers use strings. Scalar formatting preserves the
            // former owner; compound or traversing identities fail closed.
            Some(Value::Null) => "None".into(),
            Some(Value::Bool(true)) => "True".into(),
            Some(Value::Bool(false)) => "False".into(),
            Some(Value::Number(n)) => n.to_string(),
            _ => {
                return Err(format!(
                    "public bundle cleanup target={name} failed: invalid active version"
                ));
            }
        }
    };
    if version.is_empty() {
        let reason = absent.unwrap_or("empty");
        if !entries.is_empty() {
            let names: Vec<_> = entries
                .iter()
                .take(5)
                .map(|p| p.file_name().unwrap().to_string_lossy())
                .collect();
            return Err(format!(
                "public bundle cleanup target={name} failed: {reason} active while version dirs exist: {names:?}"
            ));
        }
        println!(
            "public bundle cleanup target={name} result=skipped reason={reason}-active-no-versions"
        );
        return Ok(());
    }
    if version == "." || version == ".." || version.contains('/') {
        return Err(format!(
            "public bundle cleanup target={name} failed: invalid active version"
        ));
    }
    if !safe_directory(&versions)? {
        println!("public bundle cleanup target={name} result=skipped reason=missing-version-root");
        return Ok(());
    }
    if !safe_directory(&versions.join(&version))? {
        return Err(format!(
            "public bundle cleanup target={name} failed: active version directory is missing: {version}"
        ));
    }
    let mut removed = 0;
    for path in entries {
        if path.file_name().is_some_and(|n| n == version.as_str()) {
            continue;
        }
        // Publishers atomically replace this pointer. Stop if publication or
        // ownership changed during cleanup; never continue on unknown state.
        let meta =
            fs::symlink_metadata(&active).map_err(|e| format!("read active pointer: {e}"))?;
        if !meta.is_file()
            || meta.file_type().is_symlink()
            || fs::read(&active).map_err(|e| format!("read active pointer: {e}"))? != bytes
        {
            return Err(format!(
                "public bundle cleanup target={name} failed: active pointer changed during cleanup"
            ));
        }
        safe_directory(&path)?;
        fs::remove_dir_all(&path).map_err(|e| {
            format!(
                "public bundle cleanup target={name} failed to remove {}: {e}",
                path.display()
            )
        })?;
        removed += 1;
    }
    println!("public bundle cleanup target={name} active={version} removed={removed}");
    Ok(())
}

pub fn run(args: &[String]) -> Result {
    if args.is_empty() || !args.len().is_multiple_of(2) {
        return Err("bundle-cleanup requires train|satiksme ABSOLUTE_ROOT pairs".into());
    }
    // Validate every requested boundary before any deletion.
    for pair in args.chunks_exact(2) {
        if !["train", "satiksme"].contains(&pair[0].as_str()) || !Path::new(&pair[1]).is_absolute()
        {
            return Err("invalid bundle cleanup target".into());
        }
    }
    for pair in args.chunks_exact(2) {
        cleanup(&pair[0], Path::new(&pair[1]))?;
    }
    Ok(())
}

fn publication_lock(root: &Path) -> std::io::Result<std::fs::File> {
    use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
    let path = root.join(".bundle-publication.lock");
    let file = match std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create_new(true)
        .mode(0o644)
        .open(&path)
    {
        Ok(file) => {
            file.set_permissions(std::fs::Permissions::from_mode(0o644))?;
            file
        }
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
            let metadata = std::fs::symlink_metadata(&path)?;
            if !metadata.is_file() || metadata.file_type().is_symlink() {
                return Err(std::io::Error::other("unsafe bundle publication lock"));
            }
            #[cfg(target_os = "linux")]
            const FLAGS: i32 = 0x20800; // O_NOFOLLOW | O_NONBLOCK, installed fcntl headers.
            #[cfg(target_os = "macos")]
            const FLAGS: i32 = 0x104;
            let file = std::fs::OpenOptions::new()
                .read(true)
                .custom_flags(FLAGS)
                .open(&path)?;
            let opened = file.metadata()?;
            if !opened.is_file() || (metadata.dev(), metadata.ino()) != (opened.dev(), opened.ino())
            {
                return Err(std::io::Error::other("bundle publication lock changed"));
            }
            file
        }
        Err(e) => return Err(e),
    };
    file.lock()?;
    let current = std::fs::symlink_metadata(&path)?;
    let opened = file.metadata()?;
    if !current.is_file()
        || current.file_type().is_symlink()
        || (current.dev(), current.ino()) != (opened.dev(), opened.ino())
    {
        return Err(std::io::Error::other("bundle publication lock changed"));
    }
    Ok(file)
}
