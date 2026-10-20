# Dzimumakts current guide

This guide owns the current component map and acceptance boundaries. The
[deployment ledger](../../docs/runbooks/CLOUD_UNIFIED_TRIAL.md) owns dated
release, rollback and timing evidence. Recheck the active source, release,
public origin and provider cap before reporting current availability.

- Host: `example.invalid` (`192.0.2.1`), Compose project `example.invalid`.
- Database: independent Maincloud `tuvuma-preview`; durable application data,
  including images, stays in its private tables.
- Permanent origin verified October 18, 2026: `https://dzimumakts.lv`, through
  the healthy dedicated remotely managed Cloudflare Tunnel `dzimumakts`.
  NIC.lv retains registration; Cloudflare Free owns authoritative DNS and
  traffic protection. HTTPS, the path/query-preserving `www` redirect and
  DNSSEC validation passed. Public NIC WHOIS hides both natural-person contacts.
- Active application release: `tuvuma-keyboard-focus-20261020`, clean source
  `092fb689e996efe46e530aed4c68c5496caca0ca`. Authentication requires an exact
  string issuer and only the configured audience, in either string or
  singleton-array form, at the callback and database account-claim boundaries.
  All October 20 database updates preserved tables and retained data.
  Blocked consent cannot restore private-photo
  access; moderators cannot suspend themselves and can restore suspended
  profiles after resolving reports. The review queue and approval action both
  require a viewable owner. Profile ages match the advertised 18–99 range.
  Delayed profile/report saves preserve newer navigation; exhausted history
  stops offering earlier pages. Confirmed unsent private uploads are removed
  only before a send attempt and while the original account remains active;
  uncertain sends are never deleted. Error notices follow the selected language
  and distinguish public/private photo limits and the UTC daily reset.
  Nested panes preserve their original keyboard opener; closing restores that
  live control or a navigation fallback without taking focus from an outside control.
- Database module source: `9141abf9442cb1dc6f9eb09f9ac0d4f17b1ea2ef`, artifact
  SHA256 `b1c15229f8861d46ddf60749e0cc82d45332468562a0e31100a40d474b6c1d21`.
  Supplied `enabled` and `approved` flags must be booleans; malformed values
  cannot grant consent, suspend profiles, join gatherings or change photo review.
  Existing omitted-field defaults and literal true/false behavior remain valid.
  This database-only update preserved the unchanged keyboard-focus application;
  its producer inputs and server bytes match the deployed release.
- Full source gates and independent authentication, integration and client
  checks passed, as did standard deployment validation. Fresh provider sign-in
  and broad browser acceptance remain in progress. The following sign-in and
  broad journey evidence is the October 18 baseline: fresh email sign-in recovered the
  existing linked moderator account on the permanent origin. LV/EN/RU phone
  and desktop layouts, live media authorization, consent/revocation, blocking,
  messages, stream reconnection and fixture cleanup passed; dated evidence
  belongs in the deployment ledger.
- Final browser acceptance also passed actual live invitation arrival, a reply
  sent in Brave and received by its disposable peer, private-photo denial and
  complete fixture cleanup. A build-only guard fixes ArrowJS 1.0.6 running queued
  watchers after screen teardown; its lifecycle regression and the full Tuvumā
  gate passed. The final build's pane changes and sign-out/recovery produced no
  browser warnings or errors.
- Application: TypeScript with locked Sharp and SpacetimeDB dependencies.
  The development machine builds browser/server assets with Node26.9.0 and
  installs the locked Linux x64/glibc production dependencies. The server
  mounts the verified file package read-only in the pinned Node26.9.0 runtime;
  it does no compilation or dependency installation. Application-only delivery
  needs no local Docker daemon.
- Database module: TypeScript, built as the complete JavaScript module.
  Superseded Rust sources are retired. The explicit history check reads its
  immutable original baseline from Git; the verified original database
  artifact remains a rollback resource. Ordinary development does not compile Rust.

## Product constraints and remaining proof

The interface is dark-only, map-first and complete in Latvian, English and
Russian; [design reference](design/README.md) owns the visual requirements.
Public coordinates are rounded to 0.01 degrees. No fabricated own pin or public
profile location appears before a location has been acquired or selected.
Opening the page requests location; before adult entry, a successful reading
centers only the map. Existing sessions use the validated save action.

Location requests cancel when superseded or the relevant screen/chat changes.
Profile edits cannot move location. Exact sharing remains bound to its intended
recipient. Places/gatherings show the rounded point; gathering times reject
past, daylight-saving-gap and over-90-day values. Map changes outside the
selected database snapshot may wait for the existing 60-second or focus refresh.

Desktop/phone viewport checks do not establish physical iPhone GPS accuracy,
Safari permission or keyboard behavior. Automatic location reached the browser
permission request but did not prove acquisition. Browser file selection was
blocked by extension file access; storage/thumbnail checks do not close that
UI gap. Keep these limits explicit until the corresponding acceptance succeeds.

## Operations

Follow [README](README.md) for setup, checks, database safeguards and deployment,
and [service guidance](AGENTS.md) for privacy and product requirements.
The approved monthly energy limit is 40,000 TeV across the Maincloud account.
Verify the provider's saved limit and enabled state before publishing or changing
the runtime; the environment flag records that verification and cannot replace it.

Use `--services tuvuma` for app-only changes and preserve the dedicated tunnel
process. Its token file is private, read-only and separate from application
configuration. Keep `PUBLIC_ORIGIN=https://dzimumakts.lv` and register exactly
`https://dzimumakts.lv/auth/callback`. Guest sessions do not transfer from the
old preview origin; linked accounts retain their existing database identity.

Rollback uses each component's actual retained release. An application-only release
does not contain a Kontrole image for combined rollback; follow the README and
the ledger's recorded release evidence.
