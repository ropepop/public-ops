//! Report transactions enqueue notifications; this single bot dispatcher delivers them.
use crate::{Result, model::*, runtime::Runtime, spacetime::Database, time::Time};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::sync::{Arc, Mutex, RwLock};
use tokio::sync::Notify;

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Item {
    pub id: String,
    pub payload: String,
    pub attempts: i64,
    pub created_at: Time,
    pub next_attempt_at: Time,
    pub last_attempt_at: Time,
    pub last_error: String,
}
impl Database {
    pub async fn pending_dump_count(&self) -> Result<i64> {
        #[derive(Default, Deserialize)]
        #[serde(default)]
        struct Pending {
            #[serde(deserialize_with = "null_default")]
            pending: i64,
        }
        Ok(crate::store::decode::<Pending>(
            self.procedure("service_pending_report_dump_count", json!([]))
                .await?,
        )?
        .pending)
    }
}
pub struct Dump {
    pub db: Arc<Database>,
    pub runtime: Arc<RwLock<Runtime>>,
    pub zone: chrono_tz::Tz,
    pub wake: Notify,
    pending: Mutex<Option<i64>>,
}
impl Dump {
    pub fn new(db: Arc<Database>, runtime: Arc<RwLock<Runtime>>, zone: chrono_tz::Tz) -> Self {
        Self {
            db,
            runtime,
            zone,
            wake: Notify::new(),
            pending: Mutex::new(None),
        }
    }
    pub async fn pending(&self, refresh: bool) -> i64 {
        self.pending_for(&self.db, refresh).await
    }
    async fn pending_for(&self, db: &Database, refresh: bool) -> i64 {
        if !refresh && let Some(value) = *self.pending.lock().unwrap() {
            return value;
        }
        match db.pending_dump_count().await {
            Ok(value) => {
                *self.pending.lock().unwrap() = Some(value);
                value
            }
            Err(_) => self.pending.lock().unwrap().unwrap_or_default(),
        }
    }
    pub fn adjust_pending(&self, delta: i64) -> i64 {
        let mut pending = self.pending.lock().unwrap();
        let next = pending.unwrap_or_default().saturating_add(delta).max(0);
        *pending = Some(next);
        next
    }
    fn format_time(&self, at: Time) -> String {
        at.with_timezone(&self.zone)
            .format("%Y-%m-%d %H:%M:%S")
            .to_string()
    }
    fn render(&self, item: &Item) -> Result<String> {
        #[derive(Deserialize)]
        struct Notification {
            version: u32,
            #[serde(flatten)]
            report: Report,
        }
        #[derive(Deserialize)]
        #[serde(
            tag = "kind",
            rename_all = "lowercase",
            rename_all_fields = "camelCase"
        )]
        enum Report {
            Stop {
                stop_id: String,
                stop_name: String,
            },
            Vehicle {
                mode: String,
                route_label: String,
                direction: String,
                destination: String,
            },
            Area {
                latitude: f64,
                longitude: f64,
                radius_meters: i64,
                description: String,
            },
        }
        let parsed = serde_json::from_str::<serde_json::Value>(&item.payload);
        if !item
            .payload
            .starts_with("{\"notification\":\"satiksme-report\"")
            && !parsed
                .as_ref()
                .is_ok_and(|v| v["notification"] == "satiksme-report")
        {
            return Ok(item.payload.clone());
        }
        let event: Notification =
            serde_json::from_value(parsed.map_err(|_| "invalid report notification")?)
                .map_err(|_| "invalid report notification")?;
        if event.version != 1 {
            return Err("unsupported report notification version".into());
        }
        let at = self.format_time(item.created_at);
        Ok(match event.report {
            Report::Stop { stop_id, stop_name } => format!(
                "Kontroles novērojums | {at}\nPietura: {} ({})\nTips: pietura",
                value(&stop_name),
                value(&stop_id)
            ),
            Report::Vehicle {
                mode: kind,
                route_label,
                direction,
                destination,
            } => format!(
                "Kontroles novērojums | {at}\nTips: {} {}\nVirziens: {}\nGalamērķis: {}",
                mode(&kind),
                value(&route_label),
                value(&direction),
                value(&destination)
            ),
            Report::Area {
                latitude,
                longitude,
                radius_meters,
                description,
            } => format!(
                "Kontroles novērojums | {at}\nTips: vieta kartē\nApgabals: {latitude:.5}, {longitude:.5} ({radius_meters} m)\nApraksts: {}",
                value(&description)
            ),
        })
    }
}
fn value(raw: &str) -> &str {
    let value = raw.trim();
    if value.is_empty() {
        "nav zināms"
    } else {
        value
    }
}
fn mode(raw: &str) -> &str {
    match raw.trim().to_lowercase().as_str() {
        "bus" => "autobuss",
        "tram" => "tramvajs",
        "trol" => "trolejbuss",
        "minibus" => "mikroautobuss",
        "seasonalbus" => "sezonas autobuss",
        "suburbanbus" => "piepilsētas autobuss",
        _ => value(raw),
    }
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct WireItem {
    #[serde(deserialize_with = "null_default")]
    id: String,
    #[serde(deserialize_with = "null_default")]
    payload: String,
    #[serde(deserialize_with = "null_default")]
    attempts: i64,
    #[serde(deserialize_with = "null_default")]
    created_at: String,
    #[serde(deserialize_with = "null_default")]
    next_attempt_at: String,
    #[serde(deserialize_with = "null_default")]
    last_attempt_at: String,
    #[serde(deserialize_with = "null_default")]
    last_error: String,
}
impl Database {
    pub async fn next_dump(&self, at: Option<Time>) -> Result<Option<Item>> {
        #[derive(Default, Deserialize)]
        #[serde(default)]
        struct Reply {
            item: Option<WireItem>,
        }
        let value = match at {
            Some(at) => {
                self.procedure("service_next_report_dump", json!([at.seconds()]))
                    .await?
            }
            None => {
                self.procedure("service_peek_report_dump", json!([]))
                    .await?
            }
        };
        let Some(raw) = crate::store::decode::<Reply>(value)?.item else {
            return Ok(None);
        };
        let parse = |text: &str, name: &str| -> Result<Time> {
            text.trim()
                .parse()
                .map_err(|e| format!("parse report dump {name}: {e}").into())
        };
        Ok(Some(Item {
            id: raw.id,
            payload: raw.payload,
            attempts: raw.attempts,
            created_at: parse(&raw.created_at, "createdAt")?,
            next_attempt_at: parse(&raw.next_attempt_at, "nextAttemptAt")?,
            last_attempt_at: if raw.last_attempt_at.trim().is_empty() {
                Time::default()
            } else {
                parse(&raw.last_attempt_at, "lastAttemptAt")?
            },
            last_error: raw.last_error,
        }))
    }
    pub async fn delete_dump(&self, id: &str) -> Result<()> {
        self.procedure("service_delete_report_dump", json!([id]))
            .await
            .map(|_| ())
    }
    pub async fn fail_dump(&self, item: &Item, at: Time, error: &crate::Error) -> Result<()> {
        let attempts = item.attempts.saturating_add(1).min(i64::from(u32::MAX));
        let backoff = if attempts <= 1 {
            1
        } else {
            1_i64 << (attempts - 1).min(8)
        };
        let provider_delay = error
            .downcast_ref::<crate::telegram::TelegramError>()
            .map_or(0, |e| e.retry_after_seconds);
        let deadline = |seconds| -> Result<Time> {
            use chrono::Timelike;
            let at =
                at.0.checked_add_signed(chrono::Duration::seconds(seconds))
                    .ok_or("invalid retry deadline")?;
            Ok(if at.nanosecond() == 0 {
                at
            } else {
                at.with_nanosecond(0).unwrap() + chrono::Duration::seconds(1)
            }
            .into())
        };
        let retry_after = if provider_delay > 0 {
            deadline(provider_delay)?.seconds()
        } else {
            String::new()
        };
        self.procedure(
            "service_update_report_dump_retry",
            json!([
                item.id,
                attempts,
                deadline(backoff.max(provider_delay))?.seconds(),
                at.seconds(),
                error.to_string(),
                retry_after
            ]),
        )
        .await
        .map(|_| ())
    }
}
impl Dump {
    async fn delay(db: &Database) -> Result<std::time::Duration> {
        Ok(match db.next_dump(None).await? {
            None => std::time::Duration::from_secs(30),
            Some(item) => (item.next_attempt_at - Time::now())
                .to_std()
                .unwrap_or_default()
                .min(std::time::Duration::from_secs(30)),
        })
    }
    pub async fn run(
        &self,
        client: Option<Arc<crate::telegram::Client>>,
        chat: &str,
        stop: tokio_util::sync::CancellationToken,
    ) -> Result<()> {
        let db = self.db.with_cancellation(stop.clone());
        let chat = chat.trim();
        let pending = self.pending_for(&db, true).await;
        self.runtime.write().unwrap().dump_pending = pending;
        let interval = std::time::Duration::from_secs(1);
        let mut delay = Some(std::time::Duration::ZERO);
        let mut provider_not_before = Time::default();
        loop {
            match delay {
                Some(value) if value.is_zero() => {}
                Some(value) => {
                    tokio::select! {_=stop.cancelled()=>return Ok(()),_=self.wake.notified()=>{},_=tokio::time::sleep(value)=>{}}
                }
                None => {
                    tokio::select! {_=stop.cancelled()=>return Ok(()),_=self.wake.notified()=>{}}
                }
            }
            if provider_not_before > Time::now() {
                tokio::select! { _=stop.cancelled()=>return Ok(()), _=tokio::time::sleep((provider_not_before-Time::now()).to_std().unwrap_or_default())=>{} }
            }
            let now = Time::now();
            let item = match db.next_dump(Some(now)).await {
                Ok(item) => item,
                Err(error) => {
                    eprintln!("report dump load failed: {error}");
                    self.runtime
                        .write()
                        .unwrap()
                        .dump_error(now, 0, error.to_string());
                    delay = Some(interval);
                    continue;
                }
            };
            let Some(item) = item else {
                let pending = self.pending_for(&db, true).await;
                self.runtime.write().unwrap().dump_success(now, pending);
                delay = Some(match Self::delay(&db).await {
                    Ok(value) => value,
                    Err(error) => {
                        eprintln!("report dump peek failed: {error}");
                        self.runtime
                            .write()
                            .unwrap()
                            .dump_error(now, pending, error.to_string());
                        interval
                    }
                });
                continue;
            };
            self.runtime.write().unwrap().dump_attempt = now.utc();
            let Some(client) = client.as_ref().filter(|_| !chat.is_empty()) else {
                let pending = self.pending_for(&db, false).await;
                self.runtime.write().unwrap().dump_pending = pending;
                delay = None;
                continue;
            };
            let delivery = match self.render(&item) {
                Ok(message) => client.send(json!(chat), &message, None, &stop).await,
                Err(error) => Err(error),
            };
            let mut permanently_failed = false;
            if let Err(error) = delivery {
                eprintln!("report dump send failed: {error}");
                permanently_failed = error
                    .downcast_ref::<crate::telegram::TelegramError>()
                    .is_some_and(|e| e.permanent);
                let failed_at = Time::now();
                if let Some(api_error) = error.downcast_ref::<crate::telegram::TelegramError>()
                    && api_error.retry_after_seconds > 0
                    && let Some(deadline) = failed_at.0.checked_add_signed(
                        chrono::Duration::seconds(api_error.retry_after_seconds),
                    )
                {
                    provider_not_before = deadline.into();
                }
                if !permanently_failed {
                    while let Err(failure) = db.fail_dump(&item, failed_at, &error).await {
                        eprintln!("report dump failure update failed: {failure}");
                        tokio::select! { _=stop.cancelled()=>return Ok(()), _=tokio::time::sleep(interval)=>{} }
                    }
                }
                let pending = self.pending_for(&db, false).await;
                self.runtime
                    .write()
                    .unwrap()
                    .dump_error(now, pending, error.to_string());
                if !permanently_failed {
                    delay = Some(Self::delay(&db).await.unwrap_or(interval));
                    continue;
                }
            }
            if let Err(error) = db.delete_dump(&item.id).await {
                eprintln!("report dump delete failed: {error}");
                let pending = self.pending_for(&db, false).await;
                self.runtime
                    .write()
                    .unwrap()
                    .dump_error(now, pending, error.to_string());
                delay = Some(interval);
                continue;
            }
            let pending = self.adjust_pending(-1);
            if permanently_failed {
                self.runtime.write().unwrap().dump_error(
                    now,
                    pending,
                    "report permanently rejected by Telegram".into(),
                );
            } else {
                self.runtime.write().unwrap().dump_success(now, pending);
            }
            delay = Some(Self::delay(&db).await.unwrap_or(interval));
        }
    }
}
