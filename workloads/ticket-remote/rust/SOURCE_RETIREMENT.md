# Ticket server source retirement, September 30

This is a source and developer-command change. The deployed Ticket server,
database, Pixel package, browser sessions and user records were not changed.
Actual feature acceptance and its remaining targets stay in
[LIVE_VERIFICATION.md](LIVE_VERIFICATION.md).

## Current caller and rollback boundary

At the source-retirement checkpoint, a read-only production check found PID 1 executing
`/usr/local/bin/ticket-remote`, ELF SHA-256
`b0d90c3b7a83f7fa013e4213d4a68c351983de5f589c6a3d06855c7d4d0b4c39`.
Its image is the accepted Rust image
`163dff5af86f6f21c729076c455b85525ece7154a3911c5a28da7666b435e780`
from `rust-ticket-runtime-20260929-r2`, source `8589d879`.
The current Dockerfile builds only Rust. `rust/build.rs` embeds only the four
`internal/web/{static,diagnostic,pwa,welcome}` asset directories, never the Go
handlers alongside them. All 36 asset paths and SHA-256 values match before and
after the removal and post-removal tests.
Later page-only releases are recorded in `CURRENT.md`; the image identity above
is the dated retirement observation, not the latest page deployment.

No current runtime or operator caller needs the replaced Go packages. They had
two remaining development callers: default Makefile commands and the synthetic
authentication/crypto helper. Default `make build` now writes the Rust executable
to the same `bin/ticket-remote` path. Default `make test` runs the native process,
auth/config, HTTP, browser, database-module and sidecar checks. The invitation
target uses the native authentication journey instead of Go handler tests.

`rust/tests/legacy_go.py` materializes the accepted immutable Git revision
`645ca9031b4a89ad3848591127fbae060bac72d5`, preserving its complete Go module,
command, internal package, historical Go metadata helper and browser asset
context in an owned temporary tree.
The current synthetic `go-auth-compat` fixture builds inside that frozen module.
All four former helper-build callers use this boundary. The helper's independent
Go standard-library push receiver remains test support; it is not shipped in the
Rust image. Tests require that Git revision and the pinned Go toolchain; a missing
revision fails the test rather than substituting current or rewritten source.
`make legacy-test` runs the full historical Go tests from the same snapshot.

The actual historical Go image
`cc152883a41b932557bd7c75b1bdcb2429fe73284d0913f1212c9113bd13187f`
and release `ticket-member-order-20260927-645ca903` remain retained. The original
accepted Go comparison executable, SHA-256
`0d6b462bce5a6941fd8e851ac8575974fd4b026df71358f7da002a617698ebce`,
was not modified or deleted. Source retirement neither restores production nor
changes the previous exact-image rollback evidence.

## Removed current source and retained proof

All 69 Go files under `cmd/ticket-remote` and
`internal/{auth,config,phone,state,version,web}` were identical to the frozen
revision immediately before removal. This retires 36 replaced production files
(11,053 lines) and 33 test files (7,525 lines), plus the 86-line Go module/sum
context. The old tests remain executable through `make legacy-test`.
The unreferenced 44-line `scripts/ldflags.sh`, which only emitted flags for the
retired Go version package, is also removed; its exact historical source is
included in the frozen archive. Current Rust Docker metadata remains unchanged.

| Retired owner | Remaining executable contract |
| --- | --- |
| Authentication and configuration | 96 frozen old/native cases, 78 full HTTP auth cases, real populated database/session handoff |
| Phone relay, media, demand and shutdown | Actual executable/media/stream fixtures, including slow-viewer receipts, reconnect, trial fences, cold restart, shutdown and the real 60-second durable idle transition |
| State, invitation, activity and admin handlers | 267 full HTTP cases and 145 real database/sidecar Go → Rust → Go cases |
| Server command, versions and web embedding | Native default build output executes the real HTTP journey; 36 active asset hashes remain exact |

These Go handlers are absent from the current production binary. Removing their
current copies cannot complete missing live account/notification/check-in or
distinct-user acceptance. Human installation, emitted-light, physical-touch and
power-button proof remains separate; Pixel retains the coupled physical owner.
No registration or other phone effect was repeated for this removal.

## Executed checks

Before removal, the frozen Go module compiled and every historical Go package
test passed. The independently rebuilt frozen executable has SHA-256
`bb7216754279230aba8ba46b79a73b2a505f94dde6d3d453cc94be18ed368a19`.
It and the native candidate each passed all 267 HTTP cases (78 auth, 63
monitoring, 43 activity, 83 admin). The 96 auth/config comparisons passed.

The real populated database/sidecar fixture passed 145 checks across frozen
Go → Rust → Go, preserving members, activity, invitations and session cookies.
All issuers, signing keys, state, listeners and processes were disposable;
the phone URL pointed to loopback port 9. Native local debug executable SHA-256
was `06c5a2dd1ef829b664aad94202c2b718e080ebda58372ffeda811392f0382e50`;
sidecar SHA-256 was
`5180575c1d0fd09f29bd556163aa4051f748badb516babf9bdb3252a1a57345d`.
The fixture's native warm two-request median was 3.672 ms versus frozen Go
3.088/3.220 ms, with 20 successes per leg; these local debug samples do not
establish a production performance claim.

