//! One private phone connection owner. This transports media and bounded capture
//! credits; durable phone actions continue through the existing Rust sidecar.
use crate::{
    config::{PhoneBackend, PhoneConfig},
    protocol::{FRAME_MAX, Health, PROTOCOL_MAX, now_us},
};
use futures_util::{SinkExt, StreamExt, stream::SplitSink};
use rand::Rng;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::{
    net::TcpStream,
    sync::{Mutex as AsyncMutex, watch},
    time::{Instant, timeout},
};
use tokio_tungstenite::{
    MaybeTlsStream, WebSocketStream, connect_async_with_config,
    tungstenite::{Message, protocol::WebSocketConfig},
};

type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;
type Writer = SplitSink<Socket, Message>;
#[derive(Debug)]
pub enum Event {
    Text(Vec<u8>, u64),
    Frame(Vec<u8>, u64),
    Clock {
        t0: i64,
        t1: i64,
        t2: i64,
        t3: i64,
        generation: u64,
    },
    Disconnected(Option<String>),
}
#[derive(Clone, Debug)]
pub struct CaptureReceipt {
    pub epoch: u64,
    pub generation: u64,
    pub connection: u64,
    pub sent_at: Instant,
    pub expires_at: Instant,
}
type Handler = Arc<dyn Fn(Event) + Send + Sync>;
struct Connection {
    generation: u64,
    writer: AsyncMutex<Writer>,
    cancel: watch::Sender<bool>,
    capture: Mutex<u64>,
    probes: Mutex<HashMap<String, i64>>,
}
struct Inner {
    cfg: PhoneConfig,
    health: Health,
    owner: u64,
    loop_cancel: Option<watch::Sender<bool>>,
    conn: Option<Arc<Connection>>,
    idle_sequence: u64,
    connection_generation: u64,
    probe_counter: u64,
    handler: Option<Handler>,
}
pub struct Relay {
    inner: Mutex<Inner>,
}
impl Relay {
    pub fn new(cfg: PhoneConfig) -> Arc<Self> {
        let health = Health {
            backend_id: cfg.backend_id.clone(),
            attach_name: cfg.attach_name.clone(),
            base_url: cfg.base_url.clone(),
            stream_state: "idle".into(),
            ..Default::default()
        };
        Arc::new(Self {
            inner: Mutex::new(Inner {
                cfg,
                health,
                owner: 0,
                loop_cancel: None,
                conn: None,
                idle_sequence: 0,
                connection_generation: 0,
                probe_counter: 0,
                handler: None,
            }),
        })
    }
    pub fn set_handler(&self, handler: Handler) {
        self.inner.lock().unwrap().handler = Some(handler);
    }
    pub fn snapshot(&self) -> Health {
        let mut health = self.inner.lock().unwrap().health.clone();
        health.stream_state = if health.connected {
            "streaming"
        } else if health.desired {
            "connecting"
        } else {
            "idle"
        }
        .into();
        health
    }
    pub fn add_viewer(self: &Arc<Self>) {
        let mut inner = self.inner.lock().unwrap();
        inner.idle_sequence += 1;
        inner.health.viewers += 1;
        inner.health.desired = true;
        if inner.loop_cancel.is_none() {
            self.start_locked(&mut inner);
        }
    }
    pub fn remove_viewer(self: &Arc<Self>) {
        let mut inner = self.inner.lock().unwrap();
        inner.health.viewers = inner.health.viewers.saturating_sub(1);
        if inner.health.viewers != 0 || !inner.health.desired {
            return;
        }
        inner.idle_sequence += 1;
        let sequence = inner.idle_sequence;
        let delay = inner.cfg.no_viewer_stop_delay;
        let relay = Arc::clone(self);
        tokio::spawn(async move {
            tokio::time::sleep(delay).await;
            let mut inner = relay.inner.lock().unwrap();
            if inner.idle_sequence == sequence && inner.health.viewers == 0 && inner.health.desired
            {
                inner.health.desired = false;
                detach(&mut inner);
            }
        });
    }
    pub fn close(&self) {
        let mut inner = self.inner.lock().unwrap();
        inner.idle_sequence += 1;
        inner.health.desired = false;
        inner.health.viewers = 0;
        detach(&mut inner);
    }
    pub fn switch_backend(self: &Arc<Self>, backend: PhoneBackend) {
        let mut inner = self.inner.lock().unwrap();
        let base = backend.base_url.trim().trim_end_matches('/').to_owned();
        let same = inner.health.backend_id == backend.id.trim() && inner.health.base_url == base;
        inner.health.attach_name = backend.attach_name.trim().into();
        inner.cfg.attach_name = inner.health.attach_name.clone();
        if same {
            return;
        }
        inner.idle_sequence += 1;
        detach(&mut inner);
        inner.health.last_error.clear();
        inner.health.last_config.clear();
        inner.health.last_seen_at.clear();
        inner.health.backend_id = backend.id.trim().into();
        inner.health.base_url = base.clone();
        inner.cfg.backend_id = inner.health.backend_id.clone();
        inner.cfg.base_url = base;
        if inner.health.desired && inner.health.viewers > 0 {
            self.start_locked(&mut inner);
        }
    }
    fn start_locked(self: &Arc<Self>, inner: &mut Inner) {
        inner.owner = inner.owner.wrapping_add(1);
        let owner = inner.owner;
        let (tx, rx) = watch::channel(false);
        inner.loop_cancel = Some(tx);
        let relay = Arc::clone(self);
        tokio::spawn(async move {
            relay.run(owner, rx).await;
        });
    }
    fn emit(&self, event: Event) {
        let handler = self.inner.lock().unwrap().handler.clone();
        if let Some(handler) = handler {
            handler(event);
        }
    }
    async fn run(self: Arc<Self>, owner: u64, mut cancel: watch::Receiver<bool>) {
        let cfg = self.inner.lock().unwrap().cfg.clone();
        let mut delay = cfg.reconnect_min_delay;
        loop {
            if *cancel.borrow() || !self.should_run(owner) {
                break;
            }
            let (at, result) = self.connect_once(owner, cancel.clone(), &cfg).await;
            if *cancel.borrow() || !self.should_run(owner) {
                break;
            }
            if let Err(error) = result {
                self.inner.lock().unwrap().health.last_error = error.clone();
                self.emit(Event::Text(
                    serde_json::to_vec(
                        &json!({"type":"phone","state":"reconnecting","message":error}),
                    )
                    .unwrap(),
                    0,
                ));
            }
            if at.is_some_and(|at| at.elapsed() >= Duration::from_secs(10)) {
                delay = cfg.reconnect_min_delay;
            }
            let nanos = delay.as_nanos().min(u64::MAX as u128) as u64;
            let wait = Duration::from_nanos(if nanos <= 1 {
                nanos
            } else {
                rand::thread_rng().gen_range(nanos / 2..=nanos)
            });
            tokio::select! {_ = cancel.changed()=>break,_ = tokio::time::sleep(wait)=>{}}
            delay = delay.saturating_mul(2).min(cfg.reconnect_max_delay);
        }
        let mut inner = self.inner.lock().unwrap();
        if inner.owner != owner {
            return;
        }
        inner.loop_cancel = None;
        if inner.health.desired && inner.health.viewers > 0 {
            self.start_locked(&mut inner);
        }
    }
    fn should_run(&self, owner: u64) -> bool {
        let inner = self.inner.lock().unwrap();
        inner.owner == owner && inner.health.desired && inner.health.viewers > 0
    }
    async fn connect_once(
        &self,
        owner: u64,
        mut cancel: watch::Receiver<bool>,
        cfg: &PhoneConfig,
    ) -> (Option<Instant>, Result<(), String>) {
        let url = match websocket_url(&cfg.base_url) {
            Ok(url) => url,
            Err(e) => return (None, Err(e)),
        };
        let ws_config = WebSocketConfig::default()
            .max_message_size(Some(FRAME_MAX))
            .max_frame_size(Some(FRAME_MAX));
        let result = tokio::select! {_ = cancel.changed()=>return(None,Ok(())),value=timeout(cfg.request_timeout,connect_async_with_config(url,Some(ws_config),false))=>value};
        let (socket, _) = match result {
            Ok(Ok(value)) => value,
            Ok(Err(e)) => return (None, Err(format!("dial phone video: {e}"))),
            Err(_) => return (None, Err("dial phone video: timeout".into())),
        };
        let (writer, mut reader) = socket.split();
        let at = Instant::now();
        let conn = {
            let mut inner = self.inner.lock().unwrap();
            if inner.owner != owner || !inner.health.desired || *cancel.borrow() {
                return (None, Ok(()));
            }
            inner.connection_generation = if inner.connection_generation >= PROTOCOL_MAX {
                1
            } else {
                inner.connection_generation + 1
            };
            let (tx, _) = watch::channel(false);
            let conn = Arc::new(Connection {
                generation: inner.connection_generation,
                writer: AsyncMutex::new(writer),
                cancel: tx,
                capture: Mutex::new(0),
                probes: Mutex::new(HashMap::new()),
            });
            inner.conn = Some(conn.clone());
            inner.health.connected = true;
            inner.health.last_error.clear();
            inner.health.last_seen_at = now_rfc3339();
            conn
        };
        let mut connection_cancel = conn.cancel.subscribe();
        let result=async {
            self.clock_probe(&conn).await?;
            let mut clock=tokio::time::interval_at(Instant::now()+Duration::from_secs(2),Duration::from_secs(2));clock.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
            let mut last_activity=Instant::now();let mut ping:Option<(Vec<u8>,Instant)>=None;
            loop {
                let deadline=ping.as_ref().map(|(_,at)|*at+Duration::from_secs(3)).unwrap_or(last_activity+Duration::from_secs(4));
                tokio::select!{
                    biased;
                    _=cancel.changed()=>return Ok(()),
                    _=connection_cancel.changed()=>return Ok(()),
                    message=reader.next()=>{
                        let message=message.ok_or("phone media socket closed")?.map_err(|e|e.to_string())?;
                        match message {
                            Message::Text(text)=>{last_activity=Instant::now();{let mut inner=self.inner.lock().unwrap();if !is_current(&inner,&conn){return Ok(());}inner.health.last_seen_at=now_rfc3339();if text.contains("\"type\":\"config\""){inner.health.last_config=text.to_string();}}
                                let now=now_us();let bytes=text.as_bytes();if let Ok(value)=serde_json::from_slice::<Value>(bytes)&& value["type"]=="clock_probe_result" {if let Some((t0,t1,t2))=consume_probe(&conn,bytes){self.emit(Event::Clock{t0,t1,t2,t3:now,generation:conn.generation});}continue;}
                                self.emit(Event::Text(bytes.to_vec(),conn.generation));
                            },
                            Message::Binary(bytes)=>{last_activity=Instant::now();{let mut inner=self.inner.lock().unwrap();if !is_current(&inner,&conn){return Ok(());}inner.health.last_seen_at=now_rfc3339();}self.emit(Event::Frame(bytes.to_vec(),conn.generation));},
                            Message::Pong(value)=>{if ping.as_ref().is_some_and(|(want,_)|want.as_slice()==value.as_ref()){ping=None;last_activity=Instant::now();}},
                            Message::Ping(value)=>{write(&conn,Message::Pong(value),Duration::from_secs(3)).await?;},
                            Message::Close(Some(frame)) if frame.code!=tokio_tungstenite::tungstenite::protocol::frame::coding::CloseCode::Normal=>return Err(format!("phone media close status {}",u16::from(frame.code))),
                            Message::Close(_)=>return Ok(()),
                            Message::Frame(_)=>{},
                        }
                    },
                    _=clock.tick()=>self.clock_probe(&conn).await?,
                    _=tokio::time::sleep_until(deadline)=>{
                        if ping.is_some(){return Err("phone media liveness: timeout".into());}
                        let value=now_us().to_be_bytes().to_vec();write(&conn,Message::Ping(value.clone().into()),Duration::from_secs(3)).await?;ping=Some((value,Instant::now()));
                    },
                }
            }
        }.await;
        conn.cancel.send_replace(true);
        let was_current = {
            let mut inner = self.inner.lock().unwrap();
            let current = is_current(&inner, &conn);
            if current {
                inner.conn = None;
                inner.health.connected = false;
            }
            current
        };
        if was_current {
            self.emit(Event::Disconnected(result.as_ref().err().cloned()));
        }
        (Some(at), result)
    }
    async fn clock_probe(&self, conn: &Arc<Connection>) -> Result<(), String> {
        let mut canceled = conn.cancel.subscribe();
        let mut writer = tokio::select! {_ = canceled.changed()=>return Err("phone media socket retired".into()),writer=conn.writer.lock()=>writer};
        if *canceled.borrow() {
            return Err("phone media socket retired".into());
        }
        let t0 = now_us();
        let id = {
            let mut inner = self.inner.lock().unwrap();
            if !is_current(&inner, conn) {
                return Err("phone media socket retired".into());
            }
            inner.probe_counter = inner.probe_counter.wrapping_add(1);
            format!("p-{:016x}", inner.probe_counter)
        };
        {
            let mut probes = conn.probes.lock().unwrap();
            if probes.len() >= 4 {
                probes.clear();
            }
            probes.insert(id.clone(), t0);
        }
        let message = Message::Text(
            json!({"type":"clock_probe","probeId":id,"serverSendUnixMicros":t0})
                .to_string()
                .into(),
        );
        let mut guard = SendGuard(Some(conn.cancel.clone()));
        let result = tokio::select! {_ = canceled.changed()=>Err("phone media socket retired".into()),result=timeout(Duration::from_secs(3),writer.send(message))=>result.map_err(|_|"phone clock probe: timeout".to_string()).and_then(|r|r.map_err(|e|e.to_string()))};
        if result.is_ok() {
            guard.0 = None;
        }
        if result.is_err() {
            conn.probes.lock().unwrap().remove(&id);
        }
        result
    }
    pub async fn capture_demand(&self, epoch: u64) -> Result<CaptureReceipt, String> {
        if !(1..=PROTOCOL_MAX).contains(&epoch) {
            return Err("capture demand stream epoch is invalid".into());
        }
        let conn = self
            .inner
            .lock()
            .unwrap()
            .conn
            .clone()
            .ok_or("phone media socket is not current")?;
        let mut canceled = conn.cancel.subscribe();
        let mut writer = tokio::select! {_=canceled.changed()=>return Err("phone media socket retired".into()),writer=conn.writer.lock()=>writer};
        {
            let inner = self.inner.lock().unwrap();
            if !is_current(&inner, &conn) || !inner.health.desired {
                return Err("phone media socket is not current".into());
            }
        }
        let generation = {
            let mut generation = conn.capture.lock().unwrap();
            if *generation >= PROTOCOL_MAX {
                return Err("capture demand generation exhausted".into());
            }
            *generation += 1;
            *generation
        };
        let message=Message::Text(json!({"type":"capture_demand","version":1,"streamEpoch":epoch,"generation":generation,"ttlMillis":2500}).to_string().into());
        let sent_at = Instant::now();
        let mut guard = SendGuard(Some(conn.cancel.clone()));
        tokio::select! {_=canceled.changed()=>return Err("phone media socket retired".into()),result=timeout(Duration::from_millis(2500),writer.send(message))=>result.map_err(|_|"capture demand write timeout".to_string())?.map_err(|e|e.to_string())?};
        guard.0 = None;
        {
            let inner = self.inner.lock().unwrap();
            if !is_current(&inner, &conn) || !inner.health.desired {
                return Err("phone media socket changed during capture demand".into());
            }
        }
        Ok(CaptureReceipt {
            epoch,
            generation,
            connection: conn.generation,
            sent_at,
            expires_at: sent_at + Duration::from_millis(2500),
        })
    }
    pub async fn control_code_handoff(&self, epoch: u64, generation: u64) -> Result<(), String> {
        let conn = self.inner.lock().unwrap().conn.clone()
            .filter(|conn| conn.generation == generation).ok_or("phone media socket changed")?;
        write(&conn, Message::Text(json!({"type":"control_code_handoff","version":1,
            "streamEpoch":epoch.to_string()}).to_string().into()), Duration::from_secs(3)).await
    }
}
// A canceled Sink send may have emitted a partial frame. Retire that transport
// before another owner can send; an ambiguous physical action is never retried.
struct SendGuard(Option<watch::Sender<bool>>);
impl Drop for SendGuard {
    fn drop(&mut self) {
        if let Some(cancel) = self.0.take() {
            cancel.send_replace(true);
        }
    }
}
fn detach(inner: &mut Inner) {
    if let Some(cancel) = inner.loop_cancel.take() {
        cancel.send_replace(true);
    }
    if let Some(conn) = inner.conn.take() {
        conn.cancel.send_replace(true);
    }
    inner.health.connected = false;
}
fn is_current(inner: &Inner, conn: &Arc<Connection>) -> bool {
    inner
        .conn
        .as_ref()
        .is_some_and(|current| Arc::ptr_eq(current, conn))
}
fn now_rfc3339() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}
async fn write(conn: &Connection, message: Message, deadline: Duration) -> Result<(), String> {
    let mut cancel = conn.cancel.subscribe();
    if *cancel.borrow() {
        return Err("phone media socket retired".into());
    }
    tokio::select! {_ = cancel.changed()=>Err("phone media socket retired".into()),result=timeout(deadline,async{let mut writer=conn.writer.lock().await;let mut guard=SendGuard(Some(conn.cancel.clone()));let result=writer.send(message).await;if result.is_ok(){guard.0=None;}result})=>result.map_err(|_|"phone media write timeout".into()).and_then(|r|r.map_err(|e|e.to_string()))}
}
fn websocket_url(base: &str) -> Result<String, String> {
    if base.trim().is_empty() {
        return Err("phone base URL is empty".into());
    }
    let mut url = url::Url::parse(base.trim_end_matches('/')).map_err(|e| e.to_string())?;
    let scheme = match url.scheme() {
        "http" | "ws" => "ws",
        "https" | "wss" => "wss",
        _ => return Err("unsupported phone base URL scheme".into()),
    };
    url.set_scheme(scheme).map_err(|_| "invalid phone scheme")?;
    url.set_path(&format!(
        "{}/api/v1/stream",
        url.path().trim_end_matches('/')
    ));
    url.set_query(None);
    Ok(url.into())
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ClockResult {
    #[serde(rename = "type")]
    kind: String,
    probe_id: String,
    server_send_unix_micros: i64,
    phone_receive_uptime_micros: i64,
    phone_send_uptime_micros: i64,
}
pub fn valid_probe_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"._:-".contains(&c))
}
fn consume_probe(conn: &Connection, bytes: &[u8]) -> Option<(i64, i64, i64)> {
    let value: ClockResult = serde_json::from_slice(bytes).ok()?;
    if value.kind != "clock_probe_result"
        || !valid_probe_id(&value.probe_id)
        || value.server_send_unix_micros <= 0
        || value.phone_receive_uptime_micros <= 0
        || value.phone_send_uptime_micros < value.phone_receive_uptime_micros
    {
        return None;
    }
    let t0 = conn.probes.lock().unwrap().remove(&value.probe_id)?;
    if t0 != value.server_send_unix_micros {
        return None;
    }
    Some((
        t0,
        value.phone_receive_uptime_micros,
        value.phone_send_uptime_micros,
    ))
}
