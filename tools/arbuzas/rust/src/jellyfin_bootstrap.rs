//! Idempotent Jellyfin setup; curl is only the existing HTTP platform adapter.
use serde_json::{Value, json};
#[cfg(target_os = "linux")]
use std::os::unix::process::CommandExt;
use std::{
    collections::{BTreeMap, BTreeSet},
    env,
    fs::{self, OpenOptions},
    io::{Read, Write},
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::Path,
    process::{Command, Stdio},
};
use unicode_casefold::UnicodeCaseFold;
const AUTH: &str = "MediaBrowser Client=\"Arbuzas Jellyfin Bootstrap\", Device=\"kitty-gration\", DeviceId=\"arbuzas-jellyfin-bootstrap\", Version=\"1.0.0\"";
const HEAVY: [&str; 7] = [
    "DownloadLyrics",
    "DownloadSubtitles",
    "KeyframeExtraction",
    "MoveTrickplayImages",
    "RefreshChapterImages",
    "RefreshTrickplayImages",
    "TaskExtractMediaSegments",
];
const TICKS: i64 = 144000000000;
#[derive(Debug)]
struct Error {
    message: String,
    status: Option<u16>,
}
impl From<String> for Error {
    fn from(message: String) -> Self {
        Self {
            message,
            status: None,
        }
    }
}
impl From<&str> for Error {
    fn from(message: &str) -> Self {
        message.to_owned().into()
    }
}
type Result<T> = std::result::Result<T, Error>;
fn require(ok: bool, message: impl Into<String>) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err(message.into().into())
    }
}
fn fold(value: &str) -> String {
    // The deployed Python uses Unicode 15.1. Newer Rust case assignments must
    // not change existing user lookup; change this floor only with that contract.
    value.chars().fold(String::new(), |mut out,c| {
        if matches!(c as u32,7305|42955|42956|42958|42962|42964|42970|42972|68944..=68965|93856..=93880) {
            out.push(c);
        } else { out.extend(c.to_lowercase().case_fold()); }
        out
    })
}
fn config_string(value: &str) -> String {
    format!(
        "\"{}\"",
        value
            .replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('\r', "\\r")
            .replace('\n', "\\n")
    )
}
struct Api {
    url: String,
    timeout: f64,
}
impl Api {
    fn call(
        &self,
        method: &str,
        path: &str,
        token: &str,
        payload: Option<Value>,
        expect_json: bool,
        long: bool,
    ) -> Result<Value> {
        require(
            !token.contains(['\r', '\n']),
            "Jellyfin authentication returned an invalid session",
        )?;
        let authorization = if token.is_empty() {
            AUTH.to_owned()
        } else {
            format!("{AUTH}, Token=\"{token}\"")
        };
        let mut config = format!(
            "header = {}\nheader = {}\n",
            config_string("Accept: application/json"),
            config_string(&format!("Authorization: {authorization}"))
        );
        if let Some(payload) = payload {
            config.push_str(&format!(
                "header = {}\ndata-binary = {}\n",
                config_string("Content-Type: application/json"),
                config_string(&payload.to_string())
            ));
        }
        let mut command = Command::new("curl");
        command
            .args([
                "--disable",
                "--silent",
                "--show-error",
                "--config",
                "-",
                "--request",
                method,
                "--url",
                &format!("{}{path}", self.url),
                "--max-time",
                &(if long {
                    self.timeout.max(300.0)
                } else {
                    self.timeout
                })
                .to_string(),
                "--write-out",
                "\n%{http_code}",
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(target_os = "linux")]
        unsafe {
            let parent = libc::getpid();
            command.pre_exec(move || {
                if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM) != 0 {
                    return Err(std::io::Error::last_os_error());
                }
                if libc::getppid() != parent {
                    libc::_exit(143);
                }
                Ok(())
            });
        }
        let mut child = command
            .spawn()
            .map_err(|_| Error::from("could not start Jellyfin HTTP adapter"))?;
        if child
            .stdin
            .take()
            .unwrap()
            .write_all(config.as_bytes())
            .is_err()
        {
            let _ = child.kill();
            let _ = child.wait();
            return Err("could not deliver Jellyfin request".into());
        }
        let output = child
            .wait_with_output()
            .map_err(|_| Error::from("could not collect Jellyfin response"))?;
        if !output.status.success() {
            return Err(format!("could not reach Jellyfin at {}", self.url).into());
        }
        let split = output
            .stdout
            .iter()
            .rposition(|c| *c == b'\n')
            .ok_or_else(|| Error::from("Jellyfin HTTP adapter returned no status"))?;
        let (body, status) = output.stdout.split_at(split);
        let status = std::str::from_utf8(&status[1..])
            .map_err(|_| Error::from("invalid Jellyfin HTTP status"))?
            .parse::<u16>()
            .map_err(|_| Error::from("invalid Jellyfin HTTP status"))?;
        if status >= 400 {
            return Err(Error {
                message: format!("Jellyfin API {method} {path} returned HTTP {status}"),
                status: Some(status),
            });
        }
        if body.is_empty() || !expect_json {
            return Ok(Value::Null);
        }
        serde_json::from_slice(body)
            .map_err(|_| format!("Jellyfin API {method} {path} returned invalid JSON").into())
    }
    fn get(&self, path: &str, token: &str) -> Result<Value> {
        self.call("GET", path, token, None, true, false)
    }
    fn post(&self, path: &str, token: &str, value: Value) -> Result<()> {
        self.call("POST", path, token, Some(value), false, false)
            .map(|_| ())
    }
    fn info(&self) -> Result<Value> {
        let info = self.get("/System/Info/Public", "")?;
        require(
            info.is_object(),
            "Jellyfin public system information is malformed",
        )?;
        require(
            info["Version"] == "12.1.0",
            format!("Jellyfin version is {}, expected '12.1.0'", info["Version"]),
        )?;
        Ok(info)
    }
    fn authenticate(&self, name: &str, password: &str) -> Result<(String, Value)> {
        let v = self.call(
            "POST",
            "/Users/AuthenticateByName",
            "",
            Some(json!({"Username":name,"Pw":password})),
            true,
            false,
        )?;
        require(
            v.is_object(),
            "Jellyfin authentication response is malformed",
        )?;
        let token = v["AccessToken"]
            .as_str()
            .filter(|s| !s.is_empty())
            .ok_or_else(|| Error::from("Jellyfin authentication did not return a session"))?;
        require(
            v["User"].is_object(),
            "Jellyfin authentication did not return a session",
        )?;
        Ok((token.to_owned(), v["User"].clone()))
    }
    fn logout(&self, token: &str) {
        let _ = self.post("/Sessions/Logout", token, json!({}));
    }
    fn passwordless(&self, name: &str) -> Result<bool> {
        match self.authenticate(name, "") {
            Ok((token, user)) => {
                self.logout(&token);
                Ok(user["Name"].as_str().is_some_and(|n| fold(n) == fold(name)))
            }
            Err(e) if e.status == Some(401) => Ok(false),
            Err(e) => Err(e),
        }
    }
}
fn password(path: &Path) -> Result<String> {
    require(
        path.is_absolute(),
        "--admin-password-file must be an absolute path",
    )?;
    let metadata = fs::symlink_metadata(path).map_err(|_| {
        Error::from(format!(
            "missing administrator password file: {}",
            path.display()
        ))
    })?;
    require(
        metadata.is_file() && !metadata.file_type().is_symlink(),
        format!(
            "administrator password file must be a regular non-symlink: {}",
            path.display()
        ),
    )?;
    let mut file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)
        .map_err(|_| Error::from("could not open administrator password file"))?;
    let metadata = file
        .metadata()
        .map_err(|_| Error::from("could not inspect administrator password file"))?;
    require(
        metadata.is_file(),
        "administrator password file must be regular",
    )?;
    require(
        metadata.uid() == 0,
        format!(
            "administrator password file must be owned by root: {}",
            path.display()
        ),
    )?;
    require(
        metadata.mode() & 0o077 == 0,
        format!(
            "administrator password file must not be accessible by group or others: {}",
            path.display()
        ),
    )?;
    require(
        metadata.len() <= 4096,
        "administrator password file is unexpectedly large",
    )?;
    let mut bytes = Vec::new();
    Read::by_ref(&mut file)
        .take(4097)
        .read_to_end(&mut bytes)
        .map_err(|_| Error::from("could not read administrator password file"))?;
    require(
        bytes.len() <= 4096,
        "administrator password file is unexpectedly large",
    )?;
    while bytes.last().is_some_and(|c| [b'\r', b'\n'].contains(c)) {
        bytes.pop();
    }
    require(
        !bytes.iter().any(|c| [b'\r', b'\n', 0].contains(c)),
        "administrator password must be a single text line",
    )?;
    let password = String::from_utf8(bytes)
        .map_err(|_| Error::from("administrator password must be UTF-8 text"))?;
    require(
        (24..=256).contains(&password.chars().count()),
        "administrator password must contain between 24 and 256 characters",
    )?;
    Ok(password)
}
fn objects(value: Value, label: &str) -> Result<Vec<Value>> {
    require(
        value.is_array() && value.as_array().unwrap().iter().all(Value::is_object),
        format!("Jellyfin {label} list is malformed"),
    )?;
    Ok(value.as_array().unwrap().clone())
}
fn users(api: &Api, token: &str) -> Result<BTreeMap<String, Value>> {
    let mut by_name = BTreeMap::new();
    for user in objects(api.get("/Users", token)?, "user")? {
        let name = user["Name"]
            .as_str()
            .filter(|s| !s.is_empty())
            .ok_or_else(|| Error::from("Jellyfin returned a user without a name"))?;
        require(
            !by_name.contains_key(&fold(name)),
            format!("Jellyfin contains duplicate user name: {name}"),
        )?;
        by_name.insert(fold(name), user);
    }
    Ok(by_name)
}
fn policy(user: &Value) -> Result<Value> {
    require(
        user["Policy"].is_object(),
        format!("Jellyfin user {} has no policy", user["Name"]),
    )?;
    Ok(user["Policy"].clone())
}
fn merge(mut value: Value, desired: Value) -> Result<Value> {
    let map = value
        .as_object_mut()
        .ok_or_else(|| Error::from("Jellyfin configuration is malformed"))?;
    map.extend(desired.as_object().unwrap().clone());
    Ok(value)
}
fn media_policy() -> Value {
    json!({"IsAdministrator":false,"IsHidden":false,"IsDisabled":false,"EnableCollectionManagement":false,"EnableSubtitleManagement":false,"EnableLyricManagement":false,"EnableRemoteControlOfOtherUsers":false,"EnableSharedDeviceControl":false,"EnableRemoteAccess":true,"EnableLiveTvManagement":false,"EnableLiveTvAccess":false,"EnableMediaPlayback":true,"EnableAudioPlaybackTranscoding":true,"EnableVideoPlaybackTranscoding":false,"EnablePlaybackRemuxing":true,"ForceRemoteSourceTranscoding":false,"EnableContentDeletion":false,"EnableContentDeletionFromFolders":[],"EnableContentDownloading":true,"EnableSyncTranscoding":false,"EnableMediaConversion":false,"EnablePublicSharing":false,"EnableAllDevices":true,"EnableAllFolders":true,"EnableAllChannels":true})
}
fn library_options() -> Value {
    json!({"Enabled":true,"EnablePhotos":false,"EnableRealtimeMonitor":true,"EnableLUFSScan":false,"EnableChapterImageExtraction":false,"ExtractChapterImagesDuringLibraryScan":false,"EnableTrickplayImageExtraction":false,"ExtractTrickplayImagesDuringLibraryScan":false,"SaveLocalMetadata":false,"SaveSubtitlesWithMedia":false,"SaveLyricsWithMedia":false,"SaveTrickplayWithMedia":false,"SubtitleDownloadLanguages":[],"AutomaticallyAddToCollection":false,"PathInfos":[{"Path":"/media"}]})
}
fn network_options() -> Value {
    json!({"AutoDiscovery":false,"EnableUPnP":false,"EnableRemoteAccess":true,"EnablePublishedServerUriByRequest":true})
}
fn encoding_options() -> Value {
    json!({"TranscodingTempPath":"/transcodes","HardwareAccelerationType":"none","EnableHardwareEncoding":false})
}
fn startup(api: &Api, admin: &str, password: &str) -> Result<()> {
    if api.info()?["StartupWizardCompleted"] == true {
        return Ok(());
    }
    api.get("/Startup/User", "")?;
    api.post("/Startup/Configuration","",json!({"ServerName":"Kidigration Media","UICulture":"en-US","MetadataCountryCode":"LV","PreferredMetadataLanguage":"en"}))?;
    api.post(
        "/Startup/User",
        "",
        json!({"Name":admin,"Password":password}),
    )?;
    api.post(
        "/Startup/RemoteAccess",
        "",
        json!({"EnableRemoteAccess":true,"EnableAutomaticPortMapping":false}),
    )?;
    api.post("/Startup/Complete", "", json!({}))
}
fn reconcile_users(api: &Api, token: &str, admin: &str, media: &str) -> Result<()> {
    let mut by_name = users(api, token)?;
    let administrator = by_name
        .get(&fold(admin))
        .cloned()
        .ok_or_else(|| Error::from(format!("missing Jellyfin administrator: {admin}")))?;
    if !by_name.contains_key(&fold(media)) {
        api.call(
            "POST",
            "/Users/New",
            token,
            Some(json!({"Name":media})),
            true,
            false,
        )?;
        by_name = users(api, token)?;
    }
    let user = by_name
        .get(&fold(media))
        .ok_or_else(|| Error::from(format!("could not create Jellyfin media user: {media}")))?;
    api.post(
        &format!(
            "/Users/{}/Policy",
            administrator["Id"].as_str().unwrap_or("")
        ),
        token,
        merge(
            policy(&administrator)?,
            json!({"IsAdministrator":true,"IsHidden":true,"IsDisabled":false}),
        )?,
    )?;
    api.post(
        &format!("/Users/{}/Policy", user["Id"].as_str().unwrap_or("")),
        token,
        merge(policy(user)?, media_policy())?,
    )?;
    if !api.passwordless(media)? {
        api.post(
            &format!(
                "/Users/Password?userId={}",
                encode(user["Id"].as_str().unwrap_or(""))
            ),
            token,
            json!({"ResetPassword":true}),
        )?;
    }
    Ok(())
}
fn encode(value: &str) -> String {
    value
        .bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
                (b as char).to_string()
            } else if b == b' ' {
                "+".into()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}
