//! Exact image/config rollback for the existing Compose deployment owner.
mod release_binds;
use serde_json::{Value, json};
use std::{
    env, fs,
    io::Write,
    os::unix::fs::OpenOptionsExt,
    path::Path,
    process::{Command, Stdio},
};
type Result<T> = std::result::Result<T, String>;
const ORIGIN_LABEL: &str = "id.lv.jolkins.compose-rollback.origin";
fn quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}
fn token(s: &str) -> bool {
    !s.is_empty()
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"_.-".contains(&c))
        && s != "."
        && s != ".."
}
fn immutable_image(s: &str) -> bool {
    s.rsplit_once("@sha256:")
        .is_some_and(|(repository, digest)| {
            !repository.is_empty()
                && repository
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"/_.:-".contains(&c))
                && digest.len() == 64
                && digest.bytes().all(|c| c.is_ascii_hexdigit())
        })
}
fn image_proof(reference: &str, image: &str) -> String {
    format!(
        "[ \"$(docker image inspect --format '{{{{.Id}}}}' {})\" = {} ] || {{ echo 'immutable rollback image differs' >&2; exit 1; }}\n",
        quote(reference),
        quote(image)
    )
}
fn remote(transport: &str, script: &str) -> Result<String> {
    let mut child = Command::new("bash")
        .arg(transport)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    if let Err(error) = child.stdin.take().unwrap().write_all(script.as_bytes()) {
        let _ = child.kill();
        let _ = child.wait();
        return Err(error.to_string());
    }
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err("rollback remote command failed (configuration output withheld)".into());
    }
    String::from_utf8(out.stdout).map_err(|e| e.to_string())
}
fn field<'a>(v: &'a Value, key: &str) -> Result<&'a str> {
    v[key]
        .as_str()
        .ok_or_else(|| format!("missing rollback field {key}"))
}
fn containers(transport: &str, service: &str) -> Result<Vec<Value>> {
    if !token(service) {
        return Err("invalid service name".into());
    }
    let raw = remote(
        transport,
        &format!(
            "set -eu\nids=$(docker ps -aq --filter label=com.docker.compose.project=example.invalid --filter {})\nif [ -n \"$ids\" ]; then docker inspect $ids; else printf '[]'; fi\n",
            quote(&format!("label=com.docker.compose.service={service}"))
        ),
    )?;
    let rows: Vec<Value> =
        serde_json::from_str(&raw).map_err(|_| "invalid container inspection")?;
    if rows.len() > 1 {
        return Err(format!("multiple containers for {service}"));
    }
    Ok(rows)
}
fn compose(release: &str, directory: &str) -> String {
    format!(
        "COMPOSE_PROFILES=tuvuma-preview docker compose --project-name example.invalid --env-file {} --project-directory {} -f {}",
        quote(&format!("{release}/release.env")),
        quote(directory),
        quote(&format!("{release}/infra/example.invalid/docker/compose.yml"))
    )
}
fn bind_origin(
    transport: &str,
    container: &Value,
    root: &str,
    current: &str,
) -> Result<Option<String>> {
    let mounts = container["Mounts"].as_array();
    let mut origin = None;
    let mut mountinfo = None;
    for mount in mounts.into_iter().flatten() {
        if mount["Type"] != "bind" {
            continue;
        }
        let source = field(mount, "Source")?;
        let suffix = if let Some(suffix) = source.strip_prefix(&format!("{current}/")) {
            suffix
        } else if let Some(relative) = source.strip_prefix(&format!("{root}/")) {
            let (release, suffix) = relative.split_once('/').ok_or("invalid release bind")?;
            if !token(release) {
                return Err("invalid release bind".into());
            }
            suffix
        } else {
            continue;
        };
        if mountinfo.is_none() {
            let pid = container["State"]["Pid"]
                .as_u64()
                .filter(|p| *p > 0)
                .ok_or("cannot prove retained binds of a stopped container")?;
            mountinfo = Some((
                remote(transport, &format!("cat /proc/{pid}/mountinfo"))?,
                remote(transport, "cat /proc/self/mountinfo")?,
            ));
        }
        let destination = field(mount, "Destination")?;
        let (container_mounts, host_mounts) = mountinfo.as_ref().unwrap();
        let actual =
            release_binds::source(container_mounts, host_mounts, destination, Path::new(root))?
                .to_string_lossy()
                .into_owned();
        let relative = actual
            .strip_prefix(&format!("{root}/"))
            .ok_or("bind is outside retained releases")?;
        let (release, actual_suffix) = relative.split_once('/').ok_or("invalid retained bind")?;
        if !token(release)
            || suffix != actual_suffix
            || origin.as_deref().is_some_and(|o| o != release)
        {
            return Err("retained bind configuration provenance disagrees".into());
        }
        // A bind can outlive replacing/unlinking its source. Recovery needs
        // the same retained inode, not another file with the same pathname.
        let pid = container["State"]["Pid"].as_u64().unwrap();
        let mounted = format!("/proc/{pid}/root{destination}");
        remote(
            transport,
            &format!(
                "test -e {source} && [ \"$(stat -Lc '%d:%i' {source})\" = \"$(stat -Lc '%d:%i' {mounted})\" ]",
                source = quote(&actual),
                mounted = quote(&mounted)
            ),
        )?;
        origin = Some(release.to_owned());
    }
    Ok(origin)
}
fn require_fixed_binds(
    transport: &str,
    container: &Value,
    root: &str,
    current: &str,
) -> Result<()> {
    let mounts = container["Mounts"]
        .as_array()
        .ok_or("missing container mounts")?;
    for mount in mounts {
        let kind = field(mount, "Type")?;
        if !["bind", "volume", "tmpfs"].contains(&kind) {
            return Err("unproved container mount type".into());
        }
        if kind != "bind" {
            continue;
        }
        let source = field(mount, "Source")?;
        if !source.starts_with('/') {
            return Err("unproved container bind source".into());
        }
        let canonical = remote(
            transport,
            &format!(
                "test -e {source} && readlink -f {source}",
                source = quote(source)
            ),
        )?;
        let canonical = canonical.trim();
        if !canonical.starts_with('/')
            || [root, current]
                .iter()
                .any(|base| canonical == *base || canonical.starts_with(&format!("{base}/")))
        {
            return Err("missing image origin has a release-owned or unproved bind".into());
        }
    }
    Ok(())
}
fn capture(
    transport: &str,
    state: &Path,
    root: &str,
    current: &str,
    services: &[String],
) -> Result<()> {
    let previous = remote(transport, &format!("readlink -f {}", quote(current)))?
        .trim()
        .to_string();
    let release_id = previous
        .strip_prefix(&format!("{root}/"))
        .filter(|s| token(s))
        .ok_or("current release outside release root")?;
    let mut saved = Vec::new();
    for name in services {
        let rows = containers(transport, name)?;
        let Some(container) = rows.first() else {
            saved.push(json!({"name":name,"absent":true}));
            continue;
        };
        let image = field(container, "Image")?;
        if !image.starts_with("sha256:")
            || image.len() != 71
            || !image[7..].bytes().all(|c| c.is_ascii_hexdigit())
        {
            return Err("invalid running image ID".into());
        }
        let original = field(&container["Config"], "Image")?;
        // Keep the upstream registry pin as well as the exact image ID. Public
        // security checks rely on that pin; mutable tags still recover by ID.
        let pinned = if immutable_image(original) {
            remote(transport, &image_proof(original, image))?;
            original
        } else {
            image
        };
        let restored_origin = container["Config"]["Labels"][ORIGIN_LABEL].as_str();
        // Docker records the original /current alias, while Linux records the
        // actual bind inode's release. A newer global pointer is not provenance.
        let mounted_origin = bind_origin(transport, container, root, current)?;
        let mut origin = if let Some(origin) = restored_origin {
            if !token(origin) || (original != image && !immutable_image(original)) {
                return Err("invalid exact-rollback provenance".into());
            }
            origin
        } else if original.starts_with("example.invalid/") {
            original
                .rsplit_once(':')
                .map(|(_, r)| r)
                .filter(|r| token(r))
                .ok_or("owned image has no retained release tag")?
        } else {
            mounted_origin.as_deref().unwrap_or(release_id)
        };
        if mounted_origin.as_deref().is_some_and(|r| r != origin) {
            return Err("image and retained bind configuration provenance disagree".into());
        }
        let image_origin = origin;
        let mut current_model = false;
        if restored_origin.is_none() && original.starts_with("example.invalid/") {
            let original_release = format!("{root}/{origin}");
            let presence = remote(
                transport,
                &format!(
                    "if [ -e {path} ] || [ -L {path} ]; then printf present; else printf absent; fi",
                    path = quote(&original_release)
                ),
            )?;
            match presence.as_str() {
                "present" => {}
                "absent" => {
                    // A retained image can outlive its original release. Only
                    // fixed state mounts permit proving the current model; the
                    // running image reference and full config hash still fence it.
                    require_fixed_binds(transport, container, root, current)?;
                    remote(
                        transport,
                        &format!(
                            "test -f {env} && test ! -L {env} && test -f {compose} && test ! -L {compose}",
                            env = quote(&format!("{previous}/release.env")),
                            compose =
                                quote(&format!("{previous}/infra/example.invalid/docker/compose.yml"))
                        ),
                    )?;
                    origin = release_id;
                    current_model = true;
                }
                _ => return Err("cannot establish original release presence".into()),
            }
        }
        let release = format!("{root}/{origin}");
        let labels = &container["Config"]["Labels"];
        let default_directory = format!("{release}/infra/example.invalid/docker");
        if current_model
            && labels["com.docker.compose.project.working_dir"]
                .as_str()
                .is_some_and(|directory| {
                    directory != format!("{current}/infra/example.invalid/docker")
                        && directory != format!("{root}/{image_origin}/infra/example.invalid/docker")
                })
        {
            return Err("prior Compose project directory outside retained release".into());
        }
        let directory = if restored_origin.is_some() || current_model {
            default_directory.as_str()
        } else {
            labels["com.docker.compose.project.working_dir"]
                .as_str()
                .unwrap_or(&default_directory)
        };
        if directory != format!("{current}/infra/example.invalid/docker") && directory != default_directory
        {
            return Err("prior Compose project directory outside retained release".into());
        }
        let cmd = compose(&release, directory);
        let raw = remote(transport, &format!("{cmd} config --format json"))?;
        let mut model: Value =
            serde_json::from_str(&raw).map_err(|_| "invalid resolved Compose configuration")?;
        if current_model {
            model["services"]
                .get_mut(name)
                .and_then(Value::as_object_mut)
                .ok_or("service absent in retained current Compose")?
                .insert("image".into(), json!(original));
        }
        // Compose 2.26 hashes the dependency selection used by `up --no-deps`,
        // whereas `config --hash` loads all dependencies and skips env files.
        // Hash the fully resolved model with the recorded selection instead.
        if let Some(dependencies) = labels["com.docker.compose.depends_on"].as_str()
            && let Some(deps) = model["services"][name]
                .get_mut("depends_on")
                .and_then(Value::as_object_mut)
        {
            deps.retain(|key, _| {
                dependencies
                    .split(',')
                    .any(|item| item.split(':').next() == Some(key.as_str()))
            });
            if deps.is_empty() {
                model["services"][name]
                    .as_object_mut()
                    .unwrap()
                    .remove("depends_on");
            }
        }
        // Exact IDs replace image tags during recovery. Keep one source label
        // so the next deployment can still prove the retained configuration.
        if restored_origin.is_some() {
            pin(&mut model, name, pinned, origin)?;
        }
        let hash = remote(
            transport,
            &format!(
                "COMPOSE_PROFILES=tuvuma-preview docker compose --project-name example.invalid -f - config --hash {} <<'ARBUZAS_ROLLBACK_JSON'\n{}\nARBUZAS_ROLLBACK_JSON\n",
                quote(name),
                model
            ),
        )?;
        let expected = container["Config"]["Labels"]["com.docker.compose.config-hash"]
            .as_str()
            .ok_or("running container has no Compose config hash")?;
        if hash.split_whitespace().collect::<Vec<_>>() != [name.as_str(), expected] {
            return Err(format!(
                "prior Compose configuration does not match running {name}; refusing deployment"
            ));
        }
        // Freeze release-owned bind paths before /current changes. Mutable
        // application state and host secrets keep their original absolute paths.
        if let Some(volumes) = model["services"][name]
            .get_mut("volumes")
            .and_then(Value::as_array_mut)
        {
            for volume in volumes {
                if volume["type"] == "bind"
                    && let Some(suffix) = volume["source"]
                        .as_str()
                        .and_then(|source| source.strip_prefix(&format!("{current}/")))
                {
                    volume["source"] = json!(format!("{release}/{suffix}"));
                }
            }
        }
        pin(&mut model, name, pinned, origin)?;
        remote(
            transport,
            &format!("docker image inspect {} >/dev/null", quote(image)),
        )?;
        saved.push(json!({"name":name,"image":image,"originalImage":original,"origin":origin,"model":model}));
    }
    let data = json!({"version":1,"previous":previous,"current":current,"services":saved});
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(state)
        .map_err(|e| e.to_string())?;
    serde_json::to_writer(&mut file, &data).map_err(|e| e.to_string())?;
    file.sync_all().map_err(|e| e.to_string())?;
    println!(
        "Captured {} selected Compose services for exact rollback",
        saved.len()
    );
    Ok(())
}
fn pin(model: &mut Value, name: &str, image: &str, origin: &str) -> Result<()> {
    let service = model["services"]
        .get_mut(name)
        .ok_or("service absent in prior Compose")?;
    let fields = service.as_object_mut().ok_or("invalid Compose service")?;
    fields.remove("build");
    fields.insert("image".into(), json!(image));
    let labels = fields
        .entry("labels")
        .or_insert_with(|| json!({}))
        .as_object_mut()
        .ok_or("invalid Compose labels")?;
    labels.insert(ORIGIN_LABEL.into(), json!(origin));
    Ok(())
}
fn restore(transport: &str, state: &Path) -> Result<()> {
    let data: Value = serde_json::from_slice(&fs::read(state).map_err(|e| e.to_string())?)
        .map_err(|_| "invalid rollback snapshot")?;
    if data["version"] != 1 {
        return Err("unsupported rollback snapshot".into());
    }
    let saved = data["services"].as_array().ok_or("missing services")?;
    let mut preflight = String::from(
        "set -eu\numask 077\ntmp=$(mktemp -d /tmp/arbuzas-compose-rollback.XXXXXX)\ntrap 'rm -rf \"$tmp\"' EXIT\n",
    );
    let mut apply = String::new();
    let mut cleanup = String::new();
    for (i, item) in saved.iter().enumerate() {
        let name = field(item, "name")?;
        if !token(name) {
            return Err("invalid saved service".into());
        }
        if item["absent"] == true {
            cleanup.push_str(&format!("ids=$(docker ps -aq --filter label=com.docker.compose.project=example.invalid --filter {})\nif [ -n \"$ids\" ]; then docker rm -f $ids >/dev/null; fi\n",quote(&format!("label=com.docker.compose.service={name}"))));
            continue;
        }
        let image = field(item, "image")?;
        let mut model = item["model"].clone();
        // Version-one snapshots made before this repair pinned upstream images
        // by ID too. Prove their original immutable reference before any change.
        if let Some(original) = item["originalImage"]
            .as_str()
            .filter(|s| immutable_image(s))
        {
            preflight.push_str(&image_proof(original, image));
            model["services"][name]["image"] = json!(original);
        }
        let raw = serde_json::to_string(&model).map_err(|e| e.to_string())?;
        let cmd = format!(
            "COMPOSE_PROFILES=tuvuma-preview docker compose --project-name example.invalid -f \"$tmp/{i}.json\""
        );
        preflight.push_str(&format!("docker image inspect {} >/dev/null\ncat >\"$tmp/{i}.json\" <<'ARBUZAS_ROLLBACK_JSON'\n{raw}\nARBUZAS_ROLLBACK_JSON\n{cmd} config >/dev/null\n",quote(image)));
        apply.push_str(&format!("{cmd} up -d --no-build --pull never --force-recreate --no-deps {}\nids=$(docker ps -aq --filter label=com.docker.compose.project=example.invalid --filter {})\n[ -n \"$ids\" ] && [ \"$(docker inspect --format '{{{{.Image}}}}' $ids)\" = {} ] || {{ echo 'rollback image verification failed for {name}' >&2; exit 1; }}\n",quote(name),quote(&format!("label=com.docker.compose.service={name}")),quote(image)));
    }
    preflight.push_str(&format!(
        "ln -sfn {} {}\n",
        quote(field(&data, "previous")?),
        quote(field(&data, "current")?)
    ));
    preflight.push_str(&apply);
    preflight.push_str(&cleanup);
    remote(transport, &preflight)?;
    println!("Restored selected Compose services with exact saved images");
    Ok(())
}
fn main() {
    let a: Vec<String> = env::args().skip(1).collect();
    let result=match a.first().map(String::as_str) {
        Some("capture") if a.len()>=6=>capture(&a[1],Path::new(&a[2]),&a[3],&a[4],&a[5..]),
        Some("restore") if a.len()==3=>restore(&a[1],Path::new(&a[2])),
        _=>Err("usage: arbuzas-compose-rollback capture TRANSPORT STATE RELEASES CURRENT SERVICE... | restore TRANSPORT STATE".into()),
    };
    if let Err(e) = result {
        eprintln!("{e}");
        std::process::exit(1)
    }
}
