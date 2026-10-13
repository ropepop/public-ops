//! Admit the finite prebuilt image and native-program artifacts before effects.
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, fs, os::unix::fs::PermissionsExt, path::Path};

type Result<T> = std::result::Result<T, String>;
const HOUSEKEEPER_RUNTIME: &str =
    "alpine:3.22@sha256:14358309a308569c32bdc37e2e0e9694be33a9d99e68afb0f5ff33cc1f695dce";
fn readonly_bind(mount: &Value) -> bool {
    mount["type"] == "bind"
        && mount["read_only"] == true
        && mount["bind"].as_object().is_some_and(|bind| {
            bind.get("create_host_path")
                .is_none_or(|value| value.as_bool() == Some(false))
        })
}
fn native(path: &Path) -> Result<Vec<u8>> {
    if !fs::symlink_metadata(path)
        .map_err(|e| e.to_string())?
        .is_file()
    {
        return Err("native artifact must be a regular file".into());
    }
    let bytes = fs::read(path).map_err(|e| e.to_string())?;
    if bytes.len() < 64 || bytes[..6] != *b"\x7fELF\x02\x01" || bytes[18..20] != [0x3e, 0] {
        return Err("native artifact is not a Linux amd64 ELF program".into());
    }
    Ok(bytes)
}
fn component_receipt(component: &str, root: &str, release: &str, source: &str) -> Result<Value> {
    if component != "qbittorrent_housekeeper"
        || release.is_empty()
        || !release
            .bytes()
            .all(|v| v.is_ascii_alphanumeric() || b"._-".contains(&v))
        || [".", ".."].contains(&release)
        || !digest(&format!("sha256:{source}"))
    {
        return Err("invalid component artifact identity".into());
    }
    let root = Path::new(root);
    if !root.is_absolute() || fs::canonicalize(root).map_err(|e| e.to_string())? != root {
        return Err("component artifact directory must be an absolute retained directory".into());
    }
    for entry in fs::read_dir(root).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        if ![
            "qbittorrent-housekeeper",
            "ca-certificates.crt",
            "manifest.json",
        ]
        .contains(&entry.file_name().to_str().unwrap_or(""))
            || !entry.file_type().map_err(|e| e.to_string())?.is_file()
        {
            return Err("component artifact contains an unexpected entry".into());
        }
    }
    let path = root.join("qbittorrent-housekeeper");
    let bytes = native(&path)?;
    if fs::metadata(&path)
        .map_err(|e| e.to_string())?
        .permissions()
        .mode()
        & 0o7777
        != 0o755
    {
        return Err("component artifact executable mode differs".into());
    }
    let ca_path = root.join("ca-certificates.crt");
    let ca_metadata = fs::symlink_metadata(&ca_path).map_err(|e| e.to_string())?;
    if !ca_metadata.is_file() || ca_metadata.permissions().mode() & 0o7777 != 0o644 {
        return Err("component trust bundle must be a readable regular file".into());
    }
    let ca = fs::read(ca_path).map_err(|e| e.to_string())?;
    if !ca.windows(27).any(|v| v == b"-----BEGIN CERTIFICATE-----") {
        return Err("component trust bundle is empty or invalid".into());
    }
    Ok(
        json!({"version":1,"component":component,"release":release,"source":source,
        "platform":"linux/amd64","runtime":HOUSEKEEPER_RUNTIME,"entrypoint":"/app/qbittorrent-housekeeper",
        "files":{"qbittorrent-housekeeper":{"size":bytes.len(),"sha256":format!("sha256:{:x}",Sha256::digest(&bytes)),"mode":493},
            "ca-certificates.crt":{"size":ca.len(),"sha256":format!("sha256:{:x}",Sha256::digest(&ca)),"mode":420}}}),
    )
}
fn component_check(component: &str, root: &str, expected: &[String]) -> Result<()> {
    let manifest = Path::new(root).join("manifest.json");
    let metadata = fs::symlink_metadata(&manifest).map_err(|e| e.to_string())?;
    if !metadata.is_file() || metadata.permissions().mode() & 0o7777 != 0o644 {
        return Err("component artifact manifest must be a readable regular file".into());
    }
    let receipt = load(manifest.to_str().ok_or("invalid component artifact path")?)?;
    let release = receipt["release"]
        .as_str()
        .ok_or("missing component release")?;
    let source = receipt["source"]
        .as_str()
        .ok_or("missing component source")?;
    if !expected.is_empty()
        && (expected.len() != 2 || expected[0] != release || expected[1] != source)
    {
        return Err("component artifact does not match selected release source".into());
    }
    if receipt != component_receipt(component, root, release, source)? {
        return Err("component artifact bytes or runtime differ from manifest".into());
    }
    Ok(())
}
fn digest(value: &str) -> bool {
    value.strip_prefix("sha256:").is_some_and(|v| {
        v.len() == 64
            && v.bytes()
                .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
    })
}
fn load(path: &str) -> Result<Value> {
    serde_json::from_slice(&fs::read(path).map_err(|e| e.to_string())?)
        .map_err(|_| "invalid artifact receipt".into())
}
fn platform(image: &Value) -> bool {
    for (key, expected) in [("Os", "linux"), ("Architecture", "amd64")] {
        if image[key]
            .as_str()
            .is_some_and(|v| !v.is_empty() && v != expected)
        {
            return false;
        }
    }
    if image["Descriptor"].is_object() {
        if image["Descriptor"]["platform"].is_object() {
            image["Descriptor"]["platform"]["os"] == "linux"
                && image["Descriptor"]["platform"]["architecture"] == "amd64"
        } else {
            image["Descriptor"]["platform"].is_null()
                && image["Os"] == "linux"
                && image["Architecture"] == "amd64"
        }
    } else {
        image["Os"] == "linux" && image["Architecture"] == "amd64"
    }
}
fn images(payload: &Value, references: &[String]) -> Result<BTreeMap<String, Value>> {
    let inspected = payload.as_array().ok_or("invalid image inspection")?;
    let mut output = BTreeMap::new();
    for reference in references {
        let candidates: Vec<_> = inspected
            .iter()
            .filter(|image| {
                image["RepoTags"]
                    .as_array()
                    .is_some_and(|tags| tags.iter().any(|tag| tag.as_str() == Some(reference)))
            })
            .collect();
        let [image] = candidates.as_slice() else {
            return Err(format!(
                "artifact image is absent or ambiguous: {reference}"
            ));
        };
        let id = image["Id"]
            .as_str()
            .ok_or("missing artifact image identity")?;
        if !digest(id) || !platform(image) {
            return Err(format!("artifact image is not Linux amd64: {reference}"));
        }
        if output.insert(reference.clone(), (*image).clone()).is_some() {
            return Err("duplicate artifact image".into());
        }
    }
    Ok(output)
}
fn identity(image: &Value, expected: &Value) -> Result<()> {
    let config = expected["config"]
        .as_str()
        .filter(|v| digest(v))
        .ok_or("invalid artifact config identity")?;
    if image["Descriptor"].is_object() {
        let manifest = expected["manifest"]
            .as_str()
            .filter(|v| digest(v))
            .ok_or("missing artifact platform manifest")?;
        if image["Descriptor"]["digest"] != manifest || image["Id"] != manifest {
            return Err("artifact platform manifest differs".into());
        }
        if image["Descriptor"]["annotations"]["config.digest"]
            .as_str()
            .is_some_and(|v| v != config)
        {
            return Err("artifact manifest config differs".into());
        }
    } else if image["Id"] != config {
        return Err("artifact image config differs".into());
    }
    Ok(())
}
pub fn run(args: &[String]) -> Result<()> {
    match args.first().map(String::as_str) {
        Some("artifact-compose-images") if args.len() > 1 => {
            let model = super::load(&args[1])?;
            let services = model["services"]
                .as_object()
                .ok_or("missing Compose services")?;
            let selected: Vec<_> = if args.len() == 2 {
                services.keys().map(String::as_str).collect()
            } else {
                args[2..].iter().map(String::as_str).collect()
            };
            if selected.is_empty() {
                return Err("no runtime services selected".into());
            }
            for name in selected {
                let image = services
                    .get(name)
                    .and_then(|service| service["image"].as_str())
                    .filter(|image| {
                        !image.is_empty()
                            && !image.starts_with('-')
                            && !image.chars().any(char::is_whitespace)
                    })
                    .ok_or("selected Compose service has no valid image")?;
                println!("{image}");
            }
            Ok(())
        }
        Some("artifact-native") if args.len() > 1 => {
            for name in &args[1..] {
                native(Path::new(name))?;
            }
            Ok(())
        }
        Some("artifact-component-receipt") if args.len() == 5 => {
            println!(
                "{}",
                component_receipt(&args[1], &args[2], &args[3], &args[4])?
            );
            Ok(())
        }
        Some("artifact-component-check") if [3, 5].contains(&args.len()) => {
            component_check(&args[1], &args[2], &args[3..])
        }
        Some("artifact-compose-programs") if args.len() > 1 => {
            let model = super::load(&args[1])?;
            let services = model["services"]
                .as_object()
                .ok_or("missing Compose services")?;
            if args.len() > 2 && !args[2..].iter().any(|v| v == "qbittorrent_housekeeper") {
                return Ok(());
            }
            let Some(service) = services.get("qbittorrent_housekeeper") else {
                return Ok(());
            };
            if service["image"]
                .as_str()
                .is_some_and(|v| v.starts_with("example.invalid/qbittorrent-housekeeper:"))
            {
                return Ok(());
            }
            if service["image"] != HOUSEKEEPER_RUNTIME
                || service["entrypoint"] != json!(["/app/qbittorrent-housekeeper"])
            {
                return Err("component Compose runtime or entrypoint differs".into());
            }
            let mounts: Vec<_> = service["volumes"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|v| v["target"] == "/app")
                .collect();
            let [mount] = mounts.as_slice() else {
                return Err("component Compose application bind is missing or ambiguous".into());
            };
            if !readonly_bind(mount) {
                return Err("component Compose application bind must be read only".into());
            }
            let source = mount["source"]
                .as_str()
                .ok_or("missing component artifact source")?;
            let ca_mounts: Vec<_> = service["volumes"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|v| v["target"] == "/etc/ssl/certs/ca-certificates.crt")
                .collect();
            let [ca_mount] = ca_mounts.as_slice() else {
                return Err("component Compose trust bind is missing or ambiguous".into());
            };
            if !readonly_bind(ca_mount)
                || ca_mount["source"] != format!("{source}/ca-certificates.crt")
            {
                return Err("component Compose trust bind differs".into());
            }
            component_check("qbittorrent_housekeeper", source, &[])
        }
        Some("artifact-build-check") if args.len() == 4 => {
            let metadata = load(&args[1])?;
            let id = metadata["containerimage.digest"]
                .as_str()
                .ok_or("missing built image digest")?;
            if !digest(id) {
                return Err("invalid built image digest".into());
            }
            let selected = images(&load(&args[2])?, &args[3..])?;
            if selected[&args[3]]["Id"] != id {
                return Err("built image differs from exported artifact".into());
            }
            Ok(())
        }
        Some("artifact-images-receipt") if args.len() > 5 => {
            let release = &args[1];
            let source = &args[2];
            if release.is_empty()
                || !release
                    .bytes()
                    .all(|v| v.is_ascii_alphanumeric() || b"._-".contains(&v))
                || !digest(&format!("sha256:{source}"))
            {
                return Err("invalid artifact source identity".into());
            }
            let references = &args[5..];
            if references
                .iter()
                .any(|v| !v.starts_with("example.invalid/") || !v.ends_with(&format!(":{release}")))
            {
                return Err("artifact image does not belong to the release".into());
            }
            let inspected = images(&load(&args[3])?, references)?;
            let saved = load(&args[4])?;
            let saved = saved.as_array().ok_or("invalid Docker archive manifest")?;
            let tags: Vec<_> = saved
                .iter()
                .flat_map(|image| image["RepoTags"].as_array().into_iter().flatten())
                .map(|v| v.as_str().unwrap_or("").to_owned())
                .collect();
            if saved.len() != references.len()
                || tags.len() != references.len()
                || tags.iter().any(|v| !references.contains(v))
            {
                return Err("Docker archive contains unselected images or tags".into());
            }
            let mut entries = BTreeMap::new();
            for reference in references {
                let candidates: Vec<_> = saved
                    .iter()
                    .filter(|image| {
                        image["RepoTags"].as_array().is_some_and(|tags| {
                            tags.iter().any(|tag| tag.as_str() == Some(reference))
                        })
                    })
                    .collect();
                let [image] = candidates.as_slice() else {
                    return Err("Docker archive image is absent or ambiguous".into());
                };
                let expected = json!({"config":image["ConfigId"],"manifest":image["ManifestId"]});
                if image["Platform"] != "linux/amd64" {
                    return Err("Docker archive config is not Linux amd64".into());
                }
                identity(&inspected[reference], &expected)?;
                entries.insert(reference, expected);
            }
            println!(
                "{}",
                json!({"version":1,"release":release,"source":source,"images":entries})
            );
            Ok(())
        }
        Some("artifact-images-check" | "artifact-images-cache-check") if args.len() > 5 => {
            let receipt = load(&args[1])?;
            if receipt["version"] != 1
                || receipt["release"] != args[3]
                || receipt["source"] != args[4]
            {
                return Err("artifact receipt does not match release source".into());
            }
            let entries = receipt["images"]
                .as_object()
                .filter(|v| !v.is_empty())
                .ok_or("missing artifact images")?;
            let references = &args[5..];
            if entries.len() != references.len()
                || references.iter().any(|v| !entries.contains_key(v))
            {
                return Err("artifact receipt contains unselected images".into());
            }
            let payload = load(&args[2])?;
            if args[0] == "artifact-images-cache-check" {
                let inspected = payload.as_array().ok_or("invalid image inspection")?;
                let mut aliases = Vec::new();
                for (reference, expected) in entries {
                    let candidates: BTreeMap<_, _> = inspected
                        .iter()
                        .filter(|image| platform(image) && identity(image, expected).is_ok())
                        .filter_map(|image| {
                            image["Id"]
                                .as_str()
                                .filter(|id| digest(id))
                                .map(|id| (id, image))
                        })
                        .collect();
                    let mut candidates = candidates.keys();
                    let id = candidates
                        .next()
                        .ok_or_else(|| format!("artifact image is not cached: {reference}"))?;
                    if candidates.next().is_some() {
                        return Err(format!("cached artifact image is ambiguous: {reference}"));
                    }
                    aliases.push(format!("{id}\t{reference}"));
                }
                println!("{}", aliases.join("\n"));
                return Ok(());
            }
            let inspected = images(&payload, &references)?;
            for (reference, expected) in entries {
                identity(&inspected[reference], expected)
                    .map_err(|_| format!("loaded artifact image differs: {reference}"))?;
            }
            Ok(())
        }
        _ => Err("invalid artifact command".into()),
    }
}
