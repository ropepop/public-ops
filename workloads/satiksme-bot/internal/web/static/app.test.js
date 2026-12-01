"use strict";

var test = require("node:test");
var assert = require("node:assert/strict");

var app = require("./app.js");

test("event waves expire at 15 minutes and reject absent, invalid, or future report times", () => {
  const now = Date.parse("2026-09-17T01:00:00Z");
  const expires = app.__test__.eventWaveExpiresAt;
  assert.equal(expires(now, now), now + 900000);
  assert.equal(expires(now - 899999, now), now + 1);
  for (const value of [now - 900000, now - 900001, now + 1, "", null, "invalid"]) {
    assert.equal(expires(value, now), 0);
  }
});

test("a vehicle report keeps the selected public identity through movement and disappearance", function () {
  const first = { id: "vehicle:pub-11111111", mode: "bus", routeLabel: "3", direction: "out", arrivalSeconds: 0, latitude: 56.94, longitude: 24.1 };
  const selected = { ...first, id: "vehicle:pub-22222222", latitude: 57, longitude: 24.2 };
  const payload = app.__test__.buildLiveVehicleFallbackReportPayload(selected);
  assert.equal(payload.publicVehicleId, selected.id);
  const incident = { id: "vehicle:pub-33333333", scope: "vehicle", lastReportAt: new Date().toISOString(), vehicle: payload };
  for (const vehicles of [[first, selected], [{ ...selected, latitude: 57.01, longitude: 24.21 }, first]]) {
    const merged = app.__test__.mergeLiveVehiclesWithSharedState(vehicles, { vehicleSightings: [{ ...payload, incidentId: incident.id }] }, [incident]);
    assert.equal(merged.find(vehicle => vehicle.incidents.length).id, selected.id);
    assert.equal(merged.find(vehicle => vehicle.sightingCount).id, selected.id);
  }
  const missing = app.__test__.mergeLiveVehiclesWithSharedState([first], { vehicleSightings: [payload] }, [incident]);
  assert.equal(missing[0].incidents.length, 0);
  assert.equal(missing[0].sightingCount, 0);
});
