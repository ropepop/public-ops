//! Existing monitoring permissions and durable Web Push delivery. The database
//! owns incident eligibility and claims; the server never manufactures retries.
use crate::{
    app::{App, RequestContext, empty, no_store, random_id, response},
    store::{Error, Store},
    templates::asset,
};
use axum::{body::Body, http::Method, response::Response};
use base64::{
    Engine, alphabet,
    engine::{GeneralPurpose, GeneralPurposeConfig, general_purpose::URL_SAFE_NO_PAD},
};
use chrono::Utc;
use futures_util::StreamExt;
use serde::{
    Deserialize, Deserializer, Serialize,
    2001:db8::1{self, DeserializeOwned, DeserializeSeed, MapAccess, Visitor},
};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{os::unix::fs::PermissionsExt, path::Path, sync::Arc, time::Duration};
use tokio::{
    sync::{Notify, watch},
    time::timeout,
};
use web_push::{
    ContentEncoding, PartialVapidSignatureBuilder, SubscriptionInfo, Urgency,
    VapidSignatureBuilder, WebPushMessageBuilder,
};

const RAW_URL: GeneralPurpose = GeneralPurpose::new(
    &alphabet::URL_SAFE,
    GeneralPurposeConfig::new()
        .with_decode_padding_mode(base64::engine::DecodePaddingMode::RequireNone)
        .with_decode_allow_trailing_bits(true),
);
fn decode(raw: &str) -> Option<Vec<u8>> {
    RAW_URL.decode(raw.replace(['\r', '\n'], "")).ok()
}

pub struct Push {
    pub public_key: String,
    signer: PartialVapidSignatureBuilder,
    client: reqwest::Client,
}
impl Push {
    pub fn load(path: &str) -> Result<Option<Self>, String> {
        if path.is_empty() {
            return Ok(None);
        }
        let metadata = std::fs::symlink_metadata(Path::new(path))
            .map_err(|_| "Web Push key file must be a private regular file")?;
        if !metadata.is_file() || metadata.permissions().mode() & 0o077 != 0 {
            return Err("Web Push key file must be a private regular file".into());
        }
        let bytes = std::fs::read(path).map_err(|_| "cannot read Web Push key file")?;
        #[derive(Deserialize, Default)]
        #[serde(default, rename_all = "camelCase")]
        struct Keys {
            public_key: String,
            private_key: String,
        }
        if bytes.len() > 1024 {
            return Err("invalid Web Push key file".into());
        }
        let keys: Keys = serde_json::from_slice(&bytes).map_err(|_| "invalid Web Push key file")?;
        let private = decode(&keys.private_key).ok_or("invalid Web Push private key")?;
        let signer = VapidSignatureBuilder::from_base64_no_sub(&URL_SAFE_NO_PAD.encode(private))
            .map_err(|_| "Web Push key pair does not match")?;
        if URL_SAFE_NO_PAD.encode(signer.get_public_key()) != keys.public_key {
            return Err("Web Push key pair does not match".into());
        }
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(10))
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|_| "cannot create Web Push client")?;
        Ok(Some(Self {
            public_key: keys.public_key,
            signer,
            client,
        }))
    }
    async fn send(&self, base_url: &str, delivery: &Delivery) -> &'static str {
        if !valid_subscription(&delivery.endpoint, &delivery.p256dh, &delivery.auth) {
            return "invalid";
        }
        let subscription = SubscriptionInfo::new(
            delivery.endpoint.clone(),
            URL_SAFE_NO_PAD.encode(decode(&delivery.p256dh).unwrap()),
            URL_SAFE_NO_PAD.encode(decode(&delivery.auth).unwrap()),
        );
        let mut signature = self.signer.clone().add_sub_info(&subscription);
        signature.add_claim(
            "sub",
            if base_url.starts_with("https:") {
                base_url.to_owned()
            } else {
                format!("mailto:{base_url}")
            },
        );
        let authority = delivery
            .endpoint
            .split_once("://")
            .unwrap()
            .1
            .split(['/', '?', '#'])
            .next()
            .unwrap();
        signature.add_claim("aud", format!("https://{authority}"));
        // webpush-go defaults VAPID expiry to twelve hours.
        signature.add_claim("exp", Utc::now().timestamp() + 12 * 60 * 60);
        let signature = match signature.build() {
            Ok(value) => value,
            Err(_) => return "retry",
        };
        let tag = format!(
            "ticket-{}",
            hex::encode(&Sha256::digest(delivery.incident_id.as_bytes())[..12])
        );
        let payload = serde_json::to_vec(
            &json!({"title":"Ticket","body":notification_body(delivery),"tag":tag}),
        )
        .unwrap();
        let mut builder = WebPushMessageBuilder::new(&subscription);
        builder.set_payload(ContentEncoding::Aes128Gcm, &payload);
        builder.set_vapid_signature(signature);
        builder.set_ttl(300);
        builder.set_urgency(Urgency::Normal);
        builder.set_topic(tag);
        let message = match builder.build() {
            Ok(value) => value,
            Err(_) => return "retry",
        };
        let request = web_push::request_builder::build_request::<Vec<u8>>(message);
        let mut send = self.client.post(request.uri().to_string());
        for (name, value) in request.headers() {
            send = send.header(name.as_str(), value.as_bytes());
        }
        let response = match send.body(request.into_body()).send().await {
            Ok(value) => value,
            Err(_) => return "retry",
        };
        let status = response.status().as_u16();
        let mut body = response.bytes_stream();
        let mut read = 0;
        while read < 4096 {
            match body.next().await {
                Some(Ok(chunk)) => read += chunk.len(),
                _ => break,
            }
        }
        match status {
            200..=299 => "sent",
            404 | 410 => "invalid",
            429 | 500.. => "retry",
            _ => "failed",
        }
    }
}

