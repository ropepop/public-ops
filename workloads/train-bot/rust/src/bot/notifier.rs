use super::{Client, button, callback, i18n::Catalog, keyboard, web_button};
use crate::domain::go_lossy;
use crate::{Result, cache::ScheduleCache, domain::*, state::State, time::Time};
use chrono::Duration;
use chrono_tz::Tz;
use serde_json::Value;
use std::{
    collections::{BTreeMap, HashSet},
    sync::{Arc, Mutex},
};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

#[derive(Clone, Debug, Default)]
pub struct RideAlertPayload {
    pub train_id: String,
    pub from_station: String,
    pub to_station: String,
    pub departure_at: Time,
    pub arrival_at: Time,
    pub signal: String,
    pub reported_at: Time,
    pub reporter_id: i64,
}
#[derive(Clone, Debug, Default)]
struct SightingPayload {
    station_id: String,
    station_name: String,
    destination: String,
    train: RideAlertPayload,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
enum Audience {
    #[default]
    Exact,
    Corridor,
    Saved,
    Route,
    Nearby,
}
#[derive(Clone, Debug, Default)]
struct Recipient {
    user: i64,
    audience: Audience,
    train: TrainInstance,
    favorite_from: String,
    favorite_to: String,
    route: String,
}
struct Corridor {
    train: TrainInstance,
    stops: HashSet<String>,
}
pub struct Notifier {
    client: Arc<Client>,
    state: Arc<State>,
    cache: Arc<ScheduleCache>,
    zone: Tz,
    web: String,
    dump_chat: i64,
    dump_tx: mpsc::Sender<String>,
    dump_rx: Mutex<Option<mpsc::Receiver<String>>>,
}
impl Notifier {
    pub fn new(
        client: Arc<Client>,
        state: Arc<State>,
        cache: Arc<ScheduleCache>,
        zone: Tz,
        web: String,
        dump_chat: i64,
    ) -> Self {
        let (dump_tx, dump_rx) = mpsc::channel(256);
        Self {
            client,
            state,
            cache,
            zone,
            web: web.trim().trim_end_matches('/').into(),
            dump_chat,
            dump_tx,
            dump_rx: Mutex::new(Some(dump_rx)),
        }
    }
    pub async fn run(&self, stop: CancellationToken) -> Result<()> {
        let mut queue = self
            .dump_rx
            .lock()
            .unwrap()
            .take()
            .ok_or("report dump already running")?;
        let mut ticker = tokio::time::interval_at(
            tokio::time::Instant::now() + std::time::Duration::from_secs(1),
            std::time::Duration::from_secs(1),
        );
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        let mut items = Vec::new();
        let mut messages = std::collections::VecDeque::new();
        loop {
            tokio::select! {
                _=stop.cancelled()=>return Ok(()),
                Some(item)=queue.recv()=>{if !item.trim().is_empty(){items.push(item);}},
                _=ticker.tick()=>{
                    while let Ok(item)=queue.try_recv(){if !item.trim().is_empty(){items.push(item);}}
                    if self.dump_chat==0{items.clear();messages.clear();continue;}
                    if messages.is_empty()&&!items.is_empty(){messages=split_dump(&items,3500).into();items.clear();}
                    if let Some(message)=messages.pop_front(){
                        tokio::select!{_=stop.cancelled()=>return Ok(()),result=self.client.send(self.dump_chat,&message,Value::Null,"")=>{if let Err(error)=result{eprintln!("report dump send failed: {error}");}}}
                    }
                }
            }
        }
    }
    fn enqueue(&self, item: String) {
        if self.dump_chat != 0 && !item.trim().is_empty() && self.dump_tx.try_send(item).is_err() {
            eprintln!("report dump queue full, dropping batch item");
        }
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
    async fn send_ride(
        &self,
        p: &RideAlertPayload,
        recipients: Vec<Recipient>,
        now: Time,
    ) -> Result<()> {
        for r in recipients {
            if !r.train.id.is_empty()
                && self
                    .state
                    .is_muted(r.user, &r.train.id, now)
                    .await
                    .unwrap_or(true)
            {
                continue;
            }
            let Ok(settings) = self.state.settings(r.user).await else {
                continue;
            };
            if !settings.alerts_enabled {
                continue;
            }
            let text = if settings.alert_style == "DETAILED" {
                self.ride_text(&settings.language, p, &r, now)
            } else {
                t(&settings.language, "alert_discreet", vec![])
            };
            let markup = if matches!(r.audience, Audience::Exact) {
                self.alert_keyboard(&settings.language, &p.train_id)
            } else {
                self.app_keyboard(&settings.language)
            };
            let _ = self.client.send(r.user, &text, markup, "").await;
        }
        Ok(())
    }
    async fn send_sighting(
        &self,
        p: &SightingPayload,
        recipients: Vec<Recipient>,
        now: Time,
    ) -> Result<()> {
        for r in recipients {
            if r.user == p.train.reporter_id {
                continue;
            }
            if !r.train.id.is_empty()
                && self
                    .state
                    .is_muted(r.user, &r.train.id, now)
                    .await
                    .unwrap_or(true)
            {
                continue;
            }
            let Ok(settings) = self.state.settings(r.user).await else {
                continue;
            };
            if !settings.alerts_enabled {
                continue;
            }
            let text = if settings.alert_style == "DETAILED" {
                self.sighting_text(&settings.language, p, &r, now)
            } else {
                t(
                    &settings.language,
                    "station_sighting_alert_discreet",
                    vec![],
                )
            };
            let markup = if r.train.id.trim().is_empty() {
                self.app_keyboard(&settings.language)
            } else {
                self.alert_keyboard(&settings.language, &r.train.id)
            };
            if let Err(error) = self.client.send(r.user, &text, markup, "").await {
                eprintln!("notify station sighting failed: {error}");
            }
        }
        Ok(())
    }
    pub async fn dispatch_ride_alert(
        &self,
        mut payload: RideAlertPayload,
        now: Time,
    ) -> Result<()> {
        if let Ok(Some(source)) = self.cache.train(&payload.train_id) {
            if payload.from_station.trim().is_empty() {
                payload.from_station = source.from_station;
            }
            if payload.to_station.trim().is_empty() {
                payload.to_station = source.to_station;
            }
            if payload.departure_at.is_zero() {
                payload.departure_at = source.departure_at;
            }
            if payload.arrival_at.is_zero() {
                payload.arrival_at = source.arrival_at;
            }
        }
        let corridor = self.corridors(&payload.train_id, payload.departure_at)?;
        let stops = self.stops(&payload.train_id)?;
        let mut recipients = BTreeMap::new();
        let source = TrainInstance {
            id: payload.train_id.clone(),
            from_station: payload.from_station.clone(),
            to_station: payload.to_station.clone(),
            departure_at: payload.departure_at,
            ..Default::default()
        };
        for user in self
            .state
            .active_check_in_users(&payload.train_id, now)
            .await?
        {
            add(
                &mut recipients,
                payload.reporter_id,
                0,
                Recipient {
                    user,
                    audience: Audience::Exact,
                    train: source.clone(),
                    ..Default::default()
                },
            );
        }
        if !corridor.is_empty() {
            for item in &corridor {
                if item.train.id == payload.train_id {
                    continue;
                }
                for user in self
                    .state
                    .active_check_in_users(&item.train.id, now)
                    .await?
                {
                    add(
                        &mut recipients,
                        payload.reporter_id,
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
            for favorite in self.state.all_favorites().await? {
                if favorite_matches(&favorite, &corridor) {
                    add(
                        &mut recipients,
                        payload.reporter_id,
                        4,
                        Recipient {
                            user: favorite.user_id,
                            audience: Audience::Saved,
                            favorite_from: fallback(
                                &favorite.from_station_name,
                                &favorite.from_station_id,
                            ),
                            favorite_to: fallback(
                                &favorite.to_station_name,
                                &favorite.to_station_id,
                            ),
                            ..Default::default()
                        },
                    );
                }
            }
        }
        if !stops.is_empty() {
            for route in self.state.route_check_ins(now).await? {
                if overlap(&route_stops(&route), &stops) >= 0.75 {
                    add(
                        &mut recipients,
                        payload.reporter_id,
                        3,
                        Recipient {
                            user: route.user_id,
                            audience: Audience::Route,
                            route: fallback(&route.route_name, &route.route_id),
                            ..Default::default()
                        },
                    );
                }
            }
        }
        self.send_ride(
            &payload,
            recipients.into_values().map(|(_, r)| r).collect(),
            now,
        )
        .await?;
        self.enqueue(format!("Pārbaudes ziņojums | {}\nVilciena ID: {}\nMaršruts: {} -> {}\nLaiki: {} -> {}\nSignāls: {}",self.stamp(payload.reported_at),dump(&payload.train_id),dump(&payload.from_station),dump(&payload.to_station),self.dump_clock(payload.departure_at),self.dump_clock(payload.arrival_at),self.signal("LV",&payload.signal)));
        Ok(())
    }
    pub async fn dispatch_station_sighting(&self, event: StationSighting, now: Time) -> Result<()> {
        let mut payload = SightingPayload {
            station_id: event.station_id.clone(),
            station_name: fallback(&event.station_name, &event.station_id),
            destination: event.destination_station_name.clone(),
            train: RideAlertPayload {
                train_id: event.matched_train_instance_id.clone().unwrap_or_default(),
                reported_at: event.created_at,
                reporter_id: event.user_id,
                ..Default::default()
            },
        };
        let mut recipients = BTreeMap::new();
        if !payload.train.train_id.is_empty() {
            if let Ok(Some(train)) = self.cache.train(&payload.train.train_id) {
                payload.train.from_station = train.from_station.clone();
                payload.train.to_station = train.to_station.clone();
                payload.train.departure_at = train.departure_at;
                payload.train.arrival_at = train.arrival_at;
                if payload.destination.trim().is_empty() {
                    payload.destination = train.to_station.clone();
                }
                for user in self.state.active_check_in_users(&train.id, now).await? {
                    add(
                        &mut recipients,
                        event.user_id,
                        0,
                        Recipient {
                            user,
                            audience: Audience::Exact,
                            train: train.clone(),
                            ..Default::default()
                        },
                    );
                }
                let corridor = self.corridors(&train.id, train.departure_at)?;
                if !corridor.is_empty() {
                    let filtered: Vec<_> = corridor
                        .into_iter()
                        .filter(|item| {
                            event.station_id.trim().is_empty()
                                || item.stops.contains(&event.station_id)
                        })
                        .collect();
                    for item in &filtered {
                        if item.train.id == train.id {
                            continue;
                        }
                        for user in self
                            .state
                            .active_check_in_users(&item.train.id, now)
                            .await?
                        {
                            add(
                                &mut recipients,
                                event.user_id,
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
                    for favorite in self.state.all_favorites().await? {
                        if favorite_matches(&favorite, &filtered) {
                            add(
                                &mut recipients,
                                event.user_id,
                                4,
                                Recipient {
                                    user: favorite.user_id,
                                    audience: Audience::Saved,
                                    favorite_from: fallback(
                                        &favorite.from_station_name,
                                        &favorite.from_station_id,
                                    ),
                                    favorite_to: fallback(
                                        &favorite.to_station_name,
                                        &favorite.to_station_id,
                                    ),
                                    ..Default::default()
                                },
                            );
                        }
                    }
                }
                let stops = self.stops(&train.id)?;
                if !stops.is_empty() {
                    for route in self.state.route_check_ins(now).await? {
                        if overlap(&route_stops(&route), &stops) >= 0.75 {
                            add(
                                &mut recipients,
                                event.user_id,
                                3,
                                Recipient {
                                    user: route.user_id,
                                    audience: Audience::Route,
                                    route: fallback(&route.route_name, &route.route_id),
                                    ..Default::default()
                                },
                            );
                        }
                    }
                }
            }
        } else {
            let date = now.with_timezone(&self.zone).format("%Y-%m-%d").to_string();
            for item in self.cache.station_window(
                &date,
                &event.station_id,
                now - Duration::minutes(30),
                now + Duration::minutes(30),
            )? {
                for user in self
                    .state
                    .active_check_in_users(&item.train.id, now)
                    .await?
                {
                    add(
                        &mut recipients,
                        event.user_id,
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
        if !event.station_id.trim().is_empty() {
            for route in self.state.route_check_ins(now).await? {
                if route_stops(&route).contains(event.station_id.trim()) {
                    add(
                        &mut recipients,
                        event.user_id,
                        3,
                        Recipient {
                            user: route.user_id,
                            audience: Audience::Route,
                            route: fallback(&route.route_name, &route.route_id),
                            ..Default::default()
                        },
                    );
                }
            }
        }
        self.send_sighting(
            &payload,
            recipients.into_values().map(|(_, r)| r).collect(),
            now,
        )
        .await?;
        let mut lines = vec![
            format!(
                "Perona novērojums | {}",
                self.stamp(payload.train.reported_at)
            ),
            format!(
                "Stacija: {} ({})",
                dump(&payload.station_name),
                dump(&payload.station_id)
            ),
        ];
        if event.destination_station_id.is_some() || !payload.destination.trim().is_empty() {
            lines.push(format!(
                "Galamērķis: {} ({})",
                dump(&payload.destination),
                dump(event.destination_station_id.as_deref().unwrap_or_default())
            ));
        }
        if !payload.train.train_id.is_empty() {
            lines.extend([
                format!(
                    "Atbilstošais vilciena ID: {}",
                    dump(&payload.train.train_id)
                ),
                format!(
                    "Atbilstošais maršruts: {} -> {}",
                    dump(&payload.train.from_station),
                    dump(&payload.train.to_station)
                ),
                format!(
                    "Atbilstošie laiki: {} -> {}",
                    self.dump_clock(payload.train.departure_at),
                    self.dump_clock(payload.train.arrival_at)
                ),
            ]);
        }
        self.enqueue(lines.join("\n"));
        Ok(())
    }
    fn stops(&self, train: &str) -> Result<HashSet<String>> {
        Ok(self
            .cache
            .stops(train)?
            .into_iter()
            .filter_map(|s| {
                let id = s.station_id.trim();
                if id.is_empty() {
                    None
                } else {
                    Some(id.to_owned())
                }
            })
            .collect())
    }
    fn corridors(&self, id: &str, departure: Time) -> Result<Vec<Corridor>> {
        let mut date = departure
            .with_timezone(&self.zone)
            .format("%Y-%m-%d")
            .to_string();
        if date == "0001-01-01" {
            date.clear();
        }
        if let Some(train) = self.cache.train(id)?
            && !train.service_date.trim().is_empty()
        {
            date = train.service_date;
        }
        if date.trim().is_empty() {
            return Ok(Vec::new());
        }
        let stops = self.stops(id)?;
        if stops.is_empty() {
            return Ok(Vec::new());
        }
        let mut items = Vec::new();
        for train in self.cache.trains(&date)? {
            let candidate = self.stops(&train.id)?;
            if candidate.is_empty() {
                if train.id == id {
                    items.push(Corridor {
                        train,
                        stops: stops.clone(),
                    });
                }
            } else if overlap(&stops, &candidate) >= 0.8 {
                items.push(Corridor {
                    train,
                    stops: candidate,
                });
            }
        }
        Ok(items)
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
fn route_stops(route: &RouteCheckIn) -> HashSet<String> {
    route
        .station_ids
        .iter()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect()
}
fn overlap(a: &HashSet<String>, b: &HashSet<String>) -> f64 {
    if a.is_empty() || b.is_empty() {
        0.0
    } else {
        a.intersection(b).count() as f64 / a.len().min(b.len()) as f64
    }
}
fn favorite_matches(favorite: &FavoriteRoute, items: &[Corridor]) -> bool {
    let from = favorite.from_station_id.trim();
    let to = favorite.to_station_id.trim();
    !from.is_empty()
        && !to.is_empty()
        && items
            .iter()
            .any(|item| item.stops.contains(from) && item.stops.contains(to))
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
