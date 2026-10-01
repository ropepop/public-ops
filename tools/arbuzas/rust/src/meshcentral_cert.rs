//! Existing pinned Certbot renewal, private credentials and certificate owner.
mod atomic_file;
use std::{
    env, fs,
    io::{self, Read, Write},
    os::{
        2001:db8::1sRawFd,
        unix::{
            fs::{MetadataExt, PermissionsExt},
            process::CommandExt,
        },
    },
    path::Path,
    process::{self, Child, Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::{Duration, Instant},
};

const DOMAIN: &str = "example.invalid";
const IMAGE: &str = "certbot/dns-cloudflare@sha256:ed5e95feb4d64690df77b4628876f3b72ae856d6e0acd51927a2fd45baf1ccd2";
const SECRET: &str = "/etc/example.invalid/secrets/meshcentral/cloudflare-api-token";
const STATE: &str = "/srv/example.invalid/meshcentral/certbot";
const OUTPUT: &str = "/etc/example.invalid/secrets/meshcentral";
const LOCK: &str = "/run/arbuzas-meshcentral-cert-renew.lock";
const NAME: &str = "mesh-jolkins";
static STOP: AtomicBool = AtomicBool::new(false);
extern "C" fn stop(_: libc::c_int) {
    STOP.store(true, Ordering::Relaxed);
}
fn stopping() -> bool {
    STOP.load(Ordering::Relaxed)
}

struct Lock;
impl Drop for Lock {
    fn drop(&mut self) {
        let _ = fs::remove_dir(LOCK);
    }
}

fn ended(child: &Child) -> io::Result<bool> {
    let mut information = unsafe { std::mem::zeroed::<libc::siginfo_t>() };
    if unsafe {
        libc::waitid(
            libc::P_PID,
            child.id(),
            &mut information,
            libc::WEXITED | libc::WNOHANG | libc::WNOWAIT,
        )
    } != 0
    {
        let error = io::Error::last_os_error();
        return if error.kind() == io::ErrorKind::Interrupted {
            Ok(false)
        } else {
            Err(error)
        };
    }
    #[cfg(target_os = "linux")]
    let pid = unsafe { information.si_pid() };
    #[cfg(not(target_os = "linux"))]
    let pid = information.si_pid;
    Ok(pid != 0)
}

fn execute(mut command: Command, capture: bool, cleanup: bool) -> io::Result<Vec<u8>> {
    let parent = process::id() as libc::pid_t;
    unsafe {
        command.pre_exec(move || {
            if libc::setpgid(0, 0) != 0 {
                return Err(io::Error::last_os_error());
            }
            #[cfg(target_os = "linux")]
            if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM) != 0 {
                return Err(io::Error::last_os_error());
            }
            if libc::getppid() != parent {
                libc::_exit(1);
            }
            Ok(())
        });
    }
    command.stdin(Stdio::null());
    if capture {
        command.stdout(Stdio::piped());
    }
    let mut child = command.spawn()?;
    let reader = child.stdout.take().map(|mut pipe| {
        thread::spawn(move || {
            let mut bytes = Vec::new();
            pipe.read_to_end(&mut bytes).map(|_| bytes)
        })
    });
    let deadline = cleanup.then(|| Instant::now() + Duration::from_secs(3));
    let result = loop {
        match ended(&child) {
            Ok(true) => {
                // Keep the leader unreaped until the whole owned group is gone.
                unsafe {
                    libc::kill(-(child.id() as libc::pid_t), libc::SIGKILL);
                }
                break child.wait().and_then(|status| {
                    if status.success() {
                        Ok(())
                    } else {
                        Err(io::Error::other("MeshCentral upstream command failed"))
                    }
                });
            }
            Ok(false) => {}
            Err(error) => {
                unsafe {
                    libc::kill(-(child.id() as libc::pid_t), libc::SIGKILL);
                }
                let _ = child.wait();
                break Err(error);
            }
        }
        if (!cleanup && stopping()) || deadline.is_some_and(|t| Instant::now() >= t) {
            unsafe {
                libc::kill(-(child.id() as libc::pid_t), libc::SIGTERM);
            }
            thread::sleep(Duration::from_millis(100));
            unsafe {
                libc::kill(-(child.id() as libc::pid_t), libc::SIGKILL);
            }
            let _ = child.wait();
            break Err(io::Error::new(
                io::ErrorKind::Interrupted,
                "MeshCentral certificate renewal interrupted",
            ));
        }
        thread::sleep(Duration::from_millis(10));
    };
    let bytes = reader
        .map(|r| {
            r.join()
                .unwrap_or_else(|_| Err(io::Error::other("MeshCentral adapter reader failed")))
        })
        .transpose()?
        .unwrap_or_default();
    result.map(|_| bytes)
}

