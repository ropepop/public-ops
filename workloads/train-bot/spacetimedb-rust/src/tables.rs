use serde::{Deserialize, Serialize};
use spacetimedb::SpacetimeType;

#[derive(Clone, Deserialize, Serialize, SpacetimeType, Default)]
pub struct TrainbotStationDoc {
    pub id: String,
    pub name: String,
    pub normalizedKey: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub latitude: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub longitude: Option<f64>,
}

#[derive(Clone, Deserialize, Serialize, SpacetimeType, Default)]
pub struct TrainbotStopDoc {
    pub stationId: String,
    pub stationName: String,
    pub seq: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub arrivalAt: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub departureAt: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub latitude: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub longitude: Option<f64>,
}

#[derive(Clone, Deserialize, Serialize, SpacetimeType, Default)]
pub struct TrainbotSettingsDoc {
    pub alertsEnabled: bool,
    pub alertStyle: String,
    pub language: String,
    pub updatedAt: String,
}

#[derive(Clone, Deserialize, Serialize, SpacetimeType, Default)]
pub struct TrainbotFavoriteDoc {
    pub fromStationId: String,
    pub fromStationName: String,
    pub toStationId: String,
    pub toStationName: String,
    pub createdAt: String,
}

#[derive(Clone, Deserialize, Serialize, SpacetimeType, Default)]
pub struct TrainbotRideDoc {
    pub trainInstanceId: String,
    pub boardingStationId: String,
    pub checkedInAt: String,
    pub autoCheckoutAt: String,
}

#[derive(Clone, Deserialize, Serialize, SpacetimeType, Default)]
pub struct TrainbotRouteCheckInDoc {
    pub routeId: String,
    pub routeName: String,
    pub stationIds: Vec<String>,
    pub checkedInAt: String,
    pub expiresAt: String,
}

#[derive(Clone, Deserialize, Serialize, SpacetimeType, Default)]
pub struct TrainbotUndoRideDoc {
    pub trainInstanceId: String,
    pub boardingStationId: String,
    pub checkedInAt: String,
    pub autoCheckoutAt: String,
    pub expiresAt: String,
}

#[derive(Clone, Deserialize, Serialize, SpacetimeType, Default)]
pub struct TrainbotMuteDoc {
    pub trainInstanceId: String,
    pub mutedUntil: String,
    pub createdAt: String,
}

#[derive(Clone, Deserialize, Serialize, SpacetimeType, Default)]
pub struct TrainbotSubscriptionDoc {
    pub trainInstanceId: String,
    pub expiresAt: String,
    pub isActive: bool,
    pub createdAt: String,
    pub updatedAt: String,
}

#[derive(Clone, Deserialize, Serialize, SpacetimeType, Default)]
pub struct TrainbotRecentActionStateDoc {
    pub updatedAt: String,
}

#[derive(Clone, Deserialize, Serialize, SpacetimeType, Default)]
pub struct TrainbotActivitySummaryDoc {
    pub lastReportName: String,
    pub lastReportAt: String,
    pub lastActivityName: String,
    pub lastActivityAt: String,
    pub lastActivityActor: String,
    pub lastReporter: String,
}

#[derive(Clone, Deserialize, Serialize, SpacetimeType, Default)]
pub struct TrainbotActivityTimelineDoc {
    pub id: String,
    pub kind: String,
    pub stableId: String,
    pub nickname: String,
    pub name: String,
    pub detail: String,
    pub createdAt: String,
    pub signal: String,
    pub trainInstanceId: String,
    pub stationId: String,
    pub stationName: String,
    pub destinationStationId: String,
    pub destinationStationName: String,
    pub matchedTrainInstanceId: String,
}

#[derive(Clone, Deserialize, Serialize, SpacetimeType, Default)]
pub struct TrainbotActivityCommentDoc {
    pub id: String,
    pub stableId: String,
    pub nickname: String,
    pub body: String,
    pub createdAt: String,
}

