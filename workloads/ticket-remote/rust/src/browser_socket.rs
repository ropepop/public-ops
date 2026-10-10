use crate::{
    app::{App, MemberOptions, RequestContext, api_error, random_id},
    client::Client,
    invitations,
    protocol::now_us,
    stream::{Runtime, bounded_run},
    trial::TrialMeter,
    video::{Item, VideoQueue},
};
use axum::{
    extract::{
        WebSocketUpgrade,
        ws::{CloseFrame, Message, WebSocket, rejection::WebSocketUpgradeRejection},
    },
    response::{IntoResponse, Response},
};
use futures_util::{SinkExt, StreamExt, stream::SplitSink};
use serde_json::{Value, json};
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
use tokio::{
    sync::{Mutex as AsyncMutex, Notify, watch},
    time::{Instant, timeout, timeout_at},
};

type Writer = Arc<AsyncMutex<SplitSink<WebSocket, Message>>>;
pub async fn upgrade(
    app: Arc<App>,
    req: &mut RequestContext,
    upgrade: Result<WebSocketUpgrade, WebSocketUpgradeRejection>,
) -> Response {
    if !origin_allowed(&app, req.header("origin")) {
        return api_error(403, "bad_origin", "WebSocket origin is not allowed.");
    }
    let authority_generation = app.authority.lock().unwrap().generation;
    let member = app
        .member(
            req,
            MemberOptions {
                require_fresh: true,
                ..Default::default()
            },
        )
        .await;
    let email;
    let mut session;
    let mut trial = None;
    let mut admission = None;
    if let Ok(member) = member {
        email = member.identity.email;
        session = member.session_id;
        if session.is_empty() {
            session = app.session_id(req);
        }
        let authority = app.authority.lock().unwrap();
        if !authority.available {
            return api_error(503, "membership_unavailable", "");
        }
        if authority.generation != authority_generation || !authority.members.contains(&email) {
            return api_error(403, "membership_changed", "");
        }
    } else {
        let Ok((guest, invite)) = invitations::guest_from_request(&app, req).await else {
            return api_error(401, "trial_or_member_required", "");
        };
        if invite["activeSessionId"] != guest.session_id
            || (invite["status"] != "trial_active"
                && invite["resultDeliveryUntilMs"].as_i64().unwrap_or(0)
                    <= chrono::Utc::now().timestamp_millis())
        {
            return api_error(401, "trial_or_member_required", "");
        }
        admission = Some(app.trial_admission.clone().lock_owned().await);
        let Ok(invite) = invitations::trial_status(&app, &guest).await else {
            return api_error(403, "trial_unavailable", "");
        };
        if invite["activeSessionId"] != guest.session_id || invitations::ended(&invite) {
            return api_error(403, "trial_unavailable", "");
        }
        let page = req.q("trial_page");
        if page.len() != 32 {
            return api_error(400, "trial_page_required", "");
        }
        if app.clients.lock().unwrap().values().any(|client| {
            client
                .trial
                .as_ref()
                .is_some_and(|t| t.invitation_id == guest.invitation_id)
                && client.trial_page != page
        }) {
            return crate::app::response(409, json!({"ok":false,"needsTakeover":true}));
        }
        invitations::close_trial_clients(&app, &guest.invitation_id).await;
        let Ok(invite) = invitations::trial_status(&app, &guest).await else {
            return api_error(403, "trial_unavailable", "");
        };
        trial = Some(TrialMeter::new(
            app.store.clone(),
            app.cfg.ticket_id.clone(),
            &guest,
            &invite,
        ));
        email = guest.actor_id();
        session = guest.session_id;
    }
    let upgrade = match upgrade {
        Ok(value) => value,
        Err(error) => return error.into_response(),
    };
    let Some(runtime) = app.stream.get().cloned() else {
        return api_error(503, "stream_unavailable", "");
    };
    let opening = {
        let hub = app.hub.lock().unwrap();
        if hub.reusable(&app.relay.snapshot()) {
            "warm"
        } else if hub.epoch != 0 {
            "recovery"
        } else {
            "cold"
        }
    };
    let run = startup_run(req);
    let trace = runtime.join_opening(&session, &run);
    let visibility = match req.q("visibility") {
        "visible" => "visible",
        "hidden" => "hidden",
        _ => "",
    };
    let mut queue = VideoQueue::default();
    queue.visibility = visibility.into();
    let (tx, _) = watch::channel(false);
    let client = Arc::new(Client {
        id: random_id(),
        email,
        session_id: session,
        trial_page: req.q("trial_page").into(),
        trial,
        video: Mutex::new(queue),
        wake: Notify::new(),
        cancel: tx,
        presented: AtomicBool::new(false),
        startup_trace: trace,
        log_rate: Mutex::new(Default::default()),
        opening_logged: AtomicBool::new(false),
    });
    upgrade
        .protocols(["ticket.video.v1"])
        .max_message_size(32768)
        .max_frame_size(32768)
        .on_upgrade(move |socket| async move {
            let accepted = {
                let authority = app.authority.lock().unwrap();
                let mut clients = app.clients.lock().unwrap();
                let identity = clients
                    .values()
                    .filter(|c| c.email.trim().eq_ignore_ascii_case(client.email.trim()))
                    .count();
                let sessions = clients
                    .values()
                    .filter(|c| c.session_id.trim() == client.session_id.trim())
                    .count();
                if (client.trial.is_none() && (!authority.available
                    || authority.generation != authority_generation || !authority.members.contains(&client.email)))
                    || clients.len() >= 64 || identity >= 8 || sessions >= 4 {
                    false
                } else {
                    clients.insert(client.id.clone(), client.clone());
                    true
                }
            };
            drop(admission);
            if !accepted {
                let mut socket = socket;
                let _ = timeout(
                    Duration::from_secs(2),
                    socket.send(Message::Close(Some(CloseFrame {
                        code: 1008,
                        reason: "connection limit reached".into(),
                    }))),
                )
                .await;
                return;
            }
            run_socket(app, runtime, client, socket, opening).await;
        })
        .into_response()
}
pub fn origin_allowed(app: &App, origin: &str) -> bool {
    let origin = origin.trim();
    if origin.is_empty()
        || origin == "null"
        || origin
            .split_once("://")
            .is_none_or(|(_, host)| host.contains(['/', '?', '#']))
    {
        return false;
    }
    let (Ok(origin), Ok(public)) = (
        url::Url::parse(origin),
        url::Url::parse(app.cfg.public_base_url.trim()),
    ) else {
        return false;
    };
    if !matches!(origin.scheme(), "http" | "https")
        || !origin.username().is_empty()
        || origin.password().is_some()
        || origin.path() != "/"
        || origin.query().is_some()
        || origin.fragment().is_some()
    {
        return false;
    }
    origin.scheme().eq_ignore_ascii_case(public.scheme())
        && origin.host_str().map(str::to_ascii_lowercase)
            == public.host_str().map(str::to_ascii_lowercase)
        && origin.port_or_known_default() == public.port_or_known_default()
}
fn startup_run(req: &RequestContext) -> String {
    let mut video = false;
    let mut runs = Vec::new();
    let mut invalid = false;
    for header in req.headers.get_all("sec-websocket-protocol") {
        if let Ok(header) = header.to_str() {
            for item in header.split(',').map(str::trim) {
                if item == "ticket.video.v1" {
                    video = true;
                } else {
                    let run = bounded_run(item);
                    if !run.is_empty() {
                        runs.push(run);
                    } else if !item.is_empty() {
                        invalid = true;
                    }
                }
            }
        }
    }
    if video && runs.len() == 1 && !invalid {
        runs.remove(0)
    } else {
        String::new()
    }
}
async fn run_socket(
    app: Arc<App>,
    runtime: Arc<Runtime>,
    client: Arc<Client>,
    socket: WebSocket,
    opening: &str,
) {
    let generation = runtime.add_viewer(&client.session_id).await;
    if client.trial.is_none() {
        runtime
            .retain_opening(
                &client.session_id,
                Duration::from_secs(30),
                "public_open_grace",
                &client.startup_trace,
            )
            .await;
    }
    {
        let mut hub = app.hub.lock().unwrap();
        hub.active_clients += 1;
        hub.video_connections += 1;
        hub.last_client_at = now_us();
    }
    app.log_runtime("ticket_remote_relay","info","video_socket_open",&crate::stream::trace_id("browser",&client.session_id),json!({"video":true,"version":crate::app::SERVER_VERSION,"visibility":client.video.lock().unwrap().visibility}));
    runtime.ensure_started("video_socket_open");
    client.text(&serde_json::to_vec(&json!({"type":"opening","openingClass":opening})).unwrap());
    let expected = client.video.lock().unwrap().generation;
    let (config, frame) = app.hub.lock().unwrap().warm_start(now_us());
    client.config(&config, frame.as_deref(), Some(expected));
    runtime.report("video_socket_open");
    let (writer, mut reader) = socket.split();
    let writer = Arc::new(AsyncMutex::new(writer));
    let writer_task = tokio::spawn(write_loop(writer.clone(), client.clone(), runtime.clone()));
    let mut cancel = client.cancel.subscribe();
    let mut last = Instant::now();
    let mut ping: Option<(Vec<u8>, Instant)> = None;
    loop {
        if *cancel.borrow() { break; }
        let deadline = ping
            .as_ref()
            .map(|(_, at)| *at + Duration::from_secs(3))
            .unwrap_or(last + Duration::from_secs(4));
        tokio::select! {
                    _=cancel.changed()=>break,
                    message=reader.next()=>{let Some(Ok(message))=message else{break;};let now=now_us();let at=Instant::now();match message{
                        Message::Text(bytes)=>{last=at;let value:Value=match serde_json::from_str(&bytes){Ok(value)=>value,Err(_)=>continue};match value["type"].as_str().unwrap_or(""){
                            "control_code_arm"|"control_code_disarm"=>{
                                if value["version"] != 1 { continue; }
                                let authority=app.authority.lock().unwrap();
                                let mut queue=client.video.lock().unwrap();
                                let request=value["requestId"].as_str().unwrap_or("");
                                let generation=value["configGeneration"].as_u64().unwrap_or(0);
                                if value["type"]=="control_code_disarm" {
                                    if queue.generation==generation && queue.armed(request) {queue.disarm();}
                                } else if authority.available && queue.arm(request,generation) {client.wake.notify_one();}
                            },
                            "stream_feedback"=>{let(outcome,hidden)={let mut queue=client.video.lock().unwrap();let outcome=queue.feedback(bytes.as_bytes());(outcome,queue.visibility!="visible")};if let Some(trial)=&client.trial&& hidden{trial.pause(false).await;}
        if outcome.released{client.wake.notify_one();}
        if outcome.released||outcome.became_visible{runtime.request_capture();}
        if outcome.presented&&!client.presented.swap(true,Ordering::SeqCst){runtime.release_opening(&client.session_id,&client.startup_trace,true).await;}},
                            "clock_probe"=>{let response=client.video.lock().unwrap().clock_response(bytes.as_bytes(),now,at);if let Some(response)=response{client.text(&response);}},
                            "client_log"=>{if let Some((event,detail))=crate::logging::browser_log(bytes.as_bytes()){let opening=event=="ticket_opening";if opening&&client.opening_logged.swap(true,Ordering::SeqCst){continue;}
        if client.log_rate.lock().unwrap().allow()&&app.browser_log_rate.lock().unwrap().allow(){app.log_runtime("ticket_remote_browser",if opening{"info"}else{"warn"},&event,&crate::stream::trace_id("browser",&client.session_id),detail);}}},
                            _=>{},
                        }},
                        Message::Binary(_)=>last=at,
                        Message::Pong(value)=>{if ping.as_ref().is_some_and(|(want,_)|want.as_slice()==value.as_ref()){ping=None;last=at;}},
                        Message::Ping(value)=>{if !matches!(timeout(Duration::from_secs(3),async{writer.lock().await.send(Message::Pong(value)).await}).await,Ok(Ok(()))){break;}},
                        Message::Close(_)=>break,
                    }},
                    _=tokio::time::sleep_until(deadline)=>{if ping.is_some(){break;}let value=now_us().to_be_bytes().to_vec();if !matches!(timeout(Duration::from_secs(3),async{writer.lock().await.send(Message::Ping(value.clone().into())).await}).await,Ok(Ok(()))){break;}ping=Some((value,Instant::now()));},
                }
    }
    client.cancel.send_replace(true);
    client.wake.notify_one();
    let _ = writer_task.await;
    if let Some(trial) = &client.trial {
        trial.pause(true).await;
    }
    app.clients.lock().unwrap().remove(&client.id);
    {
        let mut hub = app.hub.lock().unwrap();
        hub.active_clients = hub.active_clients.saturating_sub(1);
    }
    if !client.presented.load(Ordering::SeqCst) && client.trial.is_none() {
        runtime
            .retain_opening(
                &client.session_id,
                Duration::from_secs(30),
                "public_open_grace",
                &client.startup_trace,
            )
            .await;
    }
    app.log_runtime(
        "ticket_remote_relay",
        "info",
        "video_socket_closed",
        &crate::stream::trace_id("browser", &client.session_id),
        json!({"video":true}),
    );
    runtime.report("video_socket_closed");
    runtime.schedule_idle("relay_no_video_clients");
    runtime.remove_viewer(&client.session_id, generation).await;
    let revoked = client.video.lock().unwrap().close_reason == "access_removed";
    let _ = timeout(Duration::from_millis(100), async {
        writer
            .lock()
            .await
            .send(Message::Close(Some(CloseFrame {
                code: if revoked { 1008 } else { 1000 },
                reason: if revoked { "access_removed" } else { "closed" }.into(),
            })))
            .await
    })
    .await;
}
async fn write_loop(writer: Writer, client: Arc<Client>, runtime: Arc<Runtime>) {
    let mut cancel = client.cancel.subscribe();
    loop {
        if *cancel.borrow() {
            return;
        }
        let (item, deadline, closed) = {
            let mut queue = client.video.lock().unwrap();
            queue.expire_receipt(Instant::now());
            (queue.next_item(), queue.receipt_deadline, queue.closed)
        };
        if closed {
            client.cancel.send_replace(true);
            return;
        }
        let Some(item) = item else {
            tokio::select! {_=cancel.changed()=>return,_=client.wake.notified()=>{},_=tokio::time::sleep_until(deadline.unwrap_or(Instant::now()+Duration::from_secs(86400))),if deadline.is_some()=>{}}
            continue;
        };
        let mut trial_cancel = None;
        let (write_deadline, message) = match &item {
            Item::Control(control) => (
                Instant::now() + Duration::from_secs(2),
                Message::Text(String::from_utf8_lossy(&control.data).into_owned().into()),
            ),
            Item::Frame(frame) => {
                if let Some(trial) = &client.trial {
                    let visible = client.video.lock().unwrap().visibility == "visible";
                    if !visible {
                        client.video.lock().unwrap().clear_inflight(frame);
                        trial.pause(false).await;
                        continue;
                    }
                    if trial.admit().await.is_err() {
                        client.close("trial_ended");
                        let _ = timeout(Duration::from_secs(2), async {
                            writer
                                .lock()
                                .await
                                .send(Message::Close(Some(CloseFrame {
                                    code: 1008,
                                    reason: "trial unavailable".into(),
                                })))
                                .await
                        })
                        .await;
                        return;
                    }
                    if frame.expired(Instant::now()) {
                        client.video.lock().unwrap().clear_inflight(frame);
                        trial.pause(false).await;
                        continue;
                    }
                }
                let mut deadline = frame
                    .expires_at()
                    .min(Instant::now() + Duration::from_secs(3));
                if let Some(trial) = &client.trial {
                    let (next, receiver) = trial.write_deadline(deadline).await;
                    deadline = next;
                    trial_cancel = Some(receiver);
                }
                (deadline, Message::Binary(frame.data.clone().into()))
            }
        };
        let send = async {
            let mut writer = writer.lock().await;
            if let Item::Frame(frame) = &item
                && let Some(candidate) = &frame.candidate
            {
                if !runtime.candidate_allowed(&client, candidate, frame.generation) { return Err(()); }
                writer.send(Message::Text(candidate.announcement(frame.generation).into())).await.map_err(|_| ())?;
                if !runtime.candidate_allowed(&client, candidate, frame.generation) { return Err(()); }
            }
            writer.send(message).await.map_err(|_| ())
        };
        let result = if let Some(mut trial_cancel) = trial_cancel {
            if *trial_cancel.borrow() {
                client.close("write_timeout");
                return;
            }
            tokio::select! {_=cancel.changed()=>return,_=trial_cancel.changed()=>{client.close("write_timeout");return;},result=timeout_at(write_deadline,send)=>result}
        } else {
            tokio::select! {_=cancel.changed()=>return,result=timeout_at(write_deadline,send)=>result}
        };
        match result {
            Ok(Ok(())) => {}
            Ok(Err(_)) => {
                client.close("write_failed");
                return;
            }
            Err(_) => {
                client.close("write_timeout");
                return;
            }
        }
        match item {
            Item::Frame(frame) => {
                client
                    .video
                    .lock()
                    .unwrap()
                    .frame_written(&frame, Instant::now());
                if let Some(trial) = &client.trial {
                    trial.written(&frame).await;
                }
            }
            Item::Control(control) => {
                let current = client.video.lock().unwrap().config_written(&control);
                if current {
                    runtime.request_capture();
                }
            }
        }
    }
}
