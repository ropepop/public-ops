//! MeshCentral's existing private-state and container checks.
use super::*;

pub(super) fn state() -> Result<()> {
    for path in [
        "/etc/example.invalid/env/meshcentral.env",
        "/etc/example.invalid/env/meshcentral-config.json",
        "/etc/example.invalid/secrets/meshcentral/cloudflare-api-token",
        "/etc/example.invalid/secrets/meshcentral/webserver-cert-private.key",
    ] {
        let meta = fs::symlink_metadata(path).map_err(|e| e.to_string())?;
        require(
            meta.is_file() && meta.mode() & 0o7777 == 0o600,
            format!("unsafe MeshCentral private file: {path}"),
        )?;
        require(
            meta.uid() == 0 && meta.gid() == 0,
            format!("unsafe MeshCentral private ownership: {path}"),
        )?;
    }
    fn walk(path: &Path) -> Result<()> {
        let meta = fs::symlink_metadata(path).map_err(|e| e.to_string())?;
        require(
            !meta.is_symlink(),
            format!("unsafe MeshCentral state link: {}", path.display()),
        )?;
        let mode = if meta.is_dir() {
            0o700
        } else if meta.is_file() {
            0o600
        } else {
            return Err(format!(
                "unsafe MeshCentral state object: {}",
                path.display()
            ));
        };
        require(
            meta.mode() & 0o7777 == mode && meta.uid() == 0 && meta.gid() == 0,
            format!("unsafe MeshCentral state metadata: {}", path.display()),
        )?;
        if meta.is_dir() {
            for child in fs::read_dir(path).map_err(|e| e.to_string())? {
                walk(&child.map_err(|e| e.to_string())?.path())?;
            }
        }
        Ok(())
    }
    for path in [
        "/srv/example.invalid/meshcentral/data",
        "/srv/example.invalid/meshcentral/files",
        "/srv/example.invalid/meshcentral/web",
        "/srv/example.invalid/meshcentral/backups",
    ] {
        walk(Path::new(path))?;
    }
    let config = load("/etc/example.invalid/env/meshcentral-config.json")?;
    let settings = get(&config, "settings");
    let domain = get(get(&config, "domains"), "");
    let passwords = get(domain, "passwordRequirements");
    for (key, expected) in [
        ("tlsOffload", json!(false)),
        ("allowFraming", json!(false)),
        ("allowLoginToken", json!(false)),
        ("sessionTime", json!(60)),
        (
            "maxInvalidLogin",
            json!({"time":10,"count":5,"coolofftime":30}),
        ),
        (
            "maxInvalid2fa",
            json!({"time":10,"count":5,"coolofftime":30}),
        ),
    ] {
        let actual = get(settings, key);
        require(
            equal(actual, &expected),
            format!(
                "MeshCentral setting {key} is {}, expected {}",
                py(actual, true),
                py(&expected, true)
            ),
        )?;
    }
    require(
        get(domain, "newAccounts") == &json!(false)
            && equal(get(domain, "userSessionIdleTimeout"), &json!(30)),
        "MeshCentral account or idle-session policy is unsafe",
    )?;
    require(
        equal(get(passwords, "min"), &json!(14))
            && get(passwords, "banCommonPasswords") != &json!(true),
        "MeshCentral password policy is unsafe",
    )?;
    require(
        get(passwords, "loginTokens") == &json!(false)
            && get(passwords, "force2factor") == &json!(false),
        "MeshCentral login-token or optional-MFA policy is unsafe",
    )?;
    require(
        get(passwords, "otp2factor") == &json!(true),
        "MeshCentral TOTP enrollment is disabled",
    )
}

