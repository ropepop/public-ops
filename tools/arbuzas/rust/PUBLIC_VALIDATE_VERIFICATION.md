# Public Train/Satiksme validation migration

Initially accepted on the canonical host from clean checkpoint `2cb5a137`. The existing
eight-helper atomic installer installed the exact verified Linux command; actual
Train and Satiksme standard checks passed before migration, after migration, after
restoring the previous helpers, and after exact native restoration. No service
was restarted. Root independently verified retained signed-in Brave sessions.

## Owner and identity

`arbuzas-public-validate` stays in the existing tools package. It implements the
four public-hardening/anonymous-denial owners previously embedded in deploy.sh.
`public_http.rs` uses the already installed libcurl HTTP/TLS library, with one
connection cache, anonymous cookie clearing, duplicate CSP/Set-Cookie delivery,
GET/HEAD maximum two failed-target wire attempts, excluding completed redirect hops. Sent POST/OPTIONS are attempted once; the later setup-only recovery below permits one fresh connection before any HTTP request is sent. No new dependency,
framework, database, provider or production test flag was added.

| Initial 2cb5a137 artifact | SHA256 |
| --- | --- |
| public_validate.rs, 2,088 lines | 39c1493dc764c43270ce248790e70aa271edce6b439c2063e5ac61df3f2b1c5e |
| public_http.rs, 410 lines | 15b57a0ed346fe6c25af5da4f7abbe8183795dbda48e680f09f707a70a523ef7 |
| Mac executable | f5259f3ec599b25c56c74ec25dcbb41f722ed2dcda5f0e370bc980d07dcb1599 |
| Actual Linux executable | 9747c645e514f9235f119437431bcb03ee2ddb6d1b691f150b8705622149d0f1 |

Linux links the actual `/lib/x86_64-linux-gnu/libcurl.so.4`. Its owned retained
stage is `/tmp/jellyfin-rust-fixture.caFe06`; binary ownership is ropepop:ropepop
0755. Compilation used the existing 1 CPU/1 GiB/no-swap Docker cap. The final
incremental compile took 8.87s (the preceding dependency rebuild took 74s); the heavy slot was explicitly released afterward.

## Executable proof

The independent original deploy owner is frozen at `e51fae56`. No expected
responses or policy decisions come from the new owner.

- Mac and actual Linux: 59 original/native anonymous CLI cases each cover
  populated SQL schemas, private-table and user-procedure denial, schema privacy,
  malformed JSON/rows, omitted empty schema, config line endings/blank lines,
  opaque IDs, rounded coordinates/radius, auth-before-application errors and an
  ambiguous POST acknowledgement. Both actual anonymous shell callers deliver
  temporary HTML/config correctly and reject a missing helper before HTTP/files. All four generated callers also check exact release/services, original native argv, shell syntax and the outer 240s retry delivery.
- Real transport, original Mac and native Mac/Linux: pooled page/assets, cookie
  clearing with redirect-local cookies, duplicate headers, untrusted TLS and
  private-query redaction. A committed POST with a dropped acknowledgement has
  one wire attempt and one owned effect. Security assertions perform no request.
- Actual idle deadlines: GET 20s/two attempts, HEAD 20s/two, partial-body POST
  10s/one. A valid header arriving in 6s fragments succeeds after 12s. Native
  progress observes the OS TCP byte counter, including incomplete header lines;
  it never reads socket contents. Linux TCP_INFO and Mac SDK offsets were checked
  against their actual platform headers and exercised on both platforms.
- The original framing negative controls remain in the native owner: allowed Telegram framing, duplicated conflicting none/self directives, and public DENY. Selected-bin tests pass on Mac and actual Linux; full product CSP mutation denial remains the independent HTTP proof.
- Actual standalone native CLI interrupted during a blocked HTTP read exits on
  SIGTERM within 3s, has no child process/output/retry, and sends one request.
- Real Train: pinned Go → native → Go over the unchanged, populated TypeScript
  module, synthetic GTFS/OIDC/Telegram and retained cookies. 125 existing journey
  observations pass after the separately documented shutdown repair. Full
  native hardening and generated native callers pass. Six mutations of actual
  product responses deny unsafe CSP/cache/header/metadata/asset/nonce behavior.
- Real Satiksme: frozen e51 Go → native → Go, 18 populated/session/restart/rollback
  journeys. Original/native hardening, anonymous SQL/procedure checks and both
  generated native callers pass. Five actual-response mutations deny unsafe
  CSP/cache/header/metadata/asset behavior. The only runtime overlay replaces the
  fixed external GPS provider URL with an owned loopback feed; all handlers,
  assets, schemas and database execution remain their actual owners.

