# Native Train runtime: deployed verification, 2026-09-29

This records the independent read-only check of release
`rust-train-runtime-20260929` on `kitty-gration` (`38.45.80.240`). It is not a
claim that every Telegram or browser journey has passed. The deployment owner
controls browser interaction, mutation tests, and any restart.

## Exact deployed version

- Image: `sha256:48c345e4cddc959ad3dfe017d95ae2ecf5e57419cf5cc5e1661a5508b5aabec9`.
- Source: `95a32f5d46060c5e6020879ea708d283197369b9`, clean; this includes native
  entrypoint checkpoint `e9d00936307f`.
- Source archive SHA-256:
  `6232db897825aa50fae6ad393830ab61a32935954820da36211aa9d712e15f44`.
- Build time: `2026-09-29T13:15:21Z`; container started
  `2026-09-29T13:24:49.42923558Z`.
- Initial container: `af8f66fefe340e867e6cb74b65087e39cbf640723dead5776f1eff163f28430e`.
- Canonical deployment log records successful full validation at 13:25:15Z.
  No database module was published; the existing TypeScript module remains.

## Native import through committed state to served schedules

At 13:28–13:32Z, read-only SQL against the actual production database confirmed
the service-day import committed at `13:24:54.778Z`, after the native process
started. The active-bundle row updated at `13:24:55.722Z`. The native scheduler
also logged successful startup import. Source version was
`agg-2026-09-29-vivi_gtfs`.

The actual on-host import snapshot was compared with all committed trips:
334 trains and 5,633 stops matched. This comparison covered train IDs,
endpoints, source version, UTC-normalized departure/arrival times, every stop's
name and sequence, and coordinates (difference below 1e-12). The canonical
service-day document's 134 station names matched actual served station search.
There were zero staged import chunks remaining.

Actual HTTP requests to the deployed origin then compared trains 6101, 6242,
and 6528 with the database: 21, 18, and 25 stops respectively, all with matching
station IDs/names, order and times. Existing public coordinate rounding to five
decimal places was preserved. The public bundle remains
`2026-09-29-8b7d838bfe1b`: content did not change, so its immutable manifest keeps
its earlier `10:02:49Z` generation time. That older manifest timestamp is not
evidence of a skipped native import.

The retired `trainbot_station` projection is empty; canonical stations are in
`trainbot_service_day.stations`. Counting the retired projection would give a
misleading failure. Anonymous public HTTPS requests from this verifier's Python
client returned 403 at the edge; the checks above used the actual running
origin over SSH. The deployment owner separately owns public Brave proof.

## Private session, reversible write, and authorization

The deployment owner reported that the existing signed-in Brave session
survived the native rollout and reload. The owner changed the normal UI language
from LV to EN, reloaded, and restored LV. Independent private SQL selected only
settings and timestamps, without printing identity or other activity:

- EN persisted at `13:29:25Z`.
- LV was restored at `13:30:31Z`.
- Alerts remained enabled and notification style remained `DETAILED`.

Source tracing confirms this normal UI action calls native HTTP
`PATCH /api/v1/settings`, then `service_put_rider`; the old direct database
client helper is not the active caller. The reversible acceptance sequence is
existing session → GET settings → PATCH language → reload/read → PATCH original
language → read. It does not create public reports, rides, notifications, or
Telegram messages. The one-time test-login documentation is stale for production:
the old Go service already disabled that route on the production URL, and native
production continues to reject it.

Independent actual origin requests, without credentials or mutations, passed:

- GET session: 200, `authenticated:false`, no private settings.
- GET settings, me, location-reports, and a train's reports: 401, missing session.
- GET messages with unsupported language: 400.
- GET stops for a missing train: 404.

## Production measurements and memory investigation

The deployment owner's saved command measures station search → departures →
train stops, 21 times, on the real origin. Both runs passed 21/21 journeys.

| Measurement | Go baseline | Native Rust |
| --- | ---: | ---: |
| First measured journey | 372.063 ms | 372.040 ms |
| Warm median | 317.832 ms | 312.614 ms |
| Warm p95 | 343.460 ms | 350.924 ms |
| Process RSS after run | 35.703 MiB | 40.875 MiB |
| Process CPU ticks during run | 32 | 14 |

