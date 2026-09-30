use spacetimedb::SpacetimeType;

#[derive(Clone, serde::Deserialize, serde::Serialize, SpacetimeType)]
pub struct SatiksmeVehicleContextDoc {
    pub scopeKey: String,
    pub stopId: String,
    pub stopName: String,
    pub mode: String,
    pub routeLabel: String,
    pub direction: String,
    pub destination: String,
    pub departureSeconds: u32,
    pub liveRowId: String,
}

#[derive(Clone, serde::Deserialize, serde::Serialize, SpacetimeType)]
pub struct SatiksmeAreaContextDoc {
    pub scopeKey: String,
    pub latitude: f64,
    pub longitude: f64,
    pub radiusMeters: u32,
    pub description: String,
}

#[spacetimedb::table(accessor = satiksmebot_active_bundle, public)]
#[derive(Clone, serde::Deserialize, serde::Serialize)]
pub struct SatiksmebotActiveBundle {
    #[primary_key]
    pub id: String,
    pub version: String,
    pub generatedAt: String,
    pub stopCount: u32,
    pub routeCount: u32,
    pub updatedAt: String,
}

#[spacetimedb::table(accessor = satiksmebot_stop_catalog, public)]
#[derive(Clone, serde::Deserialize, serde::Serialize)]
pub struct SatiksmebotStopCatalog {
    #[primary_key]
    pub id: String,
    pub liveId: String,
    pub name: String,
    pub latitude: f64,
    pub longitude: f64,
    pub modes: Vec<String>,
    pub routeLabels: Vec<String>,
    pub nearbyStopIds: Vec<String>,
}

#[spacetimedb::table(accessor = satiksmebot_route_catalog, public)]
#[derive(Clone, serde::Deserialize, serde::Serialize)]
pub struct SatiksmebotRouteCatalog {
    #[primary_key]
    pub id: String,
    #[index(btree)]
    pub label: String,
    #[index(btree)]
    pub mode: String,
    pub name: String,
    pub stopIds: Vec<String>,
}

#[spacetimedb::table(accessor = satiksmebot_import_chunk)]
#[derive(Clone, serde::Deserialize, serde::Serialize)]
pub struct SatiksmebotImportChunk {
    #[primary_key]
    pub id: String,
    #[index(btree)]
    pub importId: String,
    #[index(btree)]
    pub chunkKind: String,
    pub version: String,
    pub generatedAt: String,
    #[index(btree)]
    pub createdAt: String,
    pub payloadJson: String,
}

#[spacetimedb::table(accessor = satiksmebot_reporter_identity)]
#[derive(Clone, serde::Deserialize, serde::Serialize)]
pub struct SatiksmebotReporterIdentity {
    #[primary_key]
    pub stableId: String,
    #[index(btree)]
    pub userId: String,
    pub nickname: String,
    pub language: String,
    pub createdAt: String,
    pub updatedAt: String,
    pub lastSeenAt: String,
}

#[spacetimedb::table(accessor = satiksmebot_stop_sighting)]
#[derive(Clone, serde::Deserialize, serde::Serialize)]
pub struct SatiksmebotStopSighting {
    #[primary_key]
    pub id: String,
    #[index(btree)]
    pub stopId: String,
    #[index(btree)]
    pub stableId: String,
    #[index(btree)]
    pub userId: String,
    pub hidden: bool,
    #[index(btree)]
    pub createdAt: String,
}

#[spacetimedb::table(accessor = satiksmebot_vehicle_sighting)]
#[derive(Clone, serde::Deserialize, serde::Serialize)]
pub struct SatiksmebotVehicleSighting {
    #[primary_key]
    pub id: String,
    #[index(btree)]
    pub stopId: String,
    #[index(btree)]
    pub stableId: String,
    #[index(btree)]
    pub userId: String,
    #[index(btree)]
    pub mode: String,
    #[index(btree)]
    pub routeLabel: String,
    pub direction: String,
    pub destination: String,
    pub departureSeconds: u32,
    pub liveRowId: String,
    #[index(btree)]
    pub scopeKey: String,
    pub hidden: bool,
    #[index(btree)]
    pub createdAt: String,
}

#[spacetimedb::table(accessor = satiksmebot_area_report)]
#[derive(Clone, serde::Deserialize, serde::Serialize)]
pub struct SatiksmebotAreaReport {
    #[primary_key]
    pub id: String,
    #[index(btree)]
    pub stableId: String,
    #[index(btree)]
    pub userId: String,
    pub latitude: f64,
    pub longitude: f64,
    pub radiusMeters: u32,
    pub description: String,
    #[index(btree)]
    pub scopeKey: String,
    pub hidden: bool,
    #[index(btree)]
    pub createdAt: String,
}