#[derive(Clone, Deserialize, Serialize, SpacetimeType, Default)]
pub struct TrainbotActivityVoteDoc {
    pub stableId: String,
    pub nickname: String,
    pub value: String,
    pub createdAt: String,
    pub updatedAt: String,
}

#[derive(Clone, Deserialize, Serialize, SpacetimeType, Default)]
pub struct TrainbotTimelineBucketDoc {
    pub at: String,
    pub signal: String,
    pub count: u32,
}

#[derive(Clone, Deserialize, Serialize, SpacetimeType, Default)]
pub struct TrainbotFeedImportDoc {
    pub importId: String,
    pub serviceDate: String,
    pub sourceVersion: String,
    pub status: String,
    pub eventCount: u32,
    pub committedAt: String,
    pub abortedAt: String,
    pub createdAt: String,
    pub updatedAt: String,
}

#[derive(Clone, Deserialize, Serialize, SpacetimeType, Default)]
pub struct TrainbotFeedEventDoc {
    pub id: String,
    pub importId: String,
    pub serviceDate: String,
    pub kind: String,
    pub entityId: String,
    pub sourceVersion: String,
    pub createdAt: String,
    pub payloadJson: String,
}

#[derive(Clone, Deserialize, Serialize, SpacetimeType, Default)]
pub struct TrainbotMyProfileView {
    pub stableId: String,
    pub nickname: String,
    pub alertsEnabled: bool,
    pub alertStyle: String,
    pub language: String,
    pub updatedAt: String,
}

#[derive(Clone, Deserialize, Serialize, SpacetimeType, Default)]
pub struct TrainbotMyRideView {
    pub trainInstanceId: String,
    pub boardingStationId: String,
    pub checkedInAt: String,
    pub autoCheckoutAt: String,
    pub undoTrainInstanceId: String,
    pub undoBoardingStationId: String,
    pub undoCheckedInAt: String,
    pub undoAutoCheckoutAt: String,
    pub undoExpiresAt: String,
}

#[derive(Clone, Deserialize, Serialize, SpacetimeType, Default)]
pub struct TrainbotMyTrainPrefView {
    pub trainInstanceId: String,
    pub mutedUntil: String,
    pub subscriptionExpiresAt: String,
}

#[derive(Clone, Deserialize, Serialize, SpacetimeType, Default)]
pub struct TrainbotMyIncidentVoteView {
    pub incidentId: String,
    pub value: String,
}

#[derive(Clone, Deserialize, Serialize, SpacetimeType, Default)]
pub struct TrainbotPublicNetworkMapLiveRow {
    pub kind: String,
    pub id: String,
    pub serviceDate: String,
    pub stationId: String,
    pub stationName: String,
    pub normalizedKey: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub latitude: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub longitude: Option<f64>,
    pub incidentId: String,
    pub destinationStationId: String,
    pub destinationStationName: String,
    pub matchedTrainInstanceId: String,
    pub createdAt: String,
    pub isRecent: bool,
}

#[spacetimedb::table(accessor = trainbot_service_day)]
#[derive(Clone, Deserialize, Serialize, Default)]
pub struct TrainbotServiceDay {
    #[primary_key]
    pub serviceDate: String,
    pub sourceVersion: String,
    pub importedAt: String,
    pub stations: Vec<TrainbotStationDoc>,
}

#[spacetimedb::table(accessor = trainbot_trip)]
#[derive(Clone, Deserialize, Serialize, Default)]
pub struct TrainbotTrip {
    #[primary_key]
    pub id: String,
    #[index(btree)]
    pub serviceDate: String,
    pub fromStationId: String,
    pub fromStationName: String,
    pub toStationId: String,
    pub toStationName: String,
    pub departureAt: String,
    pub arrivalAt: String,
    pub sourceVersion: String,
    pub stops: Vec<TrainbotStopDoc>,
}

