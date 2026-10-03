//! Resolve a live bind's retained source through the host's filesystem mounts.
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};
type Result<T> = std::result::Result<T, String>;
fn mount_path(encoded: &str) -> Result<String> {
    let bytes = encoded.as_bytes();
    let mut decoded = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\\' {
            let octal = bytes.get(i + 1..i + 4).ok_or("invalid mount path escape")?;
            if !octal.iter().all(|b| (b'0'..=b'7').contains(b)) {
                return Err("invalid mount path escape".into());
            }
            let value = ((octal[0] - b'0') as u16) * 64
                + ((octal[1] - b'0') as u16) * 8
                + (octal[2] - b'0') as u16;
            decoded.push(u8::try_from(value).map_err(|_| "invalid mount path escape")?);
            i += 4;
        } else {
            decoded.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(decoded).map_err(|_| "invalid mount path encoding".into())
}
pub fn source(
    container_mounts: &str,
    host_mounts: &str,
    destination: &str,
    releases: &Path,
) -> Result<PathBuf> {
    let mut actual = None;
    for line in container_mounts.lines() {
        let fields: Vec<_> = line.split_whitespace().collect();
        if fields.len() >= 6 && mount_path(fields[4])? == destination {
            if actual.is_some() {
                return Err("ambiguous retained bind".into());
            }
            actual = Some((fields[2].to_owned(), mount_path(fields[3])?));
        }
    }
    let (device, filesystem_root) = actual.ok_or("missing retained bind mount")?;
    // FSROOT is relative to its filesystem: a tmpfs under /tmp needs the host
    // mountpoint just as a root filesystem mounted at / does.
    let mut paths = BTreeSet::new();
    for line in host_mounts.lines() {
        let fields: Vec<_> = line.split_whitespace().collect();
        if fields.len() >= 6 && fields[2] == device {
            let host_root = mount_path(fields[3])?;
            if let Ok(relative) = Path::new(&filesystem_root).strip_prefix(&host_root) {
                let candidate = Path::new(&mount_path(fields[4])?).join(relative);
                if candidate.starts_with(releases) {
                    paths.insert(candidate);
                }
            }
        }
    }
    if paths.len() != 1 {
        return Err("bind is outside retained releases or ambiguous".into());
    }
    Ok(paths.into_iter().next().unwrap())
}
