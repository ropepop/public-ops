//! Existing public JSON contracts. Private database fields never serialize.
use crate::time::Time;
use serde::{Deserialize, Deserializer, Serialize};

pub(crate) fn null_default<'de, D: Deserializer<'de>, T: Deserialize<'de> + Default>(
    d: D,
) -> std::result::Result<T, 2001:db8::1rror> {
    Ok(Option::<T>2001:db8::1serialize(d)?.unwrap_or_default())
}
fn zero(n: &i64) -> bool {
    *n == 0
}
fn no(v: &bool) -> bool {
    !*v
}
fn optional_empty<T>(v: &Option<Vec<T>>) -> bool {
    v.as_ref().is_none_or(Vec::is_empty)
}

#[derive(Clone, Default, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Catalog {
    #[serde(rename = "generatedAt", deserialize_with = "null_default")]
    pub generated_at: Time,
    #[serde(rename = "stops")]
    pub stops: Option<Vec<Stop>>,
    #[serde(rename = "routes")]
    pub routes: Option<Vec<Route>>,
}

#[derive(Clone, Default, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Stop {
    #[serde(rename = "id", deserialize_with = "null_default")]
    pub id: String,
    #[serde(rename = "liveId", deserialize_with = "null_default")]
    pub live_id: String,
    #[serde(rename = "name", deserialize_with = "null_default")]
    pub name: String,
    #[serde(rename = "latitude", deserialize_with = "null_default")]
    pub latitude: f64,
    #[serde(rename = "longitude", deserialize_with = "null_default")]
    pub longitude: f64,
    #[serde(rename = "modes")]
    pub modes: Option<Vec<String>>,
    #[serde(rename = "routeLabels")]
    pub route_labels: Option<Vec<String>>,
    #[serde(rename = "nearbyStopIds", skip_serializing_if = "optional_empty")]
    pub nearby_stop_i_ds: Option<Vec<String>>,
}

#[derive(Clone, Default, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Route {
    #[serde(rename = "label", deserialize_with = "null_default")]
    pub label: String,
    #[serde(rename = "mode", deserialize_with = "null_default")]
    pub mode: String,
    #[serde(rename = "name", deserialize_with = "null_default")]
    pub name: String,
    #[serde(rename = "stopIds", skip_serializing_if = "optional_empty")]
    pub stop_i_ds: Option<Vec<String>>,
}

#[derive(Clone, Default, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct StopSighting {
    #[serde(rename = "id", deserialize_with = "null_default")]
    pub id: String,
    #[serde(rename = "stopId", deserialize_with = "null_default")]
    pub stop_id: String,
    #[serde(rename = "userId", skip_serializing, deserialize_with = "null_default")]
    pub user_id: i64,
    #[serde(rename = "hidden", skip_serializing, deserialize_with = "null_default")]
    pub hidden: bool,
    #[serde(rename = "createdAt", deserialize_with = "null_default")]
    pub created_at: Time,
}

#[derive(Clone, Default, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct VehicleSighting {
    #[serde(
        rename = "publicVehicleId",
        default,
        skip_serializing_if = "String::is_empty"
    )]
    pub public_vehicle_id: String,
    #[serde(rename = "id", deserialize_with = "null_default")]
    pub id: String,
    #[serde(
        rename = "stopId",
        skip_serializing_if = "String::is_empty",
        deserialize_with = "null_default"
    )]
    pub stop_id: String,
    #[serde(rename = "userId", skip_serializing, deserialize_with = "null_default")]
    pub user_id: i64,
    #[serde(rename = "mode", deserialize_with = "null_default")]
    pub mode: String,
    #[serde(rename = "routeLabel", deserialize_with = "null_default")]
    pub route_label: String,
    #[serde(rename = "direction", deserialize_with = "null_default")]
    pub direction: String,
    #[serde(rename = "destination", deserialize_with = "null_default")]
    pub destination: String,
    #[serde(rename = "departureSeconds", deserialize_with = "null_default")]
    pub departure_seconds: i64,
    #[serde(
        rename = "liveRowId",
        skip_serializing_if = "String::is_empty",
        deserialize_with = "null_default"
    )]
    pub live_row_id: String,
    #[serde(
        rename = "scopeKey",
        skip_serializing,
        deserialize_with = "null_default"
    )]
    pub scope_key: String,
    #[serde(rename = "hidden", skip_serializing, deserialize_with = "null_default")]
    pub hidden: bool,
    #[serde(rename = "createdAt", deserialize_with = "null_default")]
    pub created_at: Time,
    #[serde(rename = "sightingLocation", skip_serializing_if = "Option::is_none")]
    pub sighting_location: Option<ReportLocation>,
}

