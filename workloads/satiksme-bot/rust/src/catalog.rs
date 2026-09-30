//! The single catalog snapshot and its atomic filesystem publication.
use crate::{Result, config::Config, model::Catalog, runtime::CatalogStatus, time::Time};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    io::Write,
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    sync::{Arc, RwLock},
    time::{Duration, SystemTime},
};
use tokio_util::sync::CancellationToken;

#[derive(Clone, Default)]
pub struct Snapshot {
    pub catalog: Option<Arc<Catalog>>,
    pub value: Arc<Value>,
    pub bytes: Arc<[u8]>,
    pub etag: String,
    pub status: CatalogStatus,
}
pub struct Manager {
    cfg: Arc<Config>,
    client: reqwest::Client,
    current: RwLock<Snapshot>,
}
impl Manager {
    pub fn new(cfg: Arc<Config>) -> Result<Self> {
        Ok(Self {
            client: reqwest::Client::builder()
                .timeout(Duration::from_secs(cfg.http_timeout_sec.max(1) as u64))
                .build()?,
            cfg,
            current: RwLock::new(Snapshot::default()),
        })
    }
    pub fn snapshot(&self) -> Snapshot {
        self.current.read().unwrap().clone()
    }
    pub fn refresh_after(&self) -> Duration {
        Duration::from_secs(if self.cfg.catalog_refresh_hours <= 0 {
            86400
        } else {
            self.cfg.catalog_refresh_hours as u64 * 3600
        })
    }
    pub async fn load_or_refresh(
        &self,
        stop: &CancellationToken,
        force: bool,
    ) -> Result<Arc<Catalog>> {
        match self.refresh(stop, force).await {
            Ok(catalog) => Ok(catalog),
            Err(original) => {
                let Ok(body) = tokio::fs::read(&self.cfg.catalog_output_path).await else {
                    return Err(original);
                };
                let Ok(catalog) = serde_json::from_slice::<Catalog>(&body) else {
                    return Err(original);
                };
                let status = CatalogStatus {
                    loaded: true,
                    loaded_from_fallback: true,
                    generated_at: catalog.generated_at.utc(),
                    last_refresh_attempt: Time::now(),
                    last_refresh_error: original.to_string(),
                    stop_count: catalog.stops.as_ref().map_or(0, Vec::len),
                    route_count: catalog.routes.as_ref().map_or(0, Vec::len),
                    ..Default::default()
                };
                self.use_catalog(catalog, status)
            }
        }
    }
    fn use_catalog(&self, catalog: Catalog, status: CatalogStatus) -> Result<Arc<Catalog>> {
        let bytes = telegramweb::signing::go_serialize(&catalog)?.into_bytes();
        let etag = format!("\"{:x}\"", Sha256::digest(&bytes));
        let value = serde_json::to_value(&catalog)?;
        let catalog = Arc::new(catalog);
        *self.current.write().unwrap() = Snapshot {
            catalog: Some(catalog.clone()),
            value: Arc::new(value),
            bytes: bytes.into(),
            etag,
            status,
        };
        Ok(catalog)
    }
    pub async fn refresh(&self, stop: &CancellationToken, force: bool) -> Result<Arc<Catalog>> {
        let at = Time::now();
        let result = self.refresh_inner(stop, force, at).await;
        if let Err(error) = &result {
            let mut current = self.current.write().unwrap();
            if current.status.last_refresh_attempt != at {
                current.status.last_refresh_attempt = at;
                current.status.last_refresh_error = error.to_string();
            }
        }
        result
    }
    fn refresh_error(&self, at: Time, error: &dyn std::fmt::Display) -> String {
        let message = error.to_string();
        let mut current = self.current.write().unwrap();
        current.status.last_refresh_attempt = at;
        current.status.last_refresh_error = message.clone();
        message
    }
    async fn refresh_inner(
        &self,
        stop: &CancellationToken,
        force: bool,
        at: Time,
    ) -> Result<Arc<Catalog>> {
        let mirror = Path::new(&self.cfg.catalog_mirror_dir);
        let output = Path::new(&self.cfg.catalog_output_path);
        for path in [
            mirror,
            output
                .parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or(Path::new(".")),
        ] {
            tokio::fs::DirBuilder::new()
                .recursive(true)
                .mode(0o755)
                .create(path)
                .await
                .map_err(|e| {
                    format!(
                        "create directory {}: {}",
                        path.display(),
                        self.refresh_error(at, &e)
                    )
                })?;
        }
        let paths = [
            mirror.join("stops.txt"),
            mirror.join("routes.txt"),
            mirror.join("gtfs.zip"),
        ];
        for (i, name, url) in [
            (0, "stops", &self.cfg.source_stops_url),
            (1, "routes", &self.cfg.source_routes_url),
            (2, "gtfs", &self.cfg.source_gtfs_url),
        ] {
            if i == 2 && url.trim().is_empty() {
                continue;
            }
            self.mirror(stop, url, &paths[i], force)
                .await
                .map_err(|e| format!("mirror {name}: {}", self.refresh_error(at, &e)))?;
        }
        let stops = tokio::fs::read(&paths[0]).await?;
        let routes = tokio::fs::read(&paths[1]).await?;
        let gtfs = tokio::fs::read(&paths[2]).await.unwrap_or_default();
        let catalog = tokio::task::spawn_blocking(move || {
            crate::catalog_import::build(&stops, &routes, &gtfs)
                .and_then(|c| serde_json::to_value(c).map_err(Into::into))
        })
        .await?
        .map_err(|e| format!("Rust catalog importer: {e:#}"))?;
        if stop.is_cancelled() {
            return Err("context canceled".into());
        }
        let catalog: Catalog = serde_json::from_value(catalog)?;
        let copy = catalog.clone();
        let path = output.to_path_buf();
        tokio::task::spawn_blocking(move || write_catalog(&path, &copy)).await??;
        let status = CatalogStatus {
            loaded: true,
            generated_at: catalog.generated_at.utc(),
            last_refresh_attempt: at,
            last_refresh_success: at,
            stop_count: catalog.stops.as_ref().map_or(0, Vec::len),
            route_count: catalog.routes.as_ref().map_or(0, Vec::len),
            ..Default::default()
        };
        self.use_catalog(catalog, status)
    }
    async fn mirror(
        &self,
        stop: &CancellationToken,
        url: &str,
        path: &Path,
        force: bool,
    ) -> Result<()> {
        if !force
            && let Ok(metadata) = tokio::fs::metadata(path).await
            && let Ok(modified) = metadata.modified()
            && SystemTime::now()
                .duration_since(modified)
                .unwrap_or_default()
                < self.refresh_after()
        {
            return Ok(());
        }
        tokio::select! {biased;_=stop.cancelled()=>Err("context canceled".into()), result=async {
            let mut response=self.client.get(url).send().await?;
            if response.status().as_u16()>=300 {return Err(format!("download {url}: status {}",response.status().as_u16()).into())}
            let temporary=PathBuf::from(format!("{}.tmp",path.display()));
            let mut file=tokio::fs::File::create(&temporary).await?;
            use tokio::io::AsyncWriteExt;
            while let Some(bytes)=response.chunk().await? {file.write_all(&bytes).await?;}
            file.flush().await?; drop(file); tokio::fs::rename(&temporary,path).await?; Ok(())
        }=>result}
    }
}
fn write_catalog(path: &Path, catalog: &Catalog) -> Result<()> {
    // A fresh file avoids exposing a partial catalog; permissions match the old owner.
    let dir = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let temporary = dir.join(format!(
        ".catalog-{}",
        telegramweb::signing::random_hex::<12>("catalog")
    ));
    let result = (|| -> Result<()> {
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o644)
            .open(&temporary)?;
        use std::os::unix::fs::PermissionsExt;
        file.set_permissions(std::fs::Permissions::from_mode(0o644))?;
        let raw = telegramweb::signing::go_serialize(catalog)?;
        let body = crate::json_compat::pretty(&raw);
        file.write_all(&body)?;
        file.write_all(b"\n")?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&temporary, path)?;
        Ok(())
    })();
    let _ = std::fs::remove_file(temporary);
    result
}
