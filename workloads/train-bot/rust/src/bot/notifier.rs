use super::{Client, button, callback, i18n::Catalog, keyboard, web_button};
use crate::domain::go_lossy;
use crate::{
    Result,
    domain::*,
    state::{State, field},
    time::Time,
};
use chrono::Duration;
use chrono_tz::Tz;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, HashSet},
    sync::Arc,
};
use tokio::sync::Notify;
use tokio_util::sync::CancellationToken;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct RideAlertPayload {
    train_id: String,
    from_station: String,
    to_station: String,
    departure_at: Time,
    arrival_at: Time,
    signal: String,
    reported_at: Time,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct SightingPayload {
    station_id: String,
    station_name: String,
    destination: String,
    train: RideAlertPayload,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
enum Audience {
    #[default]
    Exact,
    Corridor,
    Saved,
    Route,
    Nearby,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Recipient {
    user: i64,
    audience: Audience,
    train: TrainInstance,
    favorite_from: String,
    favorite_to: String,
    route: String,
    favorite_ids: (String, String),
}
struct Corridor {
    train: TrainInstance,
    stops: HashSet<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    version: u32,
    kind: String,
    train_id: String,
    station_id: String,
    station_name: String,
    destination: String,
    destination_id: String,
    signal: String,
    reported_at: Time,
    dump_chat_id: String,
    trains: Vec<SnapshotTrain>,
    people: Vec<Person>,
}
#[derive(Deserialize)]
struct SnapshotTrain {
    #[serde(flatten)]
    train: TrainInstance,
    stops: Vec<SnapshotStop>,
}
#[derive(Deserialize)]
struct SnapshotStop {
    id: String,
    at: Option<Time>,
}
#[derive(Deserialize)]
struct Person {
    user: String,
    language: String,
    style: String,
    ride: Option<Ride>,
    route: Option<Route>,
    favorites: Vec<Favorite>,
    mutes: Vec<Mute>,
}
#[derive(Deserialize)]
struct Ride {
    train: String,
    started: String,
    until: Time,
}
#[derive(Deserialize)]
struct Route {
    id: String,
    name: String,
    stations: Vec<String>,
    started: String,
    until: Time,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Favorite {
    from: String,
    to: String,
    from_name: String,
    to_name: String,
}
#[derive(Deserialize)]
struct Mute {
    train: String,
    until: Time,
}
#[derive(Serialize, Deserialize)]
struct Message {
    ride: RideAlertPayload,
    sighting: Option<SightingPayload>,
    recipient: Recipient,
    language: String,
    style: String,
    history: String,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Planned {
    recipient_id: String,
    watch_kind: String,
    watch_id: String,
    watch_started_at: String,
    watch_until: String,
    mute_train_id: String,
    payload: Message,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Event {
    id: String,
    snapshot_json: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Delivery {
    id: String,
    recipient_id: String,
    payload_json: String,
    expires_at: String,
    lease_token: String,
}

pub struct Notifier {
    client: Arc<Client>,
    state: Arc<State>,
    zone: Tz,
    web: String,
    dump_chat: i64,
    pub wake: Notify,
}
impl Notifier {
    pub fn new(
        client: Arc<Client>,
        state: Arc<State>,
        zone: Tz,
        web: String,
        dump_chat: i64,
    ) -> Self {
        Self {
            client,
            state,
            zone,
            web: web.trim().trim_end_matches('/').into(),
            dump_chat,
            wake: Notify::new(),
        }
    }
    pub async fn configure(&self) -> Result<()> {
        self.state
            .db
            .reducer(
                "service_configure_notifications",
                json!([if self.dump_chat == 0 {
                    String::new()
                } else {
                    self.dump_chat.to_string()
                }]),
            )
            .await?;
        Ok(())
    }
    fn clock(&self, time: Time) -> String {
        time.with_timezone(&self.zone).format("%H:%M").to_string()
    }
    fn dump_clock(&self, time: Time) -> String {
        if time.is_zero() {
            "unknown".into()
        } else {
            self.clock(time)
        }
    }
    fn stamp(&self, time: Time) -> String {
        if time.is_zero() {
            "unknown".into()
        } else {
            time.with_timezone(&self.zone)
                .format("%Y-%m-%d %H:%M:%S")
                .to_string()
        }
    }
    fn ago(&self, lang: &str, now: Time, at: Time) -> String {
        let minutes = (now - at).num_seconds() / 60;
        match minutes {
            ..=0 => t(lang, "relative_now", vec![]),
            1 => t(lang, "relative_one_min", vec![]),
            _ => t(lang, "relative_many_mins", vec![minutes.to_string()]),
        }
    }
    fn signal(&self, lang: &str, signal: &str) -> String {
        t(
            lang,
            match signal {
                "INSPECTION_STARTED" => "event_inspection_started",
                "INSPECTION_IN_MY_CAR" => "event_inspection_in_car",
                "INSPECTION_ENDED" => "event_inspection_ended",
                _ => "event_unknown",
            },
            vec![],
        )
    }
    fn alert_keyboard(&self, lang: &str, train: &str) -> Value {
        let mut rows = vec![
            vec![button(
                t(lang, "btn_view_status", vec![]),
                callback("status", "view", &[train]),
            )],
            vec![button(
                t(lang, "btn_mute_30m", vec![]),
                callback("ride", "mute", &["30", train]),
            )],
        ];
        if !self.web.is_empty() {
            rows.push(vec![web_button(
                t(lang, "btn_open_app", vec![]),
                format!("{}/app", self.web),
            )]);
        }
        keyboard(rows)
    }
    fn app_keyboard(&self, lang: &str) -> Value {
        if self.web.is_empty() {
            Value::Null
        } else {
            keyboard(vec![vec![web_button(
                t(lang, "btn_open_app", vec![]),
                format!("{}/app", self.web),
            )]])
        }
    }
    fn ride_text(&self, lang: &str, p: &RideAlertPayload, r: &Recipient, now: Time) -> String {
        let mut args = vec![
            self.signal(lang, &p.signal),
            p.from_station.clone(),
            p.to_station.clone(),
            self.clock(p.departure_at),
        ];
        let key = match r.audience {
            Audience::Corridor => {
                args.extend([
                    r.train.from_station.clone(),
                    r.train.to_station.clone(),
                    self.clock(r.train.departure_at),
                ]);
                "alert_same_corridor"
            }
            Audience::Saved => {
                args.extend([r.favorite_from.clone(), r.favorite_to.clone()]);
                "alert_saved_route"
            }
            Audience::Route => {
                args.push(r.route.clone());
                "alert_route_checkin"
            }
            _ => "alert_detailed",
        };
        args.push(self.ago(lang, now, p.reported_at));
        t(lang, key, args)
    }
    fn sighting_text(&self, lang: &str, p: &SightingPayload, r: &Recipient, now: Time) -> String {
        let mut args = vec![
            p.station_name.clone(),
            p.train.from_station.clone(),
            p.train.to_station.clone(),
            self.clock(p.train.departure_at),
        ];
        let key = match r.audience {
            Audience::Exact => "station_sighting_alert_exact",
            Audience::Corridor => {
                args.extend([
                    r.train.from_station.clone(),
                    r.train.to_station.clone(),
                    self.clock(r.train.departure_at),
                ]);
                "station_sighting_alert_same_corridor"
            }
            Audience::Saved => {
                args.extend([r.favorite_from.clone(), r.favorite_to.clone()]);
                "station_sighting_alert_saved_route"
            }
            Audience::Route => {
                if p.train.train_id.is_empty() {
                    args = vec![p.station_name.clone(), r.route.clone()];
                    "station_sighting_alert_route_checkin_station"
                } else {
                    args.push(r.route.clone());
                    "station_sighting_alert_route_checkin"
                }
            }
            Audience::Nearby => {
                args = vec![
                    p.station_name.clone(),
                    r.train.from_station.clone(),
                    r.train.to_station.clone(),
                    self.clock(r.train.departure_at),
                ];
                "station_sighting_alert_nearby"
            }
        };
        args.push(self.ago(lang, now, p.train.reported_at));
        t(lang, key, args)
    }

    fn plan(&self, snapshot: &Snapshot) -> Result<Vec<Planned>> {
        if snapshot.version != 1 || !matches!(snapshot.kind.as_str(), "report" | "station_sighting")
        {
            return Err("unsupported notification snapshot".into());
        }
        let sighting = snapshot.kind == "station_sighting";
        let source = snapshot
            .trains
            .iter()
            .find(|t| t.train.id == snapshot.train_id);
        let stops: HashSet<_> = source
            .into_iter()
            .flat_map(|t| t.stops.iter().map(|s| s.id.clone()))
            .collect();
        let corridor: Vec<_> = snapshot
            .trains
            .iter()
            .filter_map(|t| {
                let candidate: HashSet<_> = t.stops.iter().map(|s| s.id.clone()).collect();
                (overlap(&stops, &candidate) >= 0.8
                    && (!sighting
                        || snapshot.station_id.is_empty()
                        || candidate.contains(&snapshot.station_id)))
                .then(|| Corridor {
                    train: t.train.clone(),
                    stops: candidate,
                })
            })
            .collect();
        let train = source.map(|t| t.train.clone()).unwrap_or_default();
        let ride = RideAlertPayload {
            train_id: snapshot.train_id.clone(),
            from_station: train.from_station.clone(),
            to_station: train.to_station.clone(),
            departure_at: train.departure_at,
            arrival_at: train.arrival_at,
            signal: snapshot.signal.clone(),
            reported_at: snapshot.reported_at,
        };
        let platform = sighting.then(|| SightingPayload {
            station_id: snapshot.station_id.clone(),
            station_name: fallback(&snapshot.station_name, &snapshot.station_id),
            destination: fallback(&snapshot.destination, &train.to_station),
            train: ride.clone(),
        });
        let mut recipients = BTreeMap::new();
        for person in &snapshot.people {
            let user = person.user.parse::<i64>()?;
            if user <= 0 {
                return Err("invalid notification recipient".into());
            }
            if let Some(watch) = &person.ride {
                if watch.train == snapshot.train_id && (!sighting || source.is_some()) {
                    add(
                        &mut recipients,
                        0,
                        0,
                        Recipient {
                            user,
                            audience: Audience::Exact,
                            train: TrainInstance {
                                id: snapshot.train_id.clone(),
                                ..train.clone()
                            },
                            ..Default::default()
                        },
                    );
                }
                for item in &corridor {
                    if item.train.id != snapshot.train_id && watch.train == item.train.id {
                        add(
                            &mut recipients,
                            0,
                            2,
                            Recipient {
                                user,
                                audience: Audience::Corridor,
                                train: item.train.clone(),
                                ..Default::default()
                            },
                        );
                    }
                }
                if sighting && snapshot.train_id.is_empty() {
                    for item in &snapshot.trains {
                        if watch.train == item.train.id
                            && item.stops.iter().any(|s| {
                                s.id == snapshot.station_id
                                    && s.at.is_some_and(|at| {
                                        at >= snapshot.reported_at - Duration::minutes(30)
                                            && at <= snapshot.reported_at + Duration::minutes(30)
                                    })
                            })
                        {
                            add(
                                &mut recipients,
                                0,
                                0,
                                Recipient {
                                    user,
                                    audience: Audience::Nearby,
                                    train: item.train.clone(),
                                    ..Default::default()
                                },
                            );
                        }
                    }
                }
            }
            for favorite in &person.favorites {
                if !favorite.from.is_empty()
                    && !favorite.to.is_empty()
                    && corridor
                        .iter()
                        .any(|c| c.stops.contains(&favorite.from) && c.stops.contains(&favorite.to))
                {
                    add(
                        &mut recipients,
                        0,
                        4,
                        Recipient {
                            user,
                            audience: Audience::Saved,
                            favorite_from: fallback(&favorite.from_name, &favorite.from),
                            favorite_to: fallback(&favorite.to_name, &favorite.to),
                            favorite_ids: (favorite.from.clone(), favorite.to.clone()),
                            ..Default::default()
                        },
                    );
                }
            }
            if let Some(route) = &person.route {
                let route_stops: HashSet<_> = route.stations.iter().cloned().collect();
                if overlap(&route_stops, &stops) >= 0.75
                    || sighting && route_stops.contains(&snapshot.station_id)
                {
                    add(
                        &mut recipients,
                        0,
                        3,
                        Recipient {
                            user,
                            audience: Audience::Route,
                            route: fallback(&route.name, &route.id),
                            ..Default::default()
                        },
                    );
                }
            }
        }
        let mut planned = Vec::new();
        for (_, (_, recipient)) in recipients {
            let person = snapshot
                .people
                .iter()
                .find(|p| p.user == recipient.user.to_string())
                .ok_or("notification recipient missing")?;
            let mute_train = if recipient.train.id.is_empty() {
                &snapshot.train_id
            } else {
                &recipient.train.id
            };
            if !mute_train.is_empty()
                && person
                    .mutes
                    .iter()
                    .any(|m| m.train == *mute_train && m.until >= snapshot.reported_at)
            {
                continue;
            }
            let (kind, id, started, until) = match recipient.audience {
                Audience::Saved => (
                    "favorite",
                    serde_json::to_string(&recipient.favorite_ids)?,
                    String::new(),
                    String::new(),
                ),
                Audience::Route => {
                    let r = person.route.as_ref().ok_or("notification route missing")?;
                    (
                        "route",
                        r.id.clone(),
                        r.started.clone(),
                        r.until.to_string(),
                    )
                }
                _ => {
                    let r = person.ride.as_ref().ok_or("notification ride missing")?;
                    (
                        "ride",
                        r.train.clone(),
                        r.started.clone(),
                        r.until.to_string(),
                    )
                }
            };
            planned.push(Planned {
                recipient_id: person.user.clone(),
                watch_kind: kind.into(),
                watch_id: id,
                watch_started_at: started,
                watch_until: until,
                mute_train_id: mute_train.clone(),
                payload: Message {
                    ride: ride.clone(),
                    sighting: platform.clone(),
                    recipient,
                    language: person.language.clone(),
                    style: person.style.clone(),
                    history: String::new(),
                },
            });
        }
        if !snapshot.dump_chat_id.is_empty() {
            let text = if let Some(p) = &platform {
                let mut lines = vec![
                    format!("Perona novērojums | {}", self.stamp(p.train.reported_at)),
                    format!(
                        "Stacija: {} ({})",
                        dump(&p.station_name),
                        dump(&p.station_id)
                    ),
                ];
                if !snapshot.destination_id.is_empty() || !p.destination.trim().is_empty() {
                    lines.push(format!(
                        "Galamērķis: {} ({})",
                        dump(&p.destination),
                        dump(&snapshot.destination_id)
                    ));
                }
                if !p.train.train_id.is_empty() {
                    lines.extend([
                        format!("Atbilstošais vilciena ID: {}", dump(&p.train.train_id)),
                        format!(
                            "Atbilstošais maršruts: {} -> {}",
                            dump(&p.train.from_station),
                            dump(&p.train.to_station)
                        ),
                        format!(
                            "Atbilstošie laiki: {} -> {}",
                            self.dump_clock(p.train.departure_at),
                            self.dump_clock(p.train.arrival_at)
                        ),
                    ]);
                }
                lines.join("\n")
            } else {
                format!(
                    "Pārbaudes ziņojums | {}\nVilciena ID: {}\nMaršruts: {} -> {}\nLaiki: {} -> {}\nSignāls: {}",
                    self.stamp(ride.reported_at),
                    dump(&ride.train_id),
                    dump(&ride.from_station),
                    dump(&ride.to_station),
                    self.dump_clock(ride.departure_at),
                    self.dump_clock(ride.arrival_at),
                    self.signal("LV", &ride.signal)
                )
            };
            for history in split_dump(&[text], 3500) {
                planned.push(Planned {
                    recipient_id: snapshot.dump_chat_id.clone(),
                    watch_kind: "history".into(),
                    watch_id: String::new(),
                    watch_started_at: String::new(),
                    watch_until: String::new(),
                    mute_train_id: String::new(),
                    payload: Message {
                        ride: ride.clone(),
                        sighting: None,
                        recipient: Recipient::default(),
                        language: String::new(),
                        style: String::new(),
                        history,
                    },
                });
            }
        }
        Ok(planned)
    }
    fn render(&self, message: &Message, discreet: bool, now: Time) -> (String, Value) {
        if !message.history.is_empty() {
            return (message.history.clone(), Value::Null);
        }
        let lang = &message.language;
        let detail = !discreet && message.style == "DETAILED";
        if let Some(p) = &message.sighting {
            let text = if detail {
                self.sighting_text(lang, p, &message.recipient, now)
            } else {
                t(lang, "station_sighting_alert_discreet", vec![])
            };
            let markup = if message.recipient.train.id.trim().is_empty() {
                self.app_keyboard(lang)
            } else {
                self.alert_keyboard(lang, &message.recipient.train.id)
            };
            (text, markup)
        } else {
            let text = if detail {
                self.ride_text(lang, &message.ride, &message.recipient, now)
            } else {
                t(lang, "alert_discreet", vec![])
            };
            let markup = if message.recipient.audience == Audience::Exact {
                self.alert_keyboard(lang, &message.ride.train_id)
            } else {
                self.app_keyboard(lang)
            };
            (text, markup)
        }
    }
    pub async fn run(&self, stop: CancellationToken) -> Result<()> {
        let db = self
            .state
            .db
            .as_ref()
            .clone()
            .with_cancellation(stop.clone());
        let mut per_chat = BTreeMap::<i64, tokio::time::Instant>::new();
        loop {
            if stop.is_cancelled() {
                return Ok(());
            }
            let work = self.step(&db, &stop, &mut per_chat).await;
            let delay = match work {
                Ok(delay) => delay,
                Err(_) if stop.is_cancelled() => return Ok(()),
                Err(error) => {
                    eprintln!("notification delivery: {error}");
                    std::time::Duration::from_secs(1)
                }
            };
            tokio::select! { _=stop.cancelled()=>return Ok(()), _=self.wake.notified()=>{}, _=tokio::time::sleep(delay)=>{} }
        }
    }
    async fn step(
        &self,
        db: &crate::spacetime::Database,
        stop: &CancellationToken,
        per_chat: &mut BTreeMap<i64, tokio::time::Instant>,
    ) -> Result<std::time::Duration> {
        let available = db
            .procedure("service_next_notification_event", json!([]))
            .await?;
        let event: Option<Event> = field(available.clone(), "event")?;
        if event.is_none() {
            let next = available["nextAttemptAt"].as_str().unwrap_or_default();
            if next.is_empty() {
                return Ok(std::time::Duration::from_secs(30));
            }
            let delay = (next.parse::<Time>()? - Time::now())
                .to_std()
                .unwrap_or_default()
                .min(std::time::Duration::from_secs(30));
            if !delay.is_zero() {
                return Ok(delay);
            }
        }
        if let Some(event) = event {
            let snapshot: Snapshot = serde_json::from_str(&event.snapshot_json)?;
            let plan = self.plan(&snapshot)?;
            db.reducer(
                "service_expand_notification_event",
                json!([event.id, serde_json::to_string(&plan)?]),
            )
            .await?;
        }
        let delivery: Option<Delivery> = field(
            db.procedure("service_claim_notification", json!([]))
                .await?,
            "delivery",
        )?;
        let Some(delivery) = delivery else {
            return Ok(std::time::Duration::from_secs(1));
        };
        let chat: i64 = delivery.recipient_id.parse()?;
        per_chat.retain(|_, at| *at > tokio::time::Instant::now());
        if let Some(at) = [per_chat.get(&chat), per_chat.get(&0)]
            .into_iter()
            .flatten()
            .max()
        {
            tokio::select! { _=stop.cancelled()=>return Ok(std::time::Duration::ZERO), _=tokio::time::sleep_until(*at)=>{} }
        }
        let checked = db
            .procedure(
                "service_check_notification",
                json!([delivery.id, delivery.lease_token]),
            )
            .await?;
        if checked["allowed"] != true {
            return Ok(std::time::Duration::ZERO);
        }
        let now = Time::now();
        if !delivery.expires_at.is_empty() && delivery.expires_at.parse::<Time>()? <= now {
            return self
                .finish(db, stop, &delivery, "retry", 0, "")
                .await
                .map(|_| std::time::Duration::ZERO);
        }
        let message: Message = serde_json::from_str(&delivery.payload_json)?;
        let (text, markup) = self.render(&message, checked["discreet"] == true, now);
        let result = tokio::select! { _=stop.cancelled()=>return Ok(std::time::Duration::ZERO), result=self.client.send_notification(chat, &text, markup)=>result };
        per_chat.insert(
            chat,
            tokio::time::Instant::now() + std::time::Duration::from_secs(1),
        );
        per_chat.insert(
            0,
            tokio::time::Instant::now() + std::time::Duration::from_millis(200),
        );
        let (outcome, delay, message_id) = match result {
            Ok(id) => ("sent", 0, id),
            Err(error) => {
                let api = error.downcast_ref::<super::client::TelegramError>();
                (
                    if api.is_some_and(|e| e.permanent) {
                        "permanent"
                    } else {
                        "retry"
                    },
                    api.map_or(0, |e| e.retry_after_seconds),
                    String::new(),
                )
            }
        };
        self.finish(db, stop, &delivery, outcome, delay, &message_id)
            .await?;
        Ok(std::time::Duration::ZERO)
    }
    async fn finish(
        &self,
        db: &crate::spacetime::Database,
        stop: &CancellationToken,
        delivery: &Delivery,
        outcome: &str,
        delay: u32,
        message_id: &str,
    ) -> Result<()> {
        // Retry the receipt, never the send, while its database acknowledgement is uncertain.
        loop {
            match db
                .reducer(
                    "service_finish_notification",
                    json!([
                        delivery.id,
                        delivery.lease_token,
                        outcome,
                        delay,
                        message_id
                    ]),
                )
                .await
            {
                Ok(_) => return Ok(()),
                Err(_) if stop.is_cancelled() => return Ok(()),
                Err(error) => eprintln!("notification receipt: {error}"),
            }
            tokio::select! { _=stop.cancelled()=>return Ok(()), _=tokio::time::sleep(std::time::Duration::from_secs(1))=>{} }
        }
    }
}
fn t(lang: &str, key: &str, args: Vec<String>) -> String {
    Catalog.t(lang, key, &args)
}
fn add(
    items: &mut BTreeMap<i64, (u8, Recipient)>,
    reporter: i64,
    priority: u8,
    recipient: Recipient,
) {
    if recipient.user == reporter
        || items
            .get(&recipient.user)
            .is_some_and(|(p, _)| *p <= priority)
    {
        return;
    }
    items.insert(recipient.user, (priority, recipient));
}
fn overlap(a: &HashSet<String>, b: &HashSet<String>) -> f64 {
    if a.is_empty() || b.is_empty() {
        0.0
    } else {
        a.intersection(b).count() as f64 / a.len().min(b.len()) as f64
    }
}
fn fallback(name: &str, id: &str) -> String {
    if name.trim().is_empty() {
        id.into()
    } else {
        name.into()
    }
}
fn dump(value: &str) -> &str {
    if value.trim().is_empty() {
        "unknown"
    } else {
        value.trim()
    }
}
pub(super) fn split_dump(items: &[String], max: usize) -> Vec<String> {
    let max = if max == 0 { 3500 } else { max };
    let mut chunks = Vec::new();
    let mut current = Vec::new();
    for item in items {
        let mut remaining = trim_bytes(item.as_bytes());
        while !remaining.is_empty() {
            let cut = if remaining.len() <= max {
                remaining.len()
            } else {
                remaining[..max]
                    .iter()
                    .rposition(|b| *b == b'\n')
                    .filter(|at| *at >= max / 2)
                    .unwrap_or(max)
            };
            let part = trim_bytes(&remaining[..cut]);
            remaining = trim_bytes(&remaining[cut..]);
            if part.is_empty() {
                continue;
            }
            if current.is_empty() {
                current.extend_from_slice(part);
            } else if current.len() + 2 + part.len() <= max {
                current.extend_from_slice(b"\n\n");
                current.extend_from_slice(part);
            } else {
                chunks.push(go_lossy(&current));
                current.clear();
                current.extend_from_slice(part);
            }
        }
    }
    if !current.is_empty() {
        chunks.push(go_lossy(&current));
    }
    chunks
}
// Go's existing channel limit counts bytes, even when a boundary cuts a UTF-8
// character. Keep those bytes until batching ends, then match encoding/json's
// one replacement character per invalid byte.
fn trim_bytes(mut bytes: &[u8]) -> &[u8] {
    while !bytes.is_empty() {
        let prefix = match std::str::from_utf8(bytes) {
            Ok(text) => text,
            Err(error) => std::str::from_utf8(&bytes[..error.valid_up_to()]).unwrap(),
        };
        let Some(ch) = prefix.chars().next().filter(|ch| ch.is_whitespace()) else {
            break;
        };
        bytes = &bytes[ch.len_utf8()..];
    }
    while !bytes.is_empty() {
        let mut width = 0;
        for n in 1..=4.min(bytes.len()) {
            if let Ok(text) = std::str::from_utf8(&bytes[bytes.len() - n..])
                && let Some(ch) = text.chars().next()
                && ch.len_utf8() == n
                && ch.is_whitespace()
            {
                width = n;
                break;
            }
        }
        if width == 0 {
            break;
        }
        bytes = &bytes[..bytes.len() - width];
    }
    bytes
}