#[spacetimedb::table(accessor = trainbot_rider)]
#[derive(Clone, Deserialize, Serialize, Default)]
pub struct TrainbotRider {
    #[primary_key]
    pub stableId: String,
    #[index(btree)]
    pub telegramUserId: String,
    pub nickname: String,
    pub createdAt: String,
    pub updatedAt: String,
    pub lastSeenAt: String,
    pub settings: TrainbotSettingsDoc,
    pub favorites: Vec<TrainbotFavoriteDoc>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub currentRide: Option<TrainbotRideDoc>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub undoRide: Option<TrainbotUndoRideDoc>,
    pub mutes: Vec<TrainbotMuteDoc>,
    pub subscriptions: Vec<TrainbotSubscriptionDoc>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recentActionState: Option<TrainbotRecentActionStateDoc>,
}

#[spacetimedb::table(accessor = trainbot_activity)]
#[derive(Clone, Deserialize, Serialize, Default)]
pub struct TrainbotActivity {
    #[primary_key]
    pub id: String,
    #[index(btree)]
    pub scopeType: String,
    #[index(btree)]
    pub subjectId: String,
    pub subjectName: String,
    #[index(btree)]
    pub serviceDate: String,
    pub active: bool,
    #[index(btree)]
    pub lastActivityAt: String,
    pub summary: TrainbotActivitySummaryDoc,
    pub timeline: Vec<TrainbotActivityTimelineDoc>,
    pub comments: Vec<TrainbotActivityCommentDoc>,
    pub votes: Vec<TrainbotActivityVoteDoc>,
}

#[spacetimedb::table(accessor = trainbot_ops_state)]
#[derive(Clone, Deserialize, Serialize, Default)]
pub struct TrainbotOpsState {
    #[primary_key]
    pub id: String,
    #[index(btree)]
    pub kind: String,
    #[index(btree)]
    pub scopeKey: String,
    #[index(btree)]
    pub serviceDate: String,
    pub updatedAt: String,
    pub sourceVersion: String,
    pub payloadJson: String,
}

#[spacetimedb::table(accessor = trainbot_runtime_state, public)]
#[derive(Clone, Deserialize, Serialize, Default)]
pub struct TrainbotRuntimeState {
    #[primary_key]
    pub id: String,
    pub requestedServiceDate: String,
    pub effectiveServiceDate: String,
    pub loadedServiceDate: String,
    pub fallbackActive: bool,
    pub cutoffHour: u32,
    pub available: bool,
    pub sameDayFresh: bool,
    pub updatedAt: String,
}

#[spacetimedb::table(accessor = trainbot_runtime_config)]
#[derive(Clone, Deserialize, Serialize, Default)]
pub struct TrainbotRuntimeConfig {
    #[primary_key]
    pub id: String,
    pub scheduleCutoffHour: u32,
    pub updatedAt: String,
}

#[spacetimedb::table(accessor = trainbot_maintenance_state)]
#[derive(Clone, Deserialize, Serialize, Default)]
pub struct TrainbotMaintenanceState {
    #[primary_key]
    pub id: String,
    pub updatedAt: String,
    pub checkinsDeleted: u32,
    pub subscriptionsDeleted: u32,
    pub reportsDeleted: u32,
    pub stationSightingsDeleted: u32,
    pub trainStopsDeleted: u32,
    pub trainsDeleted: u32,
    pub feedEventsDeleted: u32,
    pub feedImportsDeleted: u32,
    pub importChunksDeleted: u32,
}

#[spacetimedb::table(accessor = trainbot_test_login_ticket)]
#[derive(Clone, Deserialize, Serialize, Default)]
pub struct TrainbotTestLoginTicket {
    #[primary_key]
    pub nonceHash: String,
    pub stableId: String,
    pub expiresAt: String,
    pub consumedAt: String,
}

#[spacetimedb::table(accessor = trainbot_active_bundle)]
#[derive(Clone, Deserialize, Serialize, Default)]
pub struct TrainbotActiveBundle {
    #[primary_key]
    pub id: String,
    pub version: String,
    pub serviceDate: String,
    pub generatedAt: String,
    pub sourceVersion: String,
    pub updatedAt: String,
}

