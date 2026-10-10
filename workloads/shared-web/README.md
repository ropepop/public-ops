# Shared transport presentation

Kontrole and Vilciens embed the same `transit.css` and `transit.js` from this
directory. Load the script in the page head before local styles and scripts;
it applies appearance before the first paint. Keep the existing ArrowJS and
Leaflet owners in each app.

`window.TransitUI` exposes:

- `getLanguage(fallback = "lv")` and `setLanguage(value)`: `lv` or `en`.
- `getTheme()` and `setTheme(value)`: `system`, `light`, or `dark`.
- `getEffectiveTheme()`: the current `light` or `dark` appearance.
- `clearSessionTokens(basePath = "/")`: used by standalone sign-out pages to
  remove the exact legacy Train credential key for that base and known saved
  account drafts. It preserves language, appearance, map state, and unrelated
  storage. Current authentication lives in app memory and ends with navigation.
- `preferencesHTML(language)`: labelled language and appearance controls.
- `tabsHTML(items, active)`: each item has `id`, `label`, optional `icon`, and
  optional `href`. Links use anchors; app tabs use buttons with the existing
  `switch-tab` action and `data-tab` value.
- `icon(name)` and `label(key, language)`: common navigation/account content.

The document emits `transit-preferences` with
`{ language, theme, resolvedTheme }` after a preference changes. Each app updates
its existing Arrow slots from this event; it must not recreate the map or
replace a focused editor. Common navigation is plain
markup for the existing Arrow slots, rather than another rendering framework.

Preferences use `transit.language` and `transit.theme` in local storage. Existing
appearance choices win; a new or invalid preference defaults to Dark. System
and Light remain available. Existing
`trainAppLanguage` is migrated if no shared language has been chosen. A blocked
storage API still allows preferences for the current page. Storage remains
separate on the two domains.

Shared CSS owns color tokens, typography, explicit action/form controls, tabs,
menus, 44px Leaflet controls, focus, and reduced motion. Product styles own map geometry, report states,
and detail composition. Use `.transit-field` on shared form fields and
`.transit-menu`/`.transit-header` on the corresponding app surfaces. Remove
replaced local styles rather than creating another cascade of overrides.

Both sites keep Leaflet and their existing OpenStreetMap tiles. Dark appearance
uses the same tile treatment as [Tuvumā](../tuvuma/web-client/src/style.css):
`invert(1) hue-rotate(180deg) saturate(.35) brightness(.7) contrast(.94)`.
The filter applies only to the tile pane; markers, report colors, and popups
remain outside it. Attribution, popup surfaces, and tooltips use the shared
dark palette. Light appearance shows the original map. No supplier account,
alternate tile URL, or browser API key is required.

`clearSessionTokens(basePath = "/")` removes only the former Train credential
key and the two temporary SSO drafts. It preserves language, appearance, map
views, and unrelated browser storage. See the
[shared sign-in contract](../shared-rust/telegramweb/README.md#cross-site-sign-in).

Run the shared browser-script behavior checks with:

```sh
node --test workloads/shared-web/transit.test.js
```
