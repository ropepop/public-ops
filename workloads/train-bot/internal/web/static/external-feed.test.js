const test = require("node:test");
const assert = require("node:assert/strict");
const { normalizeTrainGraphPayload, matchLocalTrain } = require("./external-feed.js");

test("the public feed hides station notes and matches the same service day", () => {
  const normalized = normalizeTrainGraphPayload([{
    id: "route-6101", train: "6101", schDate: "2026-03-06", departure: "09:10",
    stops: [
      { title: "Rīga", coords: [56.94, 24.10], stationNotes: "private" },
      { title: "Daugavpils", coords: [55.87, 26.53] }
    ]
  }]);
  assert.equal(normalized.routes.length, 1);
  const route = normalized.routes[0];
  assert.equal(route.serviceDate, "2026-03-06");
  assert.equal(route.stops[0].titleKey, "riga");
  assert.deepEqual(route.stops[0].position, { lat: 56.94, lng: 24.10 });
  assert.equal(Object.hasOwn(route.stops[0], "stationNotes"), false);

  const train = {
    id: "2026-03-06-train-6101", serviceDate: route.serviceDate, trainNumber: "6101",
    origin: route.origin, destination: route.destination, departureTime: "09:10"
  };
  const otherDay = { ...train, id: "2026-03-07-train-6101", serviceDate: "2026-03-07" };
  const match = matchLocalTrain(route, [otherDay, train]);
  assert.equal(match.matchType, "exact-id");
  assert.equal(match.localTrainId, train.id);
});