Baseline image was `db963914a28b3055b82b46f64d280e95556bdc3c9d06501d5161160e9a832201`,
source `3662694baeef556cc6e12b808141af91c1ac091a`, release
`rust-train-bundle-20260929`. Measurements were at 13:06:22Z and 13:26:16Z.
These are small live samples, not an isolated benchmark: the selected next train
changed from 18 to 25 stops, concurrent work may contribute CPU, and neither
first sample establishes a cold filesystem/cache startup. Warm median improved
1.6%; warm p95 increased 2.2%. These differences do not establish a general
speed improvement.

The RSS increase is real in these samples: 5.172 MiB, or 14.5%. It was investigated,
not hidden by changing limits. RSS and high-water mark remained 41,856 KiB
(40.875 MiB) after further authenticated/public requests and idle intervals;
there were two threads, 0.01% instantaneous idle CPU, no restart and no OOM.
A separate detailed memory-map sample reported 40,964 KiB resident, including
27,984 KiB anonymous/private dirty memory and approximately 12 MiB of resident
native executable mappings. Linux's aggregate RSS and detailed mapping counters
need not give identical instantaneous totals.

Source review found one shared SQLite schedule-cache connection and one shared
schedule object, reused by jobs, web, bot and notifier. The two database handles
share the HTTP client/key/cache; only their cancellation lifetime differs.
The web server owns one active bundle cache and one asset-byte map. No duplicate
schedule owner or growing per-request cache was found. Native code/TLS assets and
allocator-retained startup/import buffers are plausible contributors, but no old
Go mapping snapshot was captured, so the exact 5.172 MiB difference cannot be
attributed to one allocation. This remains a measured memory tradeoff; no lower
memory claim is made and this short observation is not a long-duration leak test.

## Telegram and remaining proof

The native process held its single-instance lock and remained running. Logs
showed no polling, command-registration, or update-handling error. The same TLS
connection to the resolved `api.telegram.org` address remained established;
over one polling interval its received bytes advanced 12,549 → 12,986 and sent
bytes 3,807 → 3,978. No extra poller or direct Bot API request was started.
This supports ongoing network activity, not successful delivery of a real user
message or alert by itself. The deployment owner subsequently verified the real
Bot API journey at 13:38:27Z through the existing signed-in Brave Telegram
session: one `/help` message to the verified `@vivi_kontrole_bot` produced the
Latvian help reply and app-launcher message at 13:38Z (16:38 EEST). This establishes
an actual user request → deployed native poller → reply journey. No public report
was created. At 13:40Z, the owner clicked that fresh reply's app launcher,
accepted the normal Telegram Launch dialog, and opened the embedded
`https://vilciens.kontrole.info/app`. The real Telegram session was active,
Latvian was selected, ten live trains and departures rendered, and report
controls were present. No report was submitted; actual notification fan-out
and incident delivery were not manufactured for this check.

## Deployment-owner browser and restart evidence

The deployment owner subsequently reported these actual existing-profile Brave
checks; they were not reproduced by this read-only verifier:

- The same signed-in session remained active before and after deployment. The
  LV → EN → reload → LV sequence above retained the same visible account and
  settings. This verifier independently confirmed both durable language writes.
- Station search for Rīga → departures → train 6733 Rīga–Jelgava detail → live
  map and all 13 stops rendered successfully.
- One controlled container restart at approximately 13:33:34Z acknowledged in
  under a second. Manual page refresh retained the session, map and 13 stops.
  The saved actual internal-health response at 13:34:56Z confirms the same
  release/source, a new runtime instance (`20260929T133335Z-9d0048f8e0bcd64e`),
  and a ready, fresh same-day schedule.
- A scoped offline/online browser check retained visible state. Manual refresh
  returned to the connected state, with no reported browser errors. This does
  not establish automatic reconnect timing: no explicit disconnected-state
  indication was observed.

No public report or check-in was created. The restart health capture is
`output/rust-migration/train-native-after-restart-health.json`. Any broader
long-duration quiet-state observation remains separate.

