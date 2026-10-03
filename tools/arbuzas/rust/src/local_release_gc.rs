use regex::Regex;
use std::{
    collections::{BTreeMap, HashSet},
    env,
    ffi::{CStr, CString, OsString},
    fs, io,
    io::Write,
    os::unix::{ffi::OsStringExt, fs::MetadataExt},
    path::{Path, PathBuf},
    process,
    time::{SystemTime, UNIX_EPOCH},
};

const HELP: &str = "Prune direct child release directories under a managed local release root.\n\nOptions:\n  --releases-root PATH       Managed release root (required)\n  --protect-release-id ID    Direct child release id that must never be removed; may be repeated.\n  --max-age-hours HOURS      Maximum age (default: 72)\n  --keep-per-family COUNT    Newest releases to retain per family (default: 10)\n  --dry-run                 Report without removing directories\n  --verbose                 Report each selected release\n  -h, --help                 Show this help\n";

struct Options {
    root: PathBuf,
    protected: HashSet<OsString>,
    max_age: u64,
    keep: u64,
    now: f64,
    dry_run: bool,
    verbose: bool,
}

fn argument_error(message: impl std::fmt::Display) -> ! {
    eprintln!("local_release_gc: {message}");
    process::exit(2);
}

fn fail(message: impl std::fmt::Display) -> ! {
    eprintln!("{message}");
    process::exit(1);
}

fn options() -> Options {
    let mut options = Options {
        root: PathBuf::new(),
        protected: HashSet::new(),
        max_age: 72,
        keep: 10,
        now: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs_f64(),
        dry_run: false,
        verbose: false,
    };
    let mut args = env::args().skip(1);
    let integer = Regex::new(r"^[+-]?[0-9]+(?:_[0-9]+)*$").unwrap();
    while let Some(argument) = args.next() {
        let (flag, inline) = argument
            .split_once('=')
            .map_or((argument.as_str(), None), |(k, v)| (k, Some(v)));
        if inline.is_none() {
            match flag {
                "-h" | "--help" => {
                    print!("{HELP}");
                    process::exit(0);
                }
                "--dry-run" => {
                    options.dry_run = true;
                    continue;
                }
                "--verbose" => {
                    options.verbose = true;
                    continue;
                }
                _ => {}
            }
        }
        if !matches!(
            flag,
            "--releases-root"
                | "--protect-release-id"
                | "--max-age-hours"
                | "--keep-per-family"
                | "--now"
        ) {
            argument_error(format!("unrecognized argument: {argument}"));
        }
        let value = inline
            .map(str::to_owned)
            .or_else(|| args.next())
            .unwrap_or_else(|| argument_error(format!("{flag} requires a value")));
        if inline.is_none() && value.starts_with('-') && value.parse::<f64>().is_err() {
            argument_error(format!("{flag} requires a value"));
        }
        match flag {
            "--releases-root" => {
                options.root = PathBuf::from(if value.is_empty() { "." } else { &value })
                    .components()
                    .collect();
            }
            "--protect-release-id" => {
                let value = value.trim();
                if value.is_empty()
                    || matches!(value, "." | "..")
                    || Path::new(value).file_name() != Some(value.as_ref())
                {
                    argument_error("protected release ids must be direct child names");
                }
                options.protected.insert(value.into());
            }
            "--max-age-hours" | "--keep-per-family" => {
                if !integer.is_match(value.trim()) {
                    argument_error(format!("{flag}: invalid integer: {value}"));
                }
                let number = value
                    .trim()
                    .replace('_', "")
                    .parse::<i128>()
                    .unwrap_or_else(|_| {
                        argument_error(format!("{flag}: invalid integer: {value}"))
                    });
                if number < 0 {
                    fail(format!("{flag} must be a non-negative integer"));
                }
                let number = u64::try_from(number).unwrap_or_else(|_| {
                    argument_error(format!("{flag}: integer exceeds supported range"))
                });
                if flag == "--max-age-hours" {
                    options.max_age = number;
                } else {
                    options.keep = number;
                }
            }
            "--now" => {
                options.now = value
                    .parse()
                    .unwrap_or_else(|_| argument_error(format!("{flag}: invalid float: {value}")))
            }
            _ => unreachable!(),
        }
    }
    if options.root.as_os_str().is_empty() {
        argument_error("--releases-root is required");
    }
    options.root = expand_home(&options.root);
    options
}

fn expand_home(path: &Path) -> PathBuf {
    let raw = path.as_os_str().as_encoded_bytes();
    if raw.first() != Some(&b'~') {
        return path.to_path_buf();
    }
    let split = raw.iter().position(|&c| c == b'/').unwrap_or(raw.len());
    let home = if split == 1 {
        env::var_os("HOME")
    } else {
        None
    }
    .or_else(|| {
        // passwd lookups are single-threaded here; copy the returned storage immediately.
        unsafe {
            let entry = if split == 1 {
                libc::getpwuid(libc::getuid())
            } else {
                let user = CString::new(&raw[1..split]).ok()?;
                libc::getpwnam(user.as_ptr())
            };
            if entry.is_null() {
                None
            } else {
                Some(OsString::from_vec(
                    CStr::from_ptr((*entry).pw_dir).to_bytes().to_vec(),
                ))
            }
        }
    })
    .unwrap_or_else(|| {
        fail(format!(
            "could not determine home directory for {}",
            path.display()
        ))
    });
    PathBuf::from(home).join(OsString::from_vec(
        raw[split..]
            .iter()
            .copied()
            .skip_while(|&c| c == b'/')
            .collect(),
    ))
}

