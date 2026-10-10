(function () {
  "use strict";

  const root = document.documentElement;
  const systemTheme = typeof window.matchMedia === "function" ? window.matchMedia("(prefers-color-scheme: dark)") : null;
  const read = (key) => { try { return window.localStorage.getItem(key); } catch (_) { return null; } };
  const save = (key, value) => { try { window.localStorage.setItem(key, value); } catch (_) {} };
  const normalizeLanguage = (value) => /^(lv|en)$/i.test(value || "") ? value.toLowerCase() : null;
  let language = normalizeLanguage(read("transit.language")) || normalizeLanguage(read("trainAppLanguage"));
  let theme = ["system", "light", "dark"].includes(read("transit.theme")) ? read("transit.theme") : "dark";
  if (language) save("transit.language", language);

  const labels = {
    map: ["Karte", "Map"], feed: ["Ziņojumi", "Reports"], stations: ["Stacijas", "Stations"],
    settings: ["Iestatījumi", "Settings"], account: ["Konts", "Account"],
    login: ["Pieslēgties ar Telegram", "Sign in with Telegram"], logout: ["Izrakstīties", "Sign out"],
    language: ["Valoda", "Language"], theme: ["Izskats", "Appearance"],
    system: ["Sistēmas", "System"], light: ["Gaišs", "Light"], dark: ["Tumšs", "Dark"],
    transport: ["Rīgas satiksme", "Riga transport"], trains: ["Vilciens", "Trains"],
    navigation: ["Galvenā navigācija", "Main navigation"],
  };
  const paths = {
    map: '<path d="m3 5 6-2 6 2 6-2v16l-6 2-6-2-6 2V5Z"/><path d="M9 3v16M15 5v16"/>',
    feed: '<path d="M8 6h13M8 12h13M8 18h13"/><path d="M3 6h.01M3 12h.01M3 18h.01"/>',
    stations: '<path d="M20 10c0 6-8 11-8 11S4 16 4 10a8 8 0 1 1 16 0Z"/><circle cx="12" cy="10" r="2.5"/>',
    settings: '<path d="M4 6h16M4 12h16M4 18h16"/><circle cx="8" cy="6" r="2"/><circle cx="16" cy="12" r="2"/><circle cx="10" cy="18" r="2"/>',
    train: '<rect x="5" y="3" width="14" height="15" rx="4"/><path d="M5 10h14M8 18l-2 3M16 18l2 3M9 14h.01M15 14h.01"/>',
    account: '<circle cx="12" cy="8" r="4"/><path d="M4 21a8 8 0 0 1 16 0"/>',
    menu: '<path d="M4 6h16M4 12h16M4 18h16"/>',
    close: '<path d="m6 6 12 12M6 18 18 6"/>',
  };
  const escape = (value) => String(value).replace(/[&<>"']/g, (char) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[char]);
  const getLanguage = (fallback = "lv") => language || normalizeLanguage(fallback) || "lv";
  const getEffectiveTheme = () => theme === "system" ? (systemTheme && systemTheme.matches ? "dark" : "light") : theme;
  const applyTheme = () => { root.dataset.theme = getEffectiveTheme(); };
  const notify = () => document.dispatchEvent(new window.CustomEvent("transit-preferences", {
    detail: { language: getLanguage(), theme, resolvedTheme: getEffectiveTheme() },
  }));
  const label = (key, lang = getLanguage()) => labels[key] ? labels[key][normalizeLanguage(lang) === "en" ? 1 : 0] : key;
  const icon = (name) => paths[name] ? `<svg class="transit-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" focusable="false">${paths[name]}</svg>` : "";

  function setLanguage(value) {
    const next = normalizeLanguage(value);
    if (!next || next === language) return;
    language = next;
    save("transit.language", language);
    root.lang = language;
    notify();
  }

  function setTheme(value) {
    if (!["system", "light", "dark"].includes(value) || value === theme) return;
    theme = value;
    save("transit.theme", theme);
    applyTheme();
    notify();
  }

  function clearSessionTokens(basePath = "/") {
    try { window.localStorage.removeItem(`train-app-spacetime:${basePath || "/"}`); } catch (_) {}
    for (const key of ["kontrole.ssoDraft", "train-app-draft"]) {
      try { window.sessionStorage.removeItem(key); } catch (_) {}
    }
  }

  function preferencesHTML(lang = getLanguage()) {
    const selectedLanguage = normalizeLanguage(lang) || getLanguage();
    return `<div class="transit-preferences">
      <label><span>${label("language", lang)}</span><select data-transit-preference="language">
        <option value="lv"${selectedLanguage === "lv" ? " selected" : ""}>Latviešu</option>
        <option value="en"${selectedLanguage === "en" ? " selected" : ""}>English</option>
      </select></label>
      <label><span>${label("theme", lang)}</span><select data-transit-preference="theme">
        ${["system", "light", "dark"].map((value) => `<option value="${value}"${theme === value ? " selected" : ""}>${label(value, lang)}</option>`).join("")}
      </select></label>
    </div>`;
  }

  function tabsHTML(items, active) {
    return `<nav class="transit-tabs" aria-label="${label("navigation")}">${items.map((item) => {
      const selected = item.id === active;
      const content = `${icon(item.icon || item.id)}<span>${escape(item.label)}</span>`;
      const attributes = `class="transit-tab${selected ? " is-active" : ""}"${selected ? ' aria-current="page"' : ""}`;
      return item.href ? `<a ${attributes} href="${escape(item.href)}">${content}</a>`
        : `<button type="button" ${attributes} data-action="switch-tab" data-tab="${escape(item.id)}">${content}</button>`;
    }).join("")}</nav>`;
  }

  applyTheme();
  root.lang = getLanguage();
  if (systemTheme) systemTheme.addEventListener("change", () => {
    if (theme === "system") { applyTheme(); notify(); }
  });
  document.addEventListener("change", (event) => {
    const preference = event.target && event.target.dataset && event.target.dataset.transitPreference;
    if (preference === "language") setLanguage(event.target.value);
    if (preference === "theme") setTheme(event.target.value);
  });
  window.TransitUI = { getLanguage, setLanguage, getTheme: () => theme, getEffectiveTheme, setTheme, clearSessionTokens, preferencesHTML, tabsHTML, icon, label };
})();
