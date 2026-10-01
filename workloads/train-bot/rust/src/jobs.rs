use crate::{
    Error, Result,
    app::App,
    bundles::Manifest,
    config::Config,
    db_types::{ServiceDay, Trip},
    domain::{Station, TrainInstance, TrainStop},
    schedule::{Snapshot, local_time},
    spacetime::SchemaOutdated,
    state::field,
    time::Time,
};
use chrono::Duration;
use serde::Deserialize;
use serde_json::json;
use std::{collections::BTreeMap, path::PathBuf, process::Stdio, sync::Arc};
use telegramweb::signing::go_json;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    process::Command,
};
use tokio_util::sync::CancellationToken;

pub struct Jobs {
    pub app: Arc<App>,
    pub cfg: Arc<Config>,
    last_attempt: String,
    retry_at: Time,
    retry_minutes: i64,
    last_cleanup: Time,
}
impl Jobs {
    pub fn new(app: Arc<App>, cfg: Arc<Config>) -> Self {
        Self {
            app,
            cfg,
            last_attempt: String::new(),
            retry_at: Time::default(),
            retry_minutes: 0,
            last_cleanup: Time::default(),
        }
    }
    pub async fn run(mut self, cancel: CancellationToken) -> Result<()> {
        let now = Time::now();
        self.refresh(now).await;
        let loaded = self.scrape(now, &cancel, "scrape_startup").await?;
        if !cancel.is_cancelled()
            && !loaded
            && matches!(self.app.schedules.availability(), (true, None))
        {
            self.publish(now, &cancel).await?;
        }
        let mut ticker = tokio::time::interval(std::time::Duration::from_secs(60));
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        ticker.tick().await;
        loop {
            tokio::select! {_=cancel.cancelled()=>return Ok(()),_=ticker.tick()=>{}}
            self.tick(Time::now(), &cancel).await?;
        }
    }
    pub async fn tick(&mut self, now: Time, cancel: &CancellationToken) -> Result<()> {
        if cancel.is_cancelled() {
            return Ok(());
        }
        if self.last_cleanup.is_zero() || now - self.last_cleanup >= Duration::hours(1) {
            self.last_cleanup = now;
            if let Err(error) = self.cleanup(now).await {
                if fatal_schema(error.as_ref()) {
                    return Err(error);
                }
                eprintln!("cleanup failed: {error}");
            }
        }
        if cancel.is_cancelled() || self.cfg.scraper_vivi_gtfsurl.trim().is_empty() {
            return Ok(());
        }
        let local = example.invalid(now);
        if self.app.schedules.access(now).same_day_fresh {
            self.reset_retry();
            return Ok(());
        }
        if local
            < local_time(
                self.app.state.zone,
                local.date_naive(),
                self.cfg.scraper_daily_hour as u32,
                0,
                0,
            )
        {
            return Ok(());
        }
        let date = local.format("%Y-%m-%d").to_string();
        if date != self.last_attempt {
            self.last_attempt = date;
        } else if self.retry_at.is_zero() || now < self.retry_at {
            return Ok(());
        }
        if self.scrape(now, cancel, "scrape_daily_catchup").await? {
            self.reset_retry();
        } else {
            self.retry_minutes = if self.retry_minutes <= 0 {
                15
            } else {
                (self.retry_minutes * 2).min(60)
            };
            self.retry_at = now + Duration::minutes(self.retry_minutes);
        }
        Ok(())
    }
    fn reset_retry(&mut self) {
        self.last_attempt.clear();
        self.retry_at = Time::default();
        self.retry_minutes = 0;
    }
    async fn refresh(&self, now: Time) {
        if let Err(error) = self.app.schedules.load_for_access(now).await {
            eprintln!("schedule read model refresh failed: {error}");
        }
    }
    async fn scrape(&self, now: Time, cancel: &CancellationToken, label: &str) -> Result<bool> {
        if cancel.is_cancelled() || self.cfg.scraper_vivi_gtfsurl.trim().is_empty() {
            return Ok(false);
        }
        let local = example.invalid(now);
        let date = local.format("%Y-%m-%d").to_string();
        let output_dir = if self.cfg.scraper_output_dir.trim().is_empty() {
            &self.cfg.schedule_dir
        } else {
            &self.cfg.scraper_output_dir
        };
        let mut cmd = Command::new(&self.cfg.scraper_executable);
        cmd.args([
            "--date",
            &date,
            "--out-dir",
            output_dir,
            "--min-trains",
            &self.cfg.scraper_min_trains.to_string(),
            "--timeout-sec",
            &self.cfg.http_timeout_sec.to_string(),
            "--vivi-gtfs-url",
            &self.cfg.scraper_vivi_gtfsurl,
            "--snapshot-stdout",
        ])
        .env("TZ", self.app.state.zone.name())
        .env("SCRAPER_USER_AGENT", &self.cfg.scraper_user_agent);
        let imported = async {
            let output = run_child(cmd, None, cancel).await?;
            if !output.status.success() {
                return Err(format!(
                    "Rust schedule importer: {}: {}",
                    output.status,
                    String::from_utf8_lossy(&output.stderr).trim()
                )
                .into());
            }
            #[derive(Deserialize)]
            struct Import {
                snapshot: Snapshot,
                #[serde(default)]
                output_path: String,
                stats: Stats,
            }
            #[derive(Deserialize)]
            #[serde(rename_all = "PascalCase")]
            struct Stats {
                trains_merged: usize,
            }
            let result: Import = serde_json::from_slice(&output.stdout)
                .map_err(|e| format!("decode Rust schedule import: {e}"))?;
            if result.snapshot.trains.is_empty()
                || result.stats.trains_merged != result.snapshot.trains.len()
            {
                return Err("Rust schedule importer returned an incomplete snapshot".into());
            }
            let (source, trains, stops) = result.snapshot.into_domain()?;
            self.app
                .schedules
                .import(&date, &source, &trains, &stops)
                .await?;
            Ok::<_, Error>(result.output_path)
        }
        .await;
        let path = match imported {
            Ok(path) => path,
            Err(error) => {
                eprintln!("{label} scrape failed: {error}");
                return Ok(false);
            }
        };
        self.refresh(now).await;
        if path.trim().is_empty() {
            eprintln!("{label} scrape succeeded (imported directly into runtime projections)");
        } else {
            eprintln!("{label} scrape succeeded (debug snapshot: {path})");
        }
        if let Err(error) = self.publish(now, cancel).await {
            if fatal_schema(error.as_ref()) {
                return Err(error);
            }
            eprintln!("static bundle publish failed: {error}");
        }
        if local
            >= local_time(
                self.app.state.zone,
                local.date_naive(),
                self.cfg.scraper_daily_hour as u32,
                0,
                0,
            )
        {
            let previous = local
                .date_naive()
                .pred_opt()
                .ok_or("previous service date unavailable")?
                .to_string();
            if let Err(error) = self.delete_date(&previous).await {
                if fatal_schema(error.as_ref()) {
                    return Err(error);
                }
                eprintln!("{label} cleanup previous service date failed: {error}");
            }
        }
        Ok(true)
    }
    pub async fn publish(&self, now: Time, cancel: &CancellationToken) -> Result<Option<Manifest>> {
        if cancel.is_cancelled() {
            return Err(
                std::io::Error::new(std::io::ErrorKind::Interrupted, "context canceled").into(),
            );
        }
        let directory = self.cfg.train_web_bundle_dir.trim();
        if directory.is_empty() {
            return Ok(None);
        }
        let base = self.app.bundle_base(now)?;
        let input = go_json(&base)?;
        let executable = std::env::var("TRAIN_BUNDLE_EXECUTABLE")
            .ok()
            .filter(|p| !p.trim().is_empty())
            .map(|p| PathBuf::from(p.trim()))
            .unwrap_or_else(|| {
                std::env::current_exe()
                    .ok()
                    .and_then(|p| p.parent().map(|d| d.join("train-bundle")))
                    .unwrap_or_else(|| PathBuf::from("/usr/local/bin/train-bundle"))
            });
        let mut cmd = Command::new(executable);
        cmd.args([directory, &now.utc().to_string()]);
        let output = run_child(cmd, Some(input.into_bytes()), cancel).await?;
        if !output.status.success() {
            return Err(format!(
                "publish static bundle: {}: {}",
                output.status,
                String::from_utf8_lossy(&output.stderr).trim()
            )
            .into());
        }
        let manifest = serde_json::from_slice::<Option<Manifest>>(&output.stdout)
            .map_err(|e| format!("decode static bundle manifest: {e}"))?
            .unwrap_or_default();
        self.app
            .state
            .db
            .reducer(
                "service_set_active_bundle",
                json!([
                    manifest.version.trim(),
                    manifest.service_date.trim(),
                    now.seconds(),
                    base["sourceVersion"].as_str().unwrap_or_default().trim()
                ]),
            )
            .await?;
        Ok(Some(manifest))
    }
    async fn cleanup(&self, now: Time) -> Result<()> {
        let previous = self
            .app
            .local(now)
            .date_naive()
            .pred_opt()
            .ok_or("previous service date unavailable")?
            .to_string();
        let cutoff = now - Duration::hours(self.cfg.data_retention_hrs);
        let local = self.app.schedules.cache.cleanup(now, cutoff, &previous);
        let remote = self
            .app
            .state
            .db
            .reducer(
                "cleanup_expired_state",
                json!([now.seconds(), cutoff.seconds(), previous]),
            )
            .await;
        local?;
        remote?;
        Ok(())
    }
    async fn delete_date(&self, date: &str) -> Result<()> {
        let local = self.app.schedules.cache.delete_date(date);
        let remote = async {
            let result = self
                .app
                .state
                .db
                .procedure("service_get_schedule", json!([date.trim()]))
                .await?;
            let _: Option<ServiceDay> = field(result.clone(), "serviceDay")?;
            let _: Vec<Trip> = field(result, "trips")?;
            self.app
                .state
                .db
                .reducer("service_delete_service_day", json!([date.trim()]))
                .await?;
            Ok::<_, Error>(())
        }
        .await;
        local?;
        remote?;
        Ok(())
    }
    pub async fn self_heal(&self, now: Time) -> Result<bool> {
        let base = self.app.bundle_base(now)?;
        let date = base["serviceDate"].as_str().unwrap_or_default();
        let trains: Vec<TrainInstance> = serde_json::from_value(base["trains"].clone())?;
        if trains.is_empty() {
            return Err(format!("local schedule snapshot for {date} is empty").into());
        }
        let present: Option<ServiceDay> = field(
            self.app
                .state
                .db
                .procedure("service_get_schedule", json!([date.trim()]))
                .await?,
            "serviceDay",
        )?;
        if present.is_some() {
            return Ok(false);
        }
        let stations: Vec<Station> = serde_json::from_value(base["stations"].clone())?;
        let stops: Vec<TrainStop> = serde_json::from_value(base["stops"].clone())?;
        let mut grouped: BTreeMap<String, Vec<TrainStop>> = BTreeMap::new();
        for stop in stops {
            let id = stop.train_instance_id.trim();
            if !id.is_empty() {
                grouped.entry(id.into()).or_default().push(stop);
            }
        }
        self.app
            .state
            .db
            .import_schedule(
                date,
                base["sourceVersion"].as_str().unwrap_or("snapshot-unknown"),
                &stations,
                &trains,
                &grouped,
            )
            .await?;
        Ok(true)
    }
}
pub fn fatal_schema(mut error: &(dyn std::error::Error + 'static)) -> bool {
    loop {
        if error.is::<SchemaOutdated>() {
            return true;
        }
        match error.source() {
            Some(source) => error = source,
            None => return false,
        }
    }
}

// The sole caller owns and reaps each child, including cancellation while its
// pipes are busy. Never leave a helper publishing after the runtime has stopped.
async fn run_child(
    mut command: Command,
    input: Option<Vec<u8>>,
    cancel: &CancellationToken,
) -> Result<std::process::Output> {
    if cancel.is_cancelled() {
        return Err(
            std::io::Error::new(std::io::ErrorKind::Interrupted, "context canceled").into(),
        );
    }
    let mut child = command
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()?;
    let stdout = child.stdout.take().unwrap();
    let stderr = child.stderr.take().unwrap();
    let output = tokio::spawn(read_pipe(stdout));
    let errors = tokio::spawn(read_pipe(stderr));
    let input_task = child
        .stdin
        .take()
        .zip(input)
        .map(|(mut stdin, input)| tokio::spawn(async move { stdin.write_all(&input).await }));
    let stopped;
    let status = tokio::select! {
        status=child.wait()=>{stopped=false;status?},
        _=cancel.cancelled()=>{stopped=true;child.kill().await?;child.wait().await?}
    };
    let stdout = output.await??;
    let stderr = errors.await??;
    if let Some(writer) = input_task {
        let write = writer.await?;
        if status.success() && !stopped {
            write?;
        }
    }
    if stopped {
        return Err(
            std::io::Error::new(std::io::ErrorKind::Interrupted, "context canceled").into(),
        );
    }
    Ok(std::process::Output {
        status,
        stdout,
        stderr,
    })
}
async fn read_pipe(mut pipe: impl tokio::io::AsyncRead + Unpin) -> std::io::Result<Vec<u8>> {
    let mut data = vec![];
    pipe.read_to_end(&mut data).await?;
    Ok(data)
}
