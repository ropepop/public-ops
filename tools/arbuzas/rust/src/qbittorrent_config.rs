mod atomic_file;
use regex::Regex;
use std::{
    env, fs,
    os::unix::fs::{DirBuilderExt, PermissionsExt},
    path::{Path, PathBuf},
    process,
};
type Result<T> = std::result::Result<T, String>;
type Values = Vec<(String, String)>;

fn whitespace(c: char) -> bool {
    c.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&c)
}
fn trim(text: &str) -> &str {
    text.trim_matches(whitespace)
}
fn put(values: &mut Values, key: &str, value: String) {
    if let Some((_, old)) = values.iter_mut().find(|(name, _)| name == key) {
        *old = value;
    } else {
        values.push((key.to_owned(), value));
    }
}

#[derive(Default)]
struct Config {
    defaults: Values,
    sections: Vec<(String, Values)>,
}
impl Config {
    fn values(&mut self, section: usize) -> &mut Values {
        if section == usize::MAX {
            &mut self.defaults
        } else {
            &mut self.sections[section].1
        }
    }
    fn load(path: &Path) -> Result<Self> {
        let mut config = Self::default();
        if !path.exists() {
            return Ok(config);
        }
        let metadata = fs::symlink_metadata(path).map_err(|e| e.to_string())?;
        if !metadata.file_type().is_file() {
            return Err(format!(
                "refusing non-regular qBittorrent config: {}",
                path.display()
            ));
        }
        let text = fs::read_to_string(path)
            .map_err(|e| e.to_string())?
            .replace("\r\n", "\n")
            .replace('\r', "\n");
        let mut section = None;
        let mut key: Option<String> = None;
        let mut indent = 0;
        for (index, raw) in text.split('\n').enumerate() {
            let line = trim(raw);
            if line.is_empty() || line.starts_with(['#', ';']) {
                indent = usize::MAX;
                continue;
            }
            let depth = raw.chars().take_while(|c| whitespace(*c)).count();
            if let (Some(s), Some(k)) = (section, key.as_deref())
                && depth > indent
            {
                let (_, value) = config
                    .values(s)
                    .iter_mut()
                    .find(|(name, _)| name == k)
                    .unwrap();
                value.push('\n');
                value.push_str(line);
                continue;
            }
            indent = depth;
            if line.starts_with('[')
                && let Some(end) = line.rfind(']')
                && end > 1
            {
                let name = &line[1..end];
                section = Some(if name == "DEFAULT" {
                    usize::MAX
                } else if let Some(i) = config.sections.iter().position(|(n, _)| n == name) {
                    i
                } else {
                    config.sections.push((name.to_owned(), Vec::new()));
                    config.sections.len() - 1
                });
                key = None;
                continue;
            }
            let s = section.ok_or_else(|| {
                format!("missing section header at {}:{}", path.display(), index + 1)
            })?;
            let (name, value) = line.split_once('=').ok_or_else(|| {
                format!("invalid config option at {}:{}", path.display(), index + 1)
            })?;
            let name = name.trim_end_matches(whitespace);
            if name.is_empty() {
                return Err(format!(
                    "empty config option at {}:{}",
                    path.display(),
                    index + 1
                ));
            }
            put(config.values(s), name, trim(value).to_owned());
            key = Some(name.to_owned());
        }
        for values in std::iter::once(&mut config.defaults)
            .chain(config.sections.iter_mut().map(|(_, values)| values))
        {
            for (_, value) in values {
                *value = value.trim_end_matches(whitespace).to_owned();
            }
        }
        Ok(config)
    }
    fn drift(&self) -> Vec<String> {
        let mut problems = Vec::new();
        for (name, values) in MANAGED {
            let Some((_, section)) = self.sections.iter().find(|(n, _)| n == name) else {
                problems.push(format!("missing section [{name}]"));
                continue;
            };
            for (key, expected) in *values {
                let actual = section
                    .iter()
                    .chain(&self.defaults)
                    .find(|(k, _)| k == key)
                    .map(|(_, v)| v.as_str());
                if actual != Some(*expected) {
                    problems.push(format!(
                        "[{name}] {key}={}, expected {}",
                        actual.map_or("None".into(), repr),
                        repr(expected)
                    ));
                }
            }
        }
        problems
    }
    fn reconcile(&mut self) {
        for (name, values) in MANAGED {
            let index = self
                .sections
                .iter()
                .position(|(n, _)| n == name)
                .unwrap_or_else(|| {
                    self.sections.push((name.to_string(), Vec::new()));
                    self.sections.len() - 1
                });
            for (key, value) in *values {
                put(&mut self.sections[index].1, key, value.to_string());
            }
        }
    }
    fn render(&self) -> String {
        let mut output = String::new();
        let defaults = (!self.defaults.is_empty()).then_some(("DEFAULT", &self.defaults));
        for (name, values) in defaults
            .into_iter()
            .chain(self.sections.iter().map(|(n, v)| (n.as_str(), v)))
        {
            output.push_str(&format!("[{name}]\n"));
            for (key, value) in values {
                output.push_str(&format!("{key}={}\n", value.replace('\n', "\n\t")));
            }
            output.push('\n');
        }
        output
    }
}

