use super::{edge::Route, request::RequestData, server::Server, *};
use crate::{
    Result,
    app::{map_not_found, parse_language, parse_style},
    bot::RideAlertPayload,
    bundles::null_default,
    domain::RouteCheckIn,
    reports::parse_signal,
    time::Time,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
#[derive(Default, Deserialize, Serialize)]
#[serde(default)]
struct VoteBody {
    #[serde(deserialize_with = "null_default")]
    value: String,
}
#[derive(Default, Deserialize, Serialize)]
#[serde(default)]
struct CommentBody {
    #[serde(deserialize_with = "null_default")]
    body: String,
}
#[derive(Default, Deserialize, Serialize)]
#[serde(default)]
struct SightingBody {
    #[serde(deserialize_with = "null_default")]
    destinationstationid: String,
    #[serde(deserialize_with = "null_default")]
    trainid: String,
}
#[derive(Default, Deserialize, Serialize)]
#[serde(default)]
struct LocationBody {
    #[serde(deserialize_with = "null_default")]
    latitude: f64,
    #[serde(deserialize_with = "null_default")]
    longitude: f64,
    #[serde(deserialize_with = "null_default")]
    radiusmeters: i64,
    #[serde(deserialize_with = "null_default")]
    description: String,
}
#[derive(Default, Deserialize, Serialize)]
#[serde(default)]
struct RouteBody {
    #[serde(deserialize_with = "null_default")]
    routeid: String,
    #[serde(deserialize_with = "null_default")]
    durationminutes: i64,
}
#[derive(Default, Deserialize, Serialize)]
#[serde(default)]
struct SignalBody {
    #[serde(deserialize_with = "null_default")]
    signal: String,
}
#[derive(Default, Deserialize, Serialize)]
#[serde(default)]
struct SettingsBody {
    #[serde(deserialize_with = "null_default")]
    alertsenabled: Option<bool>,
    #[serde(deserialize_with = "null_default")]
    alertstyle: String,
    #[serde(deserialize_with = "null_default")]
    language: String,
}
macro_rules! body {
    ($req:expr,$kind:ty) => {
        match $req.json::<$kind>().await {
            Ok(v) => v,
            Err(reply) => return Ok(reply),
        }
    };
}
impl Server {
    pub async fn api(&self, req: &mut RequestData, route: &str, now: Time) -> Result<Reply> {
        if matches!(route, "/health" | "/ready" | "/internal/health") {
            if route == "/internal/health" && !req.peer.ip().is_loopback() {
                return Ok(not_found());
            }
            if let Some(reply) = methods(&req.method, &["GET", "HEAD"]) {
                return Ok(reply);
            }
            return Ok(match route {
                "/health" => json_reply(200, json!({"ok":true})),
                "/internal/health" => json_reply(200, self.health(now)),
                _ => {
                    let (ready, _) = self.readiness(now);
                    json_reply(
                        if ready { 200 } else { 503 },
                        json!({"ok":ready,"ready":ready}),
                    )
                }
            });
        }
        if route == "/messages" || route.starts_with("/public/") {
            return self.public(req, route, now).await;
        }
        match route {
            "/auth/telegram/config" => return self.auth_config(req, now),
            "/auth/telegram/complete" => return self.auth_complete(req, now).await,
            "/auth/telegram" => {
                if let Some(reply) = methods(&req.method, &["POST"]) {
                    return Ok(reply);
                }
                return Ok(retired(
                    "Telegram browser login now uses /api/v1/auth/telegram/config and /api/v1/auth/telegram/complete.",
                ));
            }
            "/auth/logout" => return Ok(self.logout(req)),
            "/auth/test" => return Ok(error(404, "not found")),
            "/session" => {
                if req.method != "GET" {
                    return Ok(error(405, "method not allowed"));
                }
                return if let Some(claims) = self.optional_session(req, now) {
                    self.me(&claims, now).await
                } else {
                    Ok(json_reply(
                        200,
                        json!({"authenticated":false,"baseUrl":self.cfg.train_web_public_base_url,"schedule":self.app.schedules.access(now)}),
                    ))
                };
            }
            "/routes/destinations"
            | "/routes/trains"
            | "/favorites"
            | "/checkins/current"
            | "/checkins/current/undo" => return Ok(retired(RIDE_REMOVED)),
            r if r.starts_with("/trains/") && r.ends_with("/mute") => {
                return Ok(retired(RIDE_REMOVED));
            }
            _ => {}
        }
        if matches!(route, "/auth/spacetime" | "/me")
            && let Some(reply) = methods(
                &req.method,
                if route == "/me" { &["GET"] } else { &["POST"] },
            )
        {
            return Ok(reply);
        }
        let recognized = matches!(
            route,
            "/auth/spacetime"
                | "/me"
                | "/route-checkins/current"
                | "/stations"
                | "/location-reports"
                | "/settings"
        ) || route.starts_with("/windows/")
            || ["/votes", "/comments"]
                .iter()
                .any(|s| route.starts_with("/incidents/") && route.ends_with(s))
            || [
                "/sighting-destinations",
                "/departures",
                "/sightings",
                "/reports",
            ]
            .iter()
            .any(|s| route.starts_with("/stations/") && route.ends_with(s))
            || ["/status", "/stops", "/timeline", "/reports"]
                .iter()
                .any(|s| route.starts_with("/trains/") && route.ends_with(s));
        if !recognized {
            return Ok(error(404, "not found"));
        }
        let claims = match self.require_session(req, now) {
            Ok(claims) => claims,
            Err(reply) => return Ok(reply),
        };
        let user = claims.user_id;
        if route == "/auth/spacetime" {
            return Ok(self.auth_spacetime(&claims, now));
        }
        if route == "/me" {
            return self.me(&claims, now).await;
        }
        if route == "/settings" {
            return self.settings(req, user).await;
        }
        if route == "/route-checkins/current" {
            return self.route_checkin(req, user, now).await;
        }
        let post = route.ends_with("/votes")
            || route.ends_with("/comments")
            || route.ends_with("/sightings")
            || route.ends_with("/reports")
            || route == "/location-reports";
        if req.method != if post { "POST" } else { "GET" } {
            return Ok(error(405, "method not allowed"));
        }
        if let Some(id) = part(route, "/incidents/", "/votes") {
            let body = body!(req, VoteBody);
            let value = body.value.trim().to_uppercase();
            if !matches!(value.as_str(), "ONGOING" | "CLEARED") {
                return Ok(error(400, "invalid vote value"));
            }
            let result = self
                .app
                .reports
                .vote(id, user, &value, now)
                .await
                .map_err(map_not_found)?;
            if let Some(cache) = &self.edge {
                cache.incident(id)
            }
            return Ok(json_reply(200, json!(result)));
        }
        if let Some(id) = part(route, "/incidents/", "/comments") {
            let body = body!(req, CommentBody);
            let result = self
                .app
                .reports
                .comment(id, user, &body.body, now)
                .await
                .map_err(map_not_found)?;
            if let Some(cache) = &self.edge {
                cache.incident(id)
            }
            return Ok(json_reply(200, json!(result)));
        }
        if let Some(id) = route.strip_prefix("/windows/") {
            return Ok(json_reply(
                200,
                self.view(user, "list_window_trains", json!([id.trim()]))
                    .await?,
            ));
        }
        if route == "/stations" {
            return Ok(json_reply(
                200,
                json!({"stations":self.app.stations(now,req.query("q"))?,"schedule":self.app.schedules.access(now)}),
            ));
        }
        if let Some(id) = part(route, "/stations/", "/sighting-destinations") {
            return Ok(json_reply(
                200,
                json!({"stations":self.app.sighting_destinations(now,id)?,"schedule":self.app.schedules.access(now)}),
            ));
        }
        if let Some(id) = part(route, "/stations/", "/departures") {
            return Ok(json_reply(
                200,
                self.view(user, "get_station_departures", json!([id]))
                    .await?,
            ));
        }
        if let Some(id) = part(route, "/stations/", "/sightings") {
            let body = body!(req, SightingBody);
            let destination = nonempty(&body.destinationstationid);
            let train = nonempty(&body.trainid);
            let result = self
                .app
                .submit_sighting(user, id, destination, train, now)
                .await?;
            if result.accepted
                && let Some(event) = &result.event
            {
                if let Some(cache) = &self.edge {
                    cache.sighting(
                        id,
                        event
                            .matched_train_instance_id
                            .as_deref()
                            .unwrap_or_default(),
                        &result.incident_id,
                    )
                }
                if let Some(notifier) = &self.notifier
                    && let Err(error) = notifier.dispatch_station_sighting(event.clone(), now).await
                {
                    eprintln!("notify station sighting failed after report accepted: {error}")
                }
            }
            return Ok(json_reply(200, json!(result)));
        }
        if let Some(id) = part(route, "/stations/", "/reports") {
            let result = self.app.submit_station_report(user, id, now).await?;
            if result.accepted
                && let Some(cache) = &self.edge
            {
                cache.incident(&result.incident_id)
            }
            return Ok(json_reply(200, json!(result)));
        }
        if route == "/location-reports" {
            let body = body!(req, LocationBody);
            let description = body
                .description
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ");
            if description.is_empty() {
                return Ok(error(400, "description is required"));
            }
            if description.chars().count() > 160 {
                return Ok(error(400, "description is too long"));
            }
            if !(-90.0..=90.0).contains(&body.latitude)
                || !(-180.0..=180.0).contains(&body.longitude)
            {
                return Ok(error(400, "invalid coordinates"));
            }
            let result = self
                .app
                .reports
                .submit_area_report(
                    user,
                    body.latitude,
                    body.longitude,
                    body.radiusmeters,
                    &description,
                    now,
                )
                .await?;
            if result.accepted
                && let Some(cache) = &self.edge
            {
                cache.incident(&result.incident_id)
            }
            return Ok(json_reply(200, json!(result)));
        }
        if let Some(id) = part(route, "/trains/", "/stops") {
            return Ok(json_reply(
                200,
                self.view(user, "get_train_stops", json!([id])).await?,
            ));
        }
        if let Some(id) = part(route, "/trains/", "/status") {
            let result = self.app.train_status(id, now).await?;
            return Ok(json_reply(200, self.with_schedule(json!(result), now)));
        }
        if let Some(id) = part(route, "/trains/", "/timeline") {
            let result = self.app.train_status(id, now).await?;
            return Ok(json_reply(
                200,
                json!({"timeline":result.timeline,"schedule":self.app.schedules.access(now)}),
            ));
        }
        if let Some(id) = part(route, "/trains/", "/reports") {
            let body = body!(req, SignalBody);
            let Some(signal) = parse_signal(&body.signal) else {
                return Ok(error(400, "unsupported report signal"));
            };
            let result = self.app.submit_report(user, id, &signal, now).await?;
            if result.accepted {
                if let Some(cache) = &self.edge {
                    cache.report(id, &result.incident_id)
                }
                if let Some(notifier) = &self.notifier {
                    let mut payload = RideAlertPayload {
                        train_id: id.into(),
                        signal,
                        reported_at: now,
                        reporter_id: user,
                        ..Default::default()
                    };
                    let notification = async {
                        if let Some(train) = self.app.schedules.train(id)? {
                            payload.from_station = train.from_station;
                            payload.to_station = train.to_station;
                            payload.departure_at = train.departure_at;
                            payload.arrival_at = train.arrival_at;
                        }
                        notifier.dispatch_ride_alert(payload, now).await
                    };
                    if let Err(error) = notification.await {
                        eprintln!("notify ride users failed after report accepted: {error}")
                    }
                }
            }
            return Ok(json_reply(200, json!(result)));
        }
        Ok(error(404, "not found"))
    }
    async fn public(&self, req: &mut RequestData, path: &str, now: Time) -> Result<Reply> {
        let route = match path {
            "/messages" => {
                let lang = req.query("lang").trim().to_uppercase();
                let lang = if lang.is_empty() { "LV" } else { &lang };
                if !matches!(lang, "LV" | "EN") {
                    if let Some(reply) = methods(&req.method, &["GET", "HEAD"]) {
                        return Ok(reply);
                    }
                    return Ok(error(400, "unsupported language"));
                }
                Route::new("messages", lang)
            }
            "/public/incidents" => Route::new("public_incidents", ""),
            "/public/feed" | "/public/dashboard" => Route::new("public_dashboard", ""),
            "/public/service-day-trains" => Route::new("public_service_day_trains", ""),
            "/public/map" => Route::new("public_network_map", ""),
            "/public/stations" => Route::new("public_station_search", req.query("q")),
            "/public/route-checkin-routes" => Route::new("route_checkins", ""),
            p if p.starts_with("/public/incidents/") => Route::new(
                "public_incident_detail",
                p.trim_start_matches("/public/incidents/").trim_matches('/'),
            ),
            p if part(p, "/public/stations/", "/departures").is_some() => Route::new(
                "public_station_departures",
                part(p, "/public/stations/", "/departures").unwrap(),
            ),
            p if part(p, "/public/trains/", "/stops").is_some() => Route::new(
                "public_train_stops",
                part(p, "/public/trains/", "/stops").unwrap(),
            ),
            p if p.starts_with("/public/trains/") => {
                Route::new("public_train", p.trim_start_matches("/public/trains/"))
            }
            _ => return Ok(error(404, "not found")),
        };
        if let Some(reply) = methods(&req.method, &["GET", "HEAD"]) {
            return Ok(reply);
        }
        let mut route = route;
        if matches!(route.kind, "public_incidents" | "public_dashboard") {
            route.limit = match limit(req) {
                Some(value) => value,
                None => return Ok(error(400, "invalid limit")),
            }
        }
        if route.kind == "route_checkins" {
            if !req.uri.query().unwrap_or_default().is_empty() {
                return Ok(error(400, "invalid query"));
            }
            return Ok(public_reply(
                200,
                json!({"routes":self.app.route_checkin_routes(now)?,"defaultDurationMinutes":120,"minDurationMinutes":30,"maxDurationMinutes":480,"schedule":self.app.schedules.access(now)}),
                None,
            ));
        }
        let ttl = match self.begin_cache(req, &route, now) {
            Ok(value) => value,
            Err(reply) => return Ok(reply),
        };
        let payload = match route.kind {
            "messages" => {
                json!({"lang":route.key,"messages":crate::bot::i18n::Catalog.messages(&route.key)})
            }
            "public_incidents" => {
                let viewer = self
                    .optional_session(req, now)
                    .map(|v| v.user_id)
                    .unwrap_or_default();
                json!({"generatedAt":now.utc(),"incidents":self.app.reports.incidents(now,viewer,route.limit as usize).await?,"schedule":self.app.schedules.access(now)})
            }
            "public_incident_detail" => {
                let viewer = self
                    .optional_session(req, now)
                    .map(|v| v.user_id)
                    .unwrap_or_default();
                self.with_schedule(
                    json!(
                        self.app
                            .reports
                            .detail(&route.key, now, viewer)
                            .await
                            .map_err(map_not_found)?
                    ),
                    now,
                )
            }
            "public_dashboard" => {
                self.view(0, "get_public_dashboard", json!([route.limit]))
                    .await?
            }
            "public_service_day_trains" => {
                self.view(0, "get_public_service_day_trains", json!([]))
                    .await?
            }
            "public_network_map" => self.view(0, "get_public_network_map", json!([])).await?,
            "public_station_departures" => {
                self.view(
                    0,
                    "get_public_station_departures",
                    json!([part(path, "/public/stations/", "/departures").unwrap()]),
                )
                .await?
            }
            "public_train" => {
                self.view(
                    0,
                    "get_public_train",
                    json!([path.trim_start_matches("/public/trains/")]),
                )
                .await?
            }
            "public_train_stops" => {
                self.view(
                    0,
                    "get_public_train_stops",
                    json!([part(path, "/public/trains/", "/stops").unwrap()]),
                )
                .await?
            }
            "public_station_search" => {
                if let Some(data) = self.bundles.data()? {
                    data.search(now, req.query("q"))
                } else {
                    json!({"stations":self.app.stations(now,req.query("q"))?,"schedule":self.app.schedules.access(now)})
                }
            }
            _ => unreachable!(),
        };
        Ok(public_reply(200, payload, ttl))
    }
    async fn settings(&self, req: &mut RequestData, user: i64) -> Result<Reply> {
        if req.method == "PATCH" {
            let body = body!(req, SettingsBody);
            if let Some(enabled) = body.alertsenabled {
                self.app.state.set_alerts(user, enabled).await?
            }
            if !body.alertstyle.trim().is_empty() {
                let style = match parse_style(&body.alertstyle) {
                    Ok(v) => v,
                    Err(e) => return Ok(error(400, &e.to_string())),
                };
                self.app.state.set_style(user, &style).await?
            }
            if !body.language.trim().is_empty() {
                self.app
                    .state
                    .set_language(user, &parse_language(&body.language))
                    .await?
            }
        } else if req.method != "GET" {
            return Ok(error(405, "method not allowed"));
        }
        Ok(json_reply(200, json!(self.app.state.settings(user).await?)))
    }
    async fn route_checkin(&self, req: &mut RequestData, user: i64, now: Time) -> Result<Reply> {
        let route = match req.method.as_str() {
            "GET" => self.app.current_route(user, now).await?,
            "POST" => {
                let body = body!(req, RouteBody);
                Some(
                    self.app
                        .start_route(user, &body.routeid, body.durationminutes, now)
                        .await?,
                )
            }
            "DELETE" => {
                self.app.state.route_checkout(user).await?;
                None
            }
            _ => return Ok(error(405, "method not allowed")),
        };
        Ok(json_reply(200, route_payload(route, now)))
    }
}
fn limit(req: &RequestData) -> Option<i64> {
    let Some(values) = req.query.get("limit") else {
        return Some(60);
    };
    if values.len() != 1 {
        return None;
    }
    let value = values[0].trim();
    if value.is_empty() {
        return Some(60);
    }
    value.parse::<i64>().ok().filter(|v| *v >= 0 && *v <= 2000)
}
fn part<'a>(path: &'a str, prefix: &str, suffix: &str) -> Option<&'a str> {
    Some(
        path.strip_prefix(prefix)?
            .strip_suffix(suffix)?
            .trim_matches('/'),
    )
}
fn nonempty(raw: &str) -> Option<&str> {
    let value = raw.trim();
    if value.is_empty() { None } else { Some(value) }
}
fn route_payload(route: Option<RouteCheckIn>, now: Time) -> Value {
    let mut payload = json!({"routeCheckIn":route,"defaultDurationMinutes":120,"minDurationMinutes":30,"maxDurationMinutes":480});
    if let Some(route) = route {
        payload["remainingSeconds"] = json!((route.expires_at - now).num_seconds().max(0));
    }
    payload
}
const RIDE_REMOVED: &str = "Ride check-in, saved routes, and personal ride tools were removed from the simplified train app.";
fn retired(message: &str) -> Reply {
    json_reply(410, json!({"error":"removed","message":message.trim()}))
}
