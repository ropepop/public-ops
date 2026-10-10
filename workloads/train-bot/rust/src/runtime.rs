use crate::{
    Result,
    app::App,
    bot::{Bot, Client, Notifier},
    cache::ScheduleCache,
    config::Config,
    jobs::Jobs,
    reports::Reports,
    ride::Rides,
    schedule::Schedule,
    spacetime::Database,
    state::State,
    time::Time,
    web::server::Server,
};
use serde_json::json;
use std::{
    fs::{DirBuilder, File, OpenOptions, TryLockError},
    io::Write,
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
    path::{Component, Path, PathBuf},
    sync::Arc,
};
use tokio_util::sync::CancellationToken;

pub async fn run(cfg: Config, stop: CancellationToken, client: Arc<Client>) -> Result<()> {
    let _lock = lock(&cfg.single_instance_lock_path)?;
    let cfg = Arc::new(cfg);
    let zone = cfg.timezone.parse().unwrap_or(chrono_tz::UTC);
    let db = Arc::new(Database::new(&cfg)?);
    // Background work stops immediately; existing HTTP writes retain their
    // request lifetime while the server drains for up to five seconds.
    let background_db = Arc::new(db.as_ref().clone().with_cancellation(stop.clone()));
    let path = clean_path(cfg.train_runtime_cache_path.trim());
    if path.as_os_str().is_empty() || path == Path::new(".") {
        return Err("TRAIN_RUNTIME_CACHE_PATH is required".into());
    }
    create_parent(&path, 0o750)?;
    let cache = Arc::new(
        ScheduleCache::open(&path)
            .map_err(|e| crate::context(format!("schedule cache sqlite: {e}"), e))?,
    );
    cache.migrate()?;
    let state = Arc::new(State {
        db: db.clone(),
        zone,
    });
    let schedules = Arc::new(Schedule::new(&cfg, cache.clone(), background_db.clone()));
    let cutoff = if (0..=23).contains(&cfg.scraper_daily_hour) {
        cfg.scraper_daily_hour
    } else {
        3
    };
    if let Err(e) = background_db
        .reducer("service_set_runtime_config", json!([cutoff]))
        .await
    {
        eprintln!("publish spacetime runtime config failed: {e}")
    }
    if let Err(e) = schedules.load_for_access(Time::now()).await {
        eprintln!("initial schedule bootstrap deferred: {e}")
    }
    let reports = Arc::new(Reports {
        state: state.clone(),
        cache: cache.clone(),
        cooldown: chrono::Duration::minutes(cfg.cooldown_min),
    });
    let rides = Arc::new(Rides::new(state.clone()));
    let app = Arc::new(App {
        state: state.clone(),
        schedules: schedules.clone(),
        rides: rides.clone(),
        reports: reports.as_ref().clone(),
        station_checkin_enabled: cfg.feature_station_checkin,
    });
    let jobs = Jobs::new(
        Arc::new(App {
            state: Arc::new(State {
                db: background_db,
                zone,
            }),
            ..app.as_ref().clone()
        }),
        cfg.clone(),
    );
    match jobs.self_heal(Time::now()).await {
        Ok(true) => eprintln!(
            "spacetime schedule self-heal restored serviceDate={}",
            schedules.loaded_date()
        ),
        Err(e) if e.to_string() != "schedule unavailable" => {
            eprintln!("spacetime schedule self-heal failed: {e}")
        }
        _ => {}
    }
    let web_url = cfg
        .train_web_public_base_url
        .trim()
        .trim_end_matches('/')
        .to_string();
    let notifier = Arc::new(Notifier::new(
        client.clone(),
        state.clone(),
        zone,
        web_url.clone(),
        cfg.report_dump_chat_id,
    ));
    notifier.configure().await?;
    let bot = Bot::new(
        client,
        notifier.clone(),
        state,
        schedules,
        rides,
        reports,
        zone,
        cfg.long_poll_timeout,
        cfg.feature_station_checkin,
        web_url,
        version(),
    );
    let web = if cfg.train_web_enabled {
        Some(Arc::new(Server::new(
            cfg.clone(),
            app,
            Some(notifier.clone()),
        )?))
    } else {
        None
    };
    let mut tasks = tokio::task::JoinSet::new();
    let cancel = stop.clone();
    tasks.spawn(async move { ("jobs", jobs.run(cancel).await) });
    let cancel = stop.clone();
    tasks.spawn(async move { ("bot", bot.run(cancel).await) });
    let cancel = stop.clone();
    tasks.spawn(async move { ("notifier", notifier.run(cancel).await) });
    if let Some(web) = web {
        let cancel = stop.clone();
        tasks.spawn(async move { ("train web", web.run(cancel).await) });
    }
    eprintln!("train bot started ({})", version());
    let mut error = None;
    while let Some(result) = tasks.join_next().await {
        let result = match result {
            Ok((_, Err(e))) if stop.is_cancelled() && interrupted(e.as_ref()) => Ok(()),
            Ok((name, Err(e))) => Err(crate::context(format!("{name}: {e}"), e)),
            Ok(_) => Ok(()),
            Err(e) => Err(e.into()),
        };
        if let Err(e) = result
            && error.is_none()
        {
            error = Some(e);
            stop.cancel();
        }
    }
    if let Some(error) = error {
        Err(error)
    } else {
        Ok(())
    }
}
fn interrupted(mut error: &(dyn std::error::Error + 'static)) -> bool {
    loop {
        if error
            .downcast_ref::<std::io::Error>()
            .is_some_and(|e| e.kind() == std::io::ErrorKind::Interrupted)
        {
            return true;
        }
        match error.source() {
            Some(cause) => error = cause,
            None => return false,
        }
    }
}
pub fn version() -> String {
    let commit = env!("TRAIN_COMMIT");
    let short = &commit[..commit.len().min(12)];
    format!(
        "v:{short} • {} • built {}",
        if env!("TRAIN_DIRTY").eq_ignore_ascii_case("dirty") {
            "dirty"
        } else {
            "clean"
        },
        env!("TRAIN_BUILD_TIME")
    )
}
fn create_parent(path: &Path, mode: u32) -> Result<()> {
    if let Some(parent) = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty() && *p != Path::new("."))
    {
        DirBuilder::new()
            .recursive(true)
            .mode(mode)
            .create(parent)?;
    }
    Ok(())
}
pub fn lock(path: &str) -> Result<Option<File>> {
    let path = path.trim();
    if path.is_empty() {
        return Ok(None);
    }
    let path = Path::new(path);
    create_parent(path, 0o755)?;
    let mut file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .mode(0o644)
        .open(path)?;
    match file.try_lock() {
        Ok(()) => {}
        Err(TryLockError::WouldBlock) => {
            return Err("another train-bot instance is already running".into());
        }
        Err(TryLockError::Error(e)) => return Err(format!("acquire lock: {e}").into()),
    }
    let _ = file.set_len(0);
    let _ = writeln!(file, "{}", std::process::id());
    eprintln!("single-instance lock acquired: {}", path.display());
    Ok(Some(file))
}
pub(crate) fn clean_path(raw: &str) -> PathBuf {
    let mut path = PathBuf::new();
    for component in Path::new(raw).components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if path.file_name().is_some_and(|v| v != "..") {
                    path.pop();
                } else if !path.has_root() {
                    path.push("..");
                }
            }
            other => path.push(other.as_os_str()),
        }
    }
    if path.as_os_str().is_empty() {
        PathBuf::from(".")
    } else {
        path
    }
}

#[cfg(test)]
#[path = "../tests/support/runtime_probe.rs"]
mod tests;
