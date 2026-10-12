//! Full process → durable sidecar contract → phone WebSocket → browser receipt.
//! All identities, state, and phone frames are synthetic and loopback-only.
use axum::{
    Router,
    body::{Body, to_bytes},
    extract::{State, WebSocketUpgrade, ws::Message as AMessage},
    http::{Request, StatusCode},
    response::{IntoResponse, Response},
    routing::{any, get},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use futures_util::{SinkExt, StreamExt};
use hmac::{Hmac, Mac};
use serde_json::{Value, json};
use sha2::Sha256;
use std::{
    io::{Read, Seek, SeekFrom},
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::Path,
    process::{Child, Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};
use ticket_remote::protocol::{FRAME_HEADER, canonical_config, now_us};
use tokio::{
    net::TcpListener,
    sync::{broadcast, watch},
    time::{Instant, timeout},
};
use tokio_tungstenite::{
    MaybeTlsStream, WebSocketStream,
    tungstenite::{Message, client::IntoClientRequest},
};
const KEY: &str = "synthetic-stream-contract-signing-key-not-real";
const TOKEN: &str = "synthetic-stream-sidecar-token-not-real";
#[derive(Clone)]
struct Fixture {
    snapshot: Arc<Mutex<Value>>,
    calls: Arc<Mutex<Vec<(String, Value)>>>,
    events: broadcast::Sender<Value>,
    phone_commands: broadcast::Sender<&'static str>,
    candidate_sent: watch::Sender<Option<Vec<u8>>>,
    opened: Arc<AtomicUsize>,
    closed: Arc<AtomicUsize>,
    phone_close_reasons: Arc<Mutex<Vec<&'static str>>>,
    captures: Arc<Mutex<Vec<Value>>>,
    invitation: Arc<Mutex<Value>>,
    reserve_mode: Arc<AtomicUsize>,
    errors: Arc<Mutex<Vec<String>>>,
    start_delay_ms: Arc<AtomicUsize>,
    committed_starts: Arc<AtomicUsize>,
    config_delay_ms: Arc<AtomicUsize>,
    statistics_mode: Arc<AtomicUsize>,
    handoff: Arc<AtomicUsize>,
    deliveries: Arc<Mutex<Vec<Value>>>,
    candidate_request: Arc<Mutex<String>>,
    authority_offline: Arc<AtomicUsize>,
    fail_after_remove: Arc<AtomicUsize>,
    snapshot_delay_ms: Arc<AtomicUsize>,
    snapshot_held: Arc<AtomicUsize>,
}
struct Closed(Arc<AtomicUsize>, Arc<Mutex<Vec<&'static str>>>, &'static str);
impl Drop for Closed {
    fn drop(&mut self) {
        self.0.fetch_add(1, Ordering::SeqCst);
        self.1.lock().unwrap().push(self.2);
    }
}
async fn phone(State(f): State<Fixture>, upgrade: WebSocketUpgrade) -> impl IntoResponse {
    upgrade.on_upgrade(move|mut socket|async move{let mut closed=Closed(f.closed.clone(),f.phone_close_reasons.clone(),"task_cancelled");let epoch=f.opened.fetch_add(1,Ordering::SeqCst)as u64+100;let mut commands=f.phone_commands.subscribe();let mut configured=false;let mut sequence=0u64;
    loop{tokio::select!{command=commands.recv()=>{
        if matches!(command,Ok("disconnect")){closed.2="fixture_disconnect";let _=socket.close().await;break;}
        if matches!(command,Ok("candidate"|"ordinary"|"expired_candidate")) {
            sequence+=1;
            if !matches!(command,Ok("ordinary")) {
                let request=f.candidate_request.lock().unwrap().clone();
                let deadline=(now_us()-1_000_000_000_000_000)/1000+19_000;
                let notice=json!({"type":"control_code_candidate","version":1,"requestId":request,
                    "streamEpoch":epoch.to_string(),"frameSequence":sequence.to_string(),"ackDeadlinePhoneUptimeMillis":deadline.to_string()});
                if socket.send(AMessage::Text(notice.to_string().into())).await.is_err(){closed.2="candidate_notice_write";break;}
            }
            let mut bytes=frame(epoch,sequence);
            if matches!(command,Ok("expired_candidate")) {let stale=(now_us()-1_000_000_000_000_000-4_000_000) as u64;for index in 0..5 {bytes[37+index*8..45+index*8].copy_from_slice(&(stale+index as u64*10_000).to_be_bytes());}}
            let candidate_bytes = matches!(command, Ok("candidate")).then(|| bytes.clone());
            if socket.send(AMessage::Binary(bytes.into())).await.is_err(){closed.2="command_frame_write";break;}
            if let Some(candidate_bytes) = candidate_bytes { f.candidate_sent.send_replace(Some(candidate_bytes)); }
        }
    },message=socket.next()=>{let Some(Ok(message))=message else{closed.2="socket_read_end";break;};match message{AMessage::Text(raw)=>{let value:Value=serde_json::from_str(&raw).unwrap();if value["type"]=="clock_probe"{let uptime=now_us()-1_000_000_000_000_000;let reply=json!({"type":"clock_probe_result","probeId":value["probeId"],"serverSendUnixMicros":value["serverSendUnixMicros"],"phoneReceiveUptimeMicros":uptime,"phoneSendUptimeMicros":uptime+1});if socket.send(AMessage::Text(reply.to_string().into())).await.is_err(){closed.2="clock_reply_write";break;}
if !configured{configured=true;tokio::time::sleep(Duration::from_millis(f.config_delay_ms.load(Ordering::SeqCst) as u64)).await;let mut config=canonical_config(epoch,uptime/1000);if f.handoff.load(Ordering::SeqCst)>0{config["controlCodeCandidateVersion"]=json!(1);}if socket.send(AMessage::Text(config.to_string().into())).await.is_err(){closed.2="config_write";break;}}}
if value["type"]=="control_code_handoff" && value["streamEpoch"]==epoch.to_string() && f.handoff.load(Ordering::SeqCst)>0 {
    if socket.send(AMessage::Text(json!({"type":"control_code_handoff_ready","version":1,"streamEpoch":epoch.to_string()}).to_string().into())).await.is_err(){closed.2="handoff_reply_write";break;}
}
if value["type"]=="capture_demand"{if value["streamEpoch"]!=epoch{continue;}
if value["ttlMillis"]!=2500 {f.errors.lock().unwrap().push("capture lease TTL changed".into());}f.captures.lock().unwrap().push(value);sequence+=1;if socket.send(AMessage::Binary(frame(epoch,sequence).into())).await.is_err(){closed.2="capture_frame_write";break;}}},AMessage::Ping(value)=>{if socket.send(AMessage::Pong(value)).await.is_err(){closed.2="pong_write";break;}},AMessage::Close(_)=>{closed.2="peer_close";break;},_=>{}}}}}
})
}
fn frame(epoch: u64, sequence: u64) -> Vec<u8> {
    let capture = (now_us() - 1_000_000_000_000_000 - 50_000) as u64;
    let mut out = b"TSF3\x01".to_vec();
    for value in [
        epoch,
        sequence,
        1,
        1,
        capture,
        capture + 10_000,
        capture + 20_000,
        capture + 30_000,
        capture + 40_000,
        0,
        0,
    ] {
        out.extend(value.to_be_bytes());
    }
    out.extend([0, 0, 0, 1, 0x65, 0x88]);
    out
}
async fn sidecar(State(f): State<Fixture>, req: Request<Body>) -> Response {
    if req
        .headers()
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        != Some(format!("Bearer {TOKEN}").as_str())
    {
        f.errors
            .lock()
            .unwrap()
            .push("sidecar credential missing".into());
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let path = req.uri().path().to_owned();
    let bytes = to_bytes(req.into_body(), 65537).await.unwrap();
    let value = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).unwrap()
    };
    f.calls.lock().unwrap().push((path.clone(), value.clone()));
    match path.as_str() {
        "/snapshot" => {
            let snapshot=f.snapshot.lock().unwrap().clone();
            if f.fail_after_remove.load(Ordering::SeqCst)>0 && snapshot["members"][0]["active"]==false {
                return StatusCode::SERVICE_UNAVAILABLE.into_response();
            }
            let delay=f.snapshot_delay_ms.load(Ordering::SeqCst);
            if delay>0 { f.snapshot_held.store(1,Ordering::SeqCst);tokio::time::sleep(Duration::from_millis(delay as u64)).await; }
            axum::Json(snapshot).into_response()
        },
        "/internal/v1/reducers/remove-member" => {
            f.snapshot.lock().unwrap()["members"][0]["active"] = json!(false);
            axum::Json(json!({"ok":true})).into_response()
        }
        "/internal/v1/reducers/record-streaming-second" => {
            match f.statistics_mode.load(Ordering::SeqCst) {
                1 => (
                    StatusCode::SERVICE_UNAVAILABLE,
                    axum::Json(json!({"error":"fixture_failed_save"})),
                )
                    .into_response(),
                2 => {
                    tokio::time::sleep(Duration::from_millis(1700)).await;
                    axum::Json(json!({"ok":true})).into_response()
                }
                _ => axum::Json(json!({"ok":true})).into_response(),
            }
        }
        "/internal/v1/invitations/status" => {
            axum::Json(f.invitation.lock().unwrap().clone()).into_response()
        }
        "/internal/v1/invitations/reserve-stream" => {
            let mode = f.reserve_mode.load(Ordering::SeqCst);
            if mode == 2 || (mode == 1 && value["resultOnly"] != true) {
                return (
                    StatusCode::FORBIDDEN,
                    axum::Json(json!({"error":"trial viewing allowance ended"})),
                )
                    .into_response();
            }
            let mut invite = f.invitation.lock().unwrap();
            invite["leaseSequence"] = value["sequence"].clone();
            invite["leaseUntilMs"] = json!(chrono::Utc::now().timestamp_millis() + 5000);
            axum::Json(invite.clone()).into_response()
        }
        "/internal/v1/invitations/release-stream" => {
            axum::Json(f.invitation.lock().unwrap().clone()).into_response()
        }
        "/internal/v1/reducers/append-stream-command" => {
            // The state owner commits before its HTTP acknowledgement can be
            // delayed or lost. A canceled request cannot undo that commit.
            f.committed_starts.fetch_add(1, Ordering::SeqCst);
            tokio::time::sleep(Duration::from_millis(
                f.start_delay_ms.load(Ordering::SeqCst) as u64,
            ))
            .await;
            axum::Json(json!({"ok":true})).into_response()
        }
        "/internal/v1/stream-control/events" => {
            if f.authority_offline.load(Ordering::SeqCst)>0 {return StatusCode::SERVICE_UNAVAILABLE.into_response();}
            let rx = f.events.subscribe();
            let initial = authority_event(&f, json!({}));
            let stream = futures_util::stream::unfold((rx, Some(initial), f.clone()), |(mut rx, initial, f)| async {
                let value = if let Some(value) = initial { Some(value) } else {
                    match timeout(Duration::from_secs(5), rx.recv()).await {
                        Ok(Ok(value)) if value["disconnect"] == true => return None,
                        Ok(Ok(value)) => Some(authority_event(&f, value)),
                        Ok(Err(_)) => return None,
                        Err(_) => None,
                    }
                };
                Some((Ok::<_, std::io::Error>(value.map(|value| format!("{value}\n")).unwrap_or_else(|| "\n".into())), (rx, None, f)))
            });
            Response::builder()
                .header("content-type", "application/x-ndjson")
                .body(Body::from_stream(stream))
                .unwrap()
        }
        "/internal/v1/reducers/begin-cold-restart" => {
            if value["actorEmail"] != "user@example.invalid" {
                f.errors
                    .lock()
                    .unwrap()
                    .push("cold owner identity changed".into());
            }
            let state = json!({"operationId":value["operationId"],"phase":"quiescing","startedAt":chrono::Utc::now(),"updatedAt":chrono::Utc::now(),"error":""});
            f.snapshot.lock().unwrap()["coldRestart"] = state.clone();
            let _ = f.events.send(state);
            axum::Json(json!({"ok":true})).into_response()
        }
        "/internal/v1/reducers/advance-cold-restart" => {
            let state = {
                let mut snapshot = f.snapshot.lock().unwrap();
                snapshot["coldRestart"]["phase"] = value["phase"].clone();
                snapshot["coldRestart"].clone()
            };
            let _ = f.events.send(state);
            axum::Json(json!({"ok":true})).into_response()
        }
        path if path.starts_with("/internal/v1/reducers/") => {
            axum::Json(json!({"ok":true})).into_response()
        }
        _ => StatusCode::NOT_FOUND.into_response(),
    }
}
fn authority_event(f: &Fixture, mut value: Value) -> Value {
    value["activeMemberEmails"] = json!(f.snapshot.lock().unwrap()["members"].as_array().unwrap().iter()
        .filter(|row| row["active"] == true).map(|row| row["email"].clone()).collect::<Vec<_>>());
    value["controlCodeDeliveries"] = json!(f.deliveries.lock().unwrap().clone());
    value
}
struct Process(Child, std::path::PathBuf);
impl Drop for Process {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
struct Running {
    process: Process,
    fixture: Fixture,
    origin: String,
    http: reqwest::Client,
    _temp: tempfile::TempDir,
    side_task: tokio::task::JoinHandle<()>,
    phone_task: tokio::task::JoinHandle<()>,
}
impl Drop for Running {
    fn drop(&mut self) {
        self.side_task.abort();
        self.phone_task.abort();
    }
}
fn cookie() -> String {
    cookie_for("user@example.invalid", "stream-contract")
}
fn cookie_for(email: &str, session: &str) -> String {
    let payload=URL_SAFE_NO_PAD.encode(serde_json::to_vec(&json!({"email":email,"subject":"synthetic","emailVerified":true,"ver":1,"iat":chrono::Utc::now().timestamp()-60,"exp":chrono::Utc::now().timestamp()+3600})).unwrap());
    let mut hmac = Hmac::<Sha256>::new_from_slice(KEY.as_bytes()).unwrap();
    hmac.update(payload.as_bytes());
    format!(
        "ticket_remote_auth=trsess1.{payload}.{}; ticket_remote_session={session}",
        URL_SAFE_NO_PAD.encode(hmac.finalize().into_bytes())
    )
}
fn stderr_text(path: &Path) -> String {
    let mut file = match std::fs::File::open(path) {
        Ok(file) => file,
        Err(_) => return String::new(),
    };
    let len = file.metadata().map(|meta| meta.len()).unwrap_or(0);
    let start = len.saturating_sub(65_536);
    let _ = file.seek(SeekFrom::Start(start));
    let mut buf = Vec::new();
    let _ = file.take(65_536).read_to_end(&mut buf);
    let mut text = String::from_utf8_lossy(&buf).into_owned();
    if start > 0 {
        if let Some(index) = text.find('\n') {
            text.replace_range(..=index, "");
        }
    }
    text
}
fn complete_line(text: &str, expected: &str) -> bool {
    text.lines().any(|line| line.trim_end_matches('\r') == expected)
}
fn bind_conflict(text: &str) -> bool {
    let expected = if cfg!(target_os = "linux") {
        "ticket-remote: Address already in use (os error 98)"
    } else if cfg!(target_os = "macos") {
        "ticket-remote: Address already in use (os error 48)"
    } else {
        return false;
    };
    !expected.is_empty() && complete_line(text, expected)
}
fn listening(text: &str, origin: &str) -> bool {
    let message = format!(
        "ticket-remote listening on {}",
        origin.trim_start_matches("http://")
    );
    text.lines().any(|line| {
        let line = line.trim_end_matches('\r');
        if line == message {
            return true;
        }
        let bytes = line.as_bytes();
        let marked = [4, 7, 10, 13, 16, 19];
        bytes.len() == 20 + message.len()
            && bytes[4] == b'/'
            && bytes[7] == b'/'
            && bytes[10] == b' '
            && bytes[13] == b':'
            && bytes[16] == b':'
            && bytes[19] == b' '
            && (0..20).all(|index| marked.contains(&index) || bytes[index].is_ascii_digit())
            && &line[20..] == message
    })
}
enum StartupError {
    Bind,
    Deadline,
    Other,
}
async fn retire(running: &mut Running) {
    let _ = running.process.0.kill();
    let _ = running.process.0.wait();
    running.side_task.abort();
    running.phone_task.abort();
    let _ = (&mut running.side_task).await;
    let _ = (&mut running.phone_task).await;
}
async fn ready(running: &mut Running, deadline: Instant) -> Result<(), StartupError> {
    loop {
        if Instant::now() >= deadline {
            return Err(StartupError::Deadline);
        }
        if let Some(status) = running.process.0.try_wait().unwrap() {
            let text = stderr_text(&running.process.1);
            if status.code() == Some(1)
                && bind_conflict(&text)
                && !listening(&text, &running.origin)
            {
                return Err(StartupError::Bind);
            }
            return Err(StartupError::Other);
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err(StartupError::Deadline);
        }
        let probe = timeout(remaining.min(Duration::from_millis(250)), async {
            let response = running
                .http
                .get(format!("{}/api/v1/livez", running.origin))
                .send()
                .await
                .ok()?;
            if response.status().as_u16() != 200 {
                return None;
            }
            response.text().await.ok()
        });
        if let Ok(Some(body)) = probe.await {
            if serde_json::from_str::<Value>(&body)
                .ok()
                .as_ref()
                .is_some_and(|value| value["ok"] == true)
                && listening(&stderr_text(&running.process.1), &running.origin)
                && running.process.0.try_wait().unwrap().is_none()
                // watch_cold subscribes after listen; a send needs that receiver.
                && running.fixture.events.receiver_count() > 0
            {
                return Ok(());
            }
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err(StartupError::Deadline);
        }
        tokio::time::sleep(remaining.min(Duration::from_millis(30))).await;
    }
}
async fn start() -> Running {
    let binary = std::env::var("TICKET_REMOTE_TEST_BINARY")
        .expect("actual Go or native executable required");
    let deadline = Instant::now() + Duration::from_secs(15);
    let mut attempt = 0u32;
    loop {
        if Instant::now() >= deadline {
            panic!("ticket startup deadline exhausted on attempt {attempt}");
        }
        attempt += 1;
        let temp = tempfile::tempdir().unwrap();
        let keyfile = temp.path().join("sidecar-token");
        std::fs::write(&keyfile, TOKEN).unwrap();
        std::fs::set_permissions(&keyfile, std::fs::Permissions::from_mode(0o600)).unwrap();
        let (events, _) = broadcast::channel(32);
        let (phone_commands, _) = broadcast::channel(8);
        let fixture = Fixture {
            snapshot: Arc::new(Mutex::new(
                json!({"ticket":{"id":"stream-contract","displayName":"Synthetic stream"},"members":[{"email":"user@example.invalid","role":"owner","active":true}],"viewers":[],"phone":{"id":"fixture","attachName":"Fake Pixel"},"stateBackend":"spacetime","coldRestart":{}}),
            )),
            calls: Arc::default(),
            events,
            phone_commands,
            opened: Arc::default(),
            closed: Arc::default(),
            phone_close_reasons: Arc::default(),
            captures: Arc::default(),
            invitation: Arc::new(Mutex::new(
                json!({"id":"fixture-invite","ticketId":"stream-contract","status":"trial_active","activeSessionId":"guest-session","leaseSequence":8,"streamRemainingMs":60000}),
            )),
            reserve_mode: Arc::default(),
            errors: Arc::default(),
            start_delay_ms: Arc::default(),
            committed_starts: Arc::default(),
            config_delay_ms: Arc::default(),
            statistics_mode: Arc::default(),
            handoff: Arc::default(),
            deliveries: Arc::default(),
            candidate_request: Arc::new(Mutex::new("handoff-request".into())),
            authority_offline: Arc::default(),
            fail_after_remove: Arc::default(),
            snapshot_delay_ms: Arc::default(),
            snapshot_held: Arc::default(),
            candidate_sent: watch::channel(None).0,
        };
        let stderr_path = temp.path().join("child.stderr");
        let stderr_file = std::fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(&stderr_path)
            .unwrap();
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(5))
            .build()
            .unwrap();
        let side = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let side_addr = side.local_addr().unwrap();
        let side_url = format!("http://{side_addr}");
        let phone_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let phone_addr = phone_listener.local_addr().unwrap();
        let phone_url = format!("http://{phone_addr}");
        let reserved = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = reserved.local_addr().unwrap().port();
        drop(reserved);
        let origin = format!("http://127.0.0.1:{port}");
        let mut command = Command::new(&binary);
        command
            .env_clear()
            .env("PATH", std::env::var("PATH").unwrap_or_default());
        for (key, value) in [
            ("BIND_ADDR", "127.0.0.1".into()),
            ("PORT", port.to_string()),
            ("PUBLIC_BASE_URL", origin.clone()),
            ("TICKET_ID", "stream-contract".into()),
            ("BOOTSTRAP_ADMIN_EMAIL", "user@example.invalid".into()),
            ("AUTH_MODE", "spacetime".into()),
            ("SESSION_SIGNING_KEY", KEY.into()),
            ("SPACETIME_AUTH_CLIENT_ID", "synthetic".into()),
            ("SPACETIME_AUTH_ISSUER", format!("{side_url}/oidc")),
            ("STATE_BACKEND", "spacetime".into()),
            ("SPACETIME_DATABASE", "disposable".into()),
            ("SPACETIME_CLIENT_URL", side_url),
            (
                "SPACETIME_SIDECAR_WRITE_TOKEN_FILE",
                keyfile.to_string_lossy().into_owned(),
            ),
            ("PHONE_BASE_URL", phone_url),
            ("PHONE_BACKEND_ID", "fixture".into()),
            ("PHONE_NO_VIEWER_STOP_DELAY", "0s".into()),
            (
                "ACTIVE_PHONE_BACKEND_FILE",
                temp.path()
                    .join("active.json")
                    .to_string_lossy()
                    .into_owned(),
            ),
        ] {
            command.env(format!("TICKET_REMOTE_{key}"), value);
        }
        if Instant::now() >= deadline {
            panic!("ticket startup deadline exhausted on attempt {attempt}");
        }
        let process = Process(
            command
                .stdout(Stdio::null())
                .stderr(Stdio::from(stderr_file))
                .spawn()
                .unwrap(),
            stderr_path,
        );
        let f = fixture.clone();
        let side_task = tokio::spawn(async move {
            axum::serve(side, Router::new().fallback(any(sidecar)).with_state(f))
                .await
                .unwrap();
        });
        let f = fixture.clone();
        let phone_task = tokio::spawn(async move {
            axum::serve(
                phone_listener,
                Router::new()
                    .route("/api/v1/stream", get(phone))
                    .with_state(f),
            )
            .await
            .unwrap();
        });
        let mut running = Running {
            process,
            fixture,
            origin,
            http,
            _temp: temp,
            side_task,
            phone_task,
        };
        match ready(&mut running, deadline).await {
            Ok(()) => return running,
            Err(StartupError::Bind) if attempt < 3 && Instant::now() < deadline => {
                retire(&mut running).await;
                continue;
            }
            Err(StartupError::Bind) if attempt >= 3 => {
                retire(&mut running).await;
                panic!("ticket startup failed after {attempt} confirmed bind conflicts");
            }
            Err(StartupError::Bind) => {
                retire(&mut running).await;
                panic!("ticket startup deadline exhausted on attempt {attempt}");
            }
            Err(StartupError::Deadline) => {
                retire(&mut running).await;
                panic!("ticket startup deadline exhausted on attempt {attempt}");
            }
            Err(StartupError::Other) => {
                retire(&mut running).await;
                panic!("ticket startup failed on attempt {attempt}");
            }
        }
    }
}
type Socket = WebSocketStream<MaybeTlsStream<tokio::net::TcpStream>>;
async fn connect(run: &Running) -> Socket {
    connect_as(run, &cookie(), "").await.unwrap()
}
async fn connect_as(
    run: &Running,
    cookie: &str,
    query: &str,
) -> Result<Socket, tokio_tungstenite::tungstenite::Error> {
    let mut request = format!(
        "{}/api/v1/stream?visibility=visible{query}",
        run.origin.replacen("http", "ws", 1)
    )
    .into_client_request()
    .unwrap();
    request
        .headers_mut()
        .insert("origin", run.origin.parse().unwrap());
    request
        .headers_mut()
        .insert("cookie", cookie.parse().unwrap());
    request
        .headers_mut()
        .insert("sec-websocket-protocol", "ticket.video.v1".parse().unwrap());
    let (socket, response) = tokio_tungstenite::connect_async(request).await?;
    assert_eq!(
        response.headers()["sec-websocket-protocol"],
        "ticket.video.v1"
    );
    Ok(socket)
}
async fn picture(socket: &mut Socket) -> (Value, ticket_remote::protocol::Frame) {
    let mut config = Value::Null;
    timeout(Duration::from_secs(8), async {
        loop {
            match socket.next().await.unwrap().unwrap() {
                Message::Text(raw) => {
                    let value: Value = serde_json::from_str(&raw).unwrap();
                    if value["type"] == "config" {
                        config = value;
                    }
                }
                Message::Binary(raw) => {
                    let frame = ticket_remote::protocol::Frame::parse(&raw).unwrap();
                    assert!(frame.stages[0] > 1_000_000_000_000_000);
                    assert!(frame.visual_age(now_us()).is_some());
                    return (config, frame);
                }
                Message::Ping(value) => socket.send(Message::Pong(value)).await.unwrap(),
                other => panic!("unexpected socket message {other:?}"),
            }
        }
    })
    .await
    .expect("actual browser picture")
}
async fn acknowledge(socket: &mut Socket, config: &Value, frame: &ticket_remote::protocol::Frame) {
    feedback(socket, config, frame, "visible").await;
}
async fn feedback(
    socket: &mut Socket,
    config: &Value,
    frame: &ticket_remote::protocol::Frame,
    visibility: &str,
) {
    socket.send(Message::Text(json!({"type":"stream_feedback","version":2,"epoch":frame.epoch,"configGeneration":config["feedbackConfigGeneration"],"receivedSequence":frame.sequence,"decodedSequence":frame.sequence,"renderedSequence":frame.sequence,"presentedSequence":frame.sequence,"renderedKeyframeSequence":frame.sequence,"decoderQueueSize":0,"renderedVisualAgeMillis":50,"ageKnown":true,"visibility":visibility}).to_string().into())).await.unwrap();
}
async fn wait_for(mut condition: impl FnMut() -> bool, seconds: u64) {
    timeout(Duration::from_secs(seconds), async {
        while !condition() {
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    })
    .await
    .unwrap();
}
fn guest_cookie(session: &str) -> String {
    let payload=URL_SAFE_NO_PAD.encode(serde_json::to_vec(&json!({"invitationId":"fixture-invite","sessionId":session,"iat":chrono::Utc::now().timestamp()-60,"exp":chrono::Utc::now().timestamp()+3600})).unwrap());
    let signed = format!("trguest1.{payload}");
    let mut hmac = Hmac::<Sha256>::new_from_slice(KEY.as_bytes()).unwrap();
    hmac.update(signed.as_bytes());
    format!(
        "ticket_remote_trial={signed}.{}",
        URL_SAFE_NO_PAD.encode(hmac.finalize().into_bytes())
    )
}
fn trial_calls(run: &Running, suffix: &str) -> Vec<Value> {
    run.fixture
        .calls
        .lock()
        .unwrap()
        .iter()
        .filter(|(path, _)| path.ends_with(suffix))
        .map(|(_, value)| value.clone())
        .collect()
}
async fn closed_without_picture(socket: &mut Socket) {
    timeout(Duration::from_secs(5), async {
        while let Some(Ok(message)) = socket.next().await {
            match message {
                Message::Close(_) => break,
                Message::Binary(_) => panic!("a rejected trial received a picture"),
                Message::Ping(value) => {
                    let _ = socket.send(Message::Pong(value)).await;
                }
                _ => {}
            }
        }
    })
    .await
    .expect("trial socket closed");
}
#[tokio::test]
async fn trial_ownership_hidden_pause_result_only_and_no_free_picture() {
    let run = start().await;
    let cookie = guest_cookie("guest-session");
    let page = format!("&trial_page={}", "a".repeat(32));
    let mut socket = connect_as(&run, &cookie, &page).await.unwrap();
    let (config, first) = picture(&mut socket).await;
    assert_eq!(trial_calls(&run, "reserve-stream")[0]["sequence"], 9);
    let error = connect_as(&run, &cookie, &format!("&trial_page={}", "b".repeat(32)))
        .await
        .unwrap_err();
    assert!(
        matches!(error,tokio_tungstenite::tungstenite::Error::Http(response) if response.status()==409)
    );
    feedback(&mut socket, &config, &first, "hidden").await;
    wait_for(|| trial_calls(&run, "release-stream").len() == 1, 3).await;
    let releases = trial_calls(&run, "release-stream");
    assert_eq!(releases[0], trial_calls(&run, "reserve-stream")[0]);
    let captures = run.fixture.captures.lock().unwrap().len();
    tokio::time::sleep(Duration::from_millis(250)).await;
    assert_eq!(
        run.fixture.captures.lock().unwrap().len(),
        captures,
        "hidden trial must not request pictures"
    );
    acknowledge(&mut socket, &config, &first).await;
    let (_, second) = picture(&mut socket).await;
    assert!(second.sequence > first.sequence);
    assert_eq!(trial_calls(&run, "reserve-stream")[1]["sequence"], 10);
    // Reconnecting the same page replaces exactly its socket and refunds the
    // unused old slice before a new slice is reserved.
    let mut replacement = connect_as(&run, &cookie, &page).await.unwrap();
    let _ = picture(&mut replacement).await;
    wait_for(|| trial_calls(&run, "release-stream").len() == 2, 3).await;
    assert_eq!(trial_calls(&run, "release-stream")[1]["sequence"], 10);
    assert_eq!(trial_calls(&run, "reserve-stream")[2]["sequence"], 11);
    replacement.close(None).await.unwrap();
    wait_for(|| trial_calls(&run, "release-stream").len() == 3, 3).await;
    assert_eq!(trial_calls(&run, "release-stream")[2]["sequence"], 11);
    run.fixture.reserve_mode.store(1, Ordering::SeqCst);
    let mut result = connect_as(&run, &cookie, &page).await.unwrap();
    let _ = picture(&mut result).await;
    let reserve = trial_calls(&run, "reserve-stream");
    let tail = &reserve[reserve.len() - 2..];
    assert_eq!(tail[0]["sequence"], tail[1]["sequence"]);
    assert_eq!(tail[0]["resultOnly"], false);
    assert_eq!(tail[1]["resultOnly"], true);
    result.close(None).await.unwrap();
    wait_for(|| trial_calls(&run, "release-stream").len() == 4, 3).await;
    assert_eq!(trial_calls(&run, "release-stream")[3], tail[1]);
    run.fixture.reserve_mode.store(2, Ordering::SeqCst);
    let mut denied = connect_as(&run, &cookie, &page).await.unwrap();
    closed_without_picture(&mut denied).await;
    assert_eq!(
        trial_calls(&run, "release-stream").len(),
        4,
        "denied reservation has nothing to refund"
    );
    assert!(run.fixture.errors.lock().unwrap().is_empty());
}
#[tokio::test]
async fn last_viewer_closes_phone_and_durable_idle_timer_completes() {
    let run = start().await;
    let mut socket = connect(&run).await;
    let (config, frame) = picture(&mut socket).await;
    acknowledge(&mut socket, &config, &frame).await;
    let _ = picture(&mut socket).await;
    socket.close(None).await.unwrap();
    wait_for(
        || run.fixture.closed.load(Ordering::SeqCst) == run.fixture.opened.load(Ordering::SeqCst),
        3,
    )
    .await;
    let captures = run.fixture.captures.lock().unwrap().len();
    let idle = Instant::now();
    wait_for(
        || {
            trial_calls(&run, "set-stream-desired-state")
                .iter()
                .any(|v| v["desiredActive"] == false)
        },
        65,
    )
    .await;
    assert!(
        idle.elapsed() >= Duration::from_secs(58),
        "durable idle grace was shortened"
    );
    assert_eq!(
        captures,
        run.fixture.captures.lock().unwrap().len(),
        "idle phone received another capture request"
    );
    assert_eq!(
        run.fixture.opened.load(Ordering::SeqCst),
        1,
        "idle timer must not reconnect phone"
    );
    assert!(run.fixture.errors.lock().unwrap().is_empty());
}
#[tokio::test]
async fn incomplete_headers_expire_and_shutdown_bounds_open_body() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let mut run = start().await;
    let address = run.origin.strip_prefix("http://").unwrap();
    let mut slow = tokio::net::TcpStream::connect(address).await.unwrap();
    slow.write_all(b"GET /api/v1/livez HTTP/1.1\r\nHost:")
        .await
        .unwrap();
    let started = Instant::now();
    let mut response = Vec::new();
    let _ = timeout(Duration::from_secs(12), slow.read_to_end(&mut response))
        .await
        .expect("header timeout must close real connection");
    assert!(started.elapsed() >= Duration::from_secs(9));
    assert!(!String::from_utf8_lossy(&response).starts_with("HTTP/1.1 200"));
    let mut body = tokio::net::TcpStream::connect(address).await.unwrap();
    body.write_all(format!("POST /api/v1/admin/members HTTP/1.1\r\nHost: {address}\r\nCookie: {}\r\nOrigin: {}\r\nContent-Type: application/json\r\nContent-Length: 100\r\n\r\n{{",cookie(),run.origin).as_bytes()).await.unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;
    let started = Instant::now();
    assert!(
        Command::new("kill")
            .args(["-TERM", &run.process.0.id().to_string()])
            .status()
            .unwrap()
            .success()
    );
    wait_for(|| run.process.0.try_wait().unwrap().is_some(), 7).await;
    assert!(started.elapsed() < Duration::from_secs(6));
}
#[tokio::test]
async fn shutdown_drains_admitted_start_without_new_command_or_phone_owner() {
    let mut run = start().await;
    run.fixture.start_delay_ms.store(1000, Ordering::SeqCst);
    run.fixture.config_delay_ms.store(100, Ordering::SeqCst);
    let mut socket = connect(&run).await;
    wait_for(|| trial_calls(&run, "append-stream-command").len() == 1, 3).await;
    let initial = trial_calls(&run, "append-stream-command")[0].clone();
    let started = Instant::now();
    assert!(
        Command::new("kill")
            .args(["-TERM", &run.process.0.id().to_string()])
            .status()
            .unwrap()
            .success()
    );
    wait_for(|| run.process.0.try_wait().unwrap().is_some(), 7).await;
    assert!(started.elapsed() < Duration::from_secs(6));
    wait_for(
        || run.fixture.committed_starts.load(Ordering::SeqCst) == 1,
        3,
    )
    .await;
    wait_for(
        || run.fixture.opened.load(Ordering::SeqCst) == run.fixture.closed.load(Ordering::SeqCst),
        3,
    )
    .await;
    assert_eq!(
        trial_calls(&run, "append-stream-command"),
        vec![initial],
        "shutdown must not replay an accepted start or create a replacement ID"
    );
    let captures = run.fixture.captures.lock().unwrap().len();
    tokio::time::sleep(Duration::from_millis(250)).await;
    assert_eq!(run.fixture.captures.lock().unwrap().len(), captures);
    let _ = socket.close(None).await;
    assert!(run.fixture.errors.lock().unwrap().is_empty());
}
#[tokio::test]
async fn stream_receipts_reconnect_cold_restart_and_shutdown() {
    let mut run = start().await;
    let mut socket = connect(&run).await;
    let (config, first) = picture(&mut socket).await;
    assert_eq!(config["feedbackVersion"], 2);
    assert!(config["feedbackConfigGeneration"].as_u64().unwrap() > 0);
    assert_eq!(first.sequence, 1);
    let count = run.fixture.captures.lock().unwrap().len();
    tokio::time::sleep(Duration::from_millis(250)).await;
    assert_eq!(
        run.fixture.captures.lock().unwrap().len(),
        count,
        "no new capture credit while browser receipt missing"
    );
    acknowledge(&mut socket, &config, &first).await;
    let (_, second) = picture(&mut socket).await;
    assert_eq!(second.sequence, 2);
    // Losing the receipt closes only this browser; it never repeats an action.
    timeout(Duration::from_secs(5), async {
        while let Some(Ok(message)) = socket.next().await {
            match message {
                Message::Close(_) => break,
                Message::Ping(value) => {
                    let _ = socket.send(Message::Pong(value)).await;
                }
                Message::Binary(_) => panic!("picture sent without receipt"),
                _ => {}
            }
        }
    })
    .await
    .unwrap();
    wait_for(|| run.fixture.closed.load(Ordering::SeqCst) >= 1, 3).await;
    let mut socket = connect(&run).await;
    let (config, frame) = picture(&mut socket).await;
    assert!(frame.epoch > first.epoch);
    acknowledge(&mut socket, &config, &frame).await;
    let opened = run.fixture.opened.load(Ordering::SeqCst);
    let _ = run.fixture.phone_commands.send("disconnect");
    let (config, frame) = picture(&mut socket).await;
    let frame = if config.is_null() {
        picture(&mut socket).await
    } else {
        (config, frame)
    };
    assert!(frame.0["feedbackConfigGeneration"].as_u64().unwrap() >= 2);
    assert!(run.fixture.opened.load(Ordering::SeqCst) > opened);
    acknowledge(&mut socket, &frame.0, &frame.1).await;
    let result = run
        .http
        .post(format!("{}/api/v1/admin/stream/cold-restart", run.origin))
        .header("cookie", cookie())
        .header("origin", &run.origin)
        .json(&json!({"operationId":"fixture-cold-1"}))
        .send()
        .await
        .unwrap();
    assert_eq!(result.status(), 202);
    wait_for(
        || run.fixture.snapshot.lock().unwrap()["coldRestart"]["phase"] == "stopping",
        4,
    )
    .await;
    wait_for(
        || run.fixture.opened.load(Ordering::SeqCst) == run.fixture.closed.load(Ordering::SeqCst),
        4,
    )
    .await;
    let state = {
        let mut state = run.fixture.snapshot.lock().unwrap();
        state["coldRestart"]["phase"] = json!("confirmed");
        state["coldRestart"].clone()
    };
    run.fixture.events.send(state).unwrap();
    wait_for(
        || run.fixture.snapshot.lock().unwrap()["coldRestart"]["phase"] == "reloading",
        4,
    )
    .await;
    let health: Value = run
        .http
        .get(format!("{}/api/v1/health", run.origin))
        .header("cookie", cookie())
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(health["phone"]["connected"], false);
    assert_eq!(health["phone"]["viewers"], 0);
    assert_eq!(health["directStream"]["streamEpoch"], 0);
    assert!(
        run.fixture
            .calls
            .lock()
            .unwrap()
            .iter()
            .any(|(p, v)| p.ends_with("append-stream-command") && v["commandType"] == "start")
    );
    let start = Instant::now();
    Command::new("kill")
        .args(["-TERM", &run.process.0.id().to_string()])
        .status()
        .unwrap();
    wait_for(|| run.process.0.try_wait().unwrap().is_some(), 7).await;
    assert!(start.elapsed() < Duration::from_secs(6));
    assert_eq!(
        run.fixture.opened.load(Ordering::SeqCst),
        run.fixture.closed.load(Ordering::SeqCst)
    );
    assert!(run.fixture.errors.lock().unwrap().is_empty());
}

#[tokio::test]
async fn streaming_seconds_follow_written_pictures_deduplicate_accounts_and_skip_failed_saves() {
    let run = start().await;
    let reports = || {
        run.fixture
            .calls
            .lock()
            .unwrap()
            .iter()
            .filter(|(path, _)| path.ends_with("/record-streaming-second"))
            .map(|(_, value)| value.clone())
            .collect::<Vec<_>>()
    };
    tokio::time::sleep(Duration::from_millis(1200)).await;
    assert!(
        reports()
            .iter()
            .all(|value| value["emails"].as_array().unwrap().is_empty())
    );
    let mut a = connect(&run).await;
    let mut b = connect(&run).await;
    let (ca, fa) = picture(&mut a).await;
    let (cb, fb) = picture(&mut b).await;
    let pump = |mut socket: Socket, mut config: Value, first: ticket_remote::protocol::Frame| {
        tokio::spawn(async move {
            acknowledge(&mut socket, &config, &first).await;
            loop {
                let (next, frame) = picture(&mut socket).await;
                if !next.is_null() {
                    config = next;
                }
                acknowledge(&mut socket, &config, &frame).await;
                tokio::time::sleep(Duration::from_millis(150)).await;
            }
        })
    };
    let pa = pump(a, ca, fa);
    let pb = pump(b, cb, fb);
    wait_for(
        || {
            reports()
                .iter()
                .filter(|value| value["emails"] == json!(["user@example.invalid"]))
                .count()
                >= 3
        },
        6,
    )
    .await;
    run.fixture.statistics_mode.store(1, Ordering::SeqCst);
    tokio::time::sleep(Duration::from_millis(2200)).await;
    run.fixture.statistics_mode.store(2, Ordering::SeqCst);
    let before = reports().len();
    tokio::time::sleep(Duration::from_millis(4500)).await;
    assert!(
        reports().len() - before <= 3,
        "busy saves skip intervening timer ticks"
    );
    run.fixture.statistics_mode.store(0, Ordering::SeqCst);
    let before = reports().len();
    tokio::time::sleep(Duration::from_millis(2200)).await;
    assert!(
        reports().len() > before,
        "counting resumes without waiting for a backlog"
    );
    let values = reports();
    let seconds: std::collections::BTreeSet<_> = values
        .iter()
        .map(|value| value["second"].as_i64().unwrap())
        .collect();
    assert_eq!(seconds.len(), values.len(), "failed writes are not retried");
    assert!(
        values
            .iter()
            .all(|value| value["emails"].as_array().unwrap().len() <= 1),
        "two streams count once per account"
    );
    pa.abort();
    pb.abort();
    let _ = pa.await;
    let _ = pb.await;
    tokio::time::sleep(Duration::from_millis(4200)).await;
    let before = reports().len();
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert_eq!(
        reports().len(),
        before,
        "expired/disconnected pictures never keep counting"
    );
    let mut trial = connect_as(
        &run,
        &guest_cookie("guest-session"),
        &format!("&trial_page={}", "c".repeat(32)),
    )
    .await
    .unwrap();
    let (config, frame) = picture(&mut trial).await;
    acknowledge(&mut trial, &config, &frame).await;
    wait_for(
        || {
            reports().iter().any(|value| {
                value["emails"].as_array().unwrap().iter().filter(|email| *email == "guest:fixture-invite").count() == 1
            })
        },
        6,
    )
    .await;
}

#[tokio::test]
async fn removed_access_closes_a_qualifying_stream() {
    let run = start().await;
    let mut socket = connect(&run).await;
    let (config, frame) = picture(&mut socket).await;
    acknowledge(&mut socket, &config, &frame).await;
    let result = run
        .http
        .delete(format!(
            "{}/api/v1/admin/members?email=user@example.invalid",
            run.origin
        ))
        .header("cookie", cookie())
        .header("origin", &run.origin)
        .send()
        .await
        .unwrap();
    assert_eq!(result.status(), StatusCode::OK);
    timeout(Duration::from_secs(3), async {
        loop {
            match socket.next().await {
                Some(Ok(Message::Close(_))) | None | Some(Err(_)) => break,
                _ => {}
            }
        }
    })
    .await
    .expect("access removal must close the already-qualified media connection");
    tokio::time::sleep(Duration::from_millis(2200)).await;
    let count = || {
        run.fixture
            .calls
            .lock()
            .unwrap()
            .iter()
            .filter(|(path, _)| path.ends_with("record-streaming-second"))
            .count()
    };
    let before = count();
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert_eq!(
        count(),
        before,
        "removed access cannot keep producing streaming samples"
    );
}

#[tokio::test]
async fn durable_membership_event_revokes_without_an_http_snapshot() {
    let run = start().await;
    let mut socket = connect(&run).await;
    let (config, frame) = picture(&mut socket).await;
    acknowledge(&mut socket, &config, &frame).await;
    run.fixture.snapshot.lock().unwrap()["members"][0]["active"] = json!(false);
    run.fixture.events.send(json!({})).unwrap();
    timeout(Duration::from_secs(2), async {
        loop {
            match socket.next().await {
                Some(Ok(Message::Close(Some(frame)))) => {
                    assert_eq!(u16::from(frame.code), 1008);
                    assert_eq!(frame.reason, "access_removed");
                    break;
                },
                None | Some(Err(_)) => panic!("explicit access removal must identify the close reason"),
                Some(Ok(Message::Ping(value))) => socket.send(Message::Pong(value)).await.unwrap(),
                Some(Ok(Message::Binary(_))) => {}, // Already-written bytes cannot be recalled.
                _ => {}
            }
        }
    }).await.expect("membership event must close the stream independently of HTTP");
}

async fn closed(socket: &mut Socket) {
    timeout(Duration::from_secs(2), async {
        loop {
            match socket.next().await {
                Some(Ok(Message::Close(_))) | None | Some(Err(_)) => break,
                Some(Ok(Message::Ping(value))) => { let _=socket.send(Message::Pong(value)).await; },
                _ => {}
            }
        }
    }).await.expect("revocation must close the actual transport");
}

#[tokio::test]
async fn membership_fences_failed_snapshot_admission_race_and_event_disconnect() {
    {
        let run=start().await;
        let mut socket=connect(&run).await;
        let (config,frame)=picture(&mut socket).await;
        acknowledge(&mut socket,&config,&frame).await;
        run.fixture.fail_after_remove.store(1,Ordering::SeqCst);
        let removing=run.http.delete(format!("{}/api/v1/admin/members?email=user@example.invalid",run.origin))
            .header("cookie",cookie()).header("origin",&run.origin).send();
        let (_,response)=tokio::join!(closed(&mut socket),removing);
        assert!(!response.unwrap().status().is_success(),"snapshot failure must remain visible");
    }
    {
        let run=start().await;
        run.fixture.snapshot_delay_ms.store(300,Ordering::SeqCst);
        let auth_cookie=cookie();
        let connecting=connect_as(&run,&auth_cookie,"");
        let revoke=async {
            wait_for(||run.fixture.snapshot_held.load(Ordering::SeqCst)>0,2).await;
            run.fixture.snapshot.lock().unwrap()["members"][0]["active"]=json!(false);
            run.fixture.events.send(json!({})).unwrap();
        };
        let (connection,_)=tokio::join!(connecting,revoke);
        assert!(connection.is_err(),"old snapshot must not admit a socket after revocation");
    }
    {
        let run=start().await;
        run.fixture.snapshot_delay_ms.store(300,Ordering::SeqCst);
        let auth_cookie=cookie();
        let connecting=connect_as(&run,&auth_cookie,"");
        let unrelated_update=async {
            wait_for(||run.fixture.snapshot_held.load(Ordering::SeqCst)>0,2).await;
            run.fixture.events.send(json!({})).unwrap();
        };
        let (connection,_)=tokio::join!(connecting,unrelated_update);
        assert!(connection.is_ok(),"unchanged membership must not invalidate admission when other private state updates");
    }
    {
        let run=start().await;
        let mut socket=connect(&run).await;
        let _=picture(&mut socket).await;
        run.fixture.authority_offline.store(1,Ordering::SeqCst);
        run.fixture.events.send(json!({"disconnect":true})).unwrap();
        closed(&mut socket).await;
        assert!(connect_as(&run,&cookie(),"").await.is_err());
        run.fixture.authority_offline.store(0,Ordering::SeqCst);
        let mut restored=timeout(Duration::from_secs(4),async {
            loop {
                if let Ok(socket)=connect_as(&run,&cookie(),"").await {break socket;}
                tokio::time::sleep(Duration::from_millis(25)).await;
            }
        }).await.unwrap();
        let _=picture(&mut restored).await;
    }
}

async fn coordinated_picture(socket: &mut Socket) -> (Value,ticket_remote::protocol::Frame) {
    let mut config=Value::Null;
    timeout(Duration::from_secs(5),async {
        loop {
            match socket.next().await.unwrap().unwrap() {
                Message::Text(raw)=>{let value:Value=serde_json::from_str(&raw).unwrap();if value["type"]=="config"{config=value;}},
                Message::Binary(raw)=>{let frame=ticket_remote::protocol::Frame::parse(&raw).unwrap();if config["controlCodeHandoffVersion"]==1{return(config,frame);}acknowledge(socket,&config,&frame).await;},
                Message::Ping(value)=>socket.send(Message::Pong(value)).await.unwrap(),
                value=>panic!("unexpected coordinated startup {value:?}"),
            }
        }
    }).await.expect("negotiated handoff configuration")
}
async fn arm(socket:&mut Socket,config:&Value,request:&str) {
    socket.send(Message::Text(json!({"type":"control_code_arm","version":1,"requestId":request,
        "configGeneration":config["feedbackConfigGeneration"]}).to_string().into())).await.unwrap();
    timeout(Duration::from_secs(2),async {
        loop {
            match socket.next().await.unwrap().unwrap() {
                Message::Text(raw)=>{let value:Value=serde_json::from_str(&raw).unwrap();if value["type"]=="control_code_armed"{assert_eq!(value["requestId"],request);assert_eq!(value["configGeneration"],config["feedbackConfigGeneration"]);break;}},
                Message::Ping(value)=>socket.send(Message::Pong(value)).await.unwrap(),
                value=>panic!("unexpected arm response {value:?}"),
            }
        }
    }).await.expect("arm acknowledgement before submitting an action");
}

#[tokio::test]
async fn coordinated_handoff_targets_exact_session_and_pins_the_ordered_picture() {
    let run=start().await;
    run.fixture.handoff.store(1,Ordering::SeqCst);
    run.fixture.snapshot.lock().unwrap()["members"].as_array_mut().unwrap()
        .push(json!({"email":"user@example.invalid","role":"member","active":true}));
    run.fixture.deliveries.lock().unwrap().push(json!({"requestId":"handoff-request","ticketId":"stream-contract",
        "actorId":"user@example.invalid","sessionId":"stream-contract","status":"running","expiresAt":"2099-01-01T00:00:00Z"}));
    run.fixture.events.send(json!({})).unwrap();
    let mut requester=timeout(Duration::from_secs(3),async {loop {
        if let Ok(socket)=connect_as(&run,&cookie(),"").await {break socket;}
        tokio::time::sleep(Duration::from_millis(25)).await;
    }}).await.unwrap();
    let (request_config,first)=coordinated_picture(&mut requester).await;
    let mut other=connect_as(&run,&cookie_for("user@example.invalid","other-session"),"").await.unwrap();
    let (other_config,other_first)=coordinated_picture(&mut other).await;
    let mut other_actor=connect_as(&run,&cookie_for("user@example.invalid","stream-contract"),"").await.unwrap();
    let (actor_config,actor_first)=coordinated_picture(&mut other_actor).await;
    arm(&mut requester,&request_config,"handoff-request").await;
    arm(&mut other,&other_config,"handoff-request").await; // Interest cannot claim ownership.
    arm(&mut other_actor,&actor_config,"handoff-request").await;
    let mut candidate_sent = run.fixture.candidate_sent.subscribe();
    run.fixture.phone_commands.send("candidate").unwrap();
    acknowledge(&mut other,&other_config,&other_first).await;
    let observed=timeout(Duration::from_secs(2),async {
        loop {match other.next().await.unwrap().unwrap(){
            Message::Text(raw)=>{let value:Value=serde_json::from_str(&raw).unwrap();assert_ne!(value["type"],"control_code_candidate","another session received private candidate metadata");},
            Message::Binary(raw)=>break ticket_remote::protocol::Frame::parse(&raw).unwrap(),
            Message::Ping(value)=>other.send(Message::Pong(value)).await.unwrap(),
            value=>panic!("unexpected observer {value:?}"),
        }}
    }).await.unwrap();
    acknowledge(&mut other_actor,&actor_config,&actor_first).await;
    timeout(Duration::from_secs(2),async {loop {
        match other_actor.next().await.unwrap().unwrap() {
            Message::Text(raw)=>{let value:Value=serde_json::from_str(&raw).unwrap();assert_ne!(value["type"],"control_code_candidate","matching session ID cannot claim another actor's result");},
            Message::Binary(_)=>break,
            Message::Ping(value)=>other_actor.send(Message::Pong(value)).await.unwrap(),
            value=>panic!("unexpected other actor {value:?}"),
        }
    }}).await.unwrap();
    run.fixture.phone_commands.send("ordinary").unwrap_or_else(|_| {
        let captures=run.fixture.captures.lock().unwrap().len();
        let reasons=run.fixture.phone_close_reasons.lock().unwrap().clone();
        panic!("ordinary frame receiver gone: opened={} closed={} receivers={} captures={} reasons={:?}",
            run.fixture.opened.load(Ordering::SeqCst), run.fixture.closed.load(Ordering::SeqCst),
            run.fixture.phone_commands.receiver_count(), captures, reasons);
    });
    acknowledge(&mut other,&other_config,&observed).await;
    let _=timeout(Duration::from_secs(2),async {loop{if let Message::Binary(_)=other.next().await.unwrap().unwrap(){break;}}}).await.unwrap();
    acknowledge(&mut requester,&request_config,&first).await;
    let notice=timeout(Duration::from_secs(2),async {loop{
        match requester.next().await.unwrap().unwrap(){
            Message::Text(raw)=>{let value:Value=serde_json::from_str(&raw).unwrap();if value["type"]=="control_code_candidate"{break value;}},
            Message::Ping(value)=>requester.send(Message::Pong(value)).await.unwrap(),
            value=>panic!("candidate was overwritten or delivered without announcement: {value:?}"),
        }
    }}).await.unwrap();
    let Message::Binary(bytes)=requester.next().await.unwrap().unwrap() else {panic!("candidate announcement and binary must be adjacent")};
    let candidate=ticket_remote::protocol::Frame::parse(&bytes).unwrap();
    assert_eq!(notice["frameSequence"],candidate.sequence.to_string());
    assert_eq!(notice["streamEpoch"],candidate.epoch.to_string());
    assert_eq!(notice["requestId"],"handoff-request");
    let emitted = timeout(Duration::from_secs(2), async {
        loop {
            let current = candidate_sent.borrow_and_update().clone();
            if let Some(bytes) = current {
                return bytes;
            }
            candidate_sent.changed().await.expect("candidate sender closed");
        }
    }).await.expect("phone successfully emitted candidate");
    assert!(
        bytes.len() >= FRAME_HEADER && emitted.len() >= FRAME_HEADER
            && bytes[..37] == emitted[..37]
            && bytes[FRAME_HEADER..] == emitted[FRAME_HEADER..],
        "requester did not receive phone successfully emitted candidate"
    );
    assert!(candidate.visual_age(now_us()).is_some());
    assert!(notice["ackDeadlineUnixMillis"].as_i64().unwrap()>chrono::Utc::now().timestamp_millis());
    assert!(notice.get("actorId").is_none() && notice.get("ackDeadlinePhoneUptimeMillis").is_none());
    assert!(run.fixture.errors.lock().unwrap().is_empty());
}