struct Release {
    path: PathBuf,
    family: String,
    mtime: f64,
}

fn directory_size(path: &Path) -> io::Result<u64> {
    let mut total = 0;
    // Match os.walk: inaccessible/disappearing directories contribute no files.
    let Ok(entries) = fs::read_dir(path) else {
        return Ok(0);
    };
    for entry in entries {
        let entry = entry?;
        let metadata = match fs::symlink_metadata(entry.path()) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(error) => return Err(error),
        };
        total += if metadata.is_dir() {
            directory_size(&entry.path())?
        } else {
            metadata.len()
        };
    }
    Ok(total)
}

fn run(options: Options) -> io::Result<()> {
    let root = &options.root;
    if !root.exists() {
        println!(
            "local_release_gc: root={} dry_run={} scanned=0 protected=0 selected=0 selected_bytes=0 removed=0 reclaimed_bytes=0 result=missing-root",
            root.display(),
            options.dry_run
        );
        return Ok(());
    }
    if root.is_symlink() || !root.is_dir() {
        fail(format!(
            "refusing non-directory or symlink release root: {}",
            root.display()
        ));
    }
    let patterns: Vec<_> = [
        r"^\d{8}T\d{6}Z(?:-.+)?(?:\n)?$",
        r"^(.+?)-\d{8}(?:T\d{4,6}Z?)?(?:-.+)?(?:\n)?$",
        r"^(.+?)-\d{4}-\d{2}-\d{2}(?:-.+)?(?:\n)?$",
    ]
    .iter()
    .map(|pattern| Regex::new(pattern).unwrap())
    .collect();
    let mut families: BTreeMap<String, Vec<Release>> = BTreeMap::new();
    for entry in fs::read_dir(root)? {
        let path = entry?.path();
        let metadata = match fs::symlink_metadata(&path) {
            Ok(metadata) if metadata.is_dir() => metadata,
            Ok(_) => continue,
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(error) => return Err(error),
        };
        let name = path.file_name().unwrap().to_string_lossy();
        let family = if patterns[0].is_match(&name) {
            "timestamped".to_owned()
        } else {
            patterns[1..]
                .iter()
                .find_map(|pattern| pattern.captures(&name))
                .map(|captures| captures[1].trim_matches('-').to_owned())
                .filter(|family| !family.is_empty())
                .unwrap_or_else(|| name.into_owned())
        };
        let mtime = metadata.mtime() as f64 + metadata.mtime_nsec() as f64 / 1e9;
        families.entry(family.clone()).or_default().push(Release {
            path,
            family,
            mtime,
        });
    }
    let order = |a: &Release, b: &Release| {
        a.mtime
            .total_cmp(&b.mtime)
            .then_with(|| a.path.file_name().cmp(&b.path.file_name()))
    };
    let mut scanned = 0;
    let mut protected = 0;
    let mut removals = Vec::new();
    for releases in families.values_mut() {
        scanned += releases.len();
        releases.sort_by(|a, b| order(b, a));
        for (position, release) in releases.iter().enumerate() {
            if options
                .protected
                .contains(release.path.file_name().unwrap())
            {
                protected += 1;
                continue;
            }
            let mut reasons = Vec::new();
            if (options.now - release.mtime).max(0.0) > options.max_age as f64 * 3600.0 {
                reasons.push("expired");
            }
            if position as u64 >= options.keep {
                reasons.push("over-family-limit");
            }
            if !reasons.is_empty() {
                removals.push((release, reasons));
            }
        }
    }
    removals.sort_by(|a, b| order(a.0, b.0));
    let mut removed = 0;
    let mut selected_bytes = 0;
    let mut reclaimed_bytes = 0;
    for (release, reasons) in &removals {
        let size = directory_size(&release.path)?;
        if options.verbose {
            let action = if options.dry_run {
                "would-remove"
            } else {
                "remove"
            };
            let age = ((options.now - release.mtime) / 3600.0).floor().max(0.0);
            println!(
                "local_release_gc: action={action} release={} family={} age_hours={age:.0} bytes={size} reasons={}",
                release.path.file_name().unwrap().to_string_lossy(),
                release.family,
                reasons.join(",")
            );
            io::stdout().flush()?;
        }
        selected_bytes += size;
        if !options.dry_run {
            if let Err(error) = fs::remove_dir_all(&release.path) {
                fail(format!(
                    "local_release_gc: failed to remove {}: {error}",
                    release.path.display()
                ));
            }
            removed += 1;
            reclaimed_bytes += size;
        }
    }
    println!(
        "local_release_gc: root={} dry_run={} scanned={scanned} protected={protected} selected={} selected_bytes={selected_bytes} removed={removed} reclaimed_bytes={reclaimed_bytes} max_age_hours={} keep_per_family={}",
        root.display(),
        options.dry_run,
        removals.len(),
        options.max_age,
        options.keep
    );
    Ok(())
}

fn main() {
    if let Err(error) = run(options()) {
        fail(format!("local_release_gc: {error}"));
    }
}
