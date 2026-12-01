import assert from "node:assert/strict";
import test from "node:test";
import { latestValue, ratioSeries, sumSeries } from "../src/metrics.js";

const payload = (labels, data) => ({ result: { labels: ["time", ...labels], data } });

test("host metric series are decoded from newest-first Netdata v3 rows", () => {
  const cpu = payload(
    ["user", "system", "iowait"],
    [
      [200, [8], [2], [1]],
      [100, [4], [1], [0]],
    ],
  );
  const series = sumSeries(cpu);
  assert.deepEqual(series, [
    { time: 100_000, value: 5 },
    { time: 200_000, value: 11 },
  ]);
  assert.equal(latestValue(series), 11);
});

test("memory usage is calculated against all Netdata RAM dimensions", () => {
  const memory = payload(["free", "used", "cached", "buffers"], [[100, [256], [1024], [2560], [256]]]);
  assert.equal(latestValue(ratioSeries(memory, "used", ["free", "used", "cached", "buffers"])), 25);
});

test("missing samples produce an empty series", () => {
  assert.deepEqual(sumSeries({}), []);
  assert.equal(latestValue([]), null);
});