#[spacetimedb::table(accessor = satiksmebot_incident_vote)]
#[derive(Clone, serde::Deserialize, serde::Serialize)]
pub struct SatiksmebotIncidentVote {
    #[primary_key]
    pub id: String,
    #[index(btree)]
    pub incidentId: String,
    #[index(btree)]
    pub stableId: String,
    #[index(btree)]
    pub userId: String,
    pub nickname: String,
    pub value: String,
    pub createdAt: String,
    #[index(btree)]
    pub updatedAt: String,
}

#[spacetimedb::table(accessor = satiksmebot_incident_vote_event)]
#[derive(Clone, serde::Deserialize, serde::Serialize)]
pub struct SatiksmebotIncidentVoteEvent {
    #[primary_key]
    pub id: String,
    #[index(btree)]
    pub incidentId: String,
    #[index(btree)]
    pub stableId: String,
    #[index(btree)]
    pub userId: String,
    pub nickname: String,
    pub value: String,
    #[index(btree)]
    pub source: String,
    #[index(btree)]
    pub createdAt: String,
}

#[spacetimedb::table(accessor = satiksmebot_incident_comment)]
#[derive(Clone, serde::Deserialize, serde::Serialize)]
pub struct SatiksmebotIncidentComment {
    #[primary_key]
    pub id: String,
    #[index(btree)]
    pub incidentId: String,
    #[index(btree)]
    pub stableId: String,
    #[index(btree)]
    pub userId: String,
    pub nickname: String,
    pub body: String,
    #[index(btree)]
    pub createdAt: String,
}

#[spacetimedb::table(accessor = satiksmebot_report_dump)]
#[derive(Clone, serde::Deserialize, serde::Serialize)]
pub struct SatiksmebotReportDump {
    #[primary_key]
    pub id: String,
    pub payload: String,
    pub attempts: u32,
    #[index(btree)]
    pub createdAt: String,
    #[index(btree)]
    pub nextAttemptAt: String,
    pub lastAttemptAt: String,
    pub lastError: String,
}

#[spacetimedb::table(accessor = satiksmebot_report_dedupe)]
#[derive(Clone, serde::Deserialize, serde::Serialize)]
pub struct SatiksmebotReportDedupe {
    #[primary_key]
    pub id: String,
    #[index(btree)]
    pub reportKind: String,
    #[index(btree)]
    pub stableId: String,
    #[index(btree)]
    pub scopeKey: String,
    #[index(btree)]
    pub lastReportAt: String,
}

#[spacetimedb::table(accessor = satiksmebot_chat_analyzer_checkpoint)]
#[derive(Clone, serde::Deserialize, serde::Serialize)]
pub struct SatiksmebotChatAnalyzerCheckpoint {
    #[primary_key]
    pub chatId: String,
    pub lastMessageId: String,
    #[index(btree)]
    pub updatedAt: String,
}

#[spacetimedb::table(accessor = satiksmebot_chat_analyzer_message)]
#[derive(Clone, serde::Deserialize, serde::Serialize)]
pub struct SatiksmebotChatAnalyzerMessage {
    #[primary_key]
    pub id: String,
    #[index(btree)]
    pub chatId: String,
    #[index(btree)]
    pub messageId: String,
    #[index(btree)]
    pub senderId: String,
    #[index(btree)]
    pub senderStableId: String,
    pub senderNickname: String,
    pub text: String,
    #[index(btree)]
    pub messageDate: String,
    #[index(btree)]
    pub receivedAt: String,
    pub replyToMessageId: String,
    #[index(btree)]
    pub status: String,
    pub attempts: u32,
    pub analysisJson: String,
    pub appliedActionId: String,
    #[index(btree)]
    pub appliedTargetKey: String,
    pub lastError: String,
    #[index(btree)]
    pub processedAt: String,
}

#[spacetimedb::table(accessor = satiksmebot_chat_analyzer_batch)]
#[derive(Clone, serde::Deserialize, serde::Serialize)]
pub struct SatiksmebotChatAnalyzerBatch {
    #[primary_key]
    pub id: String,
    #[index(btree)]
    pub status: String,
    pub dryRun: bool,
    #[index(btree)]
    pub startedAt: String,
    pub finishedAt: String,
    pub messageCount: u32,
    pub reportCount: u32,
    pub voteCount: u32,
    pub ignoredCount: u32,
    pub wouldApply: u32,
    pub appliedCount: u32,
    pub errorCount: u32,
    pub model: String,
    pub selectedModel: String,
    pub resultJson: String,
    pub lastError: String,
}

#[spacetimedb::table(accessor = satiksmebot_chat_analyzer_batch_message)]
#[derive(Clone, serde::Deserialize, serde::Serialize)]
pub struct SatiksmebotChatAnalyzerBatchMessage {
    #[primary_key]
    pub id: String,
    #[index(btree)]
    pub batchId: String,
    #[index(btree)]
    pub chatMessageId: String,
    #[index(btree)]
    pub messageId: String,
    #[index(btree)]
    pub status: String,
    #[index(btree)]
    pub processedAt: String,
}

