# Dzimumakts current guide

This guide owns the current component map and acceptance boundaries. The
[deployment ledger](../../docs/runbooks/CLOUD_UNIFIED_TRIAL.md) owns dated
release, rollback and timing evidence. Recheck the active source, release,
public origin and provider cap before reporting current availability.

- Host: `example.invalid` (`192.0.2.1`), Compose project `example.invalid`.
- Database: independent Maincloud `tuvuma-preview`; durable application data,
  including images, stays in its private tables.
- Intended permanent origin: `https://dzimumakts.lv`, through a dedicated
  remotely managed Cloudflare Tunnel. Source configuration is not evidence of
  completed DNS, HTTPS, authentication or browser acceptance; verify those
  during cutover before reporting the domain live.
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
UI gap. Fresh provider sign-in also remains unverified. Keep these limits
explicit until the corresponding acceptance succeeds.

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