fn repr(value: &str) -> String {
    let quote = if value.contains('\'') && !value.contains('"') {
        '"'
    } else {
        '\''
    };
    let mut output = String::from(quote);
    for c in value.chars() {
        match c {
            '\\' => output.push_str("\\\\"),
            '\n' => output.push_str("\\n"),
            '\r' => output.push_str("\\r"),
            '\t' => output.push_str("\\t"),
            c if c == quote => {
                output.push('\\');
                output.push(c);
            }
            c if c.is_control() => output.push_str(&format!("\\x{:02x}", c as u32)),
            c => output.push(c),
        }
    }
    output.push(quote);
    output
}

fn safe_parent(path: &Path, create: bool) -> Result<PathBuf> {
    let path = env::current_dir().map_err(|e| e.to_string())?.join(path);
    let mut prefix = PathBuf::new();
    for component in path.parent().ok_or("missing config parent")?.components() {
        prefix.push(component);
        let metadata = match fs::symlink_metadata(&prefix) {
            Ok(m) => m,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                if !create {
                    return Err(format!(
                        "missing qBittorrent config parent: {}",
                        prefix.display()
                    ));
                }
                match fs::DirBuilder::new().mode(0o750).create(&prefix) {
                    Ok(()) => (),
                    Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => (),
                    Err(e) => return Err(e.to_string()),
                }
                fs::symlink_metadata(&prefix).map_err(|e| e.to_string())?
            }
            Err(e) => return Err(e.to_string()),
        };
        if !metadata.file_type().is_dir() {
            return Err(format!(
                "refusing unsafe qBittorrent config parent: {}",
                prefix.display()
            ));
        }
    }
    Ok(path)
}

fn run() -> Result<()> {
    let mut path =
        PathBuf::from("/srv/arbuzas/qbittorrent/storage/config/qBittorrent/qBittorrent.conf");
    let (mut uid, mut gid, mut check) = (None, None, false);
    let mut args = env::args().skip(1);
    let integer = Regex::new(r"^[+-]?[0-9]+(?:_[0-9]+)*$").unwrap();
    while let Some(arg) = args.next() {
        if arg == "--check" {
            check = true;
            continue;
        }
        if matches!(arg.as_str(), "-h" | "--help") {
            println!(
                "Reconcile Arbuzas qBittorrent config.\n--path PATH --uid UID --gid GID [--check]"
            );
            return Ok(());
        }
        let (flag, inline) = arg
            .split_once('=')
            .map_or((arg.as_str(), None), |(k, v)| (k, Some(v)));
        if !matches!(flag, "--path" | "--uid" | "--gid") {
            usage_error(&format!("unrecognized argument: {arg}"));
        }
        let value = inline
            .map(str::to_owned)
            .or_else(|| args.next())
            .unwrap_or_else(|| usage_error(&format!("{flag} requires a value")));
        if inline.is_none()
            && value != "-"
            && value.starts_with('-')
            && !integer.is_match(trim(&value))
        {
            usage_error(&format!("{flag} requires a value"));
        }
        if flag == "--path" {
            path = if value.is_empty() {
                ".".into()
            } else {
                value.into()
            };
        } else {
            if !integer.is_match(trim(&value)) {
                usage_error(&format!("{flag}: invalid integer"));
            }
            let n = trim(&value)
                .replace('_', "")
                .parse::<u32>()
                .ok()
                .filter(|v| *v > 0)
                .ok_or("qBittorrent uid and gid must be positive integers")?;
            if flag == "--uid" {
                uid = Some(n);
            } else {
                gid = Some(n);
            }
        }
    }
    let (uid, gid) = (
        uid.unwrap_or_else(|| usage_error("--uid is required")),
        gid.unwrap_or_else(|| usage_error("--gid is required")),
    );
    let path = safe_parent(&path, !check)?;
    let mut fallback = path.file_stem().unwrap_or_default().to_os_string();
    fallback.push("_new");
    if let Some(extension) = path.extension() {
        fallback.push(".");
        fallback.push(extension);
    }
    let fallback = path.with_file_name(fallback);
    let mut paths = vec![path];
    if fallback.exists()
        || fs::symlink_metadata(&fallback).is_ok_and(|m| m.file_type().is_symlink())
    {
        paths.push(fallback);
    }
    let mut problems = Vec::new();
    for path in paths {
        let mut config = Config::load(&path)?;
        if check {
            problems.extend(
                config
                    .drift()
                    .into_iter()
                    .map(|p| format!("{}: {p}", path.display())),
            );
        } else {
            config.reconcile();
            atomic_file::write(
                &path,
                config.render().as_bytes(),
                Some(fs::Permissions::from_mode(0o640)),
                Some((uid, gid)),
            )
            .map_err(|e| e.to_string())?;
        }
    }
    if !problems.is_empty() {
        return Err(format!(
            "qBittorrent managed config drift:\n  {}",
            problems.join("\n  ")
        ));
    }
    Ok(())
}
fn usage_error(message: &str) -> ! {
    eprintln!("{message}");
    process::exit(2)
}
fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        process::exit(1);
    }
}