fn reconcile_config(api: &Api, token: &str) -> Result<()> {
    let current = api.get("/System/Configuration/network", token)?;
    require(
        current.is_object(),
        "Jellyfin network configuration is malformed",
    )?;
    let mut proxies = BTreeSet::from(["172.29.247.1".to_owned()]);
    for proxy in current["KnownProxies"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter(|s| !s.is_empty())
    {
        proxies.insert(proxy.to_owned());
    }
    let mut desired = network_options();
    desired["KnownProxies"] = json!(proxies);
    api.post(
        "/System/Configuration/network",
        token,
        merge(current, desired)?,
    )?;
    let current = api.get("/System/Configuration/encoding", token)?;
    require(
        current.is_object(),
        "Jellyfin encoding configuration is malformed",
    )?;
    api.post(
        "/System/Configuration/encoding",
        token,
        merge(current, encoding_options())?,
    )
}
fn libraries(api: &Api, token: &str) -> Result<Vec<Value>> {
    objects(api.get("/Library/VirtualFolders", token)?, "library")
}
fn reconcile_library(api: &Api, token: &str) -> Result<()> {
    let mut libraries = libraries(api, token)?;
    let mut matches: Vec<Value> = libraries
        .iter()
        .filter(|v| v["Name"] == "Torrent Library")
        .cloned()
        .collect();
    require(
        matches.len() <= 1,
        "Jellyfin contains duplicate library: Torrent Library",
    )?;
    for library in &libraries {
        if library["Name"] != "Torrent Library"
            && library["Locations"]
                .as_array()
                .is_some_and(|v| v.iter().any(|v| v == "/media"))
        {
            return Err(format!(
                "another Jellyfin library already uses /media: {}",
                library["Name"]
            )
            .into());
        }
    }
    if matches.is_empty() {
        api.call("POST","/Library/VirtualFolders?name=Torrent+Library&collectionType=mixed&paths=%2Fmedia&refreshLibrary=true",token,Some(json!({"LibraryOptions":library_options()})),false,true)?;
        libraries = self::libraries(api, token)?;
        matches = libraries
            .into_iter()
            .filter(|v| v["Name"] == "Torrent Library")
            .collect();
    }
    require(
        matches.len() == 1,
        "could not create Jellyfin library: Torrent Library",
    )?;
    let library = &matches[0];
    require(
        library["CollectionType"] == "mixed",
        format!(
            "Torrent Library has collection type {}, expected 'mixed'",
            library["CollectionType"]
        ),
    )?;
    require(
        library["Locations"] == json!(["/media"]),
        format!(
            "Torrent Library locations are {}, expected ['/media']",
            library["Locations"]
        ),
    )?;
    require(
        library["LibraryOptions"].is_object(),
        "Torrent Library options are malformed",
    )?;
    api.post("/Library/VirtualFolders/LibraryOptions",token,json!({"Id":library["ItemId"],"LibraryOptions":merge(library["LibraryOptions"].clone(),library_options())?}))
}
fn tasks(api: &Api, token: &str) -> Result<BTreeMap<String, Value>> {
    let mut out = BTreeMap::new();
    for task in objects(api.get("/ScheduledTasks", token)?, "scheduled task")? {
        if let Some(key) = task["Key"].as_str() {
            out.insert(key.to_owned(), task);
        }
    }
    Ok(out)
}
fn reconcile_tasks(api: &Api, token: &str) -> Result<()> {
    let tasks = tasks(api, token)?;
    let refresh = tasks
        .get("RefreshLibrary")
        .ok_or_else(|| Error::from("Jellyfin has no RefreshLibrary scheduled task"))?;
    api.post(
        &format!(
            "/ScheduledTasks/{}/Triggers",
            refresh["Id"].as_str().unwrap_or("")
        ),
        token,
        json!([{"Type":"DailyTrigger","TimeOfDayTicks":TICKS}]),
    )?;
    for key in HEAVY {
        let task = tasks.get(key).ok_or_else(|| {
            Error::from(format!("Jellyfin has no expected scheduled task: {key}"))
        })?;
        api.post(
            &format!(
                "/ScheduledTasks/{}/Triggers",
                task["Id"].as_str().unwrap_or("")
            ),
            token,
            json!([]),
        )?;
    }
    Ok(())
}
fn mismatch(problems: &mut Vec<String>, current: &Value, desired: &Value, prefix: &str) {
    for (key, value) in desired.as_object().unwrap() {
        if current[key] != *value {
            problems.push(format!(
                "{prefix} {key} is {}, expected {value}",
                current[key]
            ));
        }
    }
}
fn verify(api: &Api, token: &str, admin: &str, media: &str) -> Result<()> {
    let mut problems = Vec::new();
    if api.info()?["StartupWizardCompleted"] != true {
        problems.push("startup wizard is not complete".into());
    }
    let users = users(api, token)?;
    if let Some(user) = users.get(&fold(admin)) {
        let p = policy(user)?;
        if p["IsAdministrator"] != true {
            problems.push("administrator is not an administrator".into());
        }
        if p["IsHidden"] != true {
            problems.push("administrator is not hidden".into());
        }
    } else {
        problems.push(format!("missing administrator '{admin}'"));
    }
    if let Some(user) = users.get(&fold(media)) {
        let p = policy(user)?;
        let mut expected = media_policy();
        expected.as_object_mut().unwrap().retain(|key, _| {
            [
                "IsAdministrator",
                "IsHidden",
                "IsDisabled",
                "EnableMediaPlayback",
                "EnableAudioPlaybackTranscoding",
                "EnableVideoPlaybackTranscoding",
                "EnablePlaybackRemuxing",
                "EnableContentDeletion",
                "EnableSyncTranscoding",
                "EnableMediaConversion",
                "EnablePublicSharing",
            ]
            .contains(&key.as_str())
        });
        mismatch(&mut problems, &p, &expected, "media policy");
        if !api.passwordless(media)? {
            problems.push("media user is not passwordless".into());
        }
    } else {
        problems.push(format!("missing media user '{media}'"));
    }
    let public = api.get("/Users/Public", "")?;
    if let Some(public) = public.as_array() {
        let visible: BTreeSet<&str> = public.iter().filter_map(|u| u["Name"].as_str()).collect();
        if !visible.contains(media) {
            problems.push("media user is not visible on the login screen".into());
        }
        if visible.contains(admin) {
            problems.push("administrator is visible on the login screen".into());
        }
    } else {
        problems.push("public user list is malformed".into());
    }
    let libraries = libraries(api, token)?;
    let matches: Vec<&Value> = libraries
        .iter()
        .filter(|v| v["Name"] == "Torrent Library")
        .collect();
    if matches.len() != 1 {
        problems.push("expected one 'Torrent Library' library".into());
    } else {
        let library = matches[0];
        if library["CollectionType"] != "mixed" {
            problems.push("torrent library is not mixed content".into());
        }
        if library["Locations"] != json!(["/media"]) {
            problems.push("torrent library is not rooted at /media".into());
        }
        if library["LibraryOptions"].is_object() {
            mismatch(
                &mut problems,
                &library["LibraryOptions"],
                &library_options(),
                "library option",
            );
        } else {
            problems.push("torrent library options are malformed".into());
        }
    }
    let network = api.get("/System/Configuration/network", token)?;
    if network.is_object() {
        mismatch(
            &mut problems,
            &network,
            &network_options(),
            "network setting",
        );
        if !network["KnownProxies"]
            .as_array()
            .is_some_and(|v| v.iter().any(|v| v == "172.29.247.1"))
        {
            problems.push("Docker gateway is not a known Jellyfin proxy".into());
        }
    } else {
        problems.push("network configuration is malformed".into());
    }
    let encoding = api.get("/System/Configuration/encoding", token)?;
    if encoding.is_object() {
        if encoding["TranscodingTempPath"] != "/transcodes" {
            problems.push("transcoding temporary path is not /transcodes".into());
        }
        if encoding["HardwareAccelerationType"] != "none" {
            problems.push("hardware acceleration is not disabled".into());
        }
        if encoding["EnableHardwareEncoding"] != false {
            problems.push("hardware encoding is not disabled".into());
        }
    } else {
        problems.push("encoding configuration is malformed".into());
    }
    let tasks = tasks(api, token)?;
    if let Some(task) = tasks.get("RefreshLibrary") {
        let good = task["Triggers"].as_array().is_some_and(|t| {
            t.len() == 1 && t[0]["Type"] == "DailyTrigger" && t[0]["TimeOfDayTicks"] == TICKS
        });
        if !good {
            problems.push("library fallback scan is not scheduled once daily at 04:00".into());
        }
    } else {
        problems.push("RefreshLibrary scheduled task is missing".into());
    }
    for key in HEAVY {
        if let Some(task) = tasks.get(key) {
            if task["Triggers"] != json!([]) {
                problems.push(format!("scheduled task {key} is not disabled"));
            }
        } else {
            problems.push(format!("scheduled task {key} is missing"));
        }
    }
    require(
        problems.is_empty(),
        format!(
            "Jellyfin configuration drift:\n  - {}",
            problems.join("\n  - ")
        ),
    )
}
fn run() -> Result<()> {
    let raw: Vec<_> = env::args_os().skip(1).collect();
    if let [action, path] = raw.as_slice() && action == "create-password" {
        return create_password(Path::new(path));
    }
    let args: Vec<String> = env::args()
        .skip(1)
        .flat_map(|arg| {
            if arg.starts_with("--")
                && let Some((key, value)) = arg.split_once('=')
            {
                return vec![key.to_owned(), value.to_owned()];
            }
            vec![arg]
        })
        .collect();
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!("arbuzas-jellyfin-bootstrap bootstrap|check --url URL --admin-password-file PATH [--admin-name NAME] [--media-name NAME] [--timeout SECONDS]; create-password PATH");
        return Ok(());
    }
    let action = args
        .first()
        .ok_or_else(|| Error::from("bootstrap or check is required"))?;
    require(
        ["bootstrap", "check"].contains(&action.as_str()),
        "bootstrap or check is required",
    )?;
    let mut options = BTreeMap::new();
    let mut iter = args[1..].iter();
    while let Some(key) = iter.next() {
        require(
            [
                "--url",
                "--admin-password-file",
                "--admin-name",
                "--media-name",
                "--timeout",
            ]
            .contains(&key.as_str()),
            format!("unknown argument: {key}"),
        )?;
        options.insert(
            key.as_str(),
            iter.next()
                .ok_or_else(|| Error::from(format!("missing value for {key}")))?
                .as_str(),
        );
    }
    let url = options
        .get("--url")
        .ok_or_else(|| Error::from("--url is required"))?;
    let path = options
        .get("--admin-password-file")
        .ok_or_else(|| Error::from("--admin-password-file is required"))?;
    let timeout = options
        .get("--timeout")
        .unwrap_or(&"30")
        .parse::<f64>()
        .map_err(|_| Error::from("--timeout must be positive"))?;
    require(
        timeout.is_finite() && timeout > 0.0,
        "--timeout must be positive",
    )?;
    let admin = options.get("--admin-name").unwrap_or(&"JellyfinAdmin");
    let media = options.get("--media-name").unwrap_or(&"Media");
    let password = password(Path::new(path))?;
    let api = Api {
        url: url.trim_end_matches('/').into(),
        timeout,
    };
    if action == "check" {
        require(
            api.info()?["StartupWizardCompleted"] == true,
            "Jellyfin startup wizard is not complete",
        )?;
    } else {
        startup(&api, admin, &password)?;
    }
    let (token, _) = api.authenticate(admin, &password)?;
    let result = (|| {
        if action == "bootstrap" {
            reconcile_users(&api, &token, admin, media)?;
            reconcile_config(&api, &token)?;
            reconcile_library(&api, &token)?;
            reconcile_tasks(&api, &token)?;
        }
        verify(&api, &token, admin, media)
    })();
    api.logout(&token);
    result?;
    println!(
        "{}",
        if action == "bootstrap" {
            "Jellyfin bootstrap complete"
        } else {
            "Jellyfin configuration verified"
        }
    );
    Ok(())
}
fn main() {
    if let Err(e) = run() {
        eprintln!("Jellyfin bootstrap: {}", e.message);
        std::process::exit(1);
    }
}

