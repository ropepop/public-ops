const { test } = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const vm = require("node:vm");

const script = fs.readFileSync(`${__dirname}/transit.js`, "utf8");

function page({ stored = {}, sessionStored = {}, dark = false, blocked = false } = {}) {
  const values = new Map(Object.entries(stored));
  const sessionValues = new Map(Object.entries(sessionStored));
  const listeners = new Map();
  const events = [];
  const media = { matches: dark, addEventListener: (_, listener) => { media.change = listener; } };
  const document = {
    documentElement: { dataset: {} },
    addEventListener: (name, listener) => listeners.set(name, listener),
    dispatchEvent: (event) => events.push(event),
  };
  const storage = (contents) => ({
    getItem: (key) => { if (blocked) throw new Error("blocked"); return contents.get(key) || null; },
    setItem: (key, value) => { if (blocked) throw new Error("blocked"); contents.set(key, value); },
    removeItem: (key) => { if (blocked) throw new Error("blocked"); contents.delete(key); },
  });
  const window = {
    matchMedia: () => media,
    localStorage: storage(values),
    sessionStorage: storage(sessionValues),
    CustomEvent: class { constructor(type, properties) { this.type = type; this.detail = properties.detail; } },
  };
  vm.runInNewContext(script, { window, document });
  return { ui: window.TransitUI, document, values, sessionValues, media, events, listeners };
}

test("Dark is the default, saved appearance wins, and system changes only affect System mode", () => {
  const fresh = page({ dark: false });
  assert.equal(fresh.ui.getTheme(), "dark");
  assert.equal(fresh.document.documentElement.dataset.theme, "dark");
  const browser = page({ stored: { "transit.theme": "light" }, dark: true });
  assert.equal(browser.document.documentElement.dataset.theme, "light");
  browser.media.change();
  assert.equal(browser.events.length, 0);
  browser.ui.setTheme("system");
  assert.equal(browser.document.documentElement.dataset.theme, "dark");
  assert.equal(browser.values.get("transit.theme"), "system");
  browser.media.matches = false;
  browser.media.change();
  assert.equal(browser.document.documentElement.dataset.theme, "light");
  assert.equal(browser.events.at(-1).detail.resolvedTheme, "light");
  browser.ui.setTheme("dark");
  browser.media.change();
  assert.equal(browser.document.documentElement.dataset.theme, "dark");
  browser.ui.setTheme("invalid");
  assert.equal(browser.ui.getTheme(), "dark");
});

test("explicit language survives legacy migration and a page reload", () => {
  const legacy = page({ stored: { trainAppLanguage: "EN" } });
  assert.equal(legacy.ui.getLanguage(), "en");
  assert.equal(legacy.values.get("transit.language"), "en");
  legacy.listeners.get("change")({ target: { dataset: { transitPreference: "language" }, value: "lv" } });
  assert.equal(legacy.events.at(-1).detail.language, "lv");
  assert.equal(legacy.document.documentElement.lang, "lv");
  const reloaded = page({ stored: Object.fromEntries(legacy.values) });
  assert.equal(reloaded.ui.getLanguage(), "lv");
  assert.equal(reloaded.document.documentElement.lang, "lv");
  reloaded.ui.setLanguage("unsupported");
  assert.equal(reloaded.ui.getLanguage(), "lv");
});

test("blocked or invalid storage still allows controls to change current-page preferences", () => {
  const browser = page({ blocked: true, dark: true });
  assert.equal(browser.ui.getLanguage("EN"), "en");
  assert.equal(browser.ui.getTheme(), "dark");
  browser.listeners.get("change")({ target: { dataset: { transitPreference: "theme" }, value: "light" } });
  browser.ui.setLanguage("en");
  assert.equal(browser.document.documentElement.dataset.theme, "light");
  assert.equal(browser.events.at(-1).detail.language, "en");
  const invalid = page({ stored: { "transit.language": "xx", "transit.theme": "invalid" } });
  assert.equal(invalid.ui.getLanguage(), "lv");
  assert.equal(invalid.ui.getTheme(), "dark");
});

test("shared navigation preserves the apps' links and actions with escaped labels", () => {
  const browser = page();
  const html = browser.ui.tabsHTML([
    { id: "map", label: "Map & reports", href: "/?view=map&mode=app" },
    { id: "stations", label: 'Station <search> "test"' },
  ], "stations");
  assert.match(html, /href="\/\?view=map&amp;mode=app"/);
  assert.match(html, /data-action="switch-tab" data-tab="stations"/);
  assert.match(html, /aria-current="page"/);
  assert.match(html, /Station &lt;search&gt; &quot;test&quot;/);
  assert.match(browser.ui.preferencesHTML("en"), /<label><span>Appearance<\/span><select/);
});

test("standalone sign-out clears only the named legacy credential and saved account drafts", () => {
  const browser = page({
    stored: {
      "transit.theme": "dark", "transit.language": "en", "train-map-view": "saved-view",
      "train-app-spacetime:/": "legacy-auth", "train-app-spacetime:/pixel-stack/train": "mounted-auth",
      "unrelated-storage": "keep",
    },
    sessionStored: { "kontrole.ssoDraft": "saved-report", "train-app-draft": "saved-report", "map-selection": "keep" },
  });
  browser.ui.clearSessionTokens();
  assert.equal(browser.values.has("train-app-spacetime:/"), false);
  assert.equal(browser.values.get("train-app-spacetime:/pixel-stack/train"), "mounted-auth");
  assert.equal(browser.values.get("transit.theme"), "dark");
  assert.equal(browser.values.get("transit.language"), "en");
  assert.equal(browser.values.get("train-map-view"), "saved-view");
  assert.equal(browser.values.get("unrelated-storage"), "keep");
  assert.deepEqual(Object.fromEntries(browser.sessionValues), { "map-selection": "keep" });
  browser.ui.clearSessionTokens("/pixel-stack/train");
  assert.equal(browser.values.has("train-app-spacetime:/pixel-stack/train"), false);
  assert.doesNotThrow(() => page({ blocked: true }).ui.clearSessionTokens());
});
