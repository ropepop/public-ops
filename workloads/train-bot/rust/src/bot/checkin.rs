use super::*;
use crate::{Result, domain::*, time::Time};
use chrono::Duration;
use std::collections::HashSet;

const STATION: &str = "station_text";
const ORIGIN: &str = "route_origin_text";
const DESTINATION: &str = "route_dest_text";
type View = (String, Value);

impl Bot {
    pub(super) async fn checkin(
        &self,
        cb: &Callback,
        data: &CallbackData,
        lang: &str,
    ) -> Result<()> {
        let user = cb.from.id;
        let chat = cb.message.as_ref().unwrap().chat.id;
        let view = match data.action.as_str() {
            "start" | "menu" => {
                self.clear(user);
                self.route_entry(lang)?
            }
            "route_pick" | "route_watch" => {
                let route = if data.arg(0).trim().is_empty() {
                    None
                } else {
                    self.routes()?
                        .into_iter()
                        .find(|route| route.id == data.arg(0).trim())
                };
                if let Some(route) = route {
                    if data.action == "route_pick" {
                        let mut rows = Vec::new();
                        for (key, minutes) in [
                            ("btn_route_checkin_2h", "120"),
                            ("btn_route_checkin_4h", "240"),
                            ("btn_route_checkin_8h", "480"),
                        ] {
                            rows.push(vec![self.btn(
                                lang,
                                key,
                                "checkin",
                                "route_watch",
                                &[&route.id, minutes],
                            )]);
                        }
                        rows.push(vec![self.btn(lang, "btn_back", "checkin", "start", &[])]);
                        self.app_row(lang, &mut rows);
                        (
                            format!(
                                "{}\n{}",
                                route.name,
                                self.t(lang, "route_checkin_prompt", vec![])
                            ),
                            keyboard(rows),
                        )
                    } else {
                        let minutes = data.arg(1).trim().parse::<i64>().unwrap_or(0);
                        let minutes = if minutes <= 0 {
                            120
                        } else {
                            minutes.clamp(30, 480)
                        };
                        let now = Time::now();
                        let expires = now + Duration::minutes(minutes);
                        self.state
                            .set_route_check_in(
                                user,
                                &route.id,
                                &route.name,
                                &route.station_ids,
                                now,
                                expires,
                            )
                            .await?;
                        (
                            self.t(
                                lang,
                                "route_checkin_started",
                                vec![route.name, self.clock(expires)],
                            ),
                            self.route_status_keyboard(lang),
                        )
                    }
                } else {
                    (
                        self.t(lang, "not_found", vec![]),
                        self.route_status_keyboard(lang),
                    )
                }
            }
            "route_checkout" => {
                self.state.route_checkout(user).await?;
                (
                    self.t(lang, "route_checkin_checked_out", vec![]),
                    self.route_status_keyboard(lang),
                )
            }
            "cancel" => {
                self.clear(user);
                (self.t(lang, "main_prompt", vec![]), Value::Null)
            }
            "prompt_station" | "station_page" | "station_search" => {
                self.prompt(user, lang, STATION)?
            }
            "prompt_route_origin" | "route_origin_page" | "route_origin_search" => {
                self.prompt(user, lang, ORIGIN)?
            }
            "prompt_route_dest" | "route_dest_page" | "route_dest_search" => {
                self.prompt(user, lang, DESTINATION)?
            }
            "retry" => self.prompt(
                user,
                lang,
                match data.arg(0).trim() {
                    STATION => STATION,
                    DESTINATION => DESTINATION,
                    _ => ORIGIN,
                },
            )?,
            "results_page" => self.search_page(user, lang, index(data.arg(0)))?,
            "find" => match data.arg(0) {
                "time" => self.window_picker(lang),
                "station" if !self.station_enabled => (
                    self.t(lang, "station_checkin_disabled", vec![]),
                    Value::Null,
                ),
                "station" => self.prompt(user, lang, STATION)?,
                "search" => self.prompt(user, lang, ORIGIN)?,
                "favorites" => self.favorites(user, lang).await?,
                _ => {
                    self.clear(user);
                    self.route_entry(lang)?
                }
            },
            "window" | "window_page" => self.window_trains(
                lang,
                data.arg(0),
                if data.action == "window" {
                    0
                } else {
                    index(data.arg(1))
                },
            )?,
            "station" | "station_train_page" => self.station_trains(
                lang,
                data.arg(0),
                if data.action == "station" {
                    0
                } else {
                    index(data.arg(1))
                },
            )?,
            "train" | "station_train" | "route_train" => {
                let route_origin = if data.action == "route_train" {
                    match self.origin(user) {
                        Some(id) => Some(id),
                        None => {
                            let (text, kb) = self.prompt(user, lang, ORIGIN)?;
                            return self.edit(cb, text, kb).await;
                        }
                    }
                } else {
                    None
                };
                let Some(train) = self.schedules.train(data.arg(0))? else {
                    let text = self.t(lang, "not_found", vec![]);
                    return if data.action == "route_train" {
                        self.edit(cb, text, Value::Null).await
                    } else {
                        self.send(chat, text, Value::Null).await
                    };
                };
                let station = if data.action == "station_train" {
                    if !self.schedules.cache.has_stops(&train.id)? {
                        return self
                            .send(
                                chat,
                                self.t(lang, "station_flow_unavailable", vec![]),
                                Value::Null,
                            )
                            .await;
                    }
                    let Some(station) = self.schedules.cache.station(data.arg(1))? else {
                        return self
                            .send(chat, self.t(lang, "not_found", vec![]), Value::Null)
                            .await;
                    };
                    Some(station)
                } else {
                    None
                };
                let boarding = station
                    .as_ref()
                    .map(|s| s.id.as_str())
                    .or(route_origin.as_deref());
                self.state
                    .check_in(
                        user,
                        &train.id,
                        boarding,
                        Time::now(),
                        train.arrival_at + Duration::minutes(10),
                    )
                    .await?;
                self.clear(user);
                let mut args = vec![
                    train.from_station,
                    train.to_station,
                    self.clock(train.departure_at),
                ];
                let key = if let Some(station) = station {
                    args.insert(0, station.name);
                    "checked_in_station"
                } else {
                    "checked_in"
                };
                (
                    self.t(lang, key, args),
                    keyboard(vec![
                        vec![self.btn(lang, "btn_open_my_ride", "ride", "refresh", &[])],
                        vec![self.btn(lang, "btn_report_inspection", "ride", "report", &[])],
                    ]),
                )
            }
            "route_origin" => {
                self.set_origin(user, data.arg(0));
                self.prompt(user, lang, DESTINATION)?
            }
            "route_dest" | "route_page" => {
                if self.origin(user).is_none() {
                    self.prompt(user, lang, ORIGIN)?
                } else {
                    self.route_trains(
                        user,
                        lang,
                        data.arg(0),
                        if data.action == "route_dest" {
                            0
                        } else {
                            index(data.arg(1))
                        },
                    )
                    .await?
                }
            }
            "favorite_open" | "favorite_toggle" => {
                if data.args.len() < 2 {
                    self.favorites(user, lang).await?
                } else {
                    if data.action == "favorite_toggle" {
                        if self.is_favorite(user, data.arg(0), data.arg(1)).await? {
                            self.state
                                .delete_favorite(user, data.arg(0), data.arg(1))
                                .await?;
                        } else {
                            self.state
                                .put_favorite(user, data.arg(0), data.arg(1))
                                .await?;
                        }
                    }
                    self.set_origin(user, data.arg(0));
                    self.route_trains(user, lang, data.arg(1), 0).await?
                }
            }
            "favorites_page" => self.favorites(user, lang).await?,
            _ => return Ok(()),
        };
        self.edit(cb, view.0, view.1).await
    }
    fn routes(&self) -> Result<Vec<RouteCheckInRoute>> {
        let now = Time::now();
        Ok(crate::routes::build(
            &self.schedules.stations(now)?,
            &self.schedules.all_trains(now)?,
            &self.schedules.all_stops(now)?,
        ))
    }
    pub(super) fn route_entry(&self, lang: &str) -> Result<View> {
        let routes = match self.routes() {
            Ok(routes) => routes,
            Err(e) if unavailable(&e) => Vec::new(),
            Err(e) => return Err(e),
        };
        if routes.is_empty() {
            return Ok((
                self.t(lang, "route_checkin_empty", vec![]),
                self.route_status_keyboard(lang),
            ));
        }
        let mut rows = routes
            .into_iter()
            .map(|r| vec![button(r.name, callback("checkin", "route_pick", &[&r.id]))])
            .collect();
        self.app_row(lang, &mut rows);
        Ok((
            format!(
                "{}\n{}",
                self.t(lang, "checkin_entry_prompt", vec![]),
                self.t(lang, "route_checkin_prompt", vec![])
            ),
            keyboard(rows),
        ))
    }
    pub(super) async fn route_status(&self, chat: i64, user: i64, lang: &str) -> Result<()> {
        if let Some(item) = self.state.route_check_in(user, Time::now()).await? {
            self.send(
                chat,
                self.t(
                    lang,
                    "route_checkin_status",
                    vec![
                        fallback(&item.route_name, &item.route_id),
                        self.clock(item.expires_at),
                    ],
                ),
                self.route_status_keyboard(lang),
            )
            .await
        } else {
            let (text, kb) = self.route_entry(lang)?;
            self.send(
                chat,
                format!("{}\n\n{text}", self.t(lang, "my_ride_none", vec![])),
                kb,
            )
            .await
        }
    }
    fn route_status_keyboard(&self, lang: &str) -> Value {
        let mut rows = vec![
            vec![self.btn(lang, "btn_start_checkin", "checkin", "start", &[])],
            vec![self.btn(
                lang,
                "btn_route_checkin_stop",
                "checkin",
                "route_checkout",
                &[],
            )],
        ];
        self.app_row(lang, &mut rows);
        keyboard(rows)
    }
    fn window_picker(&self, lang: &str) -> View {
        let mut rows = Vec::new();
        for (key, id) in [
            ("window_now", "now"),
            ("window_next_hour", "next_hour"),
            ("window_today", "today"),
        ] {
            rows.push(vec![self.btn(lang, key, "checkin", "window", &[id])]);
        }
        rows.push(vec![self.btn(lang, "btn_back", "checkin", "start", &[])]);
        (self.t(lang, "select_window", vec![]), keyboard(rows))
    }
    fn prompt(&self, user: i64, lang: &str, mut flow: &str) -> Result<View> {
        if flow == STATION && !self.station_enabled {
            self.clear(user);
            return Ok((
                self.t(lang, "station_checkin_disabled", vec![]),
                Value::Null,
            ));
        }
        let mut args = Vec::new();
        if flow == DESTINATION {
            if let Some(origin) = self.origin(user) {
                let name = self
                    .schedules
                    .cache
                    .station(&origin)?
                    .map(|s| fallback(&s.name, &origin))
                    .unwrap_or(origin);
                args.push(name);
            } else {
                flow = ORIGIN;
            }
        }
        if flow == ORIGIN {
            self.clear(user);
        }
        self.set_flow(user, flow);
        let mut rows = Vec::new();
        match flow {
            STATION => rows.push(vec![self.btn(
                lang,
                "btn_checkin_by_time_today",
                "checkin",
                "find",
                &["time"],
            )]),
            DESTINATION => rows.push(vec![self.btn(
                lang,
                "btn_checkin_refine_search",
                "checkin",
                "prompt_route_origin",
                &[],
            )]),
            _ => {}
        }
        rows.push(vec![self.btn(
            lang,
            "btn_checkin_cancel",
            "checkin",
            "cancel",
            &[],
        )]);
        let key = match flow {
            STATION => "checkin_station_prompt",
            DESTINATION => "checkin_route_dest_prompt",
            _ => "checkin_route_origin_prompt",
        };
        Ok((self.t(lang, key, args), keyboard(rows)))
    }
    pub(super) async fn search_message(
        &self,
        chat: i64,
        user: i64,
        lang: &str,
        text: &str,
        flow: &str,
    ) -> Result<()> {
        let query = text.trim();
        if query.is_empty()
            || (flow == STATION && !self.station_enabled)
            || (flow == DESTINATION && self.origin(user).is_none())
        {
            let (text, kb) = self.prompt(user, lang, flow)?;
            return self.send(chat, text, kb).await;
        }
        let stations = match self.search_stations(user, flow) {
            Ok(stations) => stations,
            Err(e) if unavailable(&e) => {
                return self
                    .send(
                        chat,
                        self.t(lang, "schedule_unavailable", vec![]),
                        Value::Null,
                    )
                    .await;
            }
            Err(e) => return Err(e),
        };
        let (matches, exact) = rank_stations(stations, query);
        let selected = if exact.len() == 1 {
            exact.first()
        } else if matches.len() == 1 {
            matches.first()
        } else {
            None
        };
        let (text, kb) = if let Some(station) = selected {
            match flow {
                STATION => {
                    self.save_search(user, flow, query, 0);
                    self.station_trains(lang, &station.id, 0)?
                }
                ORIGIN => {
                    self.set_origin(user, &station.id);
                    self.prompt(user, lang, DESTINATION)?
                }
                _ => {
                    self.save_search(user, flow, query, 0);
                    self.route_trains(user, lang, &station.id, 0).await?
                }
            }
        } else {
            let (text, kb, offset) = self.search_view(lang, flow, query, &matches, 0);
            self.save_search(user, flow, query, offset);
            (text, kb)
        };
        self.send(chat, text, kb).await
    }
    fn search_stations(&self, user: i64, flow: &str) -> Result<Vec<Station>> {
        if flow == DESTINATION {
            self.schedules
                .destinations(Time::now(), &self.origin(user).unwrap_or_default())
        } else {
            self.schedules.stations(Time::now())
        }
    }
    fn save_search(&self, user: i64, flow: &str, query: &str, offset: usize) {
        let mut sessions = self.sessions.lock().unwrap();
        let session = sessions.entry(user).or_default();
        session.flow = flow.into();
        session.query = query.into();
        session.offset = offset;
        session.updated = Time::now();
    }
    fn search_page(&self, user: i64, lang: &str, offset: usize) -> Result<View> {
        let Some(session) = self.session(user).filter(|s| {
            !s.query.trim().is_empty() && matches!(s.flow.as_str(), STATION | ORIGIN | DESTINATION)
        }) else {
            self.clear(user);
            return self.route_entry(lang);
        };
        if session.flow == DESTINATION && self.origin(user).is_none() {
            return self.prompt(user, lang, ORIGIN);
        }
        let stations = match self.search_stations(user, &session.flow) {
            Ok(s) => s,
            Err(e) if unavailable(&e) => {
                return Ok((self.t(lang, "schedule_unavailable", vec![]), Value::Null));
            }
            Err(e) => return Err(e),
        };
        let (matches, _) = rank_stations(stations, &session.query);
        let (text, kb, offset) =
            self.search_view(lang, &session.flow, &session.query, &matches, offset);
        self.save_search(user, &session.flow, &session.query, offset);
        Ok((text, kb))
    }
    fn search_view(
        &self,
        lang: &str,
        flow: &str,
        query: &str,
        matches: &[Station],
        offset: usize,
    ) -> (String, Value, usize) {
        let prefix = match flow {
            ORIGIN => "checkin_route_origin",
            DESTINATION => "checkin_route_dest",
            _ => "checkin_station",
        };
        let mut rows = Vec::new();
        if matches.is_empty() {
            rows.push(vec![self.btn(
                lang,
                "btn_checkin_retry_search",
                "checkin",
                "retry",
                &[flow],
            )]);
            if flow == STATION {
                rows.push(vec![self.btn(
                    lang,
                    "btn_checkin_by_time_today",
                    "checkin",
                    "find",
                    &["time"],
                )]);
            }
            rows.push(vec![self.btn(
                lang,
                "btn_checkin_cancel",
                "checkin",
                "cancel",
                &[],
            )]);
            return (
                self.t(lang, &format!("{prefix}_no_match"), vec![query.into()]),
                keyboard(rows),
                0,
            );
        }
        let (start, end, page, pages) = paginate(matches.len(), offset / 8, 8);
        let action = match flow {
            ORIGIN => "route_origin",
            DESTINATION => "route_dest",
            _ => "station",
        };
        for station in &matches[start..end] {
            rows.push(vec![button(
                &station.name,
                callback("checkin", action, &[&station.id]),
            )]);
        }
        let mut nav = Vec::new();
        if start > 0 {
            nav.push(self.btn(
                lang,
                "station_prev_page",
                "checkin",
                "results_page",
                &[&(start - 8).to_string()],
            ));
        }
        if end < matches.len() {
            nav.push(self.btn(
                lang,
                "btn_checkin_more_results",
                "checkin",
                "results_page",
                &[&end.to_string()],
            ));
        }
        if !nav.is_empty() {
            rows.push(nav);
        }
        rows.push(vec![self.btn(
            lang,
            "btn_checkin_refine_search",
            "checkin",
            "retry",
            &[flow],
        )]);
        rows.push(vec![self.btn(
            lang,
            "btn_checkin_cancel",
            "checkin",
            "cancel",
            &[],
        )]);
        let text = self.page_title(
            lang,
            self.t(lang, &format!("{prefix}_matches"), vec![query.into()]),
            page,
            pages,
        );
        (text, keyboard(rows), start)
    }
    fn page_title(&self, lang: &str, text: String, page: usize, pages: usize) -> String {
        if pages > 1 {
            format!(
                "{text}\n{}",
                self.t(
                    lang,
                    "station_page_hint",
                    vec![(page + 1).to_string(), pages.to_string()]
                )
            )
        } else {
            text
        }
    }
    fn page_navigation(
        &self,
        lang: &str,
        action: &str,
        id: &str,
        page: usize,
        pages: usize,
        rows: &mut Vec<Vec<Value>>,
    ) {
        let mut nav = Vec::new();
        if page > 0 {
            nav.push(self.btn(
                lang,
                "station_prev_page",
                "checkin",
                action,
                &[id, &(page - 1).to_string()],
            ));
        }
        if page + 1 < pages {
            nav.push(self.btn(
                lang,
                "station_next_page",
                "checkin",
                action,
                &[id, &(page + 1).to_string()],
            ));
        }
        if !nav.is_empty() {
            rows.push(nav);
        }
    }
    fn window_trains(&self, lang: &str, window: &str, page: usize) -> Result<View> {
        let now = Time::now();
        let trains = match self.schedules.window(now, window) {
            Ok(t) => t,
            Err(e) if unavailable(&e) => {
                return Ok((self.t(lang, "schedule_unavailable", vec![]), Value::Null));
            }
            Err(e) => return Err(e),
        };
        if trains.is_empty() {
            return Ok((
                self.t(lang, "no_trains", vec![]),
                keyboard(vec![vec![self.btn(
                    lang,
                    "btn_back",
                    "checkin",
                    "find",
                    &["time"],
                )]]),
            ));
        }
        let (start, end, page, pages) = paginate(trains.len(), page, 8);
        let mut rows = trains[start..end]
            .iter()
            .map(|t| {
                vec![button(
                    format!(
                        "{} {} → {}",
                        self.clock(t.departure_at),
                        t.from_station,
                        t.to_station
                    ),
                    callback("checkin", "train", &[&t.id]),
                )]
            })
            .collect();
        self.page_navigation(lang, "window_page", window, page, pages, &mut rows);
        rows.push(vec![self.btn(
            lang,
            "btn_windows",
            "checkin",
            "find",
            &["time"],
        )]);
        rows.push(vec![self.btn(lang, "btn_main", "checkin", "menu", &[])]);
        let label = match window {
            "now" => self.t(lang, "window_now", vec![]),
            "next_hour" => self.t(lang, "window_next_hour", vec![]),
            "today" => self.t(lang, "window_today", vec![]),
            _ => window.into(),
        };
        let text = self.page_title(
            lang,
            self.t(lang, "checkin_window_departures", vec![label]),
            page,
            pages,
        );
        Ok((self.notice(lang, text, now), keyboard(rows)))
    }
    fn station_trains(&self, lang: &str, station: &str, page: usize) -> Result<View> {
        let now = Time::now();
        let trains = match self
            .schedules
            .station_window(now, station, Duration::hours(18))
        {
            Ok(t) => t,
            Err(e) if unavailable(&e) => {
                return Ok((self.t(lang, "schedule_unavailable", vec![]), Value::Null));
            }
            Err(e) => return Err(e),
        };
        if trains.is_empty() {
            return Ok((
                self.t(lang, "no_station_trains", vec![]),
                keyboard(vec![vec![self.btn(
                    lang,
                    "btn_checkin_refine_search",
                    "checkin",
                    "prompt_station",
                    &[],
                )]]),
            ));
        }
        let (start, end, page, pages) = paginate(trains.len(), page, 8);
        let mut rows = trains[start..end]
            .iter()
            .map(|t| {
                vec![button(
                    format!(
                        "{} {} → {}",
                        self.clock(t.pass_at),
                        t.train.from_station,
                        t.train.to_station
                    ),
                    callback("checkin", "station_train", &[&t.train.id, station]),
                )]
            })
            .collect();
        self.page_navigation(lang, "station_train_page", station, page, pages, &mut rows);
        rows.push(vec![self.btn(
            lang,
            "btn_checkin_refine_search",
            "checkin",
            "prompt_station",
            &[],
        )]);
        rows.push(vec![self.btn(
            lang,
            "btn_checkin_cancel",
            "checkin",
            "cancel",
            &[],
        )]);
        let text = self.page_title(
            lang,
            self.t(
                lang,
                "checkin_station_departures",
                vec![trains[start].station_name.clone()],
            ),
            page,
            pages,
        );
        Ok((self.notice(lang, text, now), keyboard(rows)))
    }
    async fn route_trains(
        &self,
        user: i64,
        lang: &str,
        destination: &str,
        page: usize,
    ) -> Result<View> {
        let Some(origin) = self.origin(user) else {
            return self.prompt(user, lang, ORIGIN);
        };
        let now = Time::now();
        let trains =
            match self
                .schedules
                .route_window(now, &origin, destination, Duration::hours(18))
            {
                Ok(t) => t,
                Err(e) if unavailable(&e) => {
                    return Ok((self.t(lang, "schedule_unavailable", vec![]), Value::Null));
                }
                Err(e) => return Err(e),
            };
        if trains.is_empty() {
            return Ok((
                self.t(lang, "no_trains", vec![]),
                keyboard(vec![vec![self.btn(
                    lang,
                    "btn_checkin_refine_search",
                    "checkin",
                    "prompt_route_dest",
                    &[],
                )]]),
            ));
        }
        let (start, end, page, pages) = paginate(trains.len(), page, 8);
        let mut rows = trains[start..end]
            .iter()
            .map(|t| {
                vec![button(
                    format!(
                        "{} {} → {}",
                        self.clock(t.from_pass_at),
                        t.from_station_name,
                        t.to_station_name
                    ),
                    callback("checkin", "route_train", &[&t.train.id]),
                )]
            })
            .collect();
        self.page_navigation(lang, "route_page", destination, page, pages, &mut rows);
        let key = if self.is_favorite(user, &origin, destination).await? {
            "btn_remove_favorite"
        } else {
            "btn_save_route"
        };
        rows.push(vec![self.btn(
            lang,
            key,
            "checkin",
            "favorite_toggle",
            &[&origin, destination],
        )]);
        rows.push(vec![self.btn(
            lang,
            "btn_checkin_refine_search",
            "checkin",
            "prompt_route_dest",
            &[],
        )]);
        rows.push(vec![self.btn(
            lang,
            "btn_checkin_cancel",
            "checkin",
            "cancel",
            &[],
        )]);
        let text = self.page_title(
            lang,
            self.t(
                lang,
                "checkin_route_departures",
                vec![
                    trains[start].from_station_name.clone(),
                    trains[start].to_station_name.clone(),
                ],
            ),
            page,
            pages,
        );
        Ok((self.notice(lang, text, now), keyboard(rows)))
    }
    async fn is_favorite(&self, user: i64, from: &str, to: &str) -> Result<bool> {
        Ok(self
            .state
            .favorites(user)
            .await?
            .iter()
            .any(|f| f.from_station_id == from && f.to_station_id == to))
    }
    async fn favorites(&self, user: i64, lang: &str) -> Result<View> {
        let items = self.state.favorites(user).await?;
        let key = if items.is_empty() {
            "favorite_routes_empty"
        } else {
            "favorite_routes_title"
        };
        let mut rows = items
            .into_iter()
            .map(|f| {
                vec![button(
                    format!(
                        "{} → {}",
                        fallback(&f.from_station_name, &f.from_station_id),
                        fallback(&f.to_station_name, &f.to_station_id)
                    ),
                    callback(
                        "checkin",
                        "favorite_open",
                        &[&f.from_station_id, &f.to_station_id],
                    ),
                )]
            })
            .collect::<Vec<_>>();
        rows.push(vec![self.btn(
            lang,
            "btn_checkin_search_route",
            "checkin",
            "prompt_route_origin",
            &[],
        )]);
        rows.push(vec![self.btn(
            lang,
            "btn_checkin_cancel",
            "checkin",
            "cancel",
            &[],
        )]);
        Ok((self.t(lang, key, vec![]), keyboard(rows)))
    }
}
fn unavailable(error: &crate::Error) -> bool {
    error.to_string() == "schedule unavailable"
}
fn fallback(name: &str, id: &str) -> String {
    if name.trim().is_empty() {
        id.into()
    } else {
        name.into()
    }
}
fn index(raw: &str) -> usize {
    raw.parse::<i64>().ok().filter(|v| *v >= 0).unwrap_or(0) as usize
}
fn paginate(total: usize, page: usize, size: usize) -> (usize, usize, usize, usize) {
    let size = if size == 0 { 8 } else { size };
    if total == 0 {
        return (0, 0, 0, 1);
    }
    let pages = total.div_ceil(size);
    let page = page.min(pages - 1);
    let start = page * size;
    (start, (start + size).min(total), page, pages)
}
fn rank_stations(stations: Vec<Station>, query: &str) -> (Vec<Station>, Vec<Station>) {
    let query = normalize_station(query);
    let mut seen = HashSet::new();
    let mut ranked = Vec::new();
    for station in stations {
        if seen.contains(&station.id) {
            continue;
        }
        let name = normalize_station(&station.name);
        let key = normalize_station(&station.normalized_key);
        let key = if key.is_empty() { &name } else { &key };
        let rank = if query.is_empty() || key == &query || name == query {
            0
        } else if key.starts_with(&query) {
            1
        } else if name.starts_with(&query) {
            2
        } else if key.contains(&query) {
            3
        } else if name.contains(&query) {
            4
        } else {
            continue;
        };
        seen.insert(station.id.clone());
        ranked.push((rank, name, station));
    }
    ranked.sort_by(|a, b| (&a.0, &a.1, &a.2.id).cmp(&(&b.0, &b.1, &b.2.id)));
    let exact = ranked
        .iter()
        .filter(|(rank, _, _)| !query.is_empty() && *rank == 0)
        .map(|(_, _, s)| s.clone())
        .collect();
    (ranked.into_iter().map(|(_, _, s)| s).collect(), exact)
}
