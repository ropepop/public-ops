use crate::time::Time;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct TrainInstance {
    #[serde(rename = "id")]
    pub id: String,
    #[serde(rename = "serviceDate")]
    pub service_date: String,
    #[serde(rename = "fromStation")]
    pub from_station: String,
    #[serde(rename = "toStation")]
    pub to_station: String,
    #[serde(rename = "departureAt")]
    pub departure_at: Time,
    #[serde(rename = "arrivalAt")]
    pub arrival_at: Time,
    #[serde(rename = "sourceVersion")]
    pub source_version: String,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Station {
    #[serde(rename = "id")]
    pub id: String,
    #[serde(rename = "name")]
    pub name: String,
    #[serde(rename = "normalizedKey")]
    pub normalized_key: String,
    #[serde(rename = "latitude", skip_serializing_if = "Option::is_none")]
    pub latitude: Option<f64>,
    #[serde(rename = "longitude", skip_serializing_if = "Option::is_none")]
    pub longitude: Option<f64>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct TrainStop {
    #[serde(rename = "trainInstanceId")]
    pub train_instance_id: String,
    #[serde(rename = "stationId")]
    pub station_id: String,
    #[serde(rename = "stationName")]
    pub station_name: String,
    #[serde(rename = "seq")]
    pub seq: i64,
    #[serde(rename = "arrivalAt", skip_serializing_if = "Option::is_none")]
    pub arrival_at: Option<Time>,
    #[serde(rename = "departureAt", skip_serializing_if = "Option::is_none")]
    pub departure_at: Option<Time>,
    #[serde(rename = "latitude", skip_serializing_if = "Option::is_none")]
    pub latitude: Option<f64>,
    #[serde(rename = "longitude", skip_serializing_if = "Option::is_none")]
    pub longitude: Option<f64>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct StationWindowTrain {
    #[serde(rename = "train")]
    pub train: TrainInstance,
    #[serde(rename = "stationId")]
    pub station_id: String,
    #[serde(rename = "stationName")]
    pub station_name: String,
    #[serde(rename = "passAt")]
    pub pass_at: Time,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct RouteWindowTrain {
    #[serde(rename = "train")]
    pub train: TrainInstance,
    #[serde(rename = "fromStationId")]
    pub from_station_id: String,
    #[serde(rename = "fromStationName")]
    pub from_station_name: String,
    #[serde(rename = "toStationId")]
    pub to_station_id: String,
    #[serde(rename = "toStationName")]
    pub to_station_name: String,
    #[serde(rename = "fromPassAt")]
    pub from_pass_at: Time,
    #[serde(rename = "toPassAt")]
    pub to_pass_at: Time,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct CheckIn {
    #[serde(rename = "userId")]
    pub user_id: i64,
    #[serde(rename = "trainInstanceId")]
    pub train_instance_id: String,
    #[serde(rename = "boardingStationId", skip_serializing_if = "Option::is_none")]
    pub boarding_station_id: Option<String>,
    #[serde(rename = "checkedInAt")]
    pub checked_in_at: Time,
    #[serde(rename = "autoCheckoutAt")]
    pub auto_checkout_at: Time,
    #[serde(rename = "mutedUntil", skip_serializing_if = "Option::is_none")]
    pub muted_until: Option<Time>,
    #[serde(rename = "isActive")]
    pub is_active: bool,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct RouteCheckInRoute {
    #[serde(rename = "id")]
    pub id: String,
    #[serde(rename = "name")]
    pub name: String,
    #[serde(rename = "stationIds")]
    pub station_ids: Vec<String>,
    #[serde(rename = "stationNames")]
    pub station_names: Vec<String>,
    #[serde(rename = "stationCount")]
    pub station_count: i64,
    #[serde(rename = "supplemental", skip_serializing_if = "std::ops::Not::not")]
    pub supplemental: bool,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct RouteCheckIn {
    #[serde(rename = "userId")]
    pub user_id: i64,
    #[serde(rename = "routeId")]
    pub route_id: String,
    #[serde(rename = "routeName")]
    pub route_name: String,
    #[serde(rename = "stationIds")]
    pub station_ids: Vec<String>,
    #[serde(rename = "stationNames", skip_serializing_if = "Vec::is_empty")]
    pub station_names: Vec<String>,
    #[serde(rename = "checkedInAt")]
    pub checked_in_at: Time,
    #[serde(rename = "expiresAt")]
    pub expires_at: Time,
    #[serde(rename = "isActive")]
    pub is_active: bool,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Subscription {
    #[serde(rename = "userId")]
    pub user_id: i64,
    #[serde(rename = "trainInstanceId")]
    pub train_instance_id: String,
    #[serde(rename = "expiresAt")]
    pub expires_at: Time,
    #[serde(rename = "isActive")]
    pub is_active: bool,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct FavoriteRoute {
    #[serde(rename = "userId")]
    pub user_id: i64,
    #[serde(rename = "fromStationId")]
    pub from_station_id: String,
    #[serde(rename = "fromStationName")]
    pub from_station_name: String,
    #[serde(rename = "toStationId")]
    pub to_station_id: String,
    #[serde(rename = "toStationName")]
    pub to_station_name: String,
    #[serde(rename = "createdAt")]
    pub created_at: Time,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct ReportEvent {
    #[serde(rename = "id")]
    pub id: String,
    #[serde(rename = "trainInstanceId")]
    pub train_instance_id: String,
    #[serde(rename = "userId")]
    pub user_id: i64,
    #[serde(rename = "signal")]
    pub signal: String,
    #[serde(rename = "createdAt")]
    pub created_at: Time,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct StationSighting {
    #[serde(rename = "id")]
    pub id: String,
    #[serde(rename = "stationId")]
    pub station_id: String,
    #[serde(rename = "stationName", skip_serializing_if = "String::is_empty")]
    pub station_name: String,
    #[serde(
        rename = "destinationStationId",
        skip_serializing_if = "Option::is_none"
    )]
    pub destination_station_id: Option<String>,
    #[serde(
        rename = "destinationStationName",
        skip_serializing_if = "String::is_empty"
    )]
    pub destination_station_name: String,
    #[serde(
        rename = "matchedTrainInstanceId",
        skip_serializing_if = "Option::is_none"
    )]
    pub matched_train_instance_id: Option<String>,
    #[serde(skip)]
    pub user_id: i64,
    #[serde(rename = "createdAt")]
    pub created_at: Time,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct LocationReport {
    #[serde(rename = "id")]
    pub id: String,
    #[serde(rename = "scope")]
    pub scope: String,
    #[serde(rename = "subjectId")]
    pub subject_id: String,
    #[serde(rename = "subjectName")]
    pub subject_name: String,
    #[serde(rename = "latitude", skip_serializing_if = "Option::is_none")]
    pub latitude: Option<f64>,
    #[serde(rename = "longitude", skip_serializing_if = "Option::is_none")]
    pub longitude: Option<f64>,
    #[serde(rename = "radiusMeters", skip_serializing_if = "is_zero")]
    pub radius_meters: i64,
    #[serde(rename = "description", skip_serializing_if = "String::is_empty")]
    pub description: String,
    #[serde(skip)]
    pub user_id: i64,
    #[serde(rename = "createdAt")]
    pub created_at: Time,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct UserSettings {
    #[serde(rename = "userId")]
    pub user_id: i64,
    #[serde(rename = "alertsEnabled")]
    pub alerts_enabled: bool,
    #[serde(rename = "alertStyle")]
    pub alert_style: String,
    #[serde(rename = "language")]
    pub language: String,
    #[serde(rename = "updatedAt")]
    pub updated_at: Time,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct TrainStatus {
    #[serde(rename = "state")]
    pub state: String,
    #[serde(rename = "lastReportAt", skip_serializing_if = "Option::is_none")]
    pub last_report_at: Option<Time>,
    #[serde(rename = "confidence")]
    pub confidence: String,
    #[serde(rename = "uniqueReporters")]
    pub unique_reporters: i64,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct IncidentVote {
    #[serde(rename = "incidentId")]
    pub incident_id: String,
    #[serde(skip)]
    pub user_id: i64,
    #[serde(rename = "nickname")]
    pub nickname: String,
    #[serde(rename = "value")]
    pub value: String,
    #[serde(rename = "createdAt")]
    pub created_at: Time,
    #[serde(rename = "updatedAt")]
    pub updated_at: Time,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct IncidentVoteEvent {
    #[serde(rename = "id")]
    pub id: String,
    #[serde(rename = "incidentId")]
    pub incident_id: String,
    #[serde(skip)]
    pub user_id: i64,
    #[serde(rename = "nickname")]
    pub nickname: String,
    #[serde(rename = "value")]
    pub value: String,
    #[serde(rename = "createdAt")]
    pub created_at: Time,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct IncidentComment {
    #[serde(rename = "id")]
    pub id: String,
    #[serde(rename = "incidentId")]
    pub incident_id: String,
    #[serde(skip)]
    pub user_id: i64,
    #[serde(rename = "nickname")]
    pub nickname: String,
    #[serde(rename = "body")]
    pub body: String,
    #[serde(rename = "createdAt")]
    pub created_at: Time,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct IncidentVoteSummary {
    #[serde(rename = "ongoing")]
    pub ongoing: i64,
    #[serde(rename = "cleared")]
    pub cleared: i64,
    #[serde(rename = "userValue", skip_serializing_if = "String::is_empty")]
    pub user_value: String,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct IncidentSummary {
    #[serde(rename = "id")]
    pub id: String,
    #[serde(rename = "scope")]
    pub scope: String,
    #[serde(rename = "subjectId", skip_serializing_if = "String::is_empty")]
    pub subject_id: String,
    #[serde(rename = "subjectName")]
    pub subject_name: String,
    #[serde(rename = "location", skip_serializing_if = "Option::is_none")]
    pub location: Option<IncidentLocation>,
    #[serde(rename = "mapTarget", skip_serializing_if = "Option::is_none")]
    pub map_target: Option<IncidentMapTarget>,
    #[serde(rename = "lastReportName")]
    pub last_report_name: String,
    #[serde(rename = "lastReportAt")]
    pub last_report_at: Time,
    #[serde(rename = "lastActivityName", skip_serializing_if = "String::is_empty")]
    pub last_activity_name: String,
    #[serde(rename = "lastActivityAt")]
    pub last_activity_at: Time,
    #[serde(rename = "lastActivityActor", skip_serializing_if = "String::is_empty")]
    pub last_activity_actor: String,
    #[serde(rename = "lastReporter")]
    pub last_reporter: String,
    #[serde(rename = "commentCount")]
    pub comment_count: i64,
    #[serde(rename = "votes")]
    pub votes: IncidentVoteSummary,
    #[serde(rename = "active")]
    pub active: bool,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct IncidentLocation {
    #[serde(rename = "kind")]
    pub kind: String,
    #[serde(rename = "latitude", skip_serializing_if = "Option::is_none")]
    pub latitude: Option<f64>,
    #[serde(rename = "longitude", skip_serializing_if = "Option::is_none")]
    pub longitude: Option<f64>,
    #[serde(rename = "radiusMeters", skip_serializing_if = "is_zero")]
    pub radius_meters: i64,
    #[serde(rename = "description", skip_serializing_if = "String::is_empty")]
    pub description: String,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct IncidentMapTarget {
    #[serde(rename = "type")]
    pub r#type: String,
    #[serde(rename = "trainInstanceId", skip_serializing_if = "String::is_empty")]
    pub train_instance_id: String,
    #[serde(rename = "stationId", skip_serializing_if = "String::is_empty")]
    pub station_id: String,
    #[serde(rename = "incidentId", skip_serializing_if = "String::is_empty")]
    pub incident_id: String,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct IncidentEvent {
    #[serde(rename = "id")]
    pub id: String,
    #[serde(rename = "kind")]
    pub kind: String,
    #[serde(rename = "name")]
    pub name: String,
    #[serde(rename = "detail", skip_serializing_if = "String::is_empty")]
    pub detail: String,
    #[serde(rename = "nickname")]
    pub nickname: String,
    #[serde(rename = "createdAt")]
    pub created_at: Time,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct IncidentDetail {
    #[serde(rename = "summary")]
    pub summary: IncidentSummary,
    #[serde(rename = "events")]
    pub events: Vec<IncidentEvent>,
    #[serde(rename = "comments")]
    pub comments: Option<Vec<IncidentComment>>,
}

fn is_zero(value: &i64) -> bool {
    *value == 0
}

pub fn normalize_station(value: &str) -> String {
    value
        .trim()
        .to_lowercase()
        .chars()
        .map(|c| match c {
            'ā' => 'a',
            'č' => 'c',
            'ē' => 'e',
            'ģ' => 'g',
            'ī' => 'i',
            'ķ' => 'k',
            'ļ' => 'l',
            'ņ' => 'n',
            'š' => 's',
            'ū' => 'u',
            'ž' => 'z',
            '-' => ' ',
            other => other,
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}
pub fn station_id(value: &str) -> String {
    normalize_station(value).replace(' ', "-")
}
fn fnv(value: &str) -> u32 {
    value.bytes().fold(2166136261, |hash, byte| {
        (hash ^ u32::from(byte)).wrapping_mul(16777619)
    })
}
pub fn area_incident_id(subject: &str, date: &str) -> String {
    format!(
        "area:pub-{:08x}",
        fnv(&format!("{}|{}", subject.trim(), date.trim()))
    )
}
pub fn nickname(user_id: i64) -> String {
    let adjectives = [
        "Amber", "Cedar", "Silver", "North", "Swift", "Mellow", "Harbor", "Forest", "Granite",
        "Quiet", "Bright", "Saffron", "Willow", "Copper", "River", "Cloud",
    ];
    let nouns = [
        "Scout", "Rider", "Signal", "Beacon", "Traveler", "Watcher", "Harbor", "Comet", "Falcon",
        "Lantern", "Pioneer", "Courier", "Voyager", "Pilot", "Atlas", "Drifter",
    ];
    let hash = fnv(&format!("train:{user_id}"));
    format!(
        "{} {} {:03}",
        adjectives[hash as usize % 16],
        nouns[(hash >> 8) as usize % 16],
        hash % 900 + 100
    )
}

// Preserve encoding/json replacement for every invalid input byte.
pub(crate) fn go_lossy(mut bytes: &[u8]) -> String {
    let mut out = String::new();
    loop {
        match std::str::from_utf8(bytes) {
            Ok(text) => {
                out.push_str(text);
                return out;
            }
            Err(error) => {
                let valid = error.valid_up_to();
                out.push_str(std::str::from_utf8(&bytes[..valid]).unwrap());
                let invalid = error.error_len().unwrap_or(bytes.len() - valid);
                out.extend(std::iter::repeat_n('\u{fffd}', invalid));
                bytes = &bytes[valid + invalid..];
            }
        }
    }
}