All product state, sessions, keys, process trees and fixture ports are disposable;
successful fixtures remove them. No production rows or credentials are dumped.
Warning-denying selected-bin Clippy and diff whitespace checks pass.

## Findings kept separate from equality

The original Train checker incorrectly requires the literal `<script nonce="`.
The legitimate origin tag has `data-cfasync` before its nonce. The original
failure is asserted by the runnable product fixture. The reference's two nonce
predicates are explicitly repaired only for the remaining intended-contract
comparison. This is not counted as original-owner equality. Production currently
passes its original check because Cloudflare inserts an additional nonce-first
script; native accepts the legitimate tag while retaining CSP/guard checks.

Local SpacetimeDB 2.6.0 rejects Train's existing `WHERE 1 = 0` SQL with HTTP400,
“Cannot resolve type for literal expression.” Original/native both fail. The SQL
was not changed. Actual Maincloud standard validation accepts the original queries. Both canonical
native runs passed these exact Train queries; the local-version gap remains
labelled separately from the successful production proof.

Independent controls caught and repaired four candidate differences: omitted
empty SQL schema `[{}]` wrongly denied; decimal-string radius `"250.5"` wrongly
accepted; and an incomplete header arriving within each 10s read interval wrongly
timed out; and a successful redirect consuming the failed target’s retry budget. The latter independently failed against frozen Requests before repair, then passed on Mac and Linux with two complete redirect journeys and two target attempts. Before-fix failures are recorded separately from passing reruns.

## Runnable primary owners

```sh
cargo build --locked --release --manifest-path tools/example.invalid/rust/Cargo.toml --bin arbuzas-public-validate
python3 -B tools/example.invalid/rust/tests/public_validate_e2e.py tools/example.invalid/rust/target/release/arbuzas-public-validate
uv run --with requests==2.32.3 python -B tools/example.invalid/test_train_public_transport.py
uv run --with requests==2.32.3 python -B tools/example.invalid/test_train_public_transport.py --former
uv run --with requests==2.32.3 python -B tools/example.invalid/rust/tests/public_validate_product_e2e.py tools/example.invalid/rust/target/release/arbuzas-public-validate train
uv run --with requests==2.32.3 python -B tools/example.invalid/rust/tests/public_validate_product_e2e.py tools/example.invalid/rust/target/release/arbuzas-public-validate satiksme
```

`--deploy /tmp/public-validate-deploy.sh` on the CLI/product fixture additionally
exercises the reviewed outside caller candidate. After activation, use the
canonical deploy.sh instead. The candidate patch retains Compose selection,
actual container HTML/config acquisition and the outer 240s anonymous retry;
it stages ten helpers and atomically publishes eight, leaving Netdata and
MeshCentral certificate installation scoped.

Receipts are under `output/rust-migration/public-validate-*`, with independent
radius/header failures and separately labeled original Train nonce/local SQL
gap. Root owns source checkpoint and browser evidence. The canonical installation,
standard selected validation, working historical caller rollback and exact native
restoration described below are complete.

## Canonical acceptance and measured journey

The source archive was exactly `2cb5a137`, without draft cleanup code. The
original caller archive was exactly `efa860cd`, using the same active release
`rust-native-phonebridge-20260930-r1`. Only the existing `install-config-tools`
action and selected standard validation ran. There was no release activation,
Compose recreation, account change or production test data.

| Full standard Train + Satiksme check | Wall seconds | Result |
| --- | ---: | --- |
| Original baseline | 34.457 | passed |
| Native cold | 33.600 | passed |
| Original caller after helper rollback | 34.188 | passed |
| Native warm after canonical reinstall | 34.085 | passed |

All four runs passed all four public-hardening/anonymous owners, including real
Maincloud public schemas and private-table/user-procedure denial. The two native
samples have a maximum of 34.085s; this is a sample maximum, not a percentile.
The capped native installer took 103.814s; exact restoration through the same
installer took 106.291s. External monotonic timing includes SSH/caller overhead;
the inherited shell phase counter is not used as a performance measurement.

All sixteen container IDs (fifteen example.invalid containers plus the separate Tiny-VLESS container), start times, images, configured limits/security and
mount sets stayed unchanged. Docker's unordered Mounts array is normalized only
for its iteration order. Release/env/config hashes and the whole Tailscale JSON
were unchanged. Six unrelated helpers kept exact bytes, owner and permissions.
The previous deployment-validator bytes and the public command's prior absence
were restored and independently verified before the original caller ran. After
reinstall, all eight native helper byte hashes and root:root 0755 metadata exactly
matched the first native installation. The public executable matches the Linux
SHA256 above; the Mesh-aware deployment validator is
`437a9bf408944e5a1bd31331f87ff63157a10f5b05544d8674d6785ee3f7fa41`.