Raw sanitized results are in ignored `output/rust-migration/` files
`train-native-independent-db-proof.json`, `train-native-independent-auth-proof.json`,
and `train-native-memory-maps.json`, alongside the two original measurement files
and deployment log. Those outputs are owned and readable by the regular workspace
user. This checked-in summary retains the important evidence without credentials,
user identity, messages, or session material.

## Removal boundary after acceptance

After these gates passed, the replaced Go server, bot, scheduler and localization
loader were removed, along with tests specific to that removed implementation.
The Docker build no longer bundles the temporary `train-bot-go` fallback.
No existing release image was deleted or modified. Comparison fixtures recover
the accepted Go source from pinned Git revision
`95a32f5d46060c5e6020879ea708d283197369b9` into disposable directories, including
its sibling shared-Go dependency; a second runtime is no longer kept in the
working source tree.

At the initial runtime cleanup, the operator commands `spacetime-sync`,
`spacetime-profile`, and `test-login-link` retained their required Go packages.
They have since moved into the native runtime after the separate 406-check
actual comparison recorded in [operator verification](OPERATOR_VERIFICATION.md).
The replaced Go commands, dependencies and scraper wrappers are now recovered
only through the frozen Git fixture. Browser assets, the HTML shell and all 13
SQLite migrations stay at their existing include paths.
The retained ticket-minting command can still generate its original signed
operator URL; this does not activate the absent native test-login endpoint,
which was already disabled on the production URL before migration.

This cleanup changes source and packaging only. It does not redeploy or change
the running accepted release.

Cleanup verification passed: `make test build` rebuilt all three optimized native
executables, ran 213 browser tests, the native cache/hash tests, and every retained
Go package test. The retained operator mint helper has an independent ticket
signature/lifetime check. The recovered Git baseline then passed all 265 HTTP
comparisons plus four signed OIDC age cases, and all 113 real-database runtime
checks (including native writes read after Go rollback, lost acknowledgement,
partial import, shutdown drain and final quiet). The unchanged database module
hash was `6a6afac8a40287d56df4d8875aea4482828ec0408206de85440bcd3fb11ae6a8`.

The first HTTP rerun exposed a macOS temporary-path alias that prevented the Go
main-file overlay from applying. That dummy-token process was stopped; it had no
live credentials and its upstream requests were rejected. The fixture now
resolves the extracted path, uses a disposable working directory, rejects
non-loopback HTTP through its proxy settings, and bounds helper replies. The
corrected complete HTTP and real-database suites passed. This failed fixture run
is not counted as acceptance evidence.

## September 30: normal shutdown classification repair (candidate)

The public validator's real product journey exposed a shutdown race in the
accepted runtime: SIGTERM during fallback bundle publication after a partial
schedule-import abort propagated `io::ErrorKind::Interrupted` as a fatal jobs
error. Both the production binary and the existing runtime fixture call the same
`runtime::run`; this was not solely a fixture unwrap problem.

The 15-line owner repair treats an interruption as normal only after the shared
stop token is cancelled. It follows existing error causes through their context
wrappers. Other errors and task panics still fail the runtime, and all tasks are
joined before the owner releases its lock.

The primary `runtime_journey.py` fixture now holds an actual configured publisher
process during partial-import recovery, sends SIGTERM, and verifies a successful
runtime exit, publisher death/reaping and unchanged committed public bundle. The
preserved actual pre-fix executable `da3b2ccd...` failed this exact held-publisher
stop, separately recorded in `output/rust-migration/train-cancel-original.log`.
The fixed executable `86e4939c...` passes the complete 125-observation Go/native/Go
database journey. A separate real publisher exits42 after an observed start;
the runtime still fails at the publisher boundary and preserves the old bundle.
The full journey also retains committed-write drain, partial-import abort,
scraper cancellation, durable sessions and final quiet checks.

Selected library/binary warning-denying Clippy and the library tests pass.
Source SHA256 is
`7313f2f3a90485e39322a6655563537117675fddc3e540b822280678d9d6f28a`.
Receipts are `train-cancel-{original,fixed,library,clippy}.log` and the complete
public-validator product log. All fixtures use synthetic local state and remove
their processes, ports, keys and databases. This repair still needs a clean
checkpoint and scoped production Train deployment; existing production remains
on its previously accepted image until that acceptance.