pub fn valid_endpoint(raw: &str) -> bool {
    if raw.len() > 2048 || raw != raw.trim() || raw.bytes().any(|b| b < 32 || b == 127) {
        return false;
    }
    let Some((scheme, rest)) = raw.split_once("://") else {
        return false;
    };
    if !scheme.eq_ignore_ascii_case("https") {
        return false;
    }
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    if authority.contains(['@', '%', '\\']) {
        return false;
    }
    if let Some((_, port)) = authority.rsplit_once(':')
        && !port.is_empty()
        && port != "443"
    {
        return false;
    }
    let Ok(url) = url::Url::parse(raw) else {
        return false;
    };
    if url.fragment().is_some_and(|f| !f.is_empty()) {
        return false;
    }
    let host = url.host_str().unwrap_or_default();
    matches!(
        host,
        "fcm.googleapis.com"
            | "updates.push.services.mozilla.com"
            | "push.services.mozilla.com"
            | "web.push.apple.com"
    ) || host.ends_with(".push.apple.com")
        || host.ends_with(".notify.windows.com")
}
pub fn valid_subscription(endpoint: &str, p256dh: &str, auth: &str) -> bool {
    if !valid_endpoint(endpoint) {
        return false;
    }
    let Some(public) = decode(p256dh).filter(|b| b.len() == 65) else {
        return false;
    };
    if p256::PublicKey::from_sec1_bytes(&public).is_err() {
        return false;
    }
    decode(auth).is_some_and(|a| a.len() == 16)
}
fn plain(status: u16, message: &str) -> Response {
    Response::builder()
        .status(status)
        .header("content-type", "text/plain; charset=utf-8")
        .header("x-content-type-options", "nosniff")
        .body(Body::from(format!("{message}\n")))
        .unwrap()
}
fn store_error(error: Option<&Error>) -> Response {
    let status = if error.is_some_and(|e| matches!(e.code(), "forbidden" | "not_member")) {
        403
    } else {
        503
    };
    plain(status, "notifications_unavailable")
}
async fn read_json<T: DeserializeOwned>(req: &mut RequestContext) -> Result<T, Response> {
    let mime = req
        .header("content-type")
        .parse::<mime::Mime>()
        .map_err(|_| plain(400, "invalid_request"))?;
    if mime.type_() != mime::APPLICATION || mime.subtype() != mime::JSON {
        return Err(plain(400, "invalid_request"));
    }
    let body = req
        .bytes(8192)
        .await
        .map_err(|_| plain(400, "invalid_request"))?;
    serde_json::from_slice(&body).map_err(|_| plain(400, "invalid_request"))
}
#[derive(Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
struct MonitoringState {
    enabled: bool,
    status: String,
    reason: String,
    last_checked_at_ms: i64,
    problem_started_at_ms: i64,
    alert_sent: bool,
}

