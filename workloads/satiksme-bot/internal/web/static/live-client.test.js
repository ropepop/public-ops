const assert = require("node:assert/strict");
const test = require("node:test");

global.window = {};
require("./live-client.js");

function table(rows) {
  return {
    iter: () => rows,
    id: { find: (id) => rows.find((row) => row.id === id) || null },
  };
}

test("live client keeps incident time tied to sightings and joins recent public vehicle positions", () => {
  const now = Date.now();
  const currentId = "vehicle:pub-1234abcd";
  const db = {
    satiksmebot_public_incident: table([
      { id: currentId, scope: "vehicle", lastReportAt: new Date(now - 60_000).toISOString(), ongoingVotes: 1, clearedVotes: 0 },
      { id: "vehicle:pub-expired", scope: "vehicle", lastReportAt: new Date(now - 25 * 60 * 60_000).toISOString() },
    ]),
    satiksmebot_public_vehicle_report_position: table([
      { id: currentId, latitude: 56.95, longitude: 24.12, reportedAt: new Date(now - 60_000).toISOString() },
    ]),
    satiksmebot_public_incident_event: table([]),
    satiksmebot_public_incident_comment: table([]),
  };
  const client = window.SatiksmeLiveClient.create({ host: "", database: "" });
  client.connection = { db };

  assert.deepEqual(client.currentPublicIncidents().map((row) => row.id), [currentId]);
  assert.deepEqual(client.currentPublicIncidents()[0].sightingLocation, {
    latitude: 56.95,
    longitude: 24.12,
    reportedAt: new Date(now - 60_000).toISOString().replace(/\.\d{3}Z$/, "Z"),
  });
  assert.equal(client.currentIncidentDetail("vehicle:pub-expired"), null);
});