fn stage(path: &Path, bytes: &[u8], mode: u32) -> io::Result<tempfile::NamedTempFile> {
    let mut file = tempfile::Builder::new()
        .prefix(".meshcentral-cert.")
        .tempfile_in(path.parent().unwrap())?;
    file.write_all(bytes)?;
    if unsafe { libc::fchown(file.as_file().as_raw_fd(), 0, 0) } != 0 {
        return Err(io::Error::last_os_error());
    }
    file.as_file()
        .set_permissions(fs::Permissions::from_mode(mode))?;
    file.as_file().sync_all()?;
    Ok(file)
}

fn existing(path: &Path) -> io::Result<Option<(Vec<u8>, fs::Metadata)>> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_file() && metadata.nlink() == 1 && metadata.uid() == 0 => {
            Ok(Some((fs::read(path)?, metadata)))
        }
        Ok(_) => Err(io::Error::other(
            "unsafe MeshCentral certificate destination",
        )),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

fn publish() -> io::Result<()> {
    let public = Path::new(OUTPUT).join("webserver-cert-public.crt");
    let private = Path::new(OUTPUT).join("webserver-cert-private.key");
    let previous = existing(&public)?;
    let _ = existing(&private)?;
    let source = Path::new(STATE).join("config/live").join(NAME);
    // Stage both complete files before either destination can change.
    let staged_public = stage(&public, &fs::read(source.join("fullchain.pem"))?, 0o644)?;
    let staged_private = stage(&private, &fs::read(source.join("privkey.pem"))?, 0o600)?;
    if stopping() {
        return Err(io::Error::new(
            io::ErrorKind::Interrupted,
            "MeshCentral publication interrupted",
        ));
    }
    staged_public
        .persist(&public)
        .map_err(|error| error.error)?;
    let result = if stopping() {
        Err(io::Error::new(
            io::ErrorKind::Interrupted,
            "MeshCentral publication interrupted",
        ))
    } else {
        staged_private
            .persist(&private)
            .map(|_| ())
            .map_err(|error| error.error)
    };
    if let Err(error) = result {
        match previous {
            Some((bytes, metadata)) => atomic_file::write(
                &public,
                &bytes,
                Some(metadata.permissions()),
                Some((metadata.uid(), metadata.gid())),
            )?,
            None => fs::remove_file(&public)?,
        }
        return Err(error);
    }
    Ok(())
}