#[spacetimedb::table(accessor = trainbot_station, public)]
#[derive(Clone, Deserialize, Serialize, Default)]
pub struct TrainbotStation {
    #[primary_key]
    pub id: String,
    #[index(btree)]
    pub serviceDate: String,
    pub name: String,
    pub normalizedKey: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub latitude: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub longitude: Option<f64>,
}

#[spacetimedb::table(accessor = trainbot_trip_stop, public)]
#[derive(Clone, Deserialize, Serialize, Default)]
pub struct TrainbotTripStop {
    #[primary_key]
    pub id: String,
    #[index(btree)]
    pub trainId: String,
    #[index(btree)]
    pub serviceDate: String,
    #[index(btree)]
    pub stationId: String,
    pub stationName: String,
    pub seq: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub arrivalAt: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub departureAt: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub latitude: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub longitude: Option<f64>,
}

#[spacetimedb::table(accessor = trainbot_trip_live, public)]
#[derive(Clone, Deserialize, Serialize, Default)]
pub struct TrainbotTripLive {
    #[primary_key]
    pub trainId: String,
    #[index(btree)]
    pub serviceDate: String,
    pub state: String,
    pub confidence: String,
    pub uniqueReporters: u32,
    pub riders: u32,
    pub lastReportAt: String,
    pub updatedAt: String,
}

#[spacetimedb::table(accessor = trainbot_trip_timeline_bucket, public)]
#[derive(Clone, Deserialize, Serialize, Default)]
pub struct TrainbotTripTimelineBucket {
    #[primary_key]
    pub id: String,
    #[index(btree)]
    pub trainId: String,
    #[index(btree)]
    pub serviceDate: String,
    pub at: String,
    pub signal: String,
    pub count: u32,
}

#[spacetimedb::table(accessor = trainbot_public_sighting, public)]
#[derive(Clone, Deserialize, Serialize, Default)]
pub struct TrainbotPublicSighting {
    #[primary_key]
    pub id: String,
    #[index(btree)]
    pub incidentId: String,
    #[index(btree)]
    pub serviceDate: String,
    #[index(btree)]
    pub stationId: String,
    pub stationName: String,
    pub destinationStationId: String,
    pub destinationStationName: String,
    #[index(btree)]
    pub matchedTrainInstanceId: String,
    pub createdAt: String,
    pub isRecent: bool,
}

#[spacetimedb::table(accessor = trainbot_incident_summary, public)]
#[derive(Clone, Deserialize, Serialize, Default)]
pub struct TrainbotIncidentSummary {
    #[primary_key]
    pub id: String,
    #[index(btree)]
    pub scopeType: String,
    #[index(btree)]
    pub subjectId: String,
    pub subjectName: String,
    #[index(btree)]
    pub serviceDate: String,
    pub active: bool,
    pub lastReportName: String,
    pub lastReportAt: String,
    pub lastActivityName: String,
    pub lastActivityAt: String,
    pub lastActivityActor: String,
    pub lastReporter: String,
    pub commentCount: u32,
    pub ongoingVotes: u32,
    pub clearedVotes: u32,
    pub locationKind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub latitude: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub longitude: Option<f64>,
    pub radiusMeters: u32,
    pub locationDescription: String,
    pub mapTargetType: String,
    pub mapTargetTrainInstanceId: String,
    pub mapTargetStationId: String,
    pub mapTargetIncidentId: String,
}

#[spacetimedb::table(accessor = trainbot_incident_event, public)]
#[derive(Clone, Deserialize, Serialize, Default)]
pub struct TrainbotIncidentEvent {
    #[primary_key]
    pub id: String,
    #[index(btree)]
    pub incidentId: String,
    #[index(btree)]
    pub serviceDate: String,
    pub kind: String,
    pub name: String,
    pub detail: String,
    pub nickname: String,
    pub createdAt: String,
    pub signal: String,
}

