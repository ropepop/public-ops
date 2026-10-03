use crate::{Config, Error, Result, module_bindings_rust::*, now_ms};
use serde_json::Value;
use spacetimedb_sdk::{DbContext, Event, Table, TableWithPrimaryKey};
use std::{
    future::Future,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
    },
    time::Duration,
};
use tokio::sync::{Mutex, OnceCell, broadcast, oneshot};

#[derive(Clone, Copy)]
pub enum Change {
    Changed,
    Ended,
    Disconnected,
    Closed,
}
pub struct Session {
    pub conn: Arc<DbConnection>,
    pub token: String,
    pub serial: Mutex<()>,
    ready: OnceCell<SubscriptionHandle>,
    pub events: broadcast::Sender<Change>,
    pub clients: AtomicUsize,
    last: AtomicU64,
    alive: Arc<AtomicBool>,
}
impl Session {
    pub fn active(&self) -> bool {
        self.alive.load(Ordering::Acquire)
    }
    pub fn touch(&self) {
        self.last.store(now_ms(), Ordering::Relaxed);
    }
    pub fn idle_ms(&self) -> u64 {
        now_ms().saturating_sub(self.last.load(Ordering::Relaxed))
    }
    pub fn disconnect(&self) {
        self.alive.store(false, Ordering::Release);
        let _ = self.events.send(Change::Disconnected);
        let _ = self.conn.disconnect();
    }
    pub async fn snapshot(&self) -> Result<Value> {
        if !self.active() {
            return Err("database_unavailable".into());
        }
        self.ready
            .get_or_try_init(|| subscription(self, "SELECT * FROM snapshot"))
            .await?;
        let row = self
            .conn
            .db
            .snapshot()
            .iter()
            .next()
            .ok_or_else(|| Error::from("not_authenticated"))?;
        serde_json::from_str(&row.json).map_err(|_| "request_failed".into())
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        self.disconnect();
    }
}
pub struct Client(pub Arc<Session>);
impl Drop for Client {
    fn drop(&mut self) {
        self.0.clients.fetch_sub(1, Ordering::Relaxed);
    }
}
// Hyper can drop a request future before connection/subscription setup completes.
// Keep cleanup owned by that future until a Session takes over.
struct Connecting(Option<Arc<DbConnection>>);
impl Drop for Connecting {
    fn drop(&mut self) {
        if let Some(conn) = self.0.take() {
            let _ = conn.disconnect();
        }
    }
}
struct Subscribing(Option<SubscriptionHandle>);
impl Drop for Subscribing {
    fn drop(&mut self) {
        if let Some(handle) = self.0.take() {
            use spacetimedb_sdk::SubscriptionHandle as _;
            let _ = handle.unsubscribe();
        }
    }
}
pub async fn timeout<T>(future: impl Future<Output = T>) -> Result<T> {
    tokio::time::timeout(Duration::from_secs(10), future)
        .await
        .map_err(|_| "database_unavailable".into())
}

pub async fn connect(config: &Config, token: Option<String>) -> Result<Arc<Session>> {
    connect_to(&config.db_url, &config.database, token, None, 10).await
}

pub async fn connect_uploader(uri: &str, database: &str) -> Result<Arc<Session>> {
    connect_to(
        uri,
        database,
        None,
        Some(spacetimedb_sdk::Compression::None),
        15,
    )
    .await
}