#[derive(Clone, Default, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ReportLocation {
    pub latitude: f64,
    pub longitude: f64,
    pub reported_at: Time,
}

#[derive(Clone, Default, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct AreaReport {
    #[serde(rename = "id", deserialize_with = "null_default")]
    pub id: String,
    #[serde(rename = "userId", skip_serializing, deserialize_with = "null_default")]
    pub user_id: i64,
    #[serde(rename = "latitude", deserialize_with = "null_default")]
    pub latitude: f64,
    #[serde(rename = "longitude", deserialize_with = "null_default")]
    pub longitude: f64,
    #[serde(rename = "radiusMeters", deserialize_with = "null_default")]
    pub radius_meters: i64,
    #[serde(rename = "description", deserialize_with = "null_default")]
    pub description: String,
    #[serde(
        rename = "scopeKey",
        skip_serializing,
        deserialize_with = "null_default"
    )]
    pub scope_key: String,
    #[serde(rename = "hidden", skip_serializing, deserialize_with = "null_default")]
    pub hidden: bool,
    #[serde(rename = "createdAt", deserialize_with = "null_default")]
    pub created_at: Time,
}

#[derive(Clone, Default, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct VehicleReportInput {
    #[serde(rename = "publicVehicleId", deserialize_with = "null_default")]
    pub public_vehicle_id: String,
    #[serde(rename = "stopId", deserialize_with = "null_default")]
    pub stop_id: String,
    #[serde(rename = "mode", deserialize_with = "null_default")]
    pub mode: String,
    #[serde(rename = "routeLabel", deserialize_with = "null_default")]
    pub route_label: String,
    #[serde(rename = "direction", deserialize_with = "null_default")]
    pub direction: String,
    #[serde(rename = "destination", deserialize_with = "null_default")]
    pub destination: String,
    #[serde(rename = "departureSeconds", deserialize_with = "null_default")]
    pub departure_seconds: i64,
    #[serde(rename = "liveRowId", deserialize_with = "null_default")]
    pub live_row_id: String,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
}

#[derive(Clone, Default, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct AreaReportInput {
    #[serde(rename = "latitude", deserialize_with = "null_default")]
    pub latitude: f64,
    #[serde(rename = "longitude", deserialize_with = "null_default")]
    pub longitude: f64,
    #[serde(rename = "radiusMeters", deserialize_with = "null_default")]
    pub radius_meters: i64,
    #[serde(rename = "description", deserialize_with = "null_default")]
    pub description: String,
}

#[derive(Clone, Default, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct PublicStopSighting {
    #[serde(rename = "id", deserialize_with = "null_default")]
    pub id: String,
    #[serde(rename = "stopId", deserialize_with = "null_default")]
    pub stop_id: String,
    #[serde(rename = "stopName", deserialize_with = "null_default")]
    pub stop_name: String,
    #[serde(rename = "createdAt", deserialize_with = "null_default")]
    pub created_at: Time,
}

#[derive(Clone, Default, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct PublicVehicleSighting {
    #[serde(
        rename = "publicVehicleId",
        default,
        skip_serializing_if = "String::is_empty"
    )]
    pub public_vehicle_id: String,
    #[serde(rename = "id", deserialize_with = "null_default")]
    pub id: String,
    #[serde(
        rename = "stopId",
        skip_serializing_if = "String::is_empty",
        deserialize_with = "null_default"
    )]
    pub stop_id: String,
    #[serde(
        rename = "stopName",
        skip_serializing_if = "String::is_empty",
        deserialize_with = "null_default"
    )]
    pub stop_name: String,
    #[serde(rename = "mode", deserialize_with = "null_default")]
    pub mode: String,
    #[serde(rename = "routeLabel", deserialize_with = "null_default")]
    pub route_label: String,
    #[serde(rename = "direction", deserialize_with = "null_default")]
    pub direction: String,
    #[serde(rename = "destination", deserialize_with = "null_default")]
    pub destination: String,
    #[serde(rename = "departureSeconds", deserialize_with = "null_default")]
    pub departure_seconds: i64,
    #[serde(
        rename = "liveRowId",
        skip_serializing_if = "String::is_empty",
        deserialize_with = "null_default"
    )]
    pub live_row_id: String,
    #[serde(rename = "createdAt", deserialize_with = "null_default")]
    pub created_at: Time,
}

