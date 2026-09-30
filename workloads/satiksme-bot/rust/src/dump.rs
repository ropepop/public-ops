//! Durable report notification enqueue. Delivery is owned by the single bot dispatcher.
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
    pub async fn enqueue_dump(&self, item: &Item) -> Result<()> {
        let value = json!({"id":item.id,"payload":item.payload,"attempts":item.attempts,"createdAt":item.created_at.seconds(),"nextAttemptAt":item.next_attempt_at.seconds(),"lastAttemptAt":if item.last_attempt_at.is_zero(){String::new()}else{item.last_attempt_at.seconds()},"lastError":item.last_error});
        self.procedure(
            "service_enqueue_report_dump",
            json!([telegramweb::signing::go_json(&value)?]),
        )
        .await
        .map(|_| ())
    }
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
    pub async fn enqueue_stop(&self, stop: &Stop, item: &StopSighting) {
        self.enqueue(
            format!(
                "Kontroles novērojums | {}\nPietura: {} ({})\nTips: pietura",
                self.format_time(item.created_at),
                value(&stop.name),
                value(&stop.id)
            ),
            item.created_at,
        )
        .await;
    }
    pub async fn enqueue_vehicle(&self, item: &VehicleSighting) {
        self.enqueue(
            format!(
                "Kontroles novērojums | {}\nTips: {} {}\nVirziens: {}\nGalamērķis: {}",
                self.format_time(item.created_at),
                mode(&item.mode),
                value(&item.route_label),
                value(&item.direction),
                value(&item.destination)
            ),
            item.created_at,
        )
        .await;
    }
    pub async fn enqueue_area(&self, item: &AreaReport) {
        self.enqueue(format!("Kontroles novērojums | {}\nTips: vieta kartē\nApgabals: {:.5}, {:.5} ({} m)\nApraksts: {}",self.format_time(item.created_at),item.latitude,item.longitude,item.radius_meters,value(&item.description)),item.created_at).await;
    }
    fn format_time(&self, at: Time) -> String {
        at.with_timezone(&self.zone)
            .format("%Y-%m-%d %H:%M:%S")
            .to_string()
    }
    async fn enqueue(&self, message: String, at: Time) {
        if message.trim().is_empty() {
            return;
        }
        let at = if at.is_zero() { Time::now() } else { at.utc() };
        let item = Item {
            id: telegramweb::signing::random_hex::<12>("dump"),
            payload: message,
            created_at: at,
            next_attempt_at: at,
            ..Default::default()
        };
        if let Err(error) = self.db.enqueue_dump(&item).await {
            eprintln!("report dump enqueue failed: {error}");
            let pending = self.pending(false).await;
            self.runtime
                .write()
                .unwrap()
                .dump_error(Time::now(), pending, error.to_string());
            return;
        }
        self.runtime.write().unwrap().dump_pending = self.adjust_pending(1);
        self.wake.notify_one();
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
    pub async fn fail_dump(&self, item: &Item, at: Time, error: &str) -> Result<()> {
        let attempts = item.attempts.wrapping_add(1);
        let backoff = if attempts <= 1 {
            1
        } else {
            1_i64 << (attempts - 1).min(8)
        };
        self.procedure(
            "service_update_report_dump_failure",
            json!([
                item.id,
                attempts,
                (at + chrono::Duration::seconds(backoff)).seconds(),
                at.seconds(),
                error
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
            if let Err(error) = client.send(json!(chat), &item.payload, None, &stop).await {
                eprintln!("report dump send failed: {error}");
                if let Err(error) = db.fail_dump(&item, now, &error.to_string()).await {
                    eprintln!("report dump failure update failed: {error}");
                }
                let pending = self.pending_for(&db, false).await;
                self.runtime
                    .write()
                    .unwrap()
                    .dump_error(now, pending, error.to_string());
                delay = Some(Self::delay(&db).await.unwrap_or(interval));
                continue;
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
            self.runtime
                .write()
                .unwrap()
                .dump_success(now, self.adjust_pending(-1));
            delay = Some(Self::delay(&db).await.unwrap_or(interval));
        }
    }
}