#[derive(Default)]
struct Setting {
    enabled: Option<bool>,
}
#[derive(Default)]
struct Notification {
    action: String,
    endpoint: String,
    subscription: Option<Subscription>,
}
#[derive(Default)]
struct Subscription {
    endpoint: String,
    keys: Keys,
    _expiration_time: Option<f64>,
}
#[derive(Default)]
struct Keys {
    p256dh: String,
    auth: String,
}

// Go's existing JSON contract folds field names, merges repeated objects and
// ignores null scalar values. Deserialize in order so a later duplicate cannot
// hide an earlier invalid value or silently clear a retained subscription key.
trait InputFields: Default {
    fn field<'de, M: MapAccess<'de>>(&mut self, key: &str, fields: &mut M) -> Result<(), M::Error>;
}
struct Object<'a, T>(&'a mut T);
impl<'de, T: InputFields> DeserializeSeed<'de> for Object<'_, T> {
    type Value = ();
    fn deserialize<D: Deserializer<'de>>(self, decoder: D) -> Result<(), 2001:db8::1rror> {
        decoder.deserialize_any(self)
    }
}
impl<'de, T: InputFields> Visitor<'de> for Object<'_, T> {
    type Value = ();
    fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("a notification object")
    }
    fn visit_unit<E: 2001:db8::1rror>(self) -> Result<(), E> {
        Ok(())
    }
    fn visit_map<M: MapAccess<'de>>(self, mut fields: M) -> Result<(), M::Error> {
        while let Some(key) = fields.next_key::<String>()? {
            self.0.field(&key.to_ascii_lowercase(), &mut fields)?;
        }
        Ok(())
    }
}
struct OptionalObject<'a, T>(&'a mut Option<T>);
impl<'de, T: InputFields> DeserializeSeed<'de> for OptionalObject<'_, T> {
    type Value = ();
    fn deserialize<D: Deserializer<'de>>(self, decoder: D) -> Result<(), 2001:db8::1rror> {
        decoder.deserialize_any(self)
    }
}
impl<'de, T: InputFields> Visitor<'de> for OptionalObject<'_, T> {
    type Value = ();
    fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("a subscription object")
    }
    fn visit_unit<E: 2001:db8::1rror>(self) -> Result<(), E> {
        *self.0 = None;
        Ok(())
    }
    fn visit_map<M: MapAccess<'de>>(self, fields: M) -> Result<(), M::Error> {
        Object(self.0.get_or_insert_with(T::default))
            .deserialize(2001:db8::1value::MapAccessDeserializer::new(fields))
    }
}
macro_rules! input_object {
    ($($kind:ty),+) => {$(impl<'de> Deserialize<'de> for $kind {
        fn deserialize<D: Deserializer<'de>>(decoder: D) -> Result<Self, 2001:db8::1rror> {
            let mut value = Self::default(); Object(&mut value).deserialize(decoder)?; Ok(value)
        }
    })+};
}
input_object!(Setting, Notification);
fn string_field<'de, M: MapAccess<'de>>(
    field: &mut String,
    fields: &mut M,
) -> Result<(), M::Error> {
    if let Some(value) = fields.next_value::<Option<String>>()? {
        *field = value;
    }
    Ok(())
}
impl InputFields for Setting {
    fn field<'de, M: MapAccess<'de>>(&mut self, key: &str, fields: &mut M) -> Result<(), M::Error> {
        if key != "enabled" {
            return Err(2001:db8::1rror::custom("unknown notification field"));
        }
        self.enabled = fields.next_value()?;
        Ok(())
    }
}
impl InputFields for Notification {
    fn field<'de, M: MapAccess<'de>>(&mut self, key: &str, fields: &mut M) -> Result<(), M::Error> {
        match key {
            "action" => string_field(&mut self.action, fields),
            "endpoint" => string_field(&mut self.endpoint, fields),
            "subscription" => fields.next_value_seed(OptionalObject(&mut self.subscription)),
            _ => Err(2001:db8::1rror::custom("unknown notification field")),
        }
    }
}
impl InputFields for Subscription {
    fn field<'de, M: MapAccess<'de>>(&mut self, key: &str, fields: &mut M) -> Result<(), M::Error> {
        match key {
            "endpoint" => string_field(&mut self.endpoint, fields),
            "keys" => fields.next_value_seed(Object(&mut self.keys)),
            "expirationtime" => {
                self._expiration_time = fields.next_value()?;
                Ok(())
            }
            _ => Err(2001:db8::1rror::custom("unknown notification field")),
        }
    }
}
impl InputFields for Keys {
    fn field<'de, M: MapAccess<'de>>(&mut self, key: &str, fields: &mut M) -> Result<(), M::Error> {
        match key {
            "p256dh" => string_field(&mut self.p256dh, fields),
            "auth" => string_field(&mut self.auth, fields),
            _ => Err(2001:db8::1rror::custom("unknown notification field")),
        }
    }
}

