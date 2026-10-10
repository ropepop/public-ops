use axum::{
    Router,
    extract::{State, WebSocketUpgrade, ws::Message},
    routing::get,
};
use futures_util::StreamExt;
use serde_json::{Value, json};
use std::{
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};
use ticket_remote::{
    protocol::{canonical_config, now_us},
    relay::{Event, Relay},
    video::{Candidate, Item, VideoQueue},
};
use tokio::{
    sync::mpsc,
    time::{Instant, timeout},
};

fn frame(epoch: u64, sequence: u64) -> Vec<u8> {
    let now = now_us() as u64;
    let mut out = b"TSF3\x01".to_vec();
    for value in [
        epoch,
        sequence,
        1,
        1,
        now - 50000,
        now - 40000,
        now - 30000,
        now - 20000,
        now - 10000,
        1,
        1000,
    ] {
        out.extend(value.to_be_bytes());
    }
    out.extend([0, 0, 0, 1, 0x65, 0x88]);
    out
}
fn feedback(epoch: u64, generation: u64, received: u64, presented: u64) -> Vec<u8> {
    serde_json::to_vec(&json!({"type":"stream_feedback","version":2,"epoch":epoch,"configGeneration":generation,"receivedSequence":received,"decodedSequence":received,"renderedSequence":received,"presentedSequence":presented,"renderedKeyframeSequence":received,"decoderQueueSize":0,"renderedVisualAgeMillis":55,"ageKnown":true,"visibility":"visible"})).unwrap()
}
#[test]
fn slow_viewer_keeps_latest_frame_and_requires_actual_receipt() {
    let mut queue = VideoQueue::default();
    let config = serde_json::to_vec(&canonical_config(10, 100000)).unwrap();
    assert!(queue.enqueue_config(&config, None, None));
    let Some(Item::Control(control)) = queue.next_item() else {
        panic!("config first")
    };
    assert!(queue.config_written(&control));
    assert!(queue.useful(10));
    assert!(queue.enqueue_frame(&frame(10, 1)));
    let Some(Item::Frame(first)) = queue.next_item() else {
        panic!("first frame")
    };
    // A complete receipt may arrive just before the writer records completion.
    assert!(queue.feedback(&feedback(10, 1, 1, 0)).released);
    assert!(queue.useful(10));
    assert!(queue.streaming_until.is_none(), "queued and acknowledged pictures do not count");
    queue.frame_written(&first, Instant::now());
    assert_eq!(queue.streaming_until, Some(first.expires_at()));
    assert!(queue.streaming_until.unwrap() < Instant::now() + Duration::from_secs(4));
    assert!(queue.receipt_deadline.is_none());
    assert!(!queue.feedback(&feedback(10, 1, 99, 99)).presented);
    assert!(queue.enqueue_frame(&frame(10, 2)));
    let Some(Item::Frame(second)) = queue.next_item() else {
        panic!()
    };
    queue.frame_written(&second, Instant::now());
    assert!(queue.enqueue_frame(&frame(10, 3)));
    assert!(queue.enqueue_frame(&frame(10, 4)));
    assert!(queue.next_item().is_none());
    assert!(!queue.feedback(&feedback(10, 2, 2, 2)).released);
    assert!(queue.feedback(&feedback(10, 1, 2, 2)).released);
    let Some(Item::Frame(latest)) = queue.next_item() else {
        panic!()
    };
    assert_eq!(latest.meta.sequence, 4);
    queue.frame_written(&latest, Instant::now());
    assert!(
        !queue.feedback(&feedback(10, 1, 3, 3)).presented,
        "a skipped picture cannot prove presentation"
    );
    assert!(queue.expire_receipt(Instant::now() + Duration::from_secs(4)));
    assert_eq!(queue.close_reason, "receipt_timeout");
    assert!(queue.streaming_until.is_none());
    assert!(!queue.enqueue_frame(&frame(10, 5)));
}
#[test]
fn configuration_replacement_fences_old_completions_and_freshness() {
    let mut queue = VideoQueue::default();
    let config = serde_json::to_vec(&canonical_config(10, 100000)).unwrap();
    queue.enqueue_config(&config, None, None);
    let Some(Item::Control(first_config)) = queue.next_item() else {
        panic!()
    };
    queue.config_written(&first_config);
    queue.enqueue_frame(&frame(10, 1));
    let Some(Item::Frame(old)) = queue.next_item() else {
        panic!()
    };
    queue.frame_written(&old, Instant::now());
    assert!(queue.streaming_until.is_some());
    queue.enqueue_config(&config, None, Some(1));
    assert!(queue.streaming_until.is_none());
    queue.frame_written(&old, Instant::now());
    assert_eq!(queue.written_sequence, 0);
    assert!(queue.streaming_until.is_none(), "old completions cannot restore qualification");
    assert!(queue.receipt_deadline.is_none());
    assert!(!queue.config_written(&first_config));
    assert!(!queue.enqueue_config(&config, None, Some(1)));
    let Some(Item::Control(current)) = queue.next_item() else {
        panic!()
    };
    assert!(queue.config_written(&current));
    assert!(!queue.feedback(&feedback(10, 1, 1, 1)).released);
    let mut stale = frame(10, 2);
    stale[37..45].copy_from_slice(&((now_us() - 3_100_000) as u64).to_be_bytes());
    assert!(!queue.enqueue_frame(&stale));
    let mut future = frame(10, 3);
    future[37..45].copy_from_slice(&((now_us() + 300_000) as u64).to_be_bytes());
    assert!(!queue.enqueue_frame(&future));
}