#[spacetimedb::table(accessor = trainbot_incident_comment, public)]
#[derive(Clone, Deserialize, Serialize, Default)]
pub struct TrainbotIncidentComment {
    #[primary_key]
    pub id: String,
    #[index(btree)]
    pub incidentId: String,
    #[index(btree)]
    pub serviceDate: String,
    pub nickname: String,
    pub body: String,
    pub createdAt: String,
}

#[spacetimedb::table(accessor = trainbot_import_chunk)]
#[derive(Clone, Deserialize, Serialize, Default)]
pub struct TrainbotImportChunk {
    #[primary_key]
    pub id: String,
    #[index(btree)]
    pub importId: String,
    #[index(btree)]
    pub chunkKind: String,
    #[index(btree)]
    pub serviceDate: String,
    pub sourceVersion: String,
    pub createdAt: String,
    pub payloadJson: String,
}

#[spacetimedb::table(accessor = trainbot_feed_import)]
#[derive(Clone, Deserialize, Serialize, Default)]
pub struct TrainbotFeedImport {
    #[primary_key]
    pub importId: String,
    #[index(btree)]
    pub serviceDate: String,
    pub sourceVersion: String,
    pub createdAt: String,
    pub updatedAt: String,
}

#[spacetimedb::table(accessor = trainbot_feed_event)]
#[derive(Clone, Deserialize, Serialize, Default)]
pub struct TrainbotFeedEvent {
    #[primary_key]
    pub id: String,
    #[index(btree)]
    pub importId: String,
    #[index(btree)]
    pub serviceDate: String,
    #[index(btree)]
    pub kind: String,
    #[index(btree)]
    pub entityId: String,
    pub sourceVersion: String,
    #[index(btree)]
    pub createdAt: String,
    pub payloadJson: String,
}

#[spacetimedb::table(accessor = trainbot_job, scheduled(crate::run_trainbot_job))]
#[derive(Clone)]
pub struct TrainbotJob {
    #[primary_key]
    #[auto_inc]
    pub scheduled_id: u64,
    pub scheduled_at: spacetimedb::ScheduleAt,
    #[index(btree)]
    pub jobId: String,
    #[index(btree)]
    pub kind: String,
    #[index(btree)]
    pub subjectId: String,
    #[index(btree)]
    pub serviceDate: String,
    pub createdAt: String,
    pub payloadJson: String,
}

#[spacetimedb::table(accessor = trainbot_service_station, public)]
#[derive(Clone, Deserialize, Serialize, Default)]
pub struct TrainbotServiceStation {
    #[primary_key]
    pub id: String,
    #[index(btree)]
    pub stationId: String,
    #[index(btree)]
    pub serviceDate: String,
    pub name: String,
    pub normalizedKey: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub latitude: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub longitude: Option<f64>,
}

#[spacetimedb::table(accessor = trainbot_trip_public, public)]
#[derive(Clone, Deserialize, Serialize, Default)]
pub struct TrainbotTripPublic {
    #[primary_key]
    pub id: String,
    #[index(btree)]
    pub serviceDate: String,
    pub fromStationId: String,
    pub fromStationName: String,
    pub toStationId: String,
    pub toStationName: String,
    pub departureAt: String,
    pub arrivalAt: String,
    pub sourceVersion: String,
    pub state: String,
    pub confidence: String,
    pub uniqueReporters: u32,
    pub riders: u32,
    pub lastReportAt: String,
    pub updatedAt: String,
    pub recentTimeline: Vec<TrainbotTimelineBucketDoc>,
}

#[spacetimedb::table(accessor = trainbot_rider_identity)]
#[derive(Clone, Deserialize, Serialize, Default)]
pub struct TrainbotRiderIdentity {
    #[primary_key]
    pub stableId: String,
    #[index(btree)]
    pub senderIdentity: String,
    #[index(btree)]
    pub telegramUserId: String,
    pub nickname: String,
    pub createdAt: String,
    pub updatedAt: String,
    pub lastSeenAt: String,
}

