# Rust public schedule bundle verification

`train-bundle` in the existing workload Rust package owns station-pass and map
file generation, public redaction, content hashing, immutable timestamps, atomic
file replacement, and removal of superseded bundle directories. The Go job
collects the existing schedule model, passes its JSON to the native process, and
performs the sole existing active-bundle database update after successful exit.
The public HTTP handlers, browser, authentication, Telegram, and database schemas
are unchanged.

The internal process interface is `train-bundle OUTPUT_DIR RFC3339_NOW`, with the
Go-encoded `StaticBundleBase` object on stdin and the public manifest on stdout.
Coordinate number spellings are preserved from that JSON so content hashes stay
compatible. Normal startup and daily refresh use this path; no new service,
writer, queue, or per-request process is introduced. `TRAIN_BUNDLE_EXECUTABLE`
can override the native executable; installed builds find it beside `train-bot`.

## Local acceptance recorded on 2026-09-29

The previous Go publisher was captured before modification from the source
included in `cd991354`. Both publishers consumed the same collected schedule
model from the captured official 2026-09-29 snapshot: 134 stations, 334 trains,
and 5,633 stops. All seven published files matched byte for byte, including
`active.json`, the manifest, and the five slices. Both produced
`2026-09-29-8b7d838bfe1b`.

Twenty-eight additional comparisons covered null/empty inputs, orphan stops,
missing coordinates/times, arrival fallback, stable tied times/sequences,
Unicode and HTML escaping, whitespace, fractional timestamps and time zones,
year zero, small/large/negative-zero coordinates, and train number extraction.
Every successful comparison matched all seven files. A later publication of the
same input preserved every byte, including the first generated timestamp.

`make test` passed all Go packages and 213 browser tests. The existing web tests
run the actual native publisher and follow its files through the real HTTP
handlers, preserving source-version redaction and canonical station links. The
known old publisher hash is frozen in that existing owner test. Added failure
coverage exercises malformed native input, a real filesystem write failure,
cancellation while the native child is blocked at the final active-pointer
write, retained previous content, successful retry, permissions, safe symlink
cleanup, and a lost database acknowledgement with stable publication identity.
Clippy with warnings denied and `make build` passed. Both native executables are
included in the local installation and production Docker image definition.

For 21 executions per implementation against the captured schedule model,
including file publication, warm median/p95 were 32.88/38.22 ms for the retained
Go publisher and 24.90/29.34 ms for Rust. First observed process launches were
387.47 and 24.88 ms; these include executable startup and are not controlled
machine cold-cache measurements. Peak process RSS was 32,407,552 and 23,592,960
bytes, and median measured CPU time was 0.02 and 0.01 seconds. All 42 executions
succeeded. The Go measurement uses its retained test launcher; these are bounded
publisher measurements, not whole-service memory or end-to-end speed claims.

## Required deployed acceptance

Local proof does not establish deployment acceptance. Retain the previous Train
release and deploy only `train_bot` through the shared operator entrypoint.
Startup already refreshes and publishes through the single existing job; never
launch a parallel publisher or replay another live writer for verification.

Record the release/source identity and native executable checksum, then:

1. Confirm successful startup import and bundle publication after container
   start, the new bundle file ownership/permissions, and no remaining child.
2. Compare every new public bundle file with the immediately preceding bundle
   when source content is unchanged. Its hash and first generated time must stay
   unchanged. Confirm the existing active-bundle database record still points
   to that same version and the publication timestamp advanced normally.
3. Fetch the public manifest and its station, train, stop, station-pass, and map
   slices through the served URLs. Verify private provenance is absent.
4. In the existing signed-in Brave profile, follow station search to departures,
   select a train, and inspect its itinerary/map and normal page rendering. Keep
   the existing session, check for new browser errors, and verify the final idle
   service state. Compare host memory/CPU and startup behavior with the preceding
   release separately from the publisher-only measurements above.

## Deployed acceptance, September 29

Release `rust-train-bundle-20260929` deployed through the standard `train_bot`
selector in 81.573 seconds, from clean source
`3662694baeef556cc6e12b808141af91c1ac091a`, source archive SHA-256
`08b4af1e8e4fb6af51dcc84ea935a37379472fd77b32e7df1a6026212a60001c`.
The image was
`sha256:db963914a28b3055b82b46f64d280e95556bdc3c9d06501d5161160e9a832201`;
the installed `train-bundle` hash was
`4c855779fe5ba99ea61ca28626714578b8ecdce7428dd2eafd692d7520bded98`.

The container started at 10:38:42 UTC. Its one startup owner imported 134
stations, 334 trains and 5,633 stops, committed the schedule, then replaced all
seven bundle files at 10:38:49.819–823. Every byte matched the immediately
preceding production files, retaining version `2026-09-29-8b7d838bfe1b` and
the immutable first timestamp `10:02:49Z`. All files remained 0644, owned by
ropepop. The existing database active pointer retained its identity/version
and advanced its update time to `10:38:49.892Z`, with publication generated time
`10:38:44Z`. No native child remained after publication.

All seven files fetched through their public HTTPS URLs matched the newly
published files byte for byte; none contained private source-version/import
provenance keys. A Python HTTP client initially received 403; normal curl and
the existing Brave client succeeded without changing server/security settings.
The manifest retained its public immutable cache policy.

In the existing signed-in Brave session, station search found Rīga, its
departures linked to train 6232, and the Rīga–Aizkraukle itinerary showed
13:39–14:57 and all 20 stops on a correctly rendered map. The map reported
connected live locations. Reload preserved the trip and restored the live
connection with no browser errors. Only the task-created tab was closed.
No report, route subscription or Telegram message was submitted.

The container was healthy with zero restarts; its point sample was 28.23 MiB,
0.02% CPU and eight processes, compared with 28.2 MiB/0.02% in the preceding
importer rollout. These are observations, not a controlled whole-journey latency
or capacity comparison. The previous `rust-train-importer-20260929-r2` image
remains available for rollback; no live rollback was performed. Sanitized
files, publication metadata, source identities and logs are under
`output/rust-migration/train-bundle-*` at the repository root.
