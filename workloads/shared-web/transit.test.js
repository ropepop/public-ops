const { test } = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const vm = require("node:vm");

test("navigation escapes labels and sign-out removes only the selected credentials", () => {
  function storage(entries) {
    const data = new Map(entries);
    return {
      getItem: (key) => data.get(key) ?? null,
      setItem: (key, value) => data.set(key, value),
      removeItem: (key) => data.delete(key),
    };
  }
  const localStorage = storage([["train-app-spacetime:/", "auth"], ["train-app-spacetime:/train", "other"]]);
  const sessionStorage = storage([["kontrole.ssoDraft", "draft"], ["selection", "keep"]]);
  const window = { localStorage, sessionStorage };
  const document = { documentElement: { dataset: {} }, addEventListener() {} };
  vm.runInNewContext(fs.readFileSync(require.resolve("./transit.js"), "utf8"), { window, document });

  const ui = window.TransitUI;
  const nav = ui.tabsHTML([{ id: "stops", label: "Map <stops>", href: "/?a=1&b=2" }], "stops");
  assert.match(nav, /Map &lt;stops&gt;/);
  assert.match(nav, /href="\/\?a=1&amp;b=2"/);
  assert.match(nav, /aria-current="page"/);
  ui.clearSessionTokens();
  assert.equal(localStorage.getItem("train-app-spacetime:/"), null);
  assert.equal(localStorage.getItem("train-app-spacetime:/train"), "other");
  assert.equal(sessionStorage.getItem("kontrole.ssoDraft"), null);
  assert.equal(sessionStorage.getItem("selection"), "keep");
});