#[derive(Clone, Default, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct PublicAreaReport {
    #[serde(rename = "id", deserialize_with = "null_default")]
    pub id: String,
    #[serde(rename = "incidentId", deserialize_with = "null_default")]
    pub incident_id: String,
    #[serde(rename = "latitude", deserialize_with = "null_default")]
    pub latitude: f64,
    #[serde(rename = "longitude", deserialize_with = "null_default")]
    pub longitude: f64,
    #[serde(rename = "radiusMeters", deserialize_with = "null_default")]
    pub radius_meters: i64,
    #[serde(rename = "description", deserialize_with = "null_default")]
    pub description: String,
    #[serde(rename = "createdAt", deserialize_with = "null_default")]
    pub created_at: Time,
}

#[derive(Clone, Default, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct VisibleSightings {
    #[serde(rename = "stopSightings", deserialize_with = "null_default")]
    pub stop_sightings: Option<Vec<PublicStopSighting>>,
    #[serde(rename = "vehicleSightings", deserialize_with = "null_default")]
    pub vehicle_sightings: Option<Vec<PublicVehicleSighting>>,
    #[serde(
        rename = "areaReports",
        skip_serializing_if = "optional_empty",
        deserialize_with = "null_default"
    )]
    pub area_reports: Option<Vec<PublicAreaReport>>,
}

#[derive(Clone, Default, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct ReportResult {
    #[serde(rename = "accepted", deserialize_with = "null_default")]
    pub accepted: bool,
    #[serde(rename = "deduped", deserialize_with = "null_default")]
    pub deduped: bool,
    #[serde(
        rename = "reconciled",
        skip_serializing,
        deserialize_with = "null_default"
    )]
    pub reconciled: bool,
    #[serde(
        rename = "rateLimited",
        skip_serializing_if = "no",
        deserialize_with = "null_default"
    )]
    pub rate_limited: bool,
    #[serde(
        rename = "reason",
        skip_serializing_if = "String::is_empty",
        deserialize_with = "null_default"
    )]
    pub reason: String,
    #[serde(rename = "cooldownRemaining", skip_serializing, skip_deserializing)]
    pub cooldown_remaining: chrono::Duration,
    #[serde(
        rename = "cooldownSeconds",
        skip_serializing_if = "zero",
        deserialize_with = "null_default"
    )]
    pub cooldown_seconds: i64,
    #[serde(
        rename = "incidentId",
        skip_serializing_if = "String::is_empty",
        deserialize_with = "null_default"
    )]
    pub incident_id: String,
}

#[derive(Clone, Default, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct IncidentVote {
    #[serde(rename = "incidentId", deserialize_with = "null_default")]
    pub incident_id: String,
    #[serde(rename = "userId", skip_serializing, deserialize_with = "null_default")]
    pub user_id: i64,
    #[serde(rename = "nickname", deserialize_with = "null_default")]
    pub nickname: String,
    #[serde(rename = "value", deserialize_with = "null_default")]
    pub value: String,
    #[serde(rename = "createdAt", deserialize_with = "null_default")]
    pub created_at: Time,
    #[serde(rename = "updatedAt", deserialize_with = "null_default")]
    pub updated_at: Time,
}

#[derive(Clone, Default, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct IncidentVoteEvent {
    #[serde(rename = "id", deserialize_with = "null_default")]
    pub id: String,
    #[serde(rename = "incidentId", deserialize_with = "null_default")]
    pub incident_id: String,
    #[serde(rename = "userId", skip_serializing, deserialize_with = "null_default")]
    pub user_id: i64,
    #[serde(rename = "nickname", deserialize_with = "null_default")]
    pub nickname: String,
    #[serde(rename = "value", deserialize_with = "null_default")]
    pub value: String,
    #[serde(rename = "source", deserialize_with = "null_default")]
    pub source: String,
    #[serde(rename = "createdAt", deserialize_with = "null_default")]
    pub created_at: Time,
}

