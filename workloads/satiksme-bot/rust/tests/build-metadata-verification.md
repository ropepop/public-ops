# Native Satiksme and Train build metadata

The Git/environment/dirty/UTC policy now belongs to each existing `rust/build.rs`.
The existing `scripts/ldflags.sh --rust command [args...]` entrypoints compile that
same std-only build script into a unique temporary file under `rust/target`, then
execute its metadata-wrapper mode. The Rust process unlinks the temporary before
executing the caller's command. There is no new Cargo binary, dependency, source
hash cache, or alternative application build path.

Make and both Dockerfiles retain their existing calls. Ordinary Cargo build-script
mode retains its five `rerun-if-env-changed` variables, direct-build `dev/unknown`
defaults, Satiksme server feature guard, static asset generation, and existing
`rerun-if-changed` behavior. Wrapper metadata retains the original environment
precedence, partial Git fallback, tracked/staged dirty detection (untracked files
are ignored), exact dirty aliases, UTC clock, generic arguments, and exit behavior.
Direct exec preserves ordinary inherited environment settings; Bash handles its
platform-specific failed-exec and executable-text fallback contracts.

A practical boundary is explicit: a generic wrapper command now requires `rustc`
and a writable workload `rust/target`. The actual Make/Docker Cargo callers already
require these. The old shell can run an unrelated generic command without them;
the native shim refuses it. The executable is compiled for each call, without a
separate cache owner. Single Mac timing samples measured Satiksme old 55.82 ms /
native 344.14 ms, and Train old 60.16 ms / native 361.22 ms. These are individual
samples, including compilation, rather than latency percentiles.

## Actual proof

Frozen original scripts and build scripts come from
`be01e299bf068e5805064776d05c5a6d93c10269`. Run:

```sh
python3 workloads/satiksme-bot/rust/tests/build_metadata_e2e.py
```

The final run passed 361 checks against actual old/native processes in disposable
Git repositories and real minimal Cargo crates using the production build scripts.
It covers no repository, unborn/clean/detached/staged/modified repositories,
untracked files, explicit/partial/empty/Unicode environments and Unicode paths,
dirty aliases, UTC under a non-UTC timezone, clock failure and exact signal exit 143, Git error output, usage/missing command/
permission/child errors, executable-text fallback, inherited Bash startup settings,
exact compiled metadata readback, same-timestamp warm cache reuse, changed-timestamp
rebuild, direct Cargo defaults, preserved exec PID, SIGTERM, temporary cleanup, and
the explicit unavailable-compiler/unwritable-target boundaries.

The same fixture builds the real frozen Go enrollment helper under both wrappers
and checks its help, complete binary bytes, and Go build information. Both outputs
had SHA-256 `7f5db8b8d773e3f604bf26743f7e114dc940f9ccc8386644a7514a9a762ff416`.
Current Make and Docker enrollment/adapter builds remain their unchanged unadorned
Go commands; they never consumed custom metadata flags. This is artifact and CLI
proof, not fresh Telegram enrollment proof. No Telegram account, session, secret,
production database, or deployment was accessed.

Both build scripts also passed standalone strict Clippy under edition 2024 in
0.76 seconds. Shell syntax and scoped whitespace checks passed. The receipt is
`output/rust-migration/build-metadata-proof.json`, regular-user owned with mode
0600. Owned temporary repositories, compilers, Cargo fixtures, and child processes
were removed or exited. No application dependency build or live deployment ran.

## Train deployment acceptance

The existing canonical clean deployment of source ed14900d (build-wrapper
implementation dc692716) produced `rust-train-metadata-20260930-r3`. Actual
image `sha256:8287eeac93e680b505a3ce781531d7c143e5f1c961650b49575883353dec944a`.
The running service startup identifies commit ed14900dde2f, clean source and
build2026-09-30T15:43:59Z. Canonical rollout326.338s and selected validation
22.384s passed.13 unselected main-project containers, routes and session-secret
metadata were byte-for-byte unchanged in the sanitized before/after receipt.

Existing signed-in Brave retained Amber Comet508 and its Telegram session after
reload. Actual live map positions and Rīga→Jelgava train6741 detail rendered,
station search returned Rīga, and its previous departure plus eight upcoming
schedules rendered from current stored service-day data. Screenshots and private
exact two-service rollback receipt are retained under output/rust-migration.
No database publication, check-in, fabricated incident or repeated Telegram
enrollment was performed. This accepts the Train build-metadata path.

## Satiksme deployment acceptance

Canonical source `aeed2a9c9e10dbf5d12984304aa94344e9a58143` produced clean release
`rust-satiksme-peer-20260930-r3`, shared public/private image
`81026e96a393a5167a4026b0ccfeb8c019ace0ad4b99376fa744c2bd56e652a1`.
The actual public startup reports that exact commit, clean source and build
`2026-09-30T16:18:23Z`. Selected rollout347.840s, image build170.675s and
standard validation36.410s passed.12 unselected main-project containers,
access routes and relevant session-secret metadata were unchanged. The exact
three-service working rollback receipt is retained privately.

Fresh publication `648ed830445a`, generated16:21:14Z, has all three files equal
across stored bytes, actual origin HTTP and ordinary public TLS requests from
Mac. The2,324 stops and323 routes equal the served catalog; the pointer remained
stable while live transport snapshots advanced. Existing Brave login, the live
map, stop0610 detail, its stored incident and incident-feed reload passed.
The private worker resumed the saved authorized Telegram session, successful
collection and maintenance without replay; checkpoint164022 was preserved.
Six earlier uncertain messages remain at one attempt with no applied effects.
One fresh natural post-r3 input, message164023, was received17:18:44Z and
processed17:19:21Z on September30 after one attempt. Root's scoped private read
confirmed that the input and stored model analysis indicated no inspectors;
the correct stored outcome was `ignored`, with no applied action or target.
This proves fresh ingestion → model analysis → correct stored ignore.
The scoped receipts are private0600
`output/rust-migration/satiksme-peer-closure-{fresh,ignored-input}.txt`.
Fresh eligible report → public incident → Telegram delivery remains
**UNVERIFIED** because no eligible new input has arrived. The accepted
message16400207:19/07:20 native storage/public/Telegram journey is prior evidence;
build-metadata, publication and a correctly ignored input do not establish a
fresh report-delivery pass. The complete working rollback remains retained.

Receipts: `output/rust-migration/satiksme-peer-{deploy,after-runtime,
publication,public-http-proof,startup-version,after-health,after-uncertain}`.
An initial raw Python request from VPS received403 before reading a bundle.
Actual container-origin and ordinary Mac curl/TLS requests passed; that separate
failed request is retained, with no credential export or security-policy change.