After the 71 Go/module files were removed, `make build`, `make test` and
`make legacy-test` completed successfully. Default tests passed 42 module,
12 native unit/process/media/stream, 96 auth/config, 267 HTTP, 90 browser and
21 sidecar checks, with no failure or skip. The copied default build executable
has SHA-256
`7db5df8ad2c8aa54e32890c6187750e06a4b73eb1f66d298e3896c22fac75461`
and separately passed its 78 actual HTTP auth/restart/session cases. Cargo's
ordinary build and test build have different dependency-feature assemblies;
both actual outputs were exercised. No native production source was rewritten.

After the final unused metadata helper was removed (72 removal paths total),
the default build, 96 frozen auth/config comparisons, all frozen Go package tests
and 78 default-output HTTP cases passed again. The extracted historical metadata
helper exactly matches frozen Git bytes, SHA-256
`fa5d9e78abd16a5e1eba4e601c797cc9206c9e785b023286ee060060b6fefffb`.
All 36 active asset hashes were independently rechecked after that final removal.

Formatting, Python syntax and scoped `git diff --check` passed. Logs and source
remain readable by the regular workspace user. The owned frozen source/build
fixture was removed; the existing historical comparison executable remains.
Local logs are under ignored `output/rust-migration/ticket-retirement-*`.

## Unchanged source-size contract at September 30 closure

The existing `tools/ticket/source_footprint.py --check --json --list-files`
returned exit 1 on the canonical ops and Pixel checkouts. Its manifest, immutable
baselines, classifications and thresholds were not changed. The separate four
`test_source_footprint.py` checks passed; that validates the measuring script and
baseline, not acceptance of the current source size.

| Counted source | Current lines | Original cap | Current bytes |
| --- | ---: | ---: | ---: |
| ops | 37,955 | 17,763 | 1,548,703 |
| Pixel | 26,400 | 19,859 | 1,037,455 |
| Combined | 64,355 | 37,622 | 2,586,158 |

This dated measurement is 12,374 lines below the earlier recorded
49,217 ops + 27,512 Pixel = 76,729 lines, but remains 26,733 above the unchanged
combined cap. The immutable combined baseline is 53,747 lines/2,020,890 bytes.
Baseline-relative line reduction is -49.57% for ops and 6.95% for Pixel versus
the required 20% each; combined line reduction is -10,608 versus the required
16,125. Combined byte reduction is -27.97% versus the required 25%. The full
result remains **NOT YET AT TARGET** in
`output/rust-migration/ticket-source-footprint-final-code-fix.json`, freshly rerun
against both canonical checkouts after the failed-code cleanup and long-code
recognition fixes, with temporary diagnostics removed from source `f04aac1`.
Earlier `ticket-source-footprint-final-controls.json` and
`ticket-source-footprint-final.json` remain dated measurements.

The fixed selector counts dedicated Ticket Rust server/module/sidecar owners
and its specified Pixel native files, while excluding mixed shared deployment,
orchestrator and health files. The dedicated new Pixel lifecycle/management
CLI and redeploy-policy modules are also outside that unchanged selector; no
extra native-owner credit is invented. It still charges the 331-line synthetic
`rust/tests/go-auth-compat/main.go` as `go-runtime`; this fixture is test support
and is absent from the running image. No adjusted score is substituted here.

Protected-file equality remains 0 of 10 unchanged. All ten named Rigas Satiksme
source/test files are absent: their exact deletion is recorded in Pixel commit
`4b81977`, September 7, before this Rust migration and before the 72-file Ticket
retirement. Their older baseline requirement still fails; it was not relaxed,
restored by assumption, or presented as a new deletion by this work.


## Remaining non-browser operator and build callers

The current Ticket service, SpacetimeDB module, sidecar and phone bridge run
native Rust owners. Upstream ADB, curl, socat, cloudflared and the retained
SpacetimeDB SDK bindings still provide their respective transport/platform
boundaries. No current first-party Go service caller was found; the 331-line
frozen Go authorization fixture remains test support only.

The remaining scripts are not all empty launchers. `report-activation-ledger.sh`
and `trace-spacetime.sh` now build and exec the existing native read-only report
subcommands; their SQL aggregation, sorting, dates and limits belong to Rust.
Actual frozen-shell/native/caller proof is recorded in
`OPERATOR_REPORTS_VERIFICATION.md`. Ticket bootstrap and
server-prerequisite scripts retain manual setup, admission, fingerprint and
recovery choices around the canonical deployment/Pixel installer. They are
operator tools rather than active request handlers. `build-pwa-icons.py` is an
offline Pillow asset builder; browser source/build scripts remain the browser
build boundary. Their retained decisions are explicit; this retirement does
not claim every first-party script or all Pixel Kotlin policy is already Rust.
The Pixel active-owner inventory records installed/source acceptance and the
specific retained account-reset, physical-touch and platform-reference gaps.