#[test]
fn exact_candidate_uses_existing_credit_and_cannot_extend_its_deadline() {
    let mut queue=VideoQueue::default();
    let mut config=canonical_config(10,100000);
    config["controlCodeHandoffVersion"]=json!(1);
    queue.enqueue_config(&serde_json::to_vec(&config).unwrap(),None,None);
    let Some(Item::Control(config))=queue.next_item() else {panic!()};
    queue.config_written(&config);
    assert!(queue.arm("request-a",1));
    assert!(matches!(queue.next_item(),Some(Item::Control(_))));
    queue.enqueue_frame(&frame(10,1));
    let Some(Item::Frame(first))=queue.next_item() else {panic!()};
    queue.frame_written(&first,Instant::now());
    let deadline=chrono::Utc::now().timestamp_millis()+10_000;
    let candidate=|sequence,deadline|Candidate{request_id:"request-a".into(),epoch:10,sequence,ack_deadline_ms:deadline};
    assert!(queue.enqueue_candidate(&frame(10,2),candidate(2,deadline)));
    assert!(!queue.enqueue_frame(&frame(10,3)),"ordinary newest-frame replacement must preserve the designated result");
    assert!(queue.next_item().is_none(),"candidate cannot bypass existing receipt debt");
    assert!(queue.enqueue_candidate(&frame(10,4),candidate(4,deadline+10_000)));
    assert!(queue.feedback(&feedback(10,1,1,1)).released);
    let Some(Item::Frame(result))=queue.next_item() else {panic!()};
    assert_eq!(result.meta.sequence,4);
    assert_eq!(result.candidate.as_ref().unwrap().ack_deadline_ms,deadline);
    assert!(!queue.enqueue_candidate(&frame(10,5),candidate(5,deadline)),"one designated result in flight");
    queue.frame_written(&result,Instant::now());
    assert!(!queue.enqueue_candidate(&frame(10,4),candidate(4,deadline)),"no replay of an already-written picture");
    let mut hidden:Value=serde_json::from_slice(&feedback(10,1,4,4)).unwrap();
    hidden["visibility"]=json!("hidden");
    queue.feedback(&serde_json::to_vec(&hidden).unwrap());
    assert!(!queue.armed("request-a"));
    assert!(!queue.enqueue_candidate(&frame(10,6),candidate(6,deadline)));
}

#[test]
fn config_replacement_cancels_selected_candidate_without_canceling_ordinary_viewers() {
    for candidate in [false,true] {
        let mut queue=VideoQueue::default();
        let mut config=canonical_config(10,100000);
        config["controlCodeHandoffVersion"]=json!(1);
        queue.enqueue_config(&serde_json::to_vec(&config).unwrap(),None,None);
        let Some(Item::Control(sent))=queue.next_item() else {panic!()};
        queue.config_written(&sent);
        if candidate {
            queue.arm("request",1);
            assert!(matches!(queue.next_item(),Some(Item::Control(_))));
            queue.enqueue_candidate(&frame(10,1),Candidate{request_id:"request".into(),epoch:10,sequence:1,
                ack_deadline_ms:chrono::Utc::now().timestamp_millis()+10_000});
        } else {queue.enqueue_frame(&frame(10,1));}
        let Some(Item::Frame(writing))=queue.next_item() else {panic!()};
        let (cancel,receiver)=tokio::sync::watch::channel(false);
        let client=ticket_remote::client::Client{id:"fixture".into(),email:"user@example.invalid".into(),session_id:"session".into(),
            trial_page:String::new(),trial:None,video:std::sync::Mutex::new(queue),wake:tokio::sync::Notify::new(),cancel,
            presented:std::sync::atomic::AtomicBool::new(false),startup_trace:String::new(),
            log_rate:std::sync::Mutex::new(Default::default()),opening_logged:std::sync::atomic::AtomicBool::new(false)};
        client.config(&serde_json::to_vec(&canonical_config(11,100001)).unwrap(),None,None);
        assert_eq!(*receiver.borrow(),candidate,"configuration must cancel the transport holding an old candidate");
        assert_eq!(writing.meta.epoch,10,"the writer still owns its selected old picture until cancellation");
    }
}