#[derive(Clone, Default, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct IncidentComment {
    #[serde(rename = "id", deserialize_with = "null_default")]
    pub id: String,
    #[serde(rename = "incidentId", deserialize_with = "null_default")]
    pub incident_id: String,
    #[serde(rename = "userId", skip_serializing, deserialize_with = "null_default")]
    pub user_id: i64,
    #[serde(rename = "nickname", deserialize_with = "null_default")]
    pub nickname: String,
    #[serde(rename = "body", deserialize_with = "null_default")]
    pub body: String,
    #[serde(rename = "createdAt", deserialize_with = "null_default")]
    pub created_at: Time,
}

#[derive(Clone, Default, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct IncidentVoteSummary {
    #[serde(rename = "ongoing", deserialize_with = "null_default")]
    pub ongoing: i64,
    #[serde(rename = "cleared", deserialize_with = "null_default")]
    pub cleared: i64,
    #[serde(
        rename = "userValue",
        skip_serializing_if = "String::is_empty",
        deserialize_with = "null_default"
    )]
    pub user_value: String,
}

#[derive(Clone, Default, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct IncidentVehicleContext {
    #[serde(
        rename = "publicVehicleId",
        default,
        skip_serializing_if = "String::is_empty"
    )]
    pub public_vehicle_id: String,
    #[serde(
        rename = "scopeKey",
        skip_serializing_if = "String::is_empty",
        deserialize_with = "null_default"
    )]
    pub scope_key: String,
    #[serde(
        rename = "stopId",
        skip_serializing_if = "String::is_empty",
        deserialize_with = "null_default"
    )]
    pub stop_id: String,
    #[serde(
        rename = "stopName",
        skip_serializing_if = "String::is_empty",
        deserialize_with = "null_default"
    )]
    pub stop_name: String,
    #[serde(
        rename = "mode",
        skip_serializing_if = "String::is_empty",
        deserialize_with = "null_default"
    )]
    pub mode: String,
    #[serde(
        rename = "routeLabel",
        skip_serializing_if = "String::is_empty",
        deserialize_with = "null_default"
    )]
    pub route_label: String,
    #[serde(
        rename = "direction",
        skip_serializing_if = "String::is_empty",
        deserialize_with = "null_default"
    )]
    pub direction: String,
    #[serde(
        rename = "destination",
        skip_serializing_if = "String::is_empty",
        deserialize_with = "null_default"
    )]
    pub destination: String,
    #[serde(
        rename = "departureSeconds",
        skip_serializing_if = "zero",
        deserialize_with = "null_default"
    )]
    pub departure_seconds: i64,
    #[serde(
        rename = "liveRowId",
        skip_serializing_if = "String::is_empty",
        deserialize_with = "null_default"
    )]
    pub live_row_id: String,
}

#[derive(Clone, Default, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct IncidentAreaContext {
    #[serde(
        rename = "scopeKey",
        skip_serializing_if = "String::is_empty",
        deserialize_with = "null_default"
    )]
    pub scope_key: String,
    #[serde(rename = "latitude", deserialize_with = "null_default")]
    pub latitude: f64,
    #[serde(rename = "longitude", deserialize_with = "null_default")]
    pub longitude: f64,
    #[serde(rename = "radiusMeters", deserialize_with = "null_default")]
    pub radius_meters: i64,
    #[serde(
        rename = "description",
        skip_serializing_if = "String::is_empty",
        deserialize_with = "null_default"
    )]
    pub description: String,
}

#[derive(Clone, Default, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct IncidentSummary {
    #[serde(rename = "id", deserialize_with = "null_default")]
    pub id: String,
    #[serde(rename = "scope", deserialize_with = "null_default")]
    pub scope: String,
    #[serde(
        rename = "subjectId",
        skip_serializing_if = "String::is_empty",
        deserialize_with = "null_default"
    )]
    pub subject_id: String,
    #[serde(rename = "subjectName", deserialize_with = "null_default")]
    pub subject_name: String,
    #[serde(
        rename = "stopId",
        skip_serializing_if = "String::is_empty",
        deserialize_with = "null_default"
    )]
    pub stop_id: String,
    #[serde(rename = "lastReportName", deserialize_with = "null_default")]
    pub last_report_name: String,
    #[serde(rename = "lastReportAt", deserialize_with = "null_default")]
    pub last_report_at: Time,
    #[serde(rename = "lastReporter", deserialize_with = "null_default")]
    pub last_reporter: String,
    #[serde(rename = "commentCount", deserialize_with = "null_default")]
    pub comment_count: i64,
    #[serde(rename = "votes", deserialize_with = "null_default")]
    pub votes: IncidentVoteSummary,
    #[serde(rename = "active", deserialize_with = "null_default")]
    pub active: bool,
    #[serde(rename = "resolved", deserialize_with = "null_default")]
    pub resolved: bool,
    #[serde(rename = "vehicle", skip_serializing_if = "Option::is_none")]
    pub vehicle: Option<IncidentVehicleContext>,
    #[serde(rename = "area", skip_serializing_if = "Option::is_none")]
    pub area: Option<IncidentAreaContext>,
    #[serde(rename = "sightingLocation", skip_serializing_if = "Option::is_none")]
    pub sighting_location: Option<ReportLocation>,
}

