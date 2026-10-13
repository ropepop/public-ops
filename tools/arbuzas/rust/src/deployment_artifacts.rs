//! Admit the finite prebuilt image and native-program artifacts before effects.
use serde_json::{Value, json};
use std::{collections::BTreeMap, fs, path::Path};

type Result<T> = std::result::Result<T, String>;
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
                let path = Path::new(name);
                if !fs::symlink_metadata(path)
                    .map_err(|e| e.to_string())?
                    .is_file()
                {
                    return Err("native artifact must be a regular file".into());
                }
                let bytes = fs::read(path).map_err(|e| e.to_string())?;
                if bytes.len() < 64
                    || bytes[..6] != *b"\x7fELF\x02\x01"
                    || bytes[18..20] != [0x3e, 0]
                {
                    return Err("native artifact is not a Linux amd64 ELF program".into());
                }
            }
            Ok(())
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
