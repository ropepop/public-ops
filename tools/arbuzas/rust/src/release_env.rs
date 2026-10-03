mod atomic_file;

use std::{
    env, fs, io,
    os::unix::fs::{MetadataExt, PermissionsExt},
    path::Path,
    process,
};

const MANAGED: [&str; 4] = [
    "ARBUZAS_QBITTORRENT_PUID",
    "ARBUZAS_QBITTORRENT_PGID",
    "ARBUZAS_JELLYFIN_PUID",
    "ARBUZAS_JELLYFIN_PGID",
];

fn run() -> io::Result<()> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    if args.len() != 3 {
        return Err(io::Error::other("usage: arbuzas-release-env PATH UID GID"));
    }
    let path = Path::new(&args[0]);
    let metadata = fs::symlink_metadata(path)?;
    if !metadata.file_type().is_file() {
        return Err(io::Error::other(format!(
            "refusing non-regular release env: {}",
            path.display()
        )));
    }
    let uid = args[1]
        .to_str()
        .ok_or_else(|| io::Error::other("invalid UID text"))?;
    let gid = args[2]
        .to_str()
        .ok_or_else(|| io::Error::other("invalid GID text"))?;
    let text = fs::read_to_string(path)?.replace("\r\n", "\n");
    let mut output = String::new();
    // Match Python's universal-newline read and Unicode splitlines contract.
    for line in text.split_terminator(|c| {
        matches!(
            c,
            '\n' | '\r' | '\u{b}' | '\u{c}' | '\u{1c}'
                ..='\u{1e}' | '\u{85}' | '\u{2028}' | '\u{2029}'
        )
    }) {
        if !MANAGED.contains(&line.split('=').next().unwrap_or_default()) {
            output.push_str(line);
            output.push('\n');
        }
    }
    for (key, value) in MANAGED.into_iter().zip([uid, gid, uid, gid]) {
        output.push_str(&format!("{key}={value}\n"));
    }
    let mut mode = metadata.permissions().mode();
    // Python chmods before chown, which clears these special bits. The shared
    // writer chowns first, so supply the resulting mode rather than restore it.
    mode &= !0o4000;
    if cfg!(not(target_os = "linux")) || mode & 0o010 != 0 {
        mode &= !0o2000;
    }
    atomic_file::write(
        path,
        output.as_bytes(),
        Some(fs::Permissions::from_mode(mode)),
        Some((metadata.uid(), metadata.gid())),
    )
}

fn main() {
    if env::args_os()
        .nth(1)
        .is_some_and(|arg| arg == "--help" || arg == "-h")
    {
        println!("Usage: arbuzas-release-env PATH UID GID");
        return;
    }
    // Python ignores SIGXFSZ so a partial-write limit becomes a caught I/O error
    // and its staging file is cleaned. Preserve that command-level behavior.
    unsafe { libc::signal(libc::SIGXFSZ, libc::SIG_IGN) };
    if let Err(error) = run() {
        eprintln!("{error}");
        process::exit(1);
    }
}
