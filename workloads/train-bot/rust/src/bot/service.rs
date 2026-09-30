use super::*;
use crate::{
    Result,
    reports::{self, Reports},
    ride::Rides,
    schedule::Schedule,
    state::State,
    time::Time,
};
use chrono::Duration;
use chrono_tz::Tz;
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};
use tokio_util::sync::CancellationToken;

#[derive(Clone, Default)]
pub(super) struct Session {
    pub flow: String,
    pub origin: String,
    pub query: String,
    pub offset: usize,
    pub updated: Time,
}
pub struct Bot {
    pub(super) client: Arc<Client>,
    pub(super) notifier: Arc<Notifier>,
    pub(super) state: Arc<State>,
    pub(super) schedules: Arc<Schedule>,
    pub(super) rides: Arc<Rides>,
    pub(super) reports: Arc<Reports>,
    pub(super) zone: Tz,
    poll_timeout: i64,
    pub(super) station_enabled: bool,
    pub(super) web: String,
    version: String,
    pub(super) sessions: Mutex<HashMap<i64, Session>>,
}
impl Bot {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        client: Arc<Client>,
        notifier: Arc<Notifier>,
        state: Arc<State>,
        schedules: Arc<Schedule>,
        rides: Arc<Rides>,
        reports: Arc<Reports>,
        zone: Tz,
        poll_timeout: i64,
        station_enabled: bool,
        web: String,
        version: String,
    ) -> Self {
        Self {
            client,
            notifier,
            state,
            schedules,
            rides,
            reports,
            zone,
            poll_timeout,
            station_enabled,
            web: web.trim().trim_end_matches('/').into(),
            version: format!("Bot {version}"),
            sessions: Mutex::new(HashMap::new()),
        }
    }
    pub async fn run(&self, stop: CancellationToken) -> Result<()> {
        tokio::select! {_=stop.cancelled()=>Ok(()),result=self.poll()=>result}
    }
    async fn poll(&self) -> Result<()> {
        self.configure().await;
        let mut offset = 0;
        loop {
            let updates = match self.client.updates(offset, self.poll_timeout).await {
                Ok(u) => u,
                Err(error) => {
                    eprintln!("get updates error: {error}");
                    tokio::time::sleep(std::time::Duration::from_secs(2)).await;
                    continue;
                }
            };
            for update in updates {
                if update.update_id >= offset {
                    offset = update.update_id.wrapping_add(1);
                }
                let id = update.update_id;
                if let Err(error) = self.handle_update(update).await {
                    eprintln!("handle update {id}: {error}");
                }
            }
            let now = Time::now();
            self.rides.cleanup(now);
            self.sessions
                .lock()
                .unwrap()
                .retain(|_, s| now - s.updated <= Duration::minutes(30));
        }
    }
    pub(super) async fn configure(&self) {
        if let Err(error)=self.client.commands(json!([{"command":"start","description":"Open vivi kontrole"},{"command":"menu","description":"Show vivi kontrole menu"},{"command":"help","description":"How to use the train app"}])).await{eprintln!("telegram setMyCommands error: {error}");}
        if !self.web.is_empty() && let Err(error)=self.client.menu(json!({"type":"web_app","text":"Open app","web_app":{"url":format!("{}/app",self.web)}})).await{eprintln!("telegram setChatMenuButton error: {error}");}
    }
    pub(super) async fn handle_update(&self, update: Update) -> Result<()> {
        if let Some(message) = update.message {
            self.message(message).await
        } else if let Some(callback) = update.callback_query {
            self.callback(callback).await
        } else {
            Ok(())
        }
    }
    async fn message(&self, message: Message) -> Result<()> {
        let Some(user) = &message.from else {
            return Ok(());
        };
        let lang = self.language(user.id).await;
        let text = message.text.trim();
        let command = normalize_message(text);
        let chat = message.chat.id;
        match command.as_str() {
            "/start" => {
                let mut rows = vec![
                    vec![self.btn(&lang, "onboarding_agree", "onboarding", "agree", &[])],
                    vec![self.btn(&lang, "onboarding_how", "onboarding", "how", &[])],
                ];
                self.app_row(&lang, &mut rows);
                if !self.web.is_empty() {
                    rows.push(vec![web_button(
                        self.t(&lang, "btn_open_incidents", vec![]),
                        format!("{}/incidents", self.web),
                    )]);
                }
                self.channel_row(&lang, &mut rows);
                return self
                    .send(chat, self.t(&lang, "start", vec![]), keyboard(rows))
                    .await;
            }
            "/incidents" => {
                return self
                    .send(
                        chat,
                        self.t(&lang, "incidents_unavailable", vec![]),
                        self.main_keyboard(&lang),
                    )
                    .await;
            }
            "/menu" => return self.open_app(chat, &lang).await,
            "/help" => {
                self.send(
                    chat,
                    self.t(&lang, "help", vec![]),
                    self.main_keyboard(&lang),
                )
                .await?;
                return self.open_app(chat, &lang).await;
            }
            "" => {
                return self
                    .send(
                        chat,
                        self.t(&lang, "main_prompt", vec![]),
                        self.main_keyboard(&lang),
                    )
                    .await;
            }
            "/info" | "ℹ️ Info" | "Info" => {
                return self
                    .send(
                        chat,
                        format!("{}\n{}", self.t(&lang, "info", vec![]), self.version.trim()),
                        self.main_keyboard(&lang),
                    )
                    .await;
            }
            "/health" => {
                return self
                    .send(chat, "ok".into(), self.main_keyboard(&lang))
                    .await;
            }
            _ => {}
        }
        if let Some(session) = self.session(user.id)
            && matches!(
                session.flow.as_str(),
                "station_text" | "route_origin_text" | "route_dest_text"
            )
        {
            return self
                .search_message(chat, user.id, &lang, text, &session.flow)
                .await;
        }
        match self.menu_action(text) {
            "open" | "report" => self.open_app(chat, &lang).await,
            "checkin" => {
                self.clear(user.id);
                let (text, kb) = self.route_entry(&lang)?;
                self.send(chat, text, kb).await
            }
            "ride" => self.route_status(chat, user.id, &lang).await,
            "settings" => self.settings(chat, user.id, &lang).await,
            "help" => {
                self.send(
                    chat,
                    self.t(&lang, "help", vec![]),
                    self.main_keyboard(&lang),
                )
                .await?;
                self.open_app(chat, &lang).await
            }
            _ => {
                self.send(
                    chat,
                    self.t(&lang, "main_prompt", vec![]),
                    self.main_keyboard(&lang),
                )
                .await
            }
        }
    }
    fn menu_action(&self, text: &str) -> &'static str {
        for (key, action) in [
            ("btn_open_app", "open"),
            ("btn_main_checkin", "checkin"),
            ("btn_main_my_ride", "ride"),
            ("btn_main_report", "report"),
            ("btn_main_settings", "settings"),
            ("btn_main_help", "help"),
        ] {
            if ["EN", "LV"]
                .iter()
                .any(|lang| self.t(lang, key, vec![]) == text.trim())
            {
                return action;
            }
        }
        ""
    }
    async fn callback(&self, cb: Callback) -> Result<()> {
        let Some(message) = cb.message.as_ref() else {
            return Ok(());
        };
        let lang = self.language(cb.from.id).await;
        let result = match CallbackData::parse(&cb.data) {
            Err(_) => {
                self.send(
                    message.chat.id,
                    self.t(&lang, "error_generic", vec![]),
                    Value::Null,
                )
                .await
            }
            Ok(data) => match data.scope.as_str() {
                "onboarding" if matches!(data.action.as_str(), "agree" | "how") => {
                    self.send(
                        message.chat.id,
                        self.t(
                            &lang,
                            if data.action == "agree" {
                                "main_prompt"
                            } else {
                                "how_it_works"
                            },
                            vec![],
                        ),
                        self.main_keyboard(&lang),
                    )
                    .await
                }
                "checkin" => self.checkin(&cb, &data, &lang).await,
                "status" if data.action == "view" => {
                    self.status(message.chat.id, data.arg(0), &lang).await
                }
                "report" => self.report(&cb, &data, &lang).await,
                "ride" => self.ride(&cb, &data, &lang).await,
                "settings" => self.settings_callback(&cb, &data, &lang).await,
                _ => Ok(()),
            },
        };
        let _ = self.client.answer(&cb.id, "", false).await;
        result
    }
    pub(super) fn t(&self, lang: &str, key: &str, args: Vec<String>) -> String {
        i18n::Catalog.t(lang, key, &args)
    }
    pub(super) fn clock(&self, time: Time) -> String {
        time.with_timezone(&self.zone).format("%H:%M").to_string()
    }
    pub(super) fn btn(
        &self,
        lang: &str,
        key: &str,
        scope: &str,
        action: &str,
        args: &[&str],
    ) -> Value {
        button(self.t(lang, key, vec![]), callback(scope, action, args))
    }
    pub(super) fn app_row(&self, lang: &str, rows: &mut Vec<Vec<Value>>) {
        if !self.web.is_empty() {
            rows.push(vec![web_button(
                self.t(lang, "btn_open_app", vec![]),
                format!("{}/app", self.web),
            )]);
        }
    }
    fn channel_row(&self, lang: &str, rows: &mut Vec<Vec<Value>>) {
        let link = self.t(lang, "link_reports_channel", vec![]);
        if !link.trim().is_empty() {
            rows.push(vec![url_button(
                self.t(lang, "btn_open_reports_channel", vec![]),
                link.trim(),
            )]);
        }
    }
    fn main_keyboard(&self, lang: &str) -> Value {
        main_keyboard(
            lang,
            &if self.web.is_empty() {
                String::new()
            } else {
                format!("{}/app", self.web)
            },
            "",
        )
    }
    async fn open_app(&self, chat: i64, lang: &str) -> Result<()> {
        let mut rows = Vec::new();
        self.app_row(lang, &mut rows);
        self.channel_row(lang, &mut rows);
        if rows.is_empty() {
            self.send(
                chat,
                self.t(lang, "main_prompt", vec![]),
                self.main_keyboard(lang),
            )
            .await
        } else {
            self.send(
                chat,
                self.t(lang, "open_app_prompt", vec![]),
                keyboard(rows),
            )
            .await
        }
    }
    pub(super) async fn send(&self, chat: i64, text: String, mut markup: Value) -> Result<()> {
        if markup.is_null() {
            markup = self.main_keyboard(&self.language(chat).await);
        }
        self.client.send(chat, text.trim(), markup, "").await
    }
    pub(super) async fn edit(&self, cb: &Callback, text: String, markup: Value) -> Result<()> {
        let Some(message) = &cb.message else {
            return Ok(());
        };
        match self
            .client
            .edit(
                message.chat.id,
                message.message_id,
                text.trim(),
                markup.clone(),
                "",
            )
            .await
        {
            Ok(()) => Ok(()),
            Err(error)
                if error
                    .to_string()
                    .to_lowercase()
                    .contains("message is not modified") =>
            {
                Ok(())
            }
            Err(_) => self.send(message.chat.id, text, markup).await,
        }
    }
    async fn language(&self, user: i64) -> String {
        self.state
            .settings(user)
            .await
            .map(|s| s.language)
            .unwrap_or_else(|_| "EN".into())
    }
    pub(super) fn clear(&self, user: i64) {
        self.sessions.lock().unwrap().remove(&user);
    }
    pub(super) fn session(&self, user: i64) -> Option<Session> {
        let mut sessions = self.sessions.lock().unwrap();
        if sessions
            .get(&user)
            .is_some_and(|s| Time::now() - s.updated > Duration::minutes(30))
        {
            sessions.remove(&user);
        }
        sessions.get(&user).cloned()
    }
    pub(super) fn set_flow(&self, user: i64, flow: &str) {
        let mut sessions = self.sessions.lock().unwrap();
        let session = sessions.entry(user).or_default();
        session.flow = flow.into();
        session.query.clear();
        session.offset = 0;
        session.updated = Time::now();
    }
    pub(super) fn set_origin(&self, user: i64, id: &str) {
        let mut sessions = self.sessions.lock().unwrap();
        let session = sessions.entry(user).or_default();
        session.origin = id.into();
        session.query.clear();
        session.offset = 0;
        session.updated = Time::now();
    }
    pub(super) fn origin(&self, user: i64) -> Option<String> {
        self.session(user)
            .and_then(|s| (!s.origin.trim().is_empty()).then_some(s.origin))
    }
    pub(super) fn notice(&self, lang: &str, text: String, now: Time) -> String {
        let access = self.schedules.access(now);
        if access.fallback_active && !access.effective_service_date.trim().is_empty() {
            let notice = self.t(
                lang,
                "schedule_fallback_notice",
                vec![access.effective_service_date],
            );
            if text.trim().is_empty() {
                notice
            } else {
                format!("{notice}\n\n{text}")
            }
        } else {
            text
        }
    }
    fn ago(&self, lang: &str, now: Time, at: Time) -> String {
        let minutes = (now - at).num_seconds() / 60;
        self.t(
            lang,
            if minutes <= 0 {
                "relative_now"
            } else if minutes == 1 {
                "relative_one_min"
            } else {
                "relative_many_mins"
            },
            if minutes > 1 {
                vec![minutes.to_string()]
            } else {
                vec![]
            },
        )
    }
    fn signal(&self, lang: &str, signal: &str) -> String {
        self.t(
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
    async fn settings(&self, chat: i64, user: i64, lang: &str) -> Result<()> {
        let settings = self.state.settings(user).await?;
        let text = [
            self.t(lang, "settings_title", vec![]),
            self.t(
                lang,
                if settings.alerts_enabled {
                    "alerts_on"
                } else {
                    "alerts_off"
                },
                vec![],
            ),
            self.t(
                lang,
                if settings.alert_style == "DISCREET" {
                    "style_discreet"
                } else {
                    "style_detailed"
                },
                vec![],
            ),
            self.t(
                lang,
                if settings.language == "LV" {
                    "lang_lv"
                } else {
                    "lang_en"
                },
                vec![],
            ),
        ]
        .join("\n");
        let mut rows = vec![
            vec![self.btn(
                lang,
                if settings.alerts_enabled {
                    "btn_settings_disable_alerts"
                } else {
                    "btn_settings_enable_alerts"
                },
                "settings",
                "alerts",
                &[],
            )],
            vec![self.btn(lang, "btn_settings_toggle_style", "settings", "style", &[])],
            vec![
                button("LV", callback("settings", "lang", &["lv"])),
                button("EN", callback("settings", "lang", &["en"])),
            ],
        ];
        self.channel_row(lang, &mut rows);
        self.send(chat, text, keyboard(rows)).await
    }
    async fn settings_callback(
        &self,
        cb: &Callback,
        data: &CallbackData,
        lang: &str,
    ) -> Result<()> {
        let settings = self.state.settings(cb.from.id).await?;
        let chat = cb.message.as_ref().unwrap().chat.id;
        match data.action.as_str() {
            "alerts" => {
                self.state
                    .set_alerts(cb.from.id, !settings.alerts_enabled)
                    .await?
            }
            "style" => {
                self.state.toggle_style(cb.from.id).await?;
            }
            "lang" => {
                let lang = if data.arg(0).eq_ignore_ascii_case("lv") {
                    "LV"
                } else {
                    "EN"
                };
                self.state.set_language(cb.from.id, lang).await?;
                self.settings(chat, cb.from.id, lang).await?;
                return self
                    .send(chat, self.t(lang, "settings_updated", vec![]), Value::Null)
                    .await;
            }
            _ => {}
        }
        self.settings(chat, cb.from.id, lang).await
    }
    async fn my_ride(&self, chat: i64, user: i64, lang: &str) -> Result<()> {
        let now = Time::now();
        let Some(active) = self.state.active_check_in(user, now).await? else {
            let mut rows = vec![vec![self.btn(
                lang,
                "btn_start_checkin",
                "checkin",
                "start",
                &[],
            )]];
            self.app_row(lang, &mut rows);
            return self
                .send(chat, self.t(lang, "my_ride_none", vec![]), keyboard(rows))
                .await;
        };
        let Some(train) = self.schedules.train(&active.train_instance_id)? else {
            return self
                .send(chat, self.t(lang, "not_found", vec![]), Value::Null)
                .await;
        };
        let status = self.reports.status(&train.id, now).await?;
        let riders = self
            .state
            .active_check_in_users(&train.id, now)
            .await?
            .len();
        let mut lines = vec![
            self.t(
                lang,
                "my_ride_title",
                vec![
                    train.from_station,
                    train.to_station,
                    self.clock(train.departure_at),
                ],
            ),
            self.t(lang, "ride_riders", vec![riders.to_string()]),
        ];
        lines.push(match status.last_report_at {
            Some(at) if status.state != "NO_REPORTS" => {
                self.t(lang, "ride_last", vec![self.ago(lang, now, at)])
            }
            _ => self.t(lang, "ride_no_reports", vec![]),
        });
        lines.push(self.t(
            lang,
            "auto_checkout",
            vec![self.clock(active.auto_checkout_at)],
        ));
        let mut rows = vec![
            vec![self.btn(lang, "btn_report_inspection", "ride", "report", &[])],
            vec![self.btn(lang, "btn_refresh", "ride", "refresh", &[])],
            vec![self.btn(lang, "btn_mute_30m", "ride", "mute", &["30", &train.id])],
            vec![self.btn(lang, "btn_checkout", "ride", "checkout", &[])],
        ];
        self.app_row(lang, &mut rows);
        self.send(
            chat,
            self.notice(lang, lines.join("\n"), now),
            keyboard(rows),
        )
        .await
    }
    async fn report_prompt(&self, chat: i64, user: i64, lang: &str) -> Result<()> {
        let active = self.state.active_check_in(user, Time::now()).await?;
        let (mut rows, key) = if active.is_none() {
            (
                vec![vec![self.btn(
                    lang,
                    "btn_start_checkin",
                    "checkin",
                    "start",
                    &[],
                )]],
                "report_requires_checkin",
            )
        } else {
            (
                vec![
                    vec![self.btn(
                        lang,
                        "btn_report_started",
                        "report",
                        "type",
                        &["INSPECTION_STARTED"],
                    )],
                    vec![self.btn(
                        lang,
                        "btn_report_in_car",
                        "report",
                        "type",
                        &["INSPECTION_IN_MY_CAR"],
                    )],
                    vec![self.btn(
                        lang,
                        "btn_report_ended",
                        "report",
                        "type",
                        &["INSPECTION_ENDED"],
                    )],
                    vec![self.btn(lang, "btn_cancel", "ride", "refresh", &[])],
                ],
                "report_prompt",
            )
        };
        self.app_row(lang, &mut rows);
        self.send(chat, self.t(lang, key, vec![]), keyboard(rows))
            .await
    }
    async fn report(&self, cb: &Callback, data: &CallbackData, lang: &str) -> Result<()> {
        let now = Time::now();
        let chat = cb.message.as_ref().unwrap().chat.id;
        let Some(active) = self.state.active_check_in(cb.from.id, now).await? else {
            let mut rows = vec![vec![self.btn(
                lang,
                "btn_start_checkin",
                "checkin",
                "start",
                &[],
            )]];
            self.app_row(lang, &mut rows);
            return self
                .send(
                    chat,
                    self.t(lang, "report_requires_checkin", vec![]),
                    keyboard(rows),
                )
                .await;
        };
        match data.action.as_str() {
            "type" => {
                let Some(signal) = reports::parse_signal(data.arg(0)) else {
                    return self
                        .send(chat, self.t(lang, "error_generic", vec![]), Value::Null)
                        .await;
                };
                let Some(train) = self.schedules.train(&active.train_instance_id)? else {
                    return self
                        .send(chat, self.t(lang, "not_found", vec![]), Value::Null)
                        .await;
                };
                self.send(
                    chat,
                    self.t(
                        lang,
                        "report_confirm",
                        vec![
                            train.from_station,
                            train.to_station,
                            self.clock(train.departure_at),
                            self.signal(lang, &signal),
                        ],
                    ),
                    keyboard(vec![
                        vec![self.btn(
                            lang,
                            "btn_confirm",
                            "report",
                            "confirm",
                            &[&train.id, &signal],
                        )],
                        vec![self.btn(lang, "btn_back", "ride", "report", &[])],
                    ]),
                )
                .await
            }
            "confirm" => {
                let Some(signal) = reports::parse_signal(data.arg(1)) else {
                    return self
                        .send(chat, self.t(lang, "error_generic", vec![]), Value::Null)
                        .await;
                };
                if data.arg(0).is_empty() || data.arg(0) != active.train_instance_id {
                    return self
                        .send(
                            chat,
                            self.t(lang, "report_requires_checkin", vec![]),
                            Value::Null,
                        )
                        .await;
                }
                let result = self
                    .reports
                    .submit_report(cb.from.id, &active.train_instance_id, &signal, now)
                    .await?;
                if result.deduped {
                    return self
                        .send(chat, self.t(lang, "report_deduped", vec![]), Value::Null)
                        .await;
                }
                if result.cooldown_remaining > 0 {
                    return self
                        .send(
                            chat,
                            self.t(
                                lang,
                                "report_cooldown",
                                vec![
                                    (result.cooldown_remaining / 60_000_000_000)
                                        .max(1)
                                        .to_string(),
                                ],
                            ),
                            Value::Null,
                        )
                        .await;
                }
                if result.accepted {
                    if let Err(error) = self
                        .send(chat, self.t(lang, "report_sent", vec![]), Value::Null)
                        .await
                    {
                        eprintln!("send ack failed: {error}");
                    }
                    let mut payload = RideAlertPayload {
                        train_id: active.train_instance_id,
                        signal,
                        reported_at: now,
                        reporter_id: cb.from.id,
                        ..Default::default()
                    };
                    if let Some(train) = self.schedules.train(&payload.train_id)? {
                        payload.from_station = train.from_station;
                        payload.to_station = train.to_station;
                        payload.departure_at = train.departure_at;
                        payload.arrival_at = train.arrival_at;
                    }
                    if let Err(error) = self.notifier.dispatch_ride_alert(payload, now).await {
                        eprintln!("notify users failed: {error}");
                    }
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }
    async fn ride(&self, cb: &Callback, data: &CallbackData, lang: &str) -> Result<()> {
        let chat = cb.message.as_ref().unwrap().chat.id;
        match data.action.as_str() {
            "report" => self.report_prompt(chat, cb.from.id, lang).await,
            "refresh" => self.my_ride(chat, cb.from.id, lang).await,
            "mute" => {
                let minutes = data
                    .arg(0)
                    .parse::<i64>()
                    .ok()
                    .filter(|m| *m > 0)
                    .unwrap_or(30);
                let now = Time::now();
                let train = if !data.arg(1).trim().is_empty() {
                    data.arg(1).trim().into()
                } else if let Some(active) = self.state.active_check_in(cb.from.id, now).await? {
                    active.train_instance_id
                } else {
                    return self
                        .send(
                            chat,
                            self.t(lang, "mute_requires_train", vec![]),
                            Value::Null,
                        )
                        .await;
                };
                let duration = Duration::nanoseconds(minutes.wrapping_mul(60_000_000_000));
                self.state
                    .set_mute(cb.from.id, &train, now + duration)
                    .await?;
                self.send(chat, self.t(lang, "muted_30m", vec![]), Value::Null)
                    .await
            }
            "checkout" => {
                self.rides.checkout(cb.from.id, Time::now()).await?;
                self.send(
                    chat,
                    self.t(lang, "checked_out", vec![]),
                    keyboard(vec![vec![self.btn(lang, "btn_undo", "ride", "undo", &[])]]),
                )
                .await
            }
            "undo" => {
                let restored = self.rides.undo(cb.from.id, Time::now()).await?;
                self.send(
                    chat,
                    self.t(
                        lang,
                        if restored {
                            "undo_checkout_restored"
                        } else {
                            "undo_checkout_expired"
                        },
                        vec![],
                    ),
                    Value::Null,
                )
                .await
            }
            _ => Ok(()),
        }
    }
    async fn status(&self, chat: i64, train_id: &str, lang: &str) -> Result<()> {
        let now = Time::now();
        let Some(train) = self.schedules.train(train_id)? else {
            return self
                .send(chat, self.t(lang, "not_found", vec![]), Value::Null)
                .await;
        };
        let status = self.reports.status(train_id, now).await?;
        let riders = self.state.active_check_in_users(train_id, now).await?.len();
        let timeline = self
            .reports
            .timeline(train_id, 5)
            .await?
            .unwrap_or_default();
        let status_text = match status.state.as_str() {
            "NO_REPORTS" => self.t(lang, "status_no_reports", vec![]),
            "MIXED_REPORTS" => self.t(lang, "status_mixed", vec![]),
            _ => status
                .last_report_at
                .map(|at| self.t(lang, "status_last", vec![self.ago(lang, now, at)]))
                .unwrap_or_else(|| self.t(lang, "status_no_reports", vec![])),
        };
        let mut lines = vec![
            self.t(
                lang,
                "status_view_title",
                vec![
                    train.from_station,
                    train.to_station,
                    self.clock(train.departure_at),
                ],
            ),
            self.t(lang, "ride_riders", vec![riders.to_string()]),
            status_text,
            self.t(lang, "status_recent_events", vec![]),
        ];
        if timeline.is_empty() {
            lines.push(self.t(lang, "status_no_recent_events", vec![]));
        }
        for event in timeline {
            lines.push(self.t(
                lang,
                "status_event_line",
                vec![
                    self.clock(event.at),
                    self.signal(lang, &event.signal),
                    event.count.to_string(),
                ],
            ));
        }
        let mut rows = vec![
            vec![self.btn(lang, "btn_checkin_confirm", "checkin", "train", &[train_id])],
            vec![self.btn(lang, "btn_report_inspection", "ride", "report", &[])],
            vec![self.btn(lang, "btn_refresh", "status", "view", &[train_id])],
        ];
        self.app_row(lang, &mut rows);
        self.send(
            chat,
            self.notice(lang, lines.join("\n"), now),
            keyboard(rows),
        )
        .await
    }
}
pub(super) fn normalize_message(text: &str) -> String {
    let text = text.trim();
    let first = text.split_whitespace().next().unwrap_or_default();
    if !first.starts_with('/') {
        text.into()
    } else {
        first.split('@').next().unwrap_or_default().into()
    }
}
