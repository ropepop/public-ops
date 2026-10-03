//! Static browser bundle publication and its existing database transaction boundary.
use crate::{
    Result,
    model::Catalog,
    model::null_default,
    spacetime::Database,
    web::api::{public_routes, public_stops},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    io::Write,
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
    path::Path,
};
const TRANSFORM: &str = "satiksme-static-v1";
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Manifest {
    pub version: String,
    pub generated_at: String,
    pub transform_version: &'static str,
    pub counts: Counts,
    pub slices: Slices,
}
#[derive(Serialize)]
pub struct Counts {
    stops: usize,
    routes: usize,
}
#[derive(Serialize)]
pub struct Slices {
    stops: &'static str,
    routes: &'static str,
}
#[derive(Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Active {
    #[serde(deserialize_with = "null_default")]
    pub version: String,
    #[serde(deserialize_with = "null_default")]
    pub generated_at: String,
    #[serde(deserialize_with = "null_default")]
    pub transform_version: String,
    #[serde(deserialize_with = "null_default")]
    pub manifest_path: String,
}
pub fn read_active(dir: &str) -> Result<Option<Active>> {
    if dir.trim().is_empty() {
        return Ok(None);
    }
    Ok(Some(
        serde_json::from_slice::<Option<Active>>(&std::fs::read(
            Path::new(dir).join("active.json"),
        )?)?
        .unwrap_or_default(),
    ))
}
pub async fn publish(
    dir: &str,
    catalog: &Catalog,
    db: Option<&Database>,
) -> Result<Option<Manifest>> {
    let dir = dir.trim();
    if dir.is_empty() {
        return Ok(None);
    }
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o755)
        .create(dir)
        .map_err(|e| format!("create bundle root: {e}"))?;
    let publication = publication_lock(Path::new(dir))
        .map_err(|e| format!("acquire bundle publication lock: {e}"))?;
    let stops = public_stops(catalog);
    let routes = public_routes(catalog);
    let stop_bytes = telegramweb::signing::go_serialize(&stops)?;
    let route_bytes = telegramweb::signing::go_serialize(&routes)?;
    let at = catalog.generated_at.seconds();
    let mut hash = Sha256::new();
    for piece in [TRANSFORM, &at, &stop_bytes] {
        hash.update(piece.as_bytes());
        hash.update([0]);
    }
    hash.update(route_bytes.as_bytes());
    let version = format!("{:x}", hash.finalize())[..12].to_string();
    let parent = Path::new(dir).join("bundles");
    let target = parent.join(&version);
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o755)
        .create(&target)
        .map_err(|e| format!("create bundle dir: {e}"))?;
    write(&target.join("stops.json"), stop_bytes.as_bytes())?;
    write(&target.join("routes.json"), route_bytes.as_bytes())?;
    let manifest = Manifest {
        version: version.clone(),
        generated_at: at.clone(),
        transform_version: TRANSFORM,
        counts: Counts {
            stops: stops.len(),
            routes: routes.len(),
        },
        slices: Slices {
            stops: "stops.json",
            routes: "routes.json",
        },
    };
    write(
        &target.join("manifest.json"),
        &crate::json_compat::pretty(&telegramweb::signing::go_serialize(&manifest)?),
    )?;
    let active = Active {
        version: version.clone(),
        generated_at: at.clone(),
        transform_version: TRANSFORM.into(),
        manifest_path: format!("bundles/{version}/manifest.json"),
    };
    write(
        &Path::new(dir).join("active.json"),
        &crate::json_compat::pretty(&telegramweb::signing::go_serialize(&active)?),
    )?;
    let mut entries = std::fs::read_dir(&parent)?.collect::<std::result::Result<Vec<_>, _>>()?;
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        if entry.file_type()?.is_dir() && entry.file_name() != version.as_str() {
            std::fs::remove_dir_all(entry.path()).map_err(|e| {
                format!(
                    "remove old static bundle {}: {e}",
                    entry.file_name().to_string_lossy()
                )
            })?;
        }
    }
    drop(publication);
    if let Some(db) = db {
        let stops = catalog
            .stops
            .as_deref()
            .unwrap_or_default()
            .iter()
            .map(serde_json::to_value)
            .collect::<std::result::Result<Vec<_>, _>>()?;
        let routes = catalog
            .routes
            .as_deref()
            .unwrap_or_default()
            .iter()
            .map(serde_json::to_value)
            .collect::<std::result::Result<Vec<_>, _>>()?;
        db.publish_catalog(&version, &at, &stops, &routes).await?;
    }
    Ok(Some(manifest))
}
fn write(path: &Path, body: &[u8]) -> Result<()> {
    let result = (|| -> std::io::Result<()> {
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .mode(0o644)
            .open(path)?;
        file.write_all(body)?;
        file.write_all(b"\n")
    })();
    result.map_err(|e| format!("write {}: {e}", path.display()).into())
}

fn publication_lock(root: &Path) -> std::io::Result<std::fs::File> {
    use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
    let path = root.join(".bundle-publication.lock");
    let file = match std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create_new(true)
        .mode(0o644)
        .open(&path)
    {
        Ok(file) => {
            file.set_permissions(std::fs::Permissions::from_mode(0o644))?;
            file
        }
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
            let metadata = std::fs::symlink_metadata(&path)?;
            if !metadata.is_file() || metadata.file_type().is_symlink() {
                return Err(std::io::Error::other("unsafe bundle publication lock"));
            }
            #[cfg(target_os = "linux")]
            const FLAGS: i32 = 0x20800; // O_NOFOLLOW | O_NONBLOCK, installed fcntl headers.
            #[cfg(target_os = "macos")]
            const FLAGS: i32 = 0x104;
            let file = std::fs::OpenOptions::new()
                .read(true)
                .custom_flags(FLAGS)
                .open(&path)?;
            let opened = file.metadata()?;
            if !opened.is_file() || (metadata.dev(), metadata.ino()) != (opened.dev(), opened.ino())
            {
                return Err(std::io::Error::other("bundle publication lock changed"));
            }
            file
        }
        Err(e) => return Err(e),
    };
    file.try_lock().map_err(|e| match e {
        std::fs::TryLockError::WouldBlock => std::io::Error::from(std::io::ErrorKind::WouldBlock),
        std::fs::TryLockError::Error(e) => e,
    })?;
    let current = std::fs::symlink_metadata(&path)?;
    let opened = file.metadata()?;
    if !current.is_file()
        || current.file_type().is_symlink()
        || (current.dev(), current.ino()) != (opened.dev(), opened.ino())
    {
        return Err(std::io::Error::other("bundle publication lock changed"));
    }
    Ok(file)
}
