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
- Application package verified October 28: `20261022T005603Z`, release source
  SHA256 `3a06e612836a53640598976fc406f839245562bef28e0dc2b45ff0dc3333df5e`
  (not a Git commit). Its server and web-index hashes still match those below.
  The entry/location behavior was released as `tuvuma-auto-location-20261021`
  from clean source `288b3c0d0a1ec94e3c76a15c3f20ab1b645cab28`. The
  [public-preview contract](PUBLIC_PREVIEW.md) defines inclusive individual adult
  profiles, optional public labels, discovery-only filters, selected report
  evidence, reasoned decisions, one appeal per original decision and restricted
  own-account access. All user-facing flows have Latvian, English and Russian copy.
- Database module SHA256:
  `568718362a4798625d1a06f5cf29094c111e64de30dd5ff1835744a4bb992003`.
  Server SHA256:
  `b55e01d32b207cc5626c12ef9b99f799bfd8e8cdff09cfc505ea4bff4ddb5472`.
  Web index SHA256:
  `ec9f681679c3e40d490acb446f004e0de94368d17c3bf4a12ff5c76b77a37dfa`;
  script `app-46VWJKLF.js` SHA256:
  `ac671425d0645fd18603b82bb441382bb6a5b2ba068b13a27b7a1d59c3c1e96f`.
  This location update changed only the client; server and database artifacts
  remain from the earlier public-preview release.
  Additive publication preserved all sixteen original table counts and the exact
  authentication/role configuration. The app-only deployment preserved the named
  tunnel, Ticket and VPN processes. Public anonymous health and exact served
  bytes passed; deployment validation and direct configuration/count checks
  established database readiness.
- The [October 21 release report](QA_2026-10-21.md) separates source, disposable
  database, local Brave and public acceptance evidence. Live API and moderator
  Brave journeys passed, and all three synthetic accounts/content were cleaned.
  Three anonymous ended case receipts remain intentionally for fixed thirty-day
  retention; later deletion did not extend the selected case expiry. A fresh
  magic-link confirmation reached the
  callback, which correctly required an adult guest for an unmapped provider
  identity; the existing moderator session was preserved. Fresh linked recovery
  is not proved. Native browser file selection and restricted delete confirmation
  remain unproved. Physical iPhone and real GPS are outside this proof.
- The [October 20 four-hour report](QA_2026-10-20.md) remains historical evidence
  for that earlier release. Its immediate case-deletion results do not describe
  the new policy: an involved account deletion now leaves only minimized case
  metadata for thirty days, while another surviving account's current self-only
  restriction review is its own ongoing state. No deleted person's identity,
  narrative or evidence is retained in that review.
- The build-only ArrowJS 1.0.6 queued-watcher guard and its lifecycle regression
  remain in place. Dated deployment, rollback and acceptance details belong in
  the [ledger](../../docs/runbooks/CLOUD_UNIFIED_TRIAL.md).
- Application: TypeScript with locked Sharp and SpacetimeDB dependencies.
  The development machine builds browser/server assets with Node26.12.1 and
  installs the locked Linux x64/glibc production dependencies. The server
  mounts the verified file package read-only in the pinned Node26.12.1 runtime;
  it does no compilation or dependency installation. Application-only delivery
  needs no local Docker daemon.
- Database module: TypeScript, built as the complete JavaScript module.
  Superseded Rust sources are retired. The explicit history check reads its
  immutable original baseline from Git; the verified original database
  artifact remains a rollback resource. Ordinary development does not compile Rust.

## Product constraints and remaining proof

The [October 28 candidate report](QA_2026-10-28.md) records the locally checked
entry simplification, optional age/nickname and direct sign-in recovery. It has
not been published or deployed. Browser access and fresh provider-limit proof
remain release gates; do not describe the candidate as the running behavior.

The interface is dark-only, map-first and complete in Latvian, English and
Russian; [design reference](design/README.md) owns the visual requirements.
Public coordinates are rounded to 0.01 degrees. No fabricated own pin or public
profile location appears before a location has been acquired or selected.
The first visible anonymous page may request browser location once. Before
adult entry it only centers the map and keeps a rounded in-memory candidate;
successful adult entry publishes that candidate without a second request, even
if its result arrives after entry. Sign-in handoff waits at most fifteen seconds.
Existing saved pins appear immediately. Authenticated boot, foreground return
and each visible minute refresh device location only with an existing browser
grant; prompt/denied/unsupported permission states never trigger automatic GPS.
Hidden/restricted sessions and overlapping requests are skipped. Chosen city/map
pins stay until deliberately changed; exact private sharing still needs its
separate confirmation. The existing foreground/minute refresh also updates data.
The location owner and scoped checks passed. Final-client local Brave proved
adult entry, map rendering and retained entry after reload; GPS remained unset
with unknown browser permission state, so positive browser GPS is not claimed.

Location requests cancel when superseded or the relevant screen/chat changes.
Profile edits cannot move location. Exact sharing remains bound to its intended
recipient. Places/gatherings show the rounded point; gathering times reject
past, daylight-saving-gap and over-90-day values. Map changes outside the
selected database snapshot may wait for the existing 60-second or focus refresh.

Desktop/phone viewport checks do not establish physical iPhone GPS accuracy,
Safari permission or keyboard behavior. No real GPS coordinates were granted or
read during the October 20 run; only the temporary local origin's request was
denied. Local guest file selection/upload and pending-photo display passed, but
do not close the public-origin guest upload gap. Keep these boundaries explicit.

## Operations

The canonical local mirror audit was clean in the October 28 read-only preflight.
The older October 21 report records drift that was present then; it is not the
current audit result. Recheck the mirror before any deployment and preserve the
private tunnel token and unrelated configuration.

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