Root's final intentional Brave reload retained both saved Telegram logins. Train
retained Amber Comet508 and returned actual Rīga schedules; Satiksme retained
stop0610 details and its existing activity after reconnect. Browser state was not
exported. These browser receipts are distinct from command/database checks.

A bounded disposable Mac measurement reused the existing populated anonymous
HTTP fixture, with no production request: four processes, four successes.
Original/native Train took 0.0643/0.0160s; Satiksme 0.0595/0.0150s. OS-reported
maximum resident sizes were 28,442,624/10,452,992 bytes for Train and
28,999,680/9,601,024 bytes for Satiksme. Original user/system CPU rounded to
0.03/0.01s and 0.04/0.00s; native CPU rounded to 0.00/0.00s. Those zeros are the
OS timer's resolution. RSS can include an inherited fork/exec harness floor;
these are reported process maxima, not isolated physical application peaks.
No load test or extra production retry was added for these measurements.

Canonical receipts are `public-validate-canonical-*.log` and
`public-validate-canonical-timings.json`; disposable measurements are
`public-validate-disposable-measurements.{json,log}` under `output/rust-migration`.
The nonsecret rollback backup is retained user-owned pending final cleanup
review. Logs and surrounding evidence remain accessible to the workspace user.

## Accepted setup-timeout recovery, b20a0d7f

An actual production OPTIONS failure returned numeric curl code 28 after 10,004 ms.
That code identifies a timeout; it does not distinguish DNS, TCP or TLS setup,
or establish whether an HTTP request was sent. Failure diagnostics now contain
only the numeric curl code and elapsed milliseconds, without URL query values,
headers, bodies, cookies or error-buffer output.

The repaired transport performs at most two curl attempts. A setup retry is
allowed only for code 28 and an actual outbound HTTP request count of zero.
That count includes redirect requests. A redirect followed by a TLS setup
timeout therefore cannot replay the initial OPTIONS or POST. Existing TLS
certificate denial and sent-request retry limits remain enforced.

Current source and verified artifacts:

- `public_http.rs`, 420 lines: `e415339937771830a6f980ec9e5be5dc7f57adaa61b7130dd0ec3d85ec1cdec4`.
- Mac public executable: `eba4590bb877acc24fc615a98297f7f228af540ad21291d17f3f2c4a2adb294d`.
- Installed Linux public executable: `a500a1da2843800ccacfc2a5ab7638fc0800eec2641e53d63b6d3d8057e7efef`.
- Canonical transport fixture: `b18c93bdf8aaecfb39f5d5cfbb4e2f686044815ceafeda33c8aef78d0e77b5eb`.

The existing transport fixture compiles the actual production module. Its only
test setting supplies a disposable generated certificate as CAINFO in the
driver; system trust and production options are unchanged. Frozen e51 Requests
failed both first-handshake stalls after about 10s with one TCP accept and zero
HTTP receipts. Repaired Mac and Linux OPTIONS/POST used two TCP connections but
delivered exactly one HTTP request/body. Linux recovery took 10.07–10.08s. A
redirect followed by a stalled TLS peer failed after 10.07s with exactly one
origin OPTIONS request, one target TCP accept, and no replay. Actual sent
OPTIONS and partial-body POST each timed out after 10s with one request.
Untrusted-certificate denial, pooled reads, anonymous cookies, redirects,
fragmented headers, and interrupted CLI/no-child/no-replay checks also passed.
The final 59 original/native CLI cases passed on Mac and against the actual
installed Linux command.

Root performed canonical installation and exact old/new helper restoration.
The cold eight-helper install took 118.24s. Initial native standard Train/Sat
validation passed in 91.44s, including cold local bootstrap (validator 63.453s).
Exact old restoration succeeded; its standard check failed after 43.23s on an
already-sent POST to `/assets/app.js`, with one attempt. That failure was retained
and not replayed. Exact new restoration then passed standard validation in 43.15s
(validator 42.815s). These few samples do not establish full-journey p95/p99 or a
causal old/new latency difference; whole-journey tail latency remains unsampled.

The preservation receipt records 16 production containers and identical product
state: current release/source, routes, env, Compose, secrets, security/resources,
and the other seven helpers. Only the public validator changed bytes. Root's
intentional Brave reload retained the signed-in Train/Rīga and Kontrole sessions.
No service was restarted. Receipts are `public-http-setup-*.log`,
`public-http-setup-preservation.json`, `public-validate-transport-setup-mac.log`
and `public-validate-transport-current-linux.log` under `output/rust-migration`.
The old public executable 9747… remains in the user-owned finite backup
`/tmp/arbuzas-native-upload-receipt-final.liYcEP`. The disposable Linux driver
stage is ropepop 0700 and its rustc wrapper 0755; the capped compiler container
was removed. Evidence and nonsecret stages remain accessible to the regular user.
