use std::{env, fs, path::Path};
fn main() {
    if env::args().nth(1).as_deref() == Some("--metadata-wrapper") {
        metadata_wrapper();
        return;
    }
    if env::var_os("CARGO_FEATURE_SERVER").is_none() {
        return;
    }
    let root = Path::new("../internal/web/static").canonicalize().unwrap();
    let mut assets = Vec::new();
    walk(&root, &root, &mut assets);
    let shared = Path::new("../../shared-web").canonicalize().unwrap();
    for name in ["transit.css", "transit.js"] {
        assets.push((name.into(), shared.join(name).to_str().unwrap().into()));
        println!("cargo:rerun-if-changed=../../shared-web/{name}");
    }
    assets.sort();
    let mut table = String::from("pub const ASSETS: &[(&str,&[u8])] = &[\n");
    for (name, path) in assets {
        table.push_str(&format!("({name:?},include_bytes!({path:?})),\n"));
    }
    table.push_str("];\n");
    fs::write(
        Path::new(&env::var("OUT_DIR").unwrap()).join("assets.rs"),
        table,
    )
    .unwrap();
    println!("cargo:rerun-if-changed=../internal/web/static");
    for (name, default) in [
        ("COMMIT", "dev"),
        ("BUILD_TIME", "unknown"),
        ("DIRTY", "unknown"),
        ("RELEASE_ID", "unknown"),
        ("SOURCE_SHA256", "unknown"),
    ] {
        let variable = format!("SATIKSME_{name}");
        println!("cargo:rerun-if-env-changed={variable}");
        println!(
            "cargo:rustc-env={variable}={}",
            env::var(&variable).unwrap_or(default.into())
        );
    }
}
fn walk(root: &Path, dir: &Path, assets: &mut Vec<(String, String)>) {
    for entry in fs::read_dir(dir).unwrap() {
        let entry = entry.unwrap();
        let path = entry.path();
        if entry.file_type().unwrap().is_dir() {
            walk(root, &path, assets)
        } else {
            assets.push((
                path.strip_prefix(root)
                    .unwrap()
                    .to_str()
                    .unwrap()
                    .replace('\\', "/"),
                path.to_str().unwrap().into(),
            ));
        }
    }
}

fn metadata_wrapper() {
    use std::{
        ffi::OsString,
        os::unix::{
            ffi::OsStringExt,
            process::{CommandExt, ExitStatusExt},
        },
        process::{Command, Stdio},
    };
    // This executable is a one-invocation build-script adapter, never a Cargo bin.
    fs::remove_file(env::current_exe().unwrap()).unwrap();
    let args: Vec<_> = env::args_os().skip(2).collect();
    let root = &args[0];
    let value = |name: &str, default: &str| {
        env::var_os(name)
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| default.into())
    };
    let mut commit = value("ARBUZAS_RELEASE_SOURCE_COMMIT", "");
    let mut dirty = value("ARBUZAS_RELEASE_SOURCE_DIRTY", "");
    if commit.is_empty() || dirty.is_empty() {
        let git = |arguments: &[&str]| {
            Command::new("git")
                .arg("-C")
                .arg(root)
                .args(arguments)
                .stdin(Stdio::null())
                .stderr(if arguments.first() == Some(&"diff") {
                    Stdio::inherit()
                } else {
                    Stdio::null()
                })
                .output()
        };
        let mut git_commit = OsString::from("nogit");
        let mut git_dirty = OsString::from("unknown");
        if git(&["rev-parse", "--is-inside-work-tree"]).is_ok_and(|output| output.status.success())
        {
            git_commit = match git(&["rev-parse", "--short=12", "HEAD"]) {
                Ok(mut output) => {
                    if !output.status.success() {
                        output.stdout.extend_from_slice(b"nogit\n");
                    }
                    while output.stdout.last() == Some(&b'\n') {
                        output.stdout.pop();
                    }
                    OsString::from_vec(output.stdout)
                }
                Err(_) => "nogit".into(),
            };
            git_dirty = if git(&["diff", "--quiet", "--ignore-submodules", "HEAD", "--"])
                .is_ok_and(|output| output.status.success())
            {
                "clean"
            } else {
                "dirty"
            }
            .into();
        }
        if commit.is_empty() {
            commit = git_commit;
        }
        if dirty.is_empty() {
            dirty = git_dirty;
        }
    }
    if commit.is_empty() {
        commit = "nogit".into();
    }
    if dirty.is_empty() {
        dirty = "unknown".into();
    }
    dirty = if ["clean", "dirty", "unknown"]
        .iter()
        .any(|value| dirty == *value)
    {
        dirty
    } else if ["false", "0", "no"].iter().any(|value| dirty == *value) {
        "clean".into()
    } else {
        "dirty".into()
    };
    let mut date = Command::new("date")
        .args(["-u", "+%Y-%m-%dT%H:%M:%SZ"])
        .stderr(Stdio::inherit())
        .output()
        .unwrap_or_else(|error| {
            eprintln!("date: {error}");
            std::process::exit(127)
        });
    if !date.status.success() {
        std::process::exit(
            date.status
                .code()
                .unwrap_or_else(|| 128 + date.status.signal().unwrap_or(1)),
        );
    }
    while date.stdout.last() == Some(&b'\n') {
        date.stdout.pop();
    }
    if args.len() < 4 || args[2] != "--rust" {
        eprintln!(
            "usage: {} --rust command [args...]",
            args[1].to_string_lossy()
        );
        std::process::exit(2);
    }
    let mut command = Command::new(&args[3]);
    command.args(&args[4..]);
    for (name, value) in [
        ("COMMIT", commit),
        ("DIRTY", dirty),
        ("BUILD_TIME", OsString::from_vec(date.stdout)),
        ("RELEASE_ID", value("ARBUZAS_RELEASE_ID", "unknown")),
        (
            "SOURCE_SHA256",
            value("ARBUZAS_RELEASE_SOURCE_SHA256", "unknown"),
        ),
    ] {
        command.env(format!("SATIKSME_{name}"), value);
    }
    // Preserve direct exec, including inherited BASH_ENV for non-shell children.
    let _error = command.exec();
    // Bash retains the old platform-specific exec errors and ENOEXEC fallback.
    let error = Command::new("bash")
        .args(["-c", "set -euo pipefail; exec \"$@\""])
        .arg(&args[1])
        .args(&args[3..])
        .envs(
            command
                .get_envs()
                .filter_map(|(key, value)| value.map(|value| (key, value))),
        )
        .exec();
    eprintln!("bash: {error}");
    std::process::exit(if error.kind() == std::io::ErrorKind::NotFound {
        127
    } else {
        126
    });
}
