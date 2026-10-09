use super::{request::RequestData, server::Server, *};
use crate::{
    Result,
    model::*,
    privacy::{normalize_area, vehicle_report_location},
    reports::RateLimit,
    time::Time,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
struct StopInput {
    #[serde(deserialize_with = "null_default")]
    stop_id: String,
}
#[derive(Default, Deserialize, Serialize)]
#[serde(default)]
struct VoteInput {
    #[serde(deserialize_with = "null_default")]
    value: String,
}
#[derive(Default, Deserialize, Serialize)]
#[serde(default)]
struct CommentInput {
    #[serde(deserialize_with = "null_default")]
    body: String,
}
#[derive(Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
struct Heartbeat {
    #[serde(deserialize_with = "null_default")]
    session_id: String,
    #[serde(deserialize_with = "null_default")]
    page: String,
    #[serde(deserialize_with = "null_default")]
    visible: bool,
}

impl Server {
    pub async fn api(&self, req: &mut RequestData, path: &str, now: Time) -> Result<Reply> {
        let result=match path {
            "/auth/telegram/config"=>self.auth_config(req,now),
            "/auth/telegram/complete"=>self.auth_complete(req,now).await,
            "/auth/logout"=>Ok(self.auth_logout(req)),
            "/me"=>return Ok(self.auth_me(req,now)),
            "/auth/telegram/start"|"/auth/telegram/callback"|"/auth/telegram"=>Ok(methods(&req.method,&[if path=="/auth/telegram"{"POST"}else{"GET"}]).unwrap_or_else(||error(410,"Telegram browser login now uses /api/v1/auth/telegram/config and /api/v1/auth/telegram/complete"))),
            "/health"|"/livez"|"/internal/health"=>self.health(req,path,now).await,
            "/public/live-viewer"=>self.heartbeat(req).await,
            p if p.starts_with("/public/")=>self.public(req,p,now).await,
            "/reports/stop"|"/reports/vehicle"|"/reports/area"=>self.report(req,path,now).await,
            "/reports/recent"=>{let claims=match self.require_session(req,now){Ok(c)=>c,Err(e)=>return Ok(e)};self.recent(req,claims.user_id,now).await},
            p if p.starts_with("/incidents/") && (p.ends_with("/votes")||p.ends_with("/comments"))=>{
                let claims=match self.require_session(req,now){Ok(c)=>c,Err(e)=>return Ok(e)};
                let vote=p.ends_with("/votes");let end=if vote{6}else{9};let id=p[11..p.len()-end].trim_matches('/');
                self.incident_write(req,id,vote,claims.user_id,now).await
            },
            _=>Ok(not_found()),
        };
        let mut reply = match result {
            Ok(reply) => reply,
            Err(e) => error(500, &e.to_string()),
        };
        // Catalog success/conditional replies deliberately revalidate; every other API owner is private to the request.
        if path != "/public/catalog" {
            no_store(reply.headers_mut());
        }
        Ok(reply)
    }
    async fn public(&self, req: &mut RequestData, path: &str, now: Time) -> Result<Reply> {
        if let Some(reply) = methods(&req.method, &["GET", "HEAD"]) {
            return Ok(reply);
        }
        let allowed: &[&str] = match path {
            "/public/catalog" => &[],
            "/public/sightings" => &["limit", "stopId"],
            "/public/incidents" | "/public/map" | "/public/map-live" | "/public/live-vehicles" => {
                &["limit"]
            }
            p if p.starts_with("/public/incidents/") => &[],
            _ => return Ok(not_found()),
        };
        if req
            .query
            .iter()
            .any(|(key, values)| !allowed.contains(&key.as_str()) || values.len() != 1)
        {
            let mut reply = error(400, "invalid query");
            no_store(reply.headers_mut());
            return Ok(reply);
        }
        let snapshot = self.catalog.snapshot();
        let Some(catalog) = snapshot.catalog else {
            return Ok(error(503, "catalog unavailable"));
        };
        if path == "/public/catalog" {
            let mut reply = if !snapshot.etag.is_empty()
                && req.header("if-none-match").trim() == snapshot.etag
            {
                let mut reply = axum::http::Response::new(axum::body::Body::empty());
                *reply.status_mut() = axum::http::StatusCode::NOT_MODIFIED;
                header(reply.headers_mut(), "vary", "Accept-Encoding");
                reply
            } else {
                let mut reply = json_reply(200, public_catalog(&catalog));
                if !snapshot.etag.is_empty() {
                    header(reply.headers_mut(), "etag", &snapshot.etag);
                }
                reply
            };
            header(
                reply.headers_mut(),
                "cache-control",
                "public, max-age=0, must-revalidate",
            );
            header(
                reply.headers_mut(),
                "cdn-cache-control",
                "public, max-age=0, must-revalidate",
            );
            header(
                reply.headers_mut(),
                "cloudflare-cdn-cache-control",
                "public, max-age=0, must-revalidate",
            );
            no_index(reply.headers_mut());
            return Ok(reply);
        }
        let viewer = self.optional_session(req, now).map_or(0, |c| c.user_id);
        if path == "/public/incidents" {
            let Some(limit) = limit(req, 0, true) else {
                return Ok(error(400, "invalid limit"));
            };
            return Ok(match self.reports.incidents(viewer, limit).await {
                Ok(items) => {
                    json_reply(200, json!({"generatedAt":now.seconds(),"incidents":items}))
                }
                Err(_) => error(500, "unable to load incidents"),
            });
        }
        if let Some(id) = path.strip_prefix("/public/incidents/") {
            return Ok(
                match self.reports.detail(id.trim_matches('/'), viewer, now).await {
                    Ok(item) => json_reply(200, item),
                    Err(e) if e.to_string().to_lowercase().contains("not found") => {
                        error(404, "incident not found")
                    }
                    Err(_) => error(500, "unable to load incident"),
                },
            );
        }
        let Some(limit) = limit(
            req,
            if path == "/public/sightings" {
                100
            } else {
                300
            },
            false,
        ) else {
            return Ok(error(400, "invalid limit"));
        };
        let load_error = if path == "/public/sightings" {
            "unable to load sightings"
        } else if path == "/public/live-vehicles" {
            "unable to load live vehicles"
        } else {
            "unable to load map"
        };
        let visible = match self
            .reports
            .visible(
                if path == "/public/sightings" {
                    req.query("stopId").trim()
                } else {
                    ""
                },
                limit,
            )
            .await
        {
            Ok(value) => value,
            Err(_) => return Ok(error(500, load_error)),
        };
        if path == "/public/sightings" {
            return Ok(json_reply(200, visible));
        }
        let incidents = match self.reports.map_incidents(viewer).await {
            Ok(value) => value,
            Err(_) => return Ok(error(500, load_error)),
        };
        let mut stops = Vec::new();
        let mut areas = Vec::new();
        let mut vehicles = Vec::new();
        for incident in incidents {
            match incident.scope.as_str() {
                "stop" => stops.push(incident),
                "area" => areas.push(incident),
                "vehicle" => vehicles.push(incident),
                _ => {}
            }
        }
        let live = match self
            .public_live(&snapshot.value, &visible, &vehicles, now)
            .await
        {
            Ok(value) => value,
            Err(_) if path == "/public/live-vehicles" => {
                return Ok(error(503, "live vehicles unavailable"));
            }
            Err(_) => Vec::new(),
        };
        if path == "/public/live-vehicles" {
            return Ok(json_reply(200, json!({"liveVehicles":live})));
        }
        let mut output = json!({"generatedAt":catalog.generated_at.seconds(),"sightings":visible,"liveVehicles":live});
        if path == "/public/map" {
            output["stops"] = json!(public_stops(&catalog));
        }
        if !stops.is_empty() {
            output["stopIncidents"] = json!(stops);
        }
        if !areas.is_empty() {
            output["areaIncidents"] = json!(areas);
        }
        Ok(json_reply(200, output))
    }
    async fn public_live(
        &self,
        catalog: &Value,
        visible: &VisibleSightings,
        incidents: &[IncidentSummary],
        now: Time,
    ) -> Result<Vec<crate::live::Vehicle>> {
        let mut vehicles = crate::live_fetch::fetch(&self.live_client, "", catalog, now).await?;
        let sightings = visible
            .vehicle_sightings
            .as_deref()
            .unwrap_or_default()
            .iter()
            .map(serde_json::to_value)
            .collect::<std::result::Result<Vec<_>, _>>()?;
        let incidents = incidents
            .iter()
            .map(serde_json::to_value)
            .collect::<std::result::Result<Vec<_>, _>>()?;
        crate::live::enrich(&mut vehicles, &sightings, &incidents);
        Ok(vehicles
            .into_iter()
            .enumerate()
            .map(|(index, item)| crate::live::public(item, index))
            .collect())
    }
    async fn heartbeat(&self, req: &mut RequestData) -> Result<Reply> {
        if !self.cfg.satiksme_web_live_viewer_heartbeat_enabled {
            return Ok(not_found());
        }
        if let Some(reply) = methods(&req.method, &["POST"]) {
            return Ok(reply);
        }
        if let Some(reply) = content_type(req) {
            return Ok(reply);
        }
        let input: Heartbeat = match req.json(1024).await {
            Ok(input) => input,
            Err(_) => return Ok(error(400, "invalid live viewer heartbeat")),
        };
        let session = input.session_id.trim();
        let page = if input.page.trim().is_empty() {
            "public"
        } else {
            input.page.trim()
        };
        if session.is_empty() || session.len() > 160 {
            return Ok(error(400, "invalid live viewer session"));
        }
        if page.len() > 80 {
            return Ok(error(400, "invalid live viewer page"));
        }
        Ok(
            match self
                .reports
                .db
                .set_live_viewer(session, page, input.visible)
                .await
            {
                Ok(()) => json_reply(200, json!({"ok":true})),
                Err(_) => error(503, "live viewer heartbeat failed"),
            },
        )
    }
    async fn report(&self, req: &mut RequestData, path: &str, now: Time) -> Result<Reply> {
        if req.method != "POST" {
            return Ok(error(405, "method not allowed"));
        }
        let user = match self.require_session(req, now) {
            Ok(c) => c.user_id,
            Err(e) => return Ok(e),
        };
        match path {
            "/reports/stop" => {
                let input: StopInput = match req.json(65536).await {
                    Ok(v) => v,
                    Err(e) => return Ok(e),
                };
                let snapshot = self.catalog.snapshot();
                let Some(stop) = snapshot
                    .catalog
                    .as_ref()
                    .and_then(|c| find_stop(c, &input.stop_id))
                else {
                    return Ok(error(400, "unknown stop"));
                };
                let (result, item) = self.reports.submit_stop(user, &input.stop_id, now).await?;
                if result.accepted
                    && let Some(item) = item
                    && !item.hidden
                    && let Some(dump) = &self.dump
                {
                    dump.enqueue_stop(stop, &item).await;
                }
                Ok(json_reply(200, result))
            }
            "/reports/vehicle" => {
                let mut input: VehicleReportInput = match req.json(65536).await {
                    Ok(v) => v,
                    Err(e) => return Ok(e),
                };
                input.stop_id.clear();
                if input.mode.trim().is_empty() || input.route_label.trim().is_empty() {
                    return Ok(error(400, "mode and routeLabel are required"));
                }
                if let Err(e) = vehicle_report_location(&input, now) {
                    return Ok(error(400, &e.to_string()));
                }
                let (result, item) = self.reports.submit_vehicle(user, &input, now).await?;
                if result.accepted
                    && let Some(item) = item
                    && !item.hidden
                    && let Some(dump) = &self.dump
                {
                    dump.enqueue_vehicle(&item).await;
                }
                Ok(json_reply(200, result))
            }
            _ => {
                let input: AreaReportInput = match req.json(65536).await {
                    Ok(v) => v,
                    Err(e) => return Ok(e),
                };
                if let Err(e) = normalize_area(&input) {
                    return Ok(error(400, &e.to_string()));
                }
                let (result, item) = self.reports.submit_area(user, &input, now).await?;
                if result.accepted
                    && let Some(item) = item
                    && !item.hidden
                    && let Some(dump) = &self.dump
                {
                    dump.enqueue_area(&item).await;
                }
                Ok(json_reply(200, result))
            }
        }
    }
    async fn recent(&self, req: &mut RequestData, user: i64, now: Time) -> Result<Reply> {
        if req.method != "GET" {
            return Ok(error(405, "method not allowed"));
        }
        let snapshot = self.catalog.snapshot();
        let Some(catalog) = snapshot.catalog else {
            return Ok(error(503, "catalog unavailable"));
        };
        let Some(limit) = limit(req, 100, false) else {
            return Ok(error(400, "invalid limit"));
        };
        Ok(json_reply(
            200,
            self.reports
                .mine(&catalog, user, req.query("stopId").trim(), now, limit)
                .await?,
        ))
    }
    async fn incident_write(
        &self,
        req: &mut RequestData,
        id: &str,
        vote: bool,
        user: i64,
        now: Time,
    ) -> Result<Reply> {
        if req.method != "POST" {
            return Ok(error(405, "method not allowed"));
        }
        let (value, body) = if vote {
            let input: VoteInput = match req.json(65536).await {
                Ok(v) => v,
                Err(e) => return Ok(e),
            };
            (input.value.trim().to_uppercase(), String::new())
        } else {
            let input: CommentInput = match req.json(65536).await {
                Ok(v) => v,
                Err(e) => return Ok(e),
            };
            (String::new(), input.body)
        };
        if vote && !matches!(value.as_str(), "ONGOING" | "CLEARED") {
            return Ok(error(400, "invalid vote value"));
        }
        if self.catalog.snapshot().catalog.is_none() {
            return Ok(error(503, "catalog unavailable"));
        }
        let result = if vote {
            self.reports
                .vote(id, user, &value, now)
                .await
                .map(|v| json_reply(200, v))
        } else {
            self.reports
                .comment(id, user, &body, now)
                .await
                .map(|v| json_reply(200, v))
        };
        Ok(match result {
            Ok(reply) => reply,
            Err(e) => {
                let text = e.to_string();
                let status = if !vote
                    && matches!(text.as_str(), "comment is required" | "comment is too long")
                {
                    400
                } else if e.downcast_ref::<RateLimit>().is_some() {
                    429
                } else if text.to_lowercase().contains("not found") {
                    404
                } else {
                    500
                };
                error(status, &text)
            }
        })
    }
}
fn content_type(req: &RequestData) -> Option<Reply> {
    if req
        .header("content-type")
        .split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .eq_ignore_ascii_case("application/json")
    {
        None
    } else {
        Some(error(415, "unsupported media type"))
    }
}
fn limit(req: &RequestData, fallback: i64, incidents: bool) -> Option<i64> {
    let Some(values) = req.query.get("limit") else {
        return Some(fallback);
    };
    if values.len() != 1 {
        return None;
    }
    let raw = values[0].trim();
    if raw.is_empty() {
        return if incidents { None } else { Some(fallback) };
    }
    let n = raw.parse::<i64>().ok()?;
    if n < if incidents { 0 } else { 1 } || n > if incidents { 2000 } else { 500 } {
        None
    } else {
        Some(n)
    }
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicStop<'a> {
    id: &'a str,
    name: &'a str,
    latitude: f64,
    longitude: f64,
    modes: Option<&'a Vec<String>>,
    route_labels: Option<&'a Vec<String>>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicRoute<'a> {
    label: &'a str,
    mode: &'a str,
    name: &'a str,
    stop_ids: Option<&'a Vec<String>>,
}
pub fn public_stops(catalog: &Catalog) -> Vec<PublicStop<'_>> {
    catalog
        .stops
        .as_deref()
        .unwrap_or_default()
        .iter()
        .map(|s| PublicStop {
            id: &s.id,
            name: &s.name,
            latitude: s.latitude,
            longitude: s.longitude,
            modes: s.modes.as_ref().filter(|v| !v.is_empty()),
            route_labels: s.route_labels.as_ref().filter(|v| !v.is_empty()),
        })
        .collect()
}
pub fn public_routes(catalog: &Catalog) -> Vec<PublicRoute<'_>> {
    catalog
        .routes
        .as_deref()
        .unwrap_or_default()
        .iter()
        .map(|r| PublicRoute {
            label: &r.label,
            mode: &r.mode,
            name: &r.name,
            stop_ids: r.stop_i_ds.as_ref().filter(|v| !v.is_empty()),
        })
        .collect()
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PublicCatalog<'a> {
    generated_at: String,
    stops: Vec<PublicStop<'a>>,
    routes: Vec<PublicRoute<'a>>,
}
fn public_catalog(catalog: &Catalog) -> PublicCatalog<'_> {
    PublicCatalog {
        generated_at: catalog.generated_at.seconds(),
        stops: public_stops(catalog),
        routes: public_routes(catalog),
    }
}