async fn connect_to(
    uri: &str,
    database: &str,
    token: Option<String>,
    compression: Option<spacetimedb_sdk::Compression>,
    seconds: u64,
) -> Result<Arc<Session>> {
    let (connected_tx, connected_rx) = oneshot::channel();
    let sender = Arc::new(std::sync::Mutex::new(Some(connected_tx)));
    let fail_sender = sender.clone();
    let alive = Arc::new(AtomicBool::new(true));
    let died = alive.clone();
    let (events, _) = broadcast::channel(64);
    let disconnected = events.clone();
    let builder = DbConnection::builder()
        .with_uri(uri)
        .with_database_name(database)
        .with_token(token);
    let builder = match compression {
        Some(compression) => builder.with_compression(compression),
        None => builder,
    };
    let conn = builder
        .on_connect(move |_, _, token| {
            if let Some(tx) = sender.lock().unwrap().take() {
                let _ = tx.send(Ok(token.to_owned()));
            }
        })
        .on_connect_error(move |_, _| {
            if let Some(tx) = fail_sender.lock().unwrap().take() {
                let _ = tx.send(Err(Error::from("database_unavailable")));
            }
        })
        .on_disconnect(move |_, _| {
            died.store(false, Ordering::Release);
            let _ = disconnected.send(Change::Disconnected);
        })
        .build()
        .map_err(|_| Error::from("database_unavailable"))?;
    let change = events.clone();
    conn.db
        .snapshot()
        .on_insert(move |ctx, _| changed(ctx, &change));
    let change = events.clone();
    conn.db
        .snapshot()
        .on_update(move |ctx, _, _| changed(ctx, &change));
    let change = events.clone();
    conn.db
        .snapshot()
        .on_delete(move |ctx, _| changed(ctx, &change));
    let conn = Arc::new(conn);
    let mut connecting = Connecting(Some(conn.clone()));
    let worker = conn.clone();
    tokio::spawn(async move {
        let _ = worker.run_async().await;
    });
    let token = tokio::time::timeout(Duration::from_secs(seconds), connected_rx)
        .await
        .map_err(|_| Error::from("database_unavailable"))
        .and_then(|r| r.map_err(|_| Error::from("database_unavailable")))
        .and_then(|r| r)?;
    let session = Arc::new(Session {
        conn,
        token,
        serial: Mutex::new(()),
        ready: OnceCell::new(),
        events,
        clients: AtomicUsize::new(0),
        last: AtomicU64::new(now_ms()),
        alive,
    });
    connecting.0 = None;
    Ok(session)
}
fn changed(ctx: &EventContext, events: &broadcast::Sender<Change>) {
    if matches!(
        &ctx.event,
        Event::SubscribeApplied
            | Event::Reducer(spacetimedb_sdk::ReducerEvent {
                reducer: Reducer::Select { .. } | Reducer::SelectMedia { .. },
                ..
            })
    ) {
        return;
    }
    if matches!(ctx.event, Event::Disconnected) {
        return;
    }
    let _ = events.send(if ctx.db.snapshot().iter().next().is_some() {
        Change::Changed
    } else {
        Change::Ended
    });
}
pub async fn subscription(s: &Session, query: &str) -> Result<SubscriptionHandle> {
    let (tx, rx) = oneshot::channel();
    let tx = Arc::new(std::sync::Mutex::new(Some(tx)));
    let fail_tx = tx.clone();
    let handle = s
        .conn
        .subscription_builder()
        .on_applied(move |_| {
            if let Some(tx) = tx.lock().unwrap().take() {
                let _ = tx.send(Ok(()));
            }
        })
        .on_error(move |_, _| {
            if let Some(tx) = fail_tx.lock().unwrap().take() {
                let _ = tx.send(Err(Error::from("database_unavailable")));
            }
        })
        .subscribe(query);
    let mut subscribing = Subscribing(Some(handle));
    timeout(rx)
        .await
        .and_then(|r| r.map_err(|_| Error::from("database_unavailable")))
        .and_then(|r| r)?;
    Ok(subscribing.0.take().unwrap())
}
type Done = Box<
    dyn FnOnce(
            &ReducerEventContext,
            std::result::Result<
                std::result::Result<(), String>,
                spacetimedb_sdk::__codegen::InternalError,
            >,
        ) + Send,
>;
pub async fn reducer(
    s: &Session,
    invoke: impl FnOnce(Done) -> spacetimedb_sdk::Result<()>,
) -> Result<()> {
    if !s.active() {
        return Err("database_unavailable".into());
    }
    let (tx, rx) = oneshot::channel();
    invoke(Box::new(move |_, result| {
        let _ = tx.send(
            result
                .map_err(|_| Error::from("database_unavailable"))
                .and_then(|r| r.map_err(Error::from)),
        );
    }))
    .map_err(|_| Error::from("database_unavailable"))?;
    timeout(rx)
        .await?
        .map_err(|_| Error::from("database_unavailable"))?
}