#[derive(Clone)]
struct Phone {
    opened: Arc<AtomicUsize>,
    closed: Arc<AtomicUsize>,
    observed: mpsc::UnboundedSender<Value>,
}
struct Closed(Arc<AtomicUsize>);
impl Drop for Closed {
    fn drop(&mut self) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}
async fn phone(
    State(phone): State<Phone>,
    upgrade: WebSocketUpgrade,
) -> impl axum::response::IntoResponse {
    upgrade.on_upgrade(move|mut socket|async move{let _closed=Closed(phone.closed.clone());phone.opened.fetch_add(1,Ordering::SeqCst);while let Some(Ok(message))=socket.next().await {match message{Message::Text(raw)=>{let value:Value=serde_json::from_str(&raw).unwrap();phone.observed.send(value.clone()).unwrap();if value["type"]=="clock_probe"{let reply=json!({"type":"clock_probe_result","probeId":value["probeId"],"serverSendUnixMicros":value["serverSendUnixMicros"],"phoneReceiveUptimeMicros":100_000_000,"phoneSendUptimeMicros":100_000_001});socket.send(Message::Text(reply.to_string().into())).await.unwrap();socket.send(Message::Text(reply.to_string().into())).await.unwrap();}
if value["type"]=="capture_demand"{socket.send(Message::Binary(frame(value["streamEpoch"].as_u64().unwrap(),1).into())).await.unwrap();}},Message::Ping(value)=>{let _=socket.send(Message::Pong(value)).await;},Message::Close(_)=>break,_=>{}}}})
}

#[tokio::test]
async fn private_phone_transport_calibrates_once_and_quiets_after_owner_close() {
    let (tx, mut observed) = mpsc::unbounded_channel();
    let phone_state = Phone {
        opened: Arc::new(AtomicUsize::new(0)),
        closed: Arc::new(AtomicUsize::new(0)),
        observed: tx,
    };
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let task = tokio::spawn(
        axum::serve(
            listener,
            Router::new()
                .route("/api/v1/stream", get(phone))
                .with_state(phone_state.clone()),
        )
        .into_future(),
    );
    // This fixture uses configuration parsing in a separate executable elsewhere;
    // transport here constructs the already-normalized phone configuration.
    let cfg = ticket_remote::config::PhoneConfig {
        backend_id: "fixture".into(),
        attach_name: "Fixture".into(),
        base_url: format!("http://{address}"),
        time_zone: "Europe/Riga".into(),
        backends: vec![],
        default_backend_id: "fixture".into(),
        active_backend_file: String::new(),
        request_timeout: Duration::from_secs(2),
        reconnect_min_delay: Duration::from_millis(30),
        reconnect_max_delay: Duration::from_millis(60),
        no_viewer_stop_delay: Duration::ZERO,
    };
    let relay = Relay::new(cfg);
    let (events, mut received) = mpsc::unbounded_channel();
    relay.set_handler(Arc::new(move |event| {
        let _ = events.send(event);
    }));
    relay.add_viewer();
    let probe = timeout(Duration::from_secs(2), observed.recv())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(probe["type"], "clock_probe");
    let Event::Clock { generation, t1, .. } = timeout(Duration::from_secs(2), received.recv())
        .await
        .unwrap()
        .unwrap()
    else {
        panic!("clock proof")
    };
    assert_eq!(t1, 100_000_000);
    assert!(generation > 0);
    let receipt = relay.capture_demand(55).await.unwrap();
    assert_eq!(receipt.connection, generation);
    assert_eq!(receipt.generation, 1);
    let demand = observed.recv().await.unwrap();
    assert_eq!(demand["ttlMillis"], 2500);
    assert_eq!(demand["streamEpoch"], 55);
    let Event::Frame(bytes, frame_generation) = received.recv().await.unwrap() else {
        panic!("duplicate clock result escaped")
    };
    assert_eq!(frame_generation, generation);
    assert_eq!(&bytes[..4], b"TSF3");
    assert_eq!(phone_state.opened.load(Ordering::SeqCst), 1);
    relay.close();
    assert!(relay.capture_demand(55).await.is_err());
    timeout(Duration::from_secs(2), async {
        while phone_state.closed.load(Ordering::SeqCst) != 1 {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    assert!(!relay.snapshot().connected);
    assert!(!relay.snapshot().desired);
    relay.add_viewer();
    loop {
        if matches!(timeout(Duration::from_secs(2),received.recv()).await.unwrap().unwrap(),Event::Clock{generation:next,..}if next!=generation)
        {
            break;
        }
    }
    assert_eq!(relay.capture_demand(55).await.unwrap().generation, 1);
    relay.remove_viewer();
    timeout(Duration::from_secs(2), async {
        while phone_state.closed.load(Ordering::SeqCst) != 2 {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    assert_eq!(relay.snapshot().viewers, 0);
    assert!(!relay.snapshot().desired);
    task.abort();
}