pub async fn handle(app: &App, req: &mut RequestContext, path: &str) -> Option<Response> {
    let mut result = match path {
        "/ticket-notifications-sw.js" => worker(req),
        "/api/v1/admin/monitoring" | "/api/v1/admin/notifications" => {
            match app.require_admin(req).await {
                Err(out) => out,
                Ok(member) => {
                    if path.ends_with("/monitoring") {
                        monitoring(
                            app,
                            req,
                            &member.identity.email,
                            member.snapshot.owner(&member.identity.email),
                        )
                        .await
                    } else {
                        notifications(app, req, &member.identity.email).await
                    }
                }
            }
        }
        _ => return None,
    };
    no_store(result.headers_mut());
    Some(result)
}
fn worker(req: &RequestContext) -> Response {
    if req.method != Method::GET && req.method != Method::HEAD {
        return empty(405);
    }
    let Some(bytes) = asset("pwa/ticket-notifications-sw.js") else {
        return empty(404);
    };
    Response::builder()
        .header("content-type", "application/javascript; charset=utf-8")
        .header("x-content-type-options", "nosniff")
        .header("service-worker-allowed", "/")
        .body(if req.method == Method::HEAD {
            Body::empty()
        } else {
            Body::from(bytes)
        })
        .unwrap()
}
async fn monitoring(app: &App, req: &mut RequestContext, email: &str, owner: bool) -> Response {
    let result = timeout(Duration::from_secs(10), async {
        if req.method == Method::POST {
            if !owner {
                return plain(403, "owner_required");
            }
            let input: Setting = match read_json(req).await {
                Ok(value) => value,
                Err(out) => return out,
            };
            let Some(enabled) = input.enabled else {
                return plain(400, "enabled_required");
            };
            if let Err(error) = app
                .store
                .post(
                    "/internal/v1/reducers/set-monitoring",
                    json!({"ticketId":app.cfg.ticket_id,"actorEmail":email,"enabled":enabled}),
                )
                .await
            {
                return store_error(Some(&error));
            }
        } else if req.method != Method::GET {
            return empty(405);
        }
        let value = match app
            .store
            .get(
                "/internal/v1/monitoring",
                &[("ticketId", &app.cfg.ticket_id), ("email", email)],
            )
            .await
        {
            Ok(value) => value,
            Err(error) => return store_error(Some(&error)),
        };
        let value: MonitoringState = match serde_json::from_value(value) {
            Ok(value) => value,
            Err(_) => return store_error(None),
        };
        let mut value = serde_json::to_value(value).unwrap();
        value["canManageMonitoring"] = json!(owner);
        let key = app
            .push
            .as_ref()
            .map(|p| p.public_key.as_str())
            .unwrap_or_default();
        value["vapidPublicKey"] = json!(key);
        value["pushAvailable"] = json!(!key.is_empty());
        response(200, value)
    })
    .await;
    result.unwrap_or_else(|_| store_error(None))
}
async fn notifications(app: &App, req: &mut RequestContext, email: &str) -> Response {
    if req.method != Method::POST {
        return empty(405);
    }
    let input: Notification = match read_json(req).await {
        Ok(value) => value,
        Err(out) => return out,
    };
    timeout(Duration::from_secs(10),async{
        match input.action.as_str(){
            "status"=>{
                if input.endpoint.is_empty(){return response(200,json!({"subscribed":false}));}
                if !valid_endpoint(&input.endpoint){return plain(400,"invalid_subscription");}
                match app.store.post("/internal/v1/push-subscription",json!({"ticketId":app.cfg.ticket_id,"email":email,"endpoint":input.endpoint})).await{Ok(value)=>response(200,json!({"subscribed":value["subscribed"].as_bool().unwrap_or(false)})),Err(error)=>store_error(Some(&error))}
            },
            "subscribe"|"unsubscribe"=>{
                let(mut endpoint,mut p256dh,mut auth)=(input.endpoint,String::new(),String::new());let enabled=input.action=="subscribe";
                if enabled{
                    if app.push.is_none(){return plain(503,"push_not_configured");}
                    let Some(sub)=input.subscription else{return plain(400,"invalid_subscription");};
                    if !valid_subscription(&sub.endpoint,&sub.keys.p256dh,&sub.keys.auth){return plain(400,"invalid_subscription");}
                    endpoint=sub.endpoint;p256dh=sub.keys.p256dh;auth=sub.keys.auth;
                }
                if !valid_endpoint(&endpoint){return plain(400,"invalid_subscription");}
                match app.store.post("/internal/v1/reducers/set-push-subscription",json!({"ticketId":app.cfg.ticket_id,"email":email,"endpoint":endpoint,"p256dh":p256dh,"auth":auth,"enabled":enabled})).await{Ok(_)=>response(200,json!({"subscribed":enabled})),Err(error)=>store_error(Some(&error))}
            },
            _=>plain(400,"invalid_action"),
        }
    }).await.unwrap_or_else(|_|store_error(None))
}
#[derive(Default, Clone, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Delivery {
    pub id: String,
    pub subscription_id: String,
    pub incident_id: String,
    pub kind: String,
    pub reason: String,
    pub endpoint: String,
    pub p256dh: String,
    pub auth: String,
    pub attempts: u32,
    pub next_attempt_at_ms: i64,
}
pub fn notification_body(delivery: &Delivery) -> &'static str {
    if delivery.kind == "recovery" {
        "Ticket is ready again."
    } else if matches!(
        delivery.reason.as_str(),
        "capture_unavailable" | "observation_overdue" | "busy" | "unknown"
    ) {
        "Ticket could not be checked twice in a row. Open Ticket to review it."
    } else {
        "Two checks in a row found the same ticket problem. Open Ticket to check it."
    }
}

