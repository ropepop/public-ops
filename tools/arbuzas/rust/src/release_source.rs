use sha2::{Digest, Sha256};
use std::{
    env, fs,
    io::{self, Read, Write},
    path::Path,
    process,
};

const ROOTS: &[&str] = &[
    "infra/example.invalid/docker",
    "infra/example.invalid/qbittorrent",
    "infra/example.invalid/jellyfin",
    "infra/example.invalid/tiny-vless",
    "tools/example.invalid",
    "workloads/shared-go",
    "workloads/shared-rust",
    "workloads/shared-web",
    "workloads/train-bot",
    "workloads/satiksme-bot",
    "workloads/ticket-remote",
    "workloads/qbittorrent-housekeeper",
    "workloads/tuvuma",
];

fn collect(root: &Path, directory: &Path, entries: &mut Vec<(String, String)>) -> io::Result<()> {
    // pathlib.rglob skips directory scan errors and never descends nested directory links.
    let Ok(children) = fs::read_dir(directory) else {
        return Ok(());
    };
    for child in children.flatten() {
        let path = child.path();
        if fs::metadata(&path).is_ok_and(|metadata| metadata.is_file()) {
            let mut file = fs::File::open(&path)?;
            let mut digest = Sha256::new();
            let mut buffer = vec![0; 64 * 1024];
            loop {
                let count = file.read(&mut buffer)?;
                if count == 0 {
                    break;
                }
                digest.update(&buffer[..count]);
            }
            let relative = path
                .strip_prefix(root)
                .map_err(io::Error::other)?
                .to_str()
                .ok_or_else(|| io::Error::other("release path is not UTF-8"))?
                .to_owned();
            entries.push((relative, format!("{:x}", digest.finalize())));
        } else if child.file_type().is_ok_and(|kind| kind.is_dir()) {
            collect(root, &path, entries)?;
        }
    }
    Ok(())
}

fn source_hash(root: &Path) -> io::Result<String> {
    let mut entries = Vec::new();
    for included in ROOTS {
        collect(root, &root.join(included), &mut entries)?;
    }
    entries.sort_unstable();
    let mut manifest = Sha256::new();
    manifest.update(b"arbuzas-release-source-v1\n");
    for (relative, digest) in entries {
        manifest.update(digest.as_bytes());
        manifest.update(b"  ");
        manifest.update(relative.as_bytes());
        manifest.update(b"\n");
    }
    Ok(format!("{:x}", manifest.finalize()))
}

fn main() {
    let arguments: Vec<_> = env::args_os().skip(1).collect();
    if arguments.len() == 1 && (arguments[0] == "--help" || arguments[0] == "-h") {
        println!(
            "Usage: arbuzas-release-source RELEASE_DIRECTORY\nPrint the staged release's arbuzas-release-source-v1 SHA-256."
        );
        return;
    }
    if arguments.len() != 1 {
        eprintln!("Usage: arbuzas-release-source RELEASE_DIRECTORY");
        process::exit(2);
    }
    let root = if arguments[0].is_empty() {
        Path::new(".")
    } else {
        Path::new(&arguments[0])
    };
    if let Err(error) = source_hash(root).and_then(|hash| writeln!(io::stdout().lock(), "{hash}")) {
        eprintln!("release source: {error}");
        process::exit(1);
    }
}