#[derive(Clone, Default, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct IncidentEvent {
    #[serde(rename = "id", deserialize_with = "null_default")]
    pub id: String,
    #[serde(rename = "kind", deserialize_with = "null_default")]
    pub kind: String,
    #[serde(rename = "name", deserialize_with = "null_default")]
    pub name: String,
    #[serde(rename = "nickname", deserialize_with = "null_default")]
    pub nickname: String,
    #[serde(rename = "createdAt", deserialize_with = "null_default")]
    pub created_at: Time,
}

#[derive(Clone, Default, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct IncidentDetail {
    #[serde(rename = "summary", deserialize_with = "null_default")]
    pub summary: IncidentSummary,
    #[serde(rename = "events", deserialize_with = "null_default")]
    pub events: Vec<IncidentEvent>,
    #[serde(rename = "comments", deserialize_with = "null_default")]
    pub comments: Vec<IncidentComment>,
}

pub fn stable_id(user_id: i64) -> String {
    format!("telegram:{user_id}")
}
pub fn nickname(user_id: i64) -> String {
    nickname_for_stable_id(&stable_id(user_id))
}
pub fn nickname_for_stable_id(stable: &str) -> String {
    let adjectives = [
        "Amber", "Cedar", "Silver", "North", "Swift", "Mellow", "Harbor", "Forest", "Granite",
        "Quiet", "Bright", "Saffron", "Willow", "Copper", "River", "Cloud",
    ];
    let nouns = [
        "Scout", "Rider", "Signal", "Beacon", "Traveler", "Watcher", "Harbor", "Comet", "Falcon",
        "Lantern", "Pioneer", "Courier", "Voyager", "Pilot", "Atlas", "Drifter",
    ];
    let stable = if stable.trim().is_empty() {
        "telegram:0"
    } else {
        stable.trim()
    };
    let hash = format!("satiksme:{stable}")
        .bytes()
        .fold(2166136261u32, |hash, b| {
            (hash ^ b as u32).wrapping_mul(16777619)
        });
    format!(
        "{} {} {:03}",
        adjectives[(hash % 16) as usize],
        nouns[((hash >> 8) % 16) as usize],
        hash % 900 + 100
    )
}

pub fn stop_alias(value: &str) -> &str {
    let clean = value.trim();
    let trimmed = clean.trim_start_matches('0');
    if trimmed.is_empty() && !clean.is_empty() {
        "0"
    } else {
        trimmed
    }
}
pub fn find_stop<'a>(catalog: &'a Catalog, value: &str) -> Option<&'a Stop> {
    let value = value.trim();
    if value.is_empty() {
        return None;
    }
    let stops = catalog.stops.as_deref().unwrap_or_default();
    stops
        .iter()
        .find(|s| s.id.trim() == value || s.live_id.trim() == value)
        .or_else(|| {
            stops.iter().find(|s| {
                [s.id.as_str(), s.live_id.as_str()]
                    .iter()
                    .any(|id| !id.trim().is_empty() && stop_alias(id) == stop_alias(value))
            })
        })
}
pub fn stop_names(catalog: &Catalog) -> std::collections::HashMap<String, String> {
    let mut names = std::collections::HashMap::new();
    for stop in catalog.stops.as_deref().unwrap_or_default() {
        let name = stop.name.trim();
        if name.is_empty() {
            continue;
        }
        for id in [
            stop.id.trim(),
            stop.live_id.trim(),
            stop_alias(&stop.id),
            stop_alias(&stop.live_id),
        ] {
            if !id.is_empty() {
                names.entry(id.into()).or_insert_with(|| name.into());
            }
        }
    }
    names
}