const MANAGED: &[(&str, &[(&str, &str)])] = &[
    (
        "BitTorrent",
        &[
            ("Session\\AsyncIOThreadsCount", "2"),
            ("Session\\CheckingMemUsageSize", "8"),
            ("Session\\ConnectionSpeed", "10"),
            ("Session\\DefaultSavePath", "/downloads/"),
            ("Session\\DiskIOReadMode", "DisableOSCache"),
            ("Session\\DiskIOType", "SimplePreadPwrite"),
            ("Session\\DiskIOWriteMode", "DisableOSCache"),
            ("Session\\DiskQueueSize", "1048576"),
            ("Session\\FilePoolSize", "32"),
            ("Session\\GlobalMaxInactiveSeedingMinutes", "-1"),
            ("Session\\GlobalMaxRatio", "-1"),
            ("Session\\GlobalMaxSeedingMinutes", "-1"),
            ("Session\\HashingThreadsCount", "1"),
            ("Session\\MaxActiveCheckingTorrents", "1"),
            ("Session\\MaxConcurrentHTTPAnnounces", "10"),
            ("Session\\MaxConnections", "80"),
            ("Session\\MaxConnectionsPerTorrent", "20"),
            ("Session\\MaxUploads", "12"),
            ("Session\\MaxUploadsPerTorrent", "4"),
            ("Session\\Port", "45123"),
            ("Session\\QueueingSystemEnabled", "false"),
            ("Session\\RequestQueueSize", "50"),
            ("Session\\SaveResumeDataInterval", "1"),
            ("Session\\SendBufferLowWatermark", "16"),
            ("Session\\SendBufferWatermark", "128"),
            ("Session\\SendBufferWatermarkFactor", "25"),
            ("Session\\ShareLimitAction", "Stop"),
            ("Session\\SocketReceiveBufferSize", "65536"),
            ("Session\\SocketSendBufferSize", "65536"),
            ("Session\\TempPath", "/downloads/.incomplete/"),
            ("Session\\TempPathEnabled", "true"),
            ("Session\\TorrentStopCondition", "MetadataReceived"),
        ],
    ),
    (
        "Preferences",
        &[
            ("WebUI\\Address", "*"),
            ("WebUI\\AlternativeUIEnabled", "true"),
            (
                "WebUI\\AuthSubnetWhitelist",
                "127.0.0.1/32, ::1/128, 172.29.246.0/28, 100.64.0.0/10, fd7a:115c:a1e0::/48",
            ),
            ("WebUI\\AuthSubnetWhitelistEnabled", "true"),
            ("WebUI\\CSRFProtection", "true"),
            ("WebUI\\ClickjackingProtection", "true"),
            ("WebUI\\HostHeaderValidation", "true"),
            ("WebUI\\LocalHostAuth", "false"),
            ("WebUI\\Port", "24680"),
            ("WebUI\\ReverseProxySupportEnabled", "true"),
            ("WebUI\\RootFolder", "/vuetorrent"),
            ("WebUI\\SecureCookie", "true"),
            (
                "WebUI\\ServerDomains",
                "\"arbuzas-vps.tail9345a.ts.net;localhost;127.0.0.1;qbittorrent\"",
            ),
            ("WebUI\\TrustedReverseProxiesList", "172.29.246.1"),
            ("WebUI\\UseUPnP", "false"),
            ("WebUI\\HTTPS\\Enabled", "false"),
        ],
    ),
];