fn renew() -> io::Result<()> {
    if fs::create_dir(LOCK).is_err() {
        return Ok(());
    }
    let _lock = Lock;
    let metadata = fs::metadata(SECRET)?;
    if !metadata.is_file() || metadata.len() == 0 {
        return Err(io::Error::other("missing Cloudflare DNS credential"));
    }
    let token = fs::read(SECRET)?;
    if token.is_empty() {
        return Err(io::Error::other("missing Cloudflare DNS credential"));
    }
    for path in ["config", "work", "logs"] {
        let path = Path::new(STATE).join(path);
        fs::create_dir_all(&path)?;
        fs::set_permissions(path, fs::Permissions::from_mode(0o700))?;
    }
    fs::create_dir_all(OUTPUT)?;
    fs::set_permissions(OUTPUT, fs::Permissions::from_mode(0o700))?;
    fs::set_permissions(SECRET, fs::Permissions::from_mode(0o600))?;
    let credential = Path::new(STATE).join("cloudflare.ini");
    let mut content = b"dns_cloudflare_api_token = ".to_vec();
    content.extend(
        token
            .into_iter()
            .filter(|byte| !matches!(byte, b'\r' | b'\n')),
    );
    content.push(b'\n');
    atomic_file::write(
        &credential,
        &content,
        Some(fs::Permissions::from_mode(0o600)),
        Some((0, 0)),
    )?;
    let cid = tempfile::Builder::new()
        .prefix(".certbot-cid.")
        .tempdir_in(STATE)?;
    let cid_file = cid.path().join("id");
    let mut certbot = Command::new("docker");
    certbot
        .args([
            "run",
            "--rm",
            "--name",
            "arbuzas-meshcentral-certbot",
            "--cidfile",
        ])
        .arg(&cid_file);
    for (host, container) in [
        ("config", "/etc/letsencrypt"),
        ("work", "/var/lib/letsencrypt"),
        ("logs", "/var/log/letsencrypt"),
    ] {
        certbot.arg("-v").arg(format!("{STATE}/{host}:{container}"));
    }
    certbot
        .arg("-v")
        .arg(format!(
            "{}:/run/secrets/cloudflare.ini:ro",
            credential.display()
        ))
        .arg(IMAGE);
    let renewal = Path::new(STATE)
        .join("config/renewal")
        .join(format!("{NAME}.conf"))
        .is_file();
    certbot.arg(if renewal { "renew" } else { "certonly" });
    certbot.arg("--non-interactive");
    if !renewal {
        certbot.args(["--agree-tos", "--register-unsafely-without-email"]);
    }
    certbot.args([
        "--dns-cloudflare",
        "--dns-cloudflare-credentials",
        "/run/secrets/cloudflare.ini",
        "--dns-cloudflare-propagation-seconds",
        "30",
    ]);
    if !renewal {
        certbot.args(["--key-type", "rsa", "--rsa-key-size", "2048"]);
    }
    certbot.args(["--cert-name", NAME]);
    if !renewal {
        certbot.args(["--domain", DOMAIN]);
    }
    if let Err(error) = execute(certbot, false, false) {
        // Remove only a container ID written by this run; a conflicting name
        // must never authorize removal of somebody else's container.
        if let Ok(id) = fs::read_to_string(&cid_file) {
            let id = id.trim();
            if id.len() == 64 && id.bytes().all(|b| b.is_ascii_hexdigit()) {
                let mut cleanup = Command::new("docker");
                cleanup.args(["rm", "-f", id]);
                let _ = execute(cleanup, false, true);
            }
        }
        return Err(error);
    }
    publish()?;
    if stopping() {
        return Err(io::Error::new(
            io::ErrorKind::Interrupted,
            "MeshCentral certificate renewal interrupted",
        ));
    }
    let compose = || {
        let mut command = Command::new("docker");
        command.args([
            "compose",
            "-p",
            "example.invalid",
            "--env-file",
            "/etc/example.invalid/current/release.env",
            "-f",
            "/etc/example.invalid/current/infra/example.invalid/docker/compose.yml",
        ]);
        command
    };
    let mut configured = compose();
    configured
        .args(["config", "--services"])
        .stderr(Stdio::null());
    if execute(configured, true, false).is_ok_and(|bytes| {
        bytes
            .split(|byte| *byte == b'\n')
            .any(|line| line == b"meshcentral")
    }) {
        let mut restart = compose();
        restart.args(["restart", "meshcentral"]);
        execute(restart, false, false)?;
    }
    Ok(())
}

fn main() {
    let args: Vec<_> = env::args_os().skip(1).collect();
    if args.len() == 1 && args[0] == "--help" {
        println!("usage: arbuzas-meshcentral-renew-cert");
        return;
    }
    unsafe {
        libc::umask(0o077);
        libc::signal(libc::SIGTERM, stop as *const () as libc::sighandler_t);
        libc::signal(libc::SIGINT, stop as *const () as libc::sighandler_t);
        libc::signal(libc::SIGHUP, stop as *const () as libc::sighandler_t);
        libc::signal(libc::SIGXFSZ, libc::SIG_IGN);
    }
    if let Err(error) = renew() {
        eprintln!("MeshCentral certificate renewal failed: {error}");
        process::exit(1);
    }
}
