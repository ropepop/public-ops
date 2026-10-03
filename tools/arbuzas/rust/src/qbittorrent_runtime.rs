//! Existing qBittorrent image guards; the launcher still executes upstream /init.
use std::{
    env,
    ffi::{CString, OsStr, OsString},
    fs,
    io::{self, Write},
    os::unix::ffi::OsStrExt,
    path::{Path, PathBuf},
    process::ExitCode,
};

fn access(path: &Path, mode: libc::c_int) -> bool {
    CString::new(path.as_os_str().as_bytes())
        .is_ok_and(|path| unsafe { libc::access(path.as_ptr(), mode) == 0 })
}
fn diagnostic(parts: &[&[u8]]) {
    let mut err = io::stderr().lock();
    for part in parts {
        let _ = err.write_all(part);
    }
    let _ = err.write_all(b"\n");
}
fn guard() -> ExitCode {
    let marker = Path::new("/downloads/.arbuzas-qbittorrent-volume");
    if !fs::metadata(marker).is_ok_and(|m| m.is_file())
        || fs::symlink_metadata(marker).is_ok_and(|m| m.file_type().is_symlink())
    {
        diagnostic(&[b"Refusing to start qBittorrent: the capped /downloads volume marker is missing or invalid: ", marker.as_os_str().as_bytes()]);
        return ExitCode::from(78);
    }
    if !access(Path::new("/init"), libc::X_OK) {
        diagnostic(&[
            b"Refusing to start qBittorrent: the LinuxServer /init program is unavailable.",
        ]);
        return ExitCode::from(70);
    }
    ExitCode::SUCCESS
}
fn nonempty(value: Option<OsString>, default: &str) -> OsString {
    value
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| default.into())
}
fn file_path(root: &OsStr, file: &str) -> PathBuf {
    let mut value = root.to_os_string();
    value.push("/");
    value.push(file);
    PathBuf::from(value)
}
fn health(mut args: impl Iterator<Item = OsString>) -> ExitCode {
    let root = nonempty(args.next(), "/sys/fs/cgroup");
    let expected = nonempty(args.next(), "805306368");
    let files = ["memory.max", "memory.swap.max", "memory.events"];
    for file in files {
        let path = file_path(&root, file);
        if !access(&path, libc::R_OK) {
            diagnostic(&[
                b"qBittorrent memory health: unreadable ",
                path.as_os_str().as_bytes(),
            ]);
            return ExitCode::FAILURE;
        }
    }
    for (expected, file) in [
        (expected.as_os_str(), "memory.max"),
        (OsStr::new("0"), "memory.swap.max"),
        (OsStr::new("oom 0"), "memory.events"),
        (OsStr::new("oom_kill 0"), "memory.events"),
    ] {
        let path = file_path(&root, file);
        let bytes = match fs::read(&path) {
            Ok(bytes) => bytes,
            Err(error) => {
                let message = unsafe {
                    std::ffi::CStr::from_ptr(libc::strerror(
                        error.raw_os_error().unwrap_or(libc::EIO),
                    ))
                };
                diagnostic(&[
                    b"grep: ",
                    path.as_os_str().as_bytes(),
                    b": ",
                    message.to_bytes(),
                ]);
                Vec::new()
            }
        };
        if !expected.as_bytes().split(|b| *b == b'\n').any(|pattern| {
            bytes
                .split_inclusive(|b| *b == b'\n')
                .any(|line| line.strip_suffix(b"\n").unwrap_or(line) == pattern)
        }) {
            diagnostic(&[
                b"qBittorrent memory health: expected '",
                expected.as_bytes(),
                b"' in ",
                path.as_os_str().as_bytes(),
            ]);
            return ExitCode::FAILURE;
        }
    }
    ExitCode::SUCCESS
}
fn main() -> ExitCode {
    let mut args = env::args_os().skip(1);
    match args.next().as_deref() {
        Some(mode) if mode == "entrypoint-guard" => guard(),
        Some(mode) if mode == "memory-health" => health(args),
        _ => {
            diagnostic(&[b"usage: arbuzas-qbittorrent-runtime entrypoint-guard | memory-health [cgroup-root] [memory-max]"]);
            ExitCode::from(2)
        }
    }
}
