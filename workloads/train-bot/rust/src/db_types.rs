use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct StationRow {
    #[serde(deserialize_with = "null_default")]
    pub id: String,
    #[serde(deserialize_with = "null_default")]
    pub name: String,
    #[serde(deserialize_with = "null_default")]
    pub normalized_key: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub latitude: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub longitude: Option<f64>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Stop {
    #[serde(deserialize_with = "null_default")]
    pub station_id: String,
    #[serde(deserialize_with = "null_default")]
    pub station_name: String,
    #[serde(deserialize_with = "null_default")]
    pub seq: i64,
    #[serde(skip_serializing_if = "String::is_empty")]
    #[serde(deserialize_with = "null_default")]
    pub arrival_at: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    #[serde(deserialize_with = "null_default")]
    pub departure_at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub latitude: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub longitude: Option<f64>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Trip {
    #[serde(deserialize_with = "null_default")]
    pub id: String,
    #[serde(deserialize_with = "null_default")]
    pub service_date: String,
    #[serde(deserialize_with = "null_default")]
    pub from_station_id: String,
    #[serde(deserialize_with = "null_default")]
    pub from_station_name: String,
    #[serde(deserialize_with = "null_default")]
    pub to_station_id: String,
    #[serde(deserialize_with = "null_default")]
    pub to_station_name: String,
    #[serde(deserialize_with = "null_default")]
    pub departure_at: String,
    #[serde(deserialize_with = "null_default")]
    pub arrival_at: String,
    #[serde(deserialize_with = "null_default")]
    pub source_version: String,
    pub stops: Option<Vec<Stop>>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ServiceDay {
    #[serde(deserialize_with = "null_default")]
    pub service_date: String,
    #[serde(deserialize_with = "null_default")]
    pub source_version: String,
    #[serde(deserialize_with = "null_default")]
    pub imported_at: String,
    pub stations: Option<Vec<StationRow>>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SettingsRow {
    #[serde(deserialize_with = "null_default")]
    pub alerts_enabled: bool,
    #[serde(deserialize_with = "null_default")]
    pub alert_style: String,
    #[serde(deserialize_with = "null_default")]
    pub language: String,
    #[serde(deserialize_with = "null_default")]
    pub updated_at: String,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct FavoriteRow {
    #[serde(deserialize_with = "null_default")]
    pub from_station_id: String,
    #[serde(deserialize_with = "null_default")]
    pub from_station_name: String,
    #[serde(deserialize_with = "null_default")]
    pub to_station_id: String,
    #[serde(deserialize_with = "null_default")]
    pub to_station_name: String,
    #[serde(deserialize_with = "null_default")]
    pub created_at: String,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RideRow {
    #[serde(deserialize_with = "null_default")]
    pub train_instance_id: String,
    #[serde(deserialize_with = "null_default")]
    pub boarding_station_id: String,
    #[serde(deserialize_with = "null_default")]
    pub checked_in_at: String,
    #[serde(deserialize_with = "null_default")]
    pub auto_checkout_at: String,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RouteCheckInRow {
    #[serde(deserialize_with = "null_default")]
    pub user_id: String,
    #[serde(deserialize_with = "null_default")]
    pub route_id: String,
    #[serde(deserialize_with = "null_default")]
    pub route_name: String,
    pub station_ids: Option<Vec<String>>,
    #[serde(deserialize_with = "null_default")]
    pub checked_in_at: String,
    #[serde(deserialize_with = "null_default")]
    pub expires_at: String,
    #[serde(deserialize_with = "null_default")]
    pub is_active: bool,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct UndoRideRow {
    #[serde(deserialize_with = "null_default")]
    pub train_instance_id: String,
    #[serde(deserialize_with = "null_default")]
    pub boarding_station_id: String,
    #[serde(deserialize_with = "null_default")]
    pub checked_in_at: String,
    #[serde(deserialize_with = "null_default")]
    pub auto_checkout_at: String,
    #[serde(deserialize_with = "null_default")]
    pub expires_at: String,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct MuteRow {
    #[serde(deserialize_with = "null_default")]
    pub train_instance_id: String,
    #[serde(deserialize_with = "null_default")]
    pub muted_until: String,
    #[serde(deserialize_with = "null_default")]
    pub created_at: String,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SubscriptionRow {
    #[serde(deserialize_with = "null_default")]
    pub train_instance_id: String,
    #[serde(deserialize_with = "null_default")]
    pub expires_at: String,
    #[serde(deserialize_with = "null_default")]
    pub is_active: bool,
    #[serde(deserialize_with = "null_default")]
    pub created_at: String,
    #[serde(deserialize_with = "null_default")]
    pub updated_at: String,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RecentActionRow {
    #[serde(deserialize_with = "null_default")]
    pub updated_at: String,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Rider {
    #[serde(deserialize_with = "null_default")]
    pub stable_id: String,
    #[serde(deserialize_with = "null_default")]
    pub telegram_user_id: String,
    #[serde(deserialize_with = "null_default")]
    pub nickname: String,
    #[serde(deserialize_with = "null_default")]
    pub created_at: String,
    #[serde(deserialize_with = "null_default")]
    pub updated_at: String,
    #[serde(deserialize_with = "null_default")]
    pub last_seen_at: String,
    #[serde(deserialize_with = "null_default")]
    pub settings: SettingsRow,
    pub favorites: Option<Vec<FavoriteRow>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub current_ride: Option<RideRow>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub undo_ride: Option<UndoRideRow>,
    pub mutes: Option<Vec<MuteRow>>,
    pub subscriptions: Option<Vec<SubscriptionRow>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recent_action_state: Option<RecentActionRow>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ActivitySummary {
    #[serde(deserialize_with = "null_default")]
    pub last_report_name: String,
    #[serde(deserialize_with = "null_default")]
    pub last_report_at: String,
    #[serde(deserialize_with = "null_default")]
    pub last_activity_name: String,
    #[serde(deserialize_with = "null_default")]
    pub last_activity_at: String,
    #[serde(deserialize_with = "null_default")]
    pub last_activity_actor: String,
    #[serde(deserialize_with = "null_default")]
    pub last_reporter: String,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ActivityEvent {
    #[serde(deserialize_with = "null_default")]
    pub id: String,
    #[serde(deserialize_with = "null_default")]
    pub kind: String,
    #[serde(deserialize_with = "null_default")]
    pub stable_id: String,
    #[serde(deserialize_with = "null_default")]
    pub nickname: String,
    #[serde(deserialize_with = "null_default")]
    pub name: String,
    #[serde(deserialize_with = "null_default")]
    pub detail: String,
    #[serde(deserialize_with = "null_default")]
    pub created_at: String,
    #[serde(deserialize_with = "null_default")]
    pub signal: String,
    #[serde(deserialize_with = "null_default")]
    pub train_instance_id: String,
    #[serde(deserialize_with = "null_default")]
    pub station_id: String,
    #[serde(deserialize_with = "null_default")]
    pub station_name: String,
    #[serde(deserialize_with = "null_default")]
    pub destination_station_id: String,
    #[serde(deserialize_with = "null_default")]
    pub destination_station_name: String,
    #[serde(deserialize_with = "null_default")]
    pub matched_train_instance_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub latitude: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub longitude: Option<f64>,
    #[serde(skip_serializing_if = "is_zero")]
    #[serde(deserialize_with = "null_default")]
    pub radius_meters: i64,
    #[serde(skip_serializing_if = "String::is_empty")]
    #[serde(deserialize_with = "null_default")]
    pub location_description: String,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ActivityComment {
    #[serde(deserialize_with = "null_default")]
    pub id: String,
    #[serde(deserialize_with = "null_default")]
    pub stable_id: String,
    #[serde(deserialize_with = "null_default")]
    pub nickname: String,
    #[serde(deserialize_with = "null_default")]
    pub body: String,
    #[serde(deserialize_with = "null_default")]
    pub created_at: String,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ActivityVote {
    #[serde(deserialize_with = "null_default")]
    pub stable_id: String,
    #[serde(deserialize_with = "null_default")]
    pub nickname: String,
    #[serde(deserialize_with = "null_default")]
    pub value: String,
    #[serde(deserialize_with = "null_default")]
    pub created_at: String,
    #[serde(deserialize_with = "null_default")]
    pub updated_at: String,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Activity {
    #[serde(deserialize_with = "null_default")]
    pub id: String,
    #[serde(deserialize_with = "null_default")]
    pub scope_type: String,
    #[serde(deserialize_with = "null_default")]
    pub subject_id: String,
    #[serde(deserialize_with = "null_default")]
    pub subject_name: String,
    #[serde(deserialize_with = "null_default")]
    pub service_date: String,
    #[serde(deserialize_with = "null_default")]
    pub active: bool,
    #[serde(deserialize_with = "null_default")]
    pub last_activity_at: String,
    #[serde(deserialize_with = "null_default")]
    pub summary: ActivitySummary,
    pub timeline: Option<Vec<ActivityEvent>>,
    pub comments: Option<Vec<ActivityComment>>,
    pub votes: Option<Vec<ActivityVote>>,
}

fn is_zero(value: &i64) -> bool {
    *value == 0
}
fn null_default<'de, T: Deserialize<'de> + Default, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<T, 2001:db8::1rror> {
    Ok(Option::<T>2001:db8::1serialize(deserializer)?.unwrap_or_default())
}