#[spacetimedb::table(accessor = trainbot_rider_settings)]
#[derive(Clone, Deserialize, Serialize, Default)]
pub struct TrainbotRiderSettings {
    #[primary_key]
    pub stableId: String,
    pub alertsEnabled: bool,
    pub alertStyle: String,
    pub language: String,
    pub updatedAt: String,
}

#[spacetimedb::table(accessor = trainbot_favorite_route)]
#[derive(Clone, Deserialize, Serialize, Default)]
pub struct TrainbotFavoriteRoute {
    #[primary_key]
    pub id: String,
    #[index(btree)]
    pub stableId: String,
    pub fromStationId: String,
    pub fromStationName: String,
    pub toStationId: String,
    pub toStationName: String,
    pub createdAt: String,
}

#[spacetimedb::table(accessor = trainbot_active_checkin)]
#[derive(Clone, Deserialize, Serialize, Default)]
pub struct TrainbotActiveCheckin {
    #[primary_key]
    pub stableId: String,
    #[index(btree)]
    pub trainInstanceId: String,
    pub boardingStationId: String,
    pub checkedInAt: String,
    pub autoCheckoutAt: String,
}

#[spacetimedb::table(accessor = trainbot_route_checkin)]
#[derive(Clone, Deserialize, Serialize, Default)]
pub struct TrainbotRouteCheckin {
    #[primary_key]
    pub stableId: String,
    #[index(btree)]
    pub routeId: String,
    pub routeName: String,
    pub stationIds: Vec<String>,
    pub checkedInAt: String,
    #[index(btree)]
    pub expiresAt: String,
}

#[spacetimedb::table(accessor = trainbot_undo_checkout)]
#[derive(Clone, Deserialize, Serialize, Default)]
pub struct TrainbotUndoCheckout {
    #[primary_key]
    pub stableId: String,
    #[index(btree)]
    pub trainInstanceId: String,
    pub boardingStationId: String,
    pub checkedInAt: String,
    pub autoCheckoutAt: String,
    pub expiresAt: String,
}

#[spacetimedb::table(accessor = trainbot_train_mute)]
#[derive(Clone, Deserialize, Serialize, Default)]
pub struct TrainbotTrainMute {
    #[primary_key]
    pub id: String,
    #[index(btree)]
    pub stableId: String,
    #[index(btree)]
    pub trainInstanceId: String,
    pub mutedUntil: String,
    pub createdAt: String,
}

#[spacetimedb::table(accessor = trainbot_train_subscription)]
#[derive(Clone, Deserialize, Serialize, Default)]
pub struct TrainbotTrainSubscription {
    #[primary_key]
    pub id: String,
    #[index(btree)]
    pub stableId: String,
    #[index(btree)]
    pub trainInstanceId: String,
    pub expiresAt: String,
    pub isActive: bool,
    pub createdAt: String,
    pub updatedAt: String,
}

#[spacetimedb::table(accessor = trainbot_recent_action_state)]
#[derive(Clone, Deserialize, Serialize, Default)]
pub struct TrainbotRecentActionState {
    #[primary_key]
    pub stableId: String,
    pub updatedAt: String,
}

#[spacetimedb::table(accessor = trainbot_incident_vote)]
#[derive(Clone, Deserialize, Serialize, Default)]
pub struct TrainbotIncidentVote {
    #[primary_key]
    pub id: String,
    #[index(btree)]
    pub incidentId: String,
    #[index(btree)]
    pub stableId: String,
    pub nickname: String,
    pub value: String,
    pub createdAt: String,
    pub updatedAt: String,
}

#[spacetimedb::table(accessor = trainbot_incident_vote_event)]
#[derive(Clone, Deserialize, Serialize, Default)]
pub struct TrainbotIncidentVoteEvent {
    #[primary_key]
    pub id: String,
    #[index(btree)]
    pub incidentId: String,
    #[index(btree)]
    pub stableId: String,
    pub value: String,
    #[index(btree)]
    pub createdAt: String,
}