pub(super) fn inspect(payload: &Value, port: &str) -> Result<()> {
    let container = first(payload)?;
    let host = get(container, "HostConfig");
    let config = get(container, "Config");
    require(
        get(config, "User") == &json!("0:0"),
        format!(
            "MeshCentral runs as {}, expected explicit root",
            py(get(config, "User"), true)
        ),
    )?;
    object_equal(
        get(config, "Image"),
        json!(
            "ghcr.io/ylianst/meshcentral:1.2.6-slim@sha256:48f9cb31bd1e9209b043f30c2a70a0eac1595d330b1a71ab04551eefc03347e3"
        ),
        "MeshCentral image is not pinned as expected",
    )?;
    object_equal(
        get(config, "Entrypoint"),
        json!([
            "/bin/bash",
            "-lc",
            "umask 077; exec /bin/bash /opt/meshcentral/entrypoint.sh"
        ]),
        "MeshCentral private-file umask entrypoint is missing",
    )?;
    require(
        get(host, "ReadonlyRootfs") == &json!(true) && get(host, "Privileged") == &json!(false),
        "MeshCentral root filesystem or privilege policy is unsafe",
    )?;
    object_equal(
        get(host, "CapDrop"),
        json!(["ALL"]),
        "MeshCentral capability policy is unsafe",
    )?;
    require(
        contains(get(host, "SecurityOpt"), "no-new-privileges:true"),
        format!(
            "MeshCentral no-new-privileges is missing: {}",
            py(get(host, "SecurityOpt"), true)
        ),
    )?;
    object_equal(
        get(host, "PidsLimit"),
        json!(256),
        "MeshCentral process limit is unsafe",
    )?;
    let log = get(host, "LogConfig");
    require(
        get(log, "Type") == &json!("local")
            && equal(
                get(log, "Config"),
                &json!({"max-file":"3","max-size":"10m"}),
            ),
        format!("MeshCentral logging is not bounded: {}", py(log, true)),
    )?;
    let tmpfs = get(host, "Tmpfs");
    require(
        keys(tmpfs)? == BTreeSet::from(["/tmp".into()])
            && ["rw", "noexec", "nosuid", "nodev"].iter().all(|want| {
                get(tmpfs, "/tmp")
                    .as_str()
                    .is_some_and(|s| s.split(',').any(|flag| flag == *want))
            }),
        format!("MeshCentral tmpfs policy is unsafe: {}", py(tmpfs, true)),
    )?;
    let actual = mounts(container)?;
    object_equal(
        &actual,
        json!({
            "/opt/meshcentral/meshcentral-data":["/srv/example.invalid/meshcentral/data",true],
            "/opt/meshcentral/meshcentral-files":["/srv/example.invalid/meshcentral/files",true],
            "/opt/meshcentral/meshcentral-web":["/srv/example.invalid/meshcentral/web",true],
            "/opt/meshcentral/meshcentral-backups":["/srv/example.invalid/meshcentral/backups",true],
            "/opt/meshcentral/meshcentral-data/config.json":["/etc/example.invalid/env/meshcentral-config.json",false],
            "/opt/meshcentral/meshcentral-data/webserver-cert-public.crt":["/etc/example.invalid/secrets/meshcentral/webserver-cert-public.crt",false],
            "/opt/meshcentral/meshcentral-data/webserver-cert-private.key":["/etc/example.invalid/secrets/meshcentral/webserver-cert-private.key",false]
        }),
        "unexpected MeshCentral mounts",
    )?;
    let network = get(container, "NetworkSettings");
    let networks = keys(network.get("Networks").unwrap_or(&json!({})))?;
    require(
        networks == BTreeSet::from(["arbuzas_meshcentral_private".into()]),
        format!(
            "unexpected MeshCentral networks: {}",
            py(&json!(networks), true)
        ),
    )?;
    let mut published = BTreeMap::new();
    let ports = get(network, "Ports");
    if truth(ports) {
        for (key, value) in entries(ports)? {
            if truth(value) {
                published.insert(key.as_str(), value);
            }
        }
    }
    let web = published.remove("28443/tcp").unwrap_or(&NULL);
    require(
        truth(web)
            && items(web)?
                .iter()
                .all(|v| get(v, "HostPort") == &json!(port)),
        format!("unexpected MeshCentral HTTPS publishing: {}", py(web, true)),
    )?;
    require(
        published.is_empty(),
        format!(
            "MeshCentral publishes unexpected host ports: {}",
            py(&json!(published), true)
        ),
    )
}