#[spacetimedb::table(accessor = satiksmebot_public_stop_sighting, public)]
#[derive(Clone, serde::Deserialize, serde::Serialize)]
pub struct SatiksmebotPublicStopSighting {
    #[primary_key]
    pub id: String,
    #[index(btree)]
    pub incidentId: String,
    #[index(btree)]
    pub stopId: String,
    pub stopName: String,
    #[index(btree)]
    pub createdAt: String,
}

#[spacetimedb::table(accessor = satiksmebot_public_vehicle_sighting, public)]
#[derive(Clone, serde::Deserialize, serde::Serialize)]
pub struct SatiksmebotPublicVehicleSighting {
    #[primary_key]
    pub id: String,
    #[index(btree)]
    pub incidentId: String,
    #[index(btree)]
    pub stopId: String,
    pub stopName: String,
    #[index(btree)]
    pub mode: String,
    #[index(btree)]
    pub routeLabel: String,
    pub direction: String,
    pub destination: String,
    pub departureSeconds: u32,
    pub liveRowId: String,
    #[index(btree)]
    pub createdAt: String,
}

#[spacetimedb::table(accessor = satiksmebot_public_area_report, public)]
#[derive(Clone, serde::Deserialize, serde::Serialize)]
pub struct SatiksmebotPublicAreaReport {
    #[primary_key]
    pub id: String,
    #[index(btree)]
    pub incidentId: String,
    pub latitude: f64,
    pub longitude: f64,
    pub radiusMeters: u32,
    pub description: String,
    #[index(btree)]
    pub createdAt: String,
}

#[spacetimedb::table(accessor = satiksmebot_public_incident, public)]
#[derive(Clone, serde::Deserialize, serde::Serialize)]
pub struct SatiksmebotPublicIncident {
    #[primary_key]
    pub id: String,
    #[index(btree)]
    pub scope: String,
    #[index(btree)]
    pub subjectId: String,
    pub subjectName: String,
    #[index(btree)]
    pub stopId: String,
    pub lastReportName: String,
    #[index(btree)]
    pub lastReportAt: String,
    pub lastReporter: String,
    pub commentCount: u32,
    pub ongoingVotes: u32,
    pub clearedVotes: u32,
    pub active: bool,
    pub resolved: bool,
    pub vehicle: Option<SatiksmeVehicleContextDoc>,
    // The former default only backfilled this column during its historical addition.
    // Every supported retained schema already has the column; inserts supply it explicitly.
    pub area: Option<SatiksmeAreaContextDoc>,
}

#[spacetimedb::table(accessor = satiksmebot_public_incident_event, public)]
#[derive(Clone, serde::Deserialize, serde::Serialize)]
pub struct SatiksmebotPublicIncidentEvent {
    #[primary_key]
    pub id: String,
    #[index(btree)]
    pub incidentId: String,
    pub kind: String,
    pub name: String,
    pub nickname: String,
    #[index(btree)]
    pub createdAt: String,
}

#[spacetimedb::table(accessor = satiksmebot_public_incident_comment, public)]
#[derive(Clone, serde::Deserialize, serde::Serialize)]
pub struct SatiksmebotPublicIncidentComment {
    #[primary_key]
    pub id: String,
    #[index(btree)]
    pub incidentId: String,
    pub nickname: String,
    pub body: String,
    #[index(btree)]
    pub createdAt: String,
}

#[spacetimedb::table(accessor = satiksmebot_public_live_snapshot_state, public)]
#[derive(Clone, serde::Deserialize, serde::Serialize)]
pub struct SatiksmebotPublicLiveSnapshotState {
    #[primary_key]
    pub feed: String,
    pub version: String,
    pub path: String,
    pub hash: String,
    pub publishedAt: String,
    pub lastSuccessAt: String,
    pub lastAttemptAt: String,
    pub status: String,
    pub consecutiveFailures: u32,
    pub vehicleCount: u32,
    #[index(btree)]
    pub updatedAt: String,
}

#[spacetimedb::table(accessor = satiksmebot_live_viewer_heartbeat, public)]
#[derive(Clone, serde::Deserialize, serde::Serialize)]
pub struct SatiksmebotLiveViewerHeartbeat {
    #[primary_key]
    pub sessionId: String,
    #[index(btree)]
    pub page: String,
    #[index(btree)]
    pub lastSeenAt: String,
}

#[spacetimedb::table(accessor = satiksmebot_live_viewer_state)]
#[derive(Clone, serde::Deserialize, serde::Serialize)]
pub struct SatiksmebotLiveViewerState {
    #[primary_key]
    pub sessionId: String,
    #[index(btree)]
    pub page: String,
    pub visible: bool,
    #[index(btree)]
    pub updatedAt: String,
}