fn create_password(path: &Path) -> Result<()> {
    // Forty-eight random bytes encode to exactly 64 URL-safe characters.
    // Complete bytes precede no-clobber publication: faults cannot turn a retry
    // into acceptance of an empty/partial password or rotate an existing one.
    require(path.is_absolute(), "password path must be absolute")?;
    let mut random = [0u8; 48];
    fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut random))
        .map_err(|e| Error::from(e.to_string()))?;
    let alphabet = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut encoded = Vec::with_capacity(65);
    for bytes in random.chunks_exact(3) {
        encoded.extend([alphabet[(bytes[0] >> 2) as usize],
            alphabet[(((bytes[0] & 3) << 4) | (bytes[1] >> 4)) as usize],
            alphabet[(((bytes[1] & 15) << 2) | (bytes[2] >> 6)) as usize],
            alphabet[(bytes[2] & 63) as usize]]);
    }
    encoded.push(b'\n');
    let mut staged = tempfile::Builder::new().prefix(".jellyfin-password.")
        .tempfile_in(path.parent().ok_or("missing password directory")?)
        .map_err(|e| Error::from(e.to_string()))?;
    unsafe { libc::signal(libc::SIGXFSZ, libc::SIG_IGN); }
    staged.write_all(&encoded).and_then(|()| staged.flush())
        .and_then(|()| staged.as_file().sync_all()).map_err(|e| Error::from(e.to_string()))?;
    staged.persist_noclobber(path).map_err(|e| Error::from(e.error.to_string()))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::fold;
    use sha2::{Digest, Sha256};
    #[test]
    fn preserves_deployed_unicode_15_1_user_lookup() {
        // Independent baseline: all scalar values in actual host Python 15.1;
        // SHA256 over LE32 codepoint, LE32 UTF8 byte length, then folded bytes.
        let mut hash = Sha256::new();
        for n in 0..0x110000 {
            if let Some(c) = char::from_u32(n) {
                let folded = fold(&c.to_string());
                if folded != c.to_string() {
                    hash.update(n.to_le_bytes());
                    hash.update((folded.len() as u32).to_le_bytes());
                    hash.update(folded.as_bytes());
                }
            }
        }
        assert_eq!(
            format!("{:x}", hash.finalize()),
            "cd8d7f5c8c73006a4e7750386ed4b4bed1ac53e644f3ab09e37686bd465cf23f"
        );
    }
}
