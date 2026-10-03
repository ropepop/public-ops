//! Existing capped-storage owner. New-image creation remains the proved release
//! shell adapter until another fully allocated 25 GiB image can be tested.
#[cfg(target_os = "linux")]
use std::os::unix::process::CommandExt;
use std::{
    env, fs,
    fs::{File, OpenOptions},
    os::fd::AsRawFd,
    os::unix::fs::{FileTypeExt, MetadataExt},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};
type Result<T> = std::result::Result<T, String>;
const BASE: &str = "/srv/example.invalid/qbittorrent";
const MOUNT: &str = "/srv/example.invalid/qbittorrent/storage";
const IMAGE: &str = "/srv/example.invalid/qbittorrent/downloads.ext4";
const SIZE: u64 = 26843545600;
const UNIT: &str = "srv-arbuzas-qbittorrent-storage.mount";
const LOOP_POLICY: &str = "arbuzas-qbittorrent-loop.conf";
const ORDERING: &str = "10-loop-module-ordering.conf";
const IGNORE: &str = "/srv/example.invalid/qbittorrent/storage/payload/.incomplete/.ignore";
fn require(ok: bool, message: impl Into<String>) -> Result<()> {
    if ok { Ok(()) } else { Err(message.into()) }
}
fn exists(path: impl AsRef<Path>) -> bool {
    fs::symlink_metadata(path).is_ok()
}
fn regular(path: impl AsRef<Path>) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.is_file() && !m.file_type().is_symlink())
}
fn directory(path: impl AsRef<Path>) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.is_dir() && !m.file_type().is_symlink())
}
fn lines(path: impl AsRef<Path>, line: &str) -> bool {
    fs::read(path).is_ok_and(|s| s.split(|b| *b == b'\n').any(|v| v == line.as_bytes()))
}
fn call(command: &str, args: &[&str]) -> Result<(bool, String)> {
    let mut cmd = Command::new(command);
    cmd.args(args).stdin(Stdio::null()).stderr(Stdio::null());
    #[cfg(target_os = "linux")]
    unsafe {
        let parent = libc::getpid();
        cmd.pre_exec(move || {
            if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM) != 0 {
                return Err(std::io::Error::last_os_error());
            }
            if libc::getppid() != parent {
                libc::_exit(143);
            }
            Ok(())
        });
    }
    let output = cmd
        .output()
        .map_err(|e| format!("could not run {command}: {e}"))?;
    Ok((
        output.status.success(),
        String::from_utf8_lossy(&output.stdout).trim().to_owned(),
    ))
}
fn run(command: &str, args: &[&str]) -> Result<String> {
    let (success, output) = call(command, args)?;
    require(
        success,
        format!("{command} failed while managing qBittorrent storage"),
    )?;
    Ok(output)
}
fn available(command: &str) -> bool {
    env::split_paths(&env::var_os("PATH").unwrap_or_default())
        .any(|p| fs::metadata(p.join(command)).is_ok_and(|m| m.is_file() && m.mode() & 0o111 != 0))
}
fn nonempty(path: &str) -> Result<bool> {
    if !Path::new(path).is_dir() {
        return Ok(false);
    }
    fs::read_dir(path)
        .map(|mut i| i.next().is_some())
        .map_err(|e| e.to_string())
}
fn image(path: &str) -> Result<()> {
    require(exists(path), format!("missing image: {path}"))?;
    require(
        regular(path),
        format!("image is not a regular non-symlink file: {path}"),
    )?;
    let metadata = fs::metadata(path).map_err(|e| e.to_string())?;
    require(
        metadata.len() == SIZE,
        format!(
            "existing image is {} bytes; expected {SIZE}; refusing to resize or reformat it",
            metadata.len()
        ),
    )?;
    let filesystem = call("blkid", &["-p", "-s", "TYPE", "-o", "value", path])?.1;
    let label = call("blkid", &["-p", "-s", "LABEL", "-o", "value", path])?.1;
    require(
        filesystem == "ext4",
        "existing image is not ext4; refusing to reformat it",
    )?;
    require(
        label == "ARBUZAS_QBT",
        "existing image label is not ARBUZAS_QBT; refusing to adopt it",
    )?;
    let allocated = metadata.blocks().saturating_mul(512);
    require(
        allocated >= SIZE,
        format!(
            "image is sparse ({allocated}/{SIZE} bytes allocated); refusing an uncapped backing file"
        ),
    )?;
    let output = call("tune2fs", &["-l", path])?.1;
    let reserved = output
        .lines()
        .find_map(|line| line.strip_prefix("Reserved block count:"))
        .unwrap_or("unknown")
        .trim();
    require(
        reserved == "0",
        format!("ext4 reserved block count is {reserved}, expected 0"),
    )
}
fn mounted() -> Result<bool> {
    Ok(call("findmnt", &["-rn", "-M", MOUNT])?.0)
}
fn active_mount() -> Result<()> {
    require(mounted()?, format!("{MOUNT} is not mounted"))?;
    let source = run("findmnt", &["-rn", "-M", MOUNT, "-o", "SOURCE"])?;
    let filesystem = run("findmnt", &["-rn", "-M", MOUNT, "-o", "FSTYPE"])?;
    require(
        filesystem == "ext4",
        format!("{MOUNT} has filesystem {filesystem}, expected ext4"),
    )?;
    let options = run("findmnt", &["-rn", "-M", MOUNT, "-o", "OPTIONS"])?;
    for option in ["rw", "nosuid", "nodev", "noexec", "noatime"] {
        require(
            options.split(',').any(|v| v == option),
            format!("{MOUNT} is missing required mount option: {option}"),
        )?;
    }
    let loops = call("losetup", &["-j", IMAGE, "--noheadings", "-O", "NAME"])?.1;
    require(
        loops
            .lines()
            .any(|v| v.split_whitespace().next() == Some(&source)),
        format!("{MOUNT} is not backed by {IMAGE}"),
    )?;
    let marker = format!("{MOUNT}/payload/.arbuzas-qbittorrent-volume");
    require(
        regular(&marker),
        format!("mounted filesystem has no valid {marker}; refusing to adopt it"),
    )?;
    require(
        lines(&marker, "format=arbuzas-qbittorrent-volume-v1"),
        "mounted filesystem marker format is unknown",
    )?;
    require(
        lines(&marker, &format!("size_bytes={SIZE}")),
        "mounted filesystem marker has the wrong size",
    )
}
fn ignore() -> Result<()> {
    require(
        regular(IGNORE),
        format!("missing safe Jellyfin ignore marker: {IGNORE}"),
    )?;
    require(
        fs::metadata(IGNORE).map_err(|e| e.to_string())?.len() == 0,
        format!("Jellyfin ignore marker must be empty: {IGNORE}"),
    )
}
struct Storage {
    release: PathBuf,
    uid: String,
    gid: String,
}
impl Storage {
    fn paths(&self) -> [(PathBuf, PathBuf); 3] {
        [
            (
                self.release.join(format!("etc/systemd/system/{UNIT}")),
                PathBuf::from(format!("/etc/systemd/system/{UNIT}")),
            ),
            (
                self.release
                    .join(format!("../host-security/modules-load/{LOOP_POLICY}")),
                PathBuf::from(format!("/etc/modules-load.d/{LOOP_POLICY}")),
            ),
            (
                self.release
                    .join(format!("../host-security/systemd/{UNIT}.d/{ORDERING}")),
                PathBuf::from(format!("/etc/systemd/system/{UNIT}.d/{ORDERING}")),
            ),
        ]
    }
    fn same_policy(&self, index: usize) -> Result<()> {
        let (source, target) = &self.paths()[index];
        require(
            regular(source),
            format!("missing policy source: {}", source.display()),
        )?;
        require(
            regular(target),
            format!("missing installed policy: {}", target.display()),
        )?;
        require(
            fs::read(source).map_err(|e| e.to_string())?
                == fs::read(target).map_err(|e| e.to_string())?,
            "installed policy differs from the release copy",
        )
    }
    fn install_policy(&self, index: usize) -> Result<bool> {
        let (source, target) = &self.paths()[index];
        require(
            regular(source),
            format!("missing policy source: {}", source.display()),
        )?;
        if exists(target) {
            require(
                regular(target),
                format!(
                    "refusing unsafe installed policy path: {}",
                    target.display()
                ),
            )?;
        }
        let desired = fs::read(source).map_err(|e| e.to_string())?;
        let changed = fs::read(target).map_or(true, |current| current != desired);
        if changed {
            run(
                "install",
                &[
                    "-d",
                    "-m",
                    "0755",
                    target
                        .parent()
                        .unwrap()
                        .to_str()
                        .ok_or("invalid policy path")?,
                ],
            )?;
            run(
                "install",
                &[
                    "-m",
                    "0644",
                    source.to_str().ok_or("invalid policy path")?,
                    target.to_str().ok_or("invalid policy path")?,
                ],
            )?;
        }
        Ok(changed)
    }
    fn loop_policy(&self) -> Result<()> {
        self.same_policy(1)?;
        self.same_policy(2)?;
        require(
            fs::metadata("/dev/loop-control").is_ok_and(|m| m.file_type().is_char_device()),
            "loop driver is not active: /dev/loop-control is absent",
        )
    }
    fn service(&self) -> Result<()> {
        self.same_policy(0)?;
        require(
            call("systemctl", &["is-enabled", "--quiet", UNIT])?.0,
            format!("{UNIT} is not enabled"),
        )?;
        require(
            call("systemctl", &["is-active", "--quiet", UNIT])?.0,
            format!("{UNIT} is not active"),
        )
    }
    fn owned_directory(&self, path: &str, mode: &str) -> Result<()> {
        if exists(path) {
            require(
                directory(path),
                format!("refusing unsafe managed directory: {path}"),
            )?;
        } else {
            run("install", &["-d", "-m", mode, path])?;
        }
        run("chown", &[&format!("{}:{}", self.uid, self.gid), path])?;
        run("chmod", &[mode, path])?;
        Ok(())
    }
    fn ensure_ignore(&self) -> Result<()> {
        self.owned_directory(&format!("{MOUNT}/payload"), "0750")?;
        self.owned_directory(&format!("{MOUNT}/payload/.incomplete"), "0750")?;
        if exists(IGNORE) {
            require(
                regular(IGNORE),
                format!("refusing unsafe Jellyfin ignore marker: {IGNORE}"),
            )?;
        } else {
            run(
                "install",
                &[
                    "-o",
                    &self.uid,
                    "-g",
                    &self.gid,
                    "-m",
                    "0640",
                    "/dev/null",
                    IGNORE,
                ],
            )?;
        }
        require(
            fs::metadata(IGNORE).map_err(|e| e.to_string())?.len() == 0,
            format!("Jellyfin ignore marker must be empty: {IGNORE}"),
        )?;
        run("chown", &[&format!("{}:{}", self.uid, self.gid), IGNORE])?;
        run("chmod", &["0640", IGNORE])?;
        ignore()
    }
    fn verify(&self) -> Result<()> {
        self.loop_policy()?;
        image(IMAGE)?;
        active_mount()?;
        self.service()
    }
    fn no_swap(&self) -> Result<()> {
        if !available("docker") {
            return Ok(());
        }
        for id in run("docker", &["ps", "-q", "--no-trunc"])?.lines() {
            require(
                id.len() == 64
                    && id
                        .bytes()
                        .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c)),
                format!("Docker returned an invalid full container ID: {id}"),
            )?;
            let limits = run(
                "docker",
                &[
                    "inspect",
                    "--format",
                    "{{.HostConfig.Memory}} {{.HostConfig.MemorySwap}}",
                    id,
                ],
            )?;
            let fields: Vec<&str> = limits.split_whitespace().collect();
            let Some(memory) = fields
                .first()
                .copied()
                .filter(|m| m.parse::<u64>().is_ok_and(|v| v > 0))
            else {
                continue;
            };
            if fields.get(1).copied() != Some(memory) {
                continue;
            }
            run(
                "docker",
                &["update", "--memory", memory, "--memory-swap", memory, id],
            )?;
            let scope = format!("docker-{id}.scope");
            require(
                call("systemctl", &["is-active", "--quiet", &scope])?.0,
                format!("missing active Docker systemd scope: {scope}"),
            )?;
            run(
                "systemctl",
                &["set-property", "--runtime", &scope, "MemorySwapMax=0"],
            )?;
            let limit = run(
                "systemctl",
                &["show", "--property=MemorySwapMax", "--value", &scope],
            )?;
            require(
                limit == "0",
                format!("{scope} retained MemorySwapMax={limit}"),
            )?;
            let group = run(
                "systemctl",
                &["show", "--property=ControlGroup", "--value", &scope],
            )?;
            require(
                group
                    .strip_suffix(&format!("/{scope}"))
                    .is_some_and(|prefix| prefix.starts_with('/')),
                format!("unexpected control group for {scope}: {group}"),
            )?;
            let path = format!("/sys/fs/cgroup{group}/memory.swap.max");
            require(
                lines(&path, "0"),
                format!("{scope} did not retain a zero cgroup swap limit"),
            )?;
        }
        Ok(())
    }
    fn install(&self, lock: &File) -> Result<()> {
        self.install_policy(1)?;
        let ordering_changed = self.install_policy(2)?;
        run("modprobe", &["loop"])?;
        self.loop_policy()?;
        for path in [BASE, MOUNT] {
            if exists(path) {
                require(
                    directory(path),
                    format!("refusing unsafe directory path: {path}"),
                )?;
            }
        }
        for path in [format!("{BASE}/config"), format!("{BASE}/downloads")] {
            require(
                !exists(&path),
                format!("refusing unmanaged legacy path outside the capped filesystem: {path}"),
            )?;
        }
        run("install", &["-d", "-m", "0750", BASE, MOUNT])?;
        if !exists(IMAGE) {
            let adapter = self.release.join("create-image.sh");
            require(
                regular(&adapter),
                "missing retained qBittorrent image creation adapter",
            )?;
            // The old creator installs by no-clobber hard link. Native validation
            // below still owns admission before mount or runtime permissions.
            run(
                "bash",
                &[
                    adapter.to_str().ok_or("invalid creation adapter path")?,
                    env::current_exe()
                        .map_err(|e| e.to_string())?
                        .to_str()
                        .ok_or("invalid native executable path")?,
                    &lock.as_raw_fd().to_string(),
                ],
            )?;
        }
        image(IMAGE)?;
        let unit_changed = self.install_policy(0)?;
        if unit_changed || ordering_changed {
            run("systemctl", &["daemon-reload"])?;
        }
        let enablement_changed = !call("systemctl", &["is-enabled", "--quiet", UNIT])?.0;
        if enablement_changed {
            run("systemctl", &["enable", UNIT])?;
        }
        if unit_changed || enablement_changed || ordering_changed {
            self.no_swap()?;
        }
        if !mounted()? {
            require(
                !nonempty(MOUNT)?,
                format!("{MOUNT} became nonempty before mount; refusing to hide its contents"),
            )?;
            run("systemctl", &["start", UNIT])?;
        }
        active_mount()?;
        self.owned_directory(&format!("{MOUNT}/config"), "0750")?;
        self.owned_directory(&format!("{MOUNT}/config/qBittorrent"), "0750")?;
        self.ensure_ignore()?;
        run(
            "find",
            &[
                &format!("{MOUNT}/config"),
                "-xdev",
                "-mindepth",
                "1",
                "-exec",
                "chown",
                "-h",
                &format!("{}:{}", self.uid, self.gid),
                "{}",
                "+",
            ],
        )?;
        Ok(())
    }
}
fn lock() -> Result<File> {
    run("install", &["-d", "-m", "0755", "/run/lock"])?;
    let file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open("/run/lock/arbuzas-qbittorrent-storage.lock")
        .map_err(|e| e.to_string())?;
    let deadline = Instant::now() + Duration::from_secs(120);
    loop {
        if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0 {
            // The retained creator verifies the same inherited locked open-file
            // description, so it cannot be run without the canonical lock.
            require(
                unsafe { libc::fcntl(file.as_raw_fd(), libc::F_SETFD, 0) } == 0,
                "could not share storage lock with platform adapters",
            )?;
            return Ok(file);
        }
        let error = std::io::Error::last_os_error();
        if error.raw_os_error() != Some(libc::EWOULDBLOCK) {
            return Err(error.to_string());
        }
        require(
            Instant::now() < deadline,
            "timed out waiting for storage lock: /run/lock/arbuzas-qbittorrent-storage.lock",
        )?;
        thread::sleep(Duration::from_millis(100));
    }
}
fn main_run() -> Result<()> {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.iter().any(|v| v == "--help" || v == "-h") {
        println!(
            "arbuzas-qbittorrent-storage install|prepare-media|check --release-dir PATH [--uid UID --gid GID]\n       arbuzas-qbittorrent-storage verify-image --image-file PATH"
        );
        return Ok(());
    }
    let action = args.first().map_or("check", String::as_str);
    require(
        ["install", "prepare-media", "check", "verify-image"].contains(&action),
        "expected install, prepare-media, check or verify-image",
    )?;
    let mut storage = Storage {
        release: "/etc/example.invalid/current/infra/example.invalid/qbittorrent".into(),
        uid: String::new(),
        gid: String::new(),
    };
    let mut image_path = None;
    let mut pairs = args.iter().skip(1);
    while let Some(key) = pairs.next() {
        let value = pairs
            .next()
            .ok_or_else(|| format!("missing value for {key}"))?;
        match key.as_str() {
            "--release-dir" => storage.release = value.into(),
            "--uid" => storage.uid = value.clone(),
            "--gid" => storage.gid = value.clone(),
            "--image-file" => image_path = Some(value),
            _ => return Err(format!("unknown argument: {key}")),
        }
    }
    if ["install", "prepare-media"].contains(&action) {
        for (label, value) in [("uid", &storage.uid), ("gid", &storage.gid)] {
            require(
                !value.starts_with('0')
                    && value.bytes().all(|v| v.is_ascii_digit())
                    && value.parse::<u32>().is_ok_and(|v| v > 0),
                format!("{action} requires a positive --{label}"),
            )?;
        }
    } else {
        require(
            storage.uid.is_empty() && storage.gid.is_empty(),
            format!("{action} does not accept uid/gid"),
        )?;
    }
    require(unsafe { libc::geteuid() } == 0, "must run as root")?;
    if action == "verify-image" {
        return image(image_path.ok_or("verify-image requires --image-file")?);
    }
    require(
        image_path.is_none(),
        "--image-file is only accepted by verify-image",
    )?;
    require(
        storage.release.is_absolute(),
        "--release-dir must be absolute",
    )?;
    for command in [
        "blkid",
        "cmp",
        "fallocate",
        "find",
        "findmnt",
        "flock",
        "losetup",
        "mkfs.ext4",
        "modprobe",
        "stat",
        "systemctl",
        "tune2fs",
    ] {
        require(
            available(command),
            format!("missing required command: {command}"),
        )?;
    }
    let _lock = lock()?;
    match action {
        "check" => {
            storage.verify()?;
            ignore()
        }
        "prepare-media" => {
            storage.verify()?;
            storage.ensure_ignore()
        }
        _ => storage.install(&_lock),
    }
}
fn main() {
    if let Err(error) = main_run() {
        eprintln!("qBittorrent storage: {error}");
        std::process::exit(1);
    }
}