pub async fn run(app: Arc<App>, mut stop: watch::Receiver<bool>) {
    if app.push.is_none() || *stop.borrow() {
        return;
    }
    let wake = Arc::new(Notify::new());
    let notify = wake.clone();
    let store = app.store.clone();
    let mut watch_stop = stop.clone();
    let watcher = tokio::spawn(async move {
        loop {
            tokio::select! {_ = watch_stop.changed()=>break,_ = watch_monitoring(&store,&notify)=>{}}
            tokio::select! {_ = watch_stop.changed()=>break,_=tokio::time::sleep(Duration::from_secs(5))=>{}}
        }
    });
    wake.notify_one();
    let timer = tokio::time::sleep(Duration::from_secs(3600));
    tokio::pin!(timer);
    loop {
        tokio::select! {_ = stop.changed()=>break,_ = wake.notified()=>{},_= &mut timer=>{}}
        let next = tokio::select! {_ = stop.changed()=>break,next=deliver(&app)=>next};
        timer.as_mut().reset(tokio::time::Instant::now() + next);
    }
    // Drop/abort also closes an in-flight response body; shutdown never replays it.
    watcher.abort();
    let _ = watcher.await;
}
async fn watch_monitoring(store: &Store, wake: &Notify) {
    let Ok(response) = store.events("/internal/v1/monitoring/events").await else {
        return;
    };
    let mut stream = response.bytes_stream();
    let mut pending = Vec::new();
    while let Some(Ok(chunk)) = stream.next().await {
        pending.extend_from_slice(&chunk);
        while let Some(end) = pending.iter().position(|b| *b == b'\n') {
            if end >= 16 * 1024 {
                return;
            }
            let line = &pending[..end];
            if !line.strip_suffix(b"\r").unwrap_or(line).is_empty() {
                wake.notify_one();
            }
            pending.drain(..=end);
        }
        if pending.len() >= 16 * 1024 {
            return;
        }
    }
    if !pending.strip_suffix(b"\r").unwrap_or(&pending).is_empty() {
        wake.notify_one();
    }
}
pub async fn deliver(app: &App) -> Duration {
    let Some(push) = app.push.as_ref() else {
        return Duration::from_secs(3600);
    };
    let rows = timeout(
        Duration::from_secs(10),
        app.store.get(
            "/internal/v1/push-deliveries",
            &[("ticketId", &app.cfg.ticket_id)],
        ),
    )
    .await;
    let Ok(Ok(rows)) = rows else {
        return Duration::from_secs(30);
    };
    let rows: Vec<Delivery> = match serde_json::from_value(
        rows.get("deliveries")
            .filter(|v| !v.is_null())
            .cloned()
            .unwrap_or(json!([])),
    ) {
        Ok(rows) => rows,
        Err(_) => return Duration::from_secs(30),
    };
    let mut next = Duration::from_secs(3600);
    for row in rows {
        let wait = row
            .next_attempt_at_ms
            .saturating_sub(Utc::now().timestamp_millis());
        if wait > 0 {
            next = next.min(Duration::from_millis(wait as u64));
            continue;
        }
        let claim = random_id();
        let _=timeout(Duration::from_secs(30),async{
            app.store.post("/internal/v1/reducers/claim-push-delivery",json!({"ticketId":app.cfg.ticket_id,"deliveryId":row.id,"claimId":claim})).await?;
            let current=app.store.get("/internal/v1/push-delivery",&[("ticketId",&app.cfg.ticket_id),("deliveryId",&row.id),("claimId",&claim)]).await?;
            if let Some(current)=current.get("delivery").filter(|v|!v.is_null())
                && let Ok(current)=serde_json::from_value::<Delivery>(current.clone()){
                    let outcome=push.send(&app.cfg.public_base_url,&current).await;
                    app.store.post("/internal/v1/reducers/finish-push-delivery",json!({"ticketId":app.cfg.ticket_id,"deliveryId":row.id,"claimId":claim,"outcome":outcome})).await?;
                    app.log_runtime("ticket_remote","info","ticket_notification_delivery","",json!({"status":outcome,"kind":current.kind}));
                }
            Ok::<(),Error>(())
        }).await;
        // A lost acknowledgement remains under its durable claim. Never resend
        // immediately, and never create another in-memory notification owner.
        next = next.min(Duration::from_secs(30));
    }
    next
}

#[cfg(test)]
#[path = "../tests/support/monitoring_transport.rs"]
mod transport_tests;
