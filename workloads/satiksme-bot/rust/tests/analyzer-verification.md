# Native analyzer core verification

The native candidate is inactive. The existing Go worker still owns collection,
model calls, durable claims, publication and session state. This checkpoint does
not establish production or Telegram end-to-end acceptance.

The core reuses the existing native catalog, live vehicle and incident types,
shared Go-compatible JSON writer, and shared JSON input normalization. It owns
candidate construction, the batch and location prompts, structured request
payloads, response decoding, and model ranking. Prompts and schema retain the
existing content; both structured request limits include the accepted 8192-token
repair. There is no production subprocess or additional writer for this core.

Run the independent comparison from the repository root:

```sh
cargo build --locked --manifest-path workloads/satiksme-bot/rust/Cargo.toml --features server --example analyzer_probe -j1
python3 workloads/satiksme-bot/rust/tests/analyzer_compat.py workloads/satiksme-bot/rust/target/debug/examples/analyzer_probe
```

An optional second argument to the Python command is a public catalog snapshot.
The verification run also used the previously captured canonical public catalog
at `/tmp/rust-migration-baseline-20260929/satiksme-generated-catalog.json`, which
contains all 2324 stops and 323 routes. No private chat messages are used.

The old executable is rebuilt from commit `1b740e79` and calls the actual Go
functions. Its package location is adjusted only inside the ignored build
directory so it remains reproducible after eventual Go cleanup. The native
example invokes the same functions intended for the native worker directly.

516 comparisons passed with that public catalog, in both debug and optimized native builds. They cover:

- Latvian, Russian and English stop aliases, fuzzy scores, central-direction
  exclusions, same-name and between-stop areas, coordinates, route matching,
  vehicle direction/destination, deduplication, stable sorting and limits.
- Exact system prompts and serialized user prompts; reply links and UTC dates;
  relevant incident filtering and the 120-stop prompt cap. Sender identities,
  retry history, and stored errors stay out of the model input.
- Eight requests captured through the actual old HTTP client, compared with
  native request bytes: batch/location, provider-specific options, schema and
  both 8192-token limits.
- Signed 64-bit IDs above JavaScript's exact integer range, nulls, duplicate
  fields, merged objects, case-insensitive fields, Unicode replacement, ignored
  unknown large numbers, malformed input and typed-value rejection. Errors keep
  only safe provider finish/size/token metadata, not response text.
- Parameter/version/capability model ordering, free-tier eligibility, family
  restrictions, unsuitable-model exclusions, limits and stable tie handling.

The comparison exposed a real Unicode scoring mismatch: Rust's broad alphabetic
and numeric predicates include some combining marks and superscript numbers that
Go excludes. The corrected classifier uses the small `unicode-general-category`
crate pinned to Unicode 15.0, matching the retained Go toolchain. The same
executable cases failed before that correction and pass after it.

Remaining acceptance belongs to the complete native worker: discovery cache and
HTTP retry/cancellation, collection checkpoint/session lifecycle, model-to-store
publication, uncertain acknowledgement recovery, restart, actual Telegram input,
public browser result, and final quiet state. The independent Go freshness repair
in `7df60766` must be preserved when moving that owner: sources are checked again
after model and claim latency, just before effects, using the configured age
limit. Existing source/receipt timestamps and vote ordering are unchanged.

## Supporting local measurements

A synthetic Russian location message against the complete public catalog was
run through both optimized line-oriented executables on the same Mac. Five cold
starts and 25 warm calls each succeeded. Go: cold median 57.03ms, warm median
50.01ms, warm p95 52.68ms, peak resident memory 20,381,696 bytes. Rust: cold median
20.37ms, warm median 16.19ms, warm p95 16.43ms, peak resident memory 12,255,232 bytes.
These include JSON transport and parsing; they are core measurements, not a
claim about the complete worker or provider latency.

The preserved prompt is bounded but broad. With the public catalog and one
synthetic location message it selected 93 directory stops and produced a 15,668
byte request. Five synthetic messages selected the maximum 120 directory stops
and produced 27,857 bytes; both had zero vehicle/incident candidates. The schema
is nonrecursive, and only one location recheck can follow an initial batch. This
does not establish the cause of the live provider's long or truncated responses.

The retained worker blocks collection while awaiting model work. At the active
180-second timeout, each stage can try two models; cold discovery and fallback
discovery have separate bounded contexts. A cold initial stage can therefore take
up to 12 minutes and a cached location stage another 9 minutes, excluding live
and database work. Health timestamps and terminal batch records currently update
only after completion. Native acceptance must measure these delays explicitly,
and preserve the final source-age check rather than treating unchanged health
timestamps as proof of progress or freshness.

## Shared public and private configuration

The shared native configuration loader now has the same two entrypoints as Go:
public loading requires the bot/web credentials; private-worker loading requires
analysis enabled, web disabled, and canonical Spacetime storage. Private loading
leaves the bot token empty, even when that environment variable is present.
Analyzer settings are parsed once and omitted from public configuration output.

`config_e2e.py` rebuilds the actual Go loader from `9251f53f`. All 736 executable
comparisons passed, including the original 291 public scenarios, private flags,
provider defaults and normalization, exact fractional durations and confidence
bits, retry limits, overnight clock settings, malformed input, secret precedence,
missing/empty files, private file permissions, and symlink/directory rejection.
Every credential is synthetic. The matrix exposed a native numeric-parsing gap
for existing Go hexadecimal and underscore formats; those same cases failed
before the correction and pass afterward. Strict Clippy passed for this scope.

```sh
cargo build --locked --manifest-path workloads/satiksme-bot/rust/Cargo.toml --features server --example config_probe -j1
python3 workloads/satiksme-bot/rust/tests/config_e2e.py workloads/satiksme-bot/rust/target/debug/examples/config_probe
```

This is configuration compatibility evidence, not activation of the private worker.

## Model transport and private state adapters

The inactive native model client now owns discovery, the bounded shared cache,
request pacing, provider fallback and cancellation. `analyzer_transport.py`
passed 52 comparisons against the actual Go HTTP client in both debug and
optimized builds. These include pagination limits, 20 concurrent callers sharing
one discovery, cache expiry, malformed discovery/output, partial responses,
429/5xx retries, permanent failures, interrupted discovery/generation/fallback,
and subsequent recovery on the same client. Request bodies and model order are
compared, using synthetic loopback servers only. An 80ms per-model deadline test
finished both deliberately stalled models in about 174ms; this is not a live
provider latency claim.

`analyzer_store.py` passed 83 comparisons through actual HTTP and signed service
credentials. It checks every private checkpoint/queue/batch method, exact nested
payload bytes, IDs above 2^53, timestamps, malformed responses, and RSA claim
identity. Lost acknowledgements, 5xx responses and cancellation produce one
request, with no automatic mutation retry. The Go oracle runs as amd64 to match
production's numeric conversion behavior. Every key and row is disposable.

```sh
python3 workloads/satiksme-bot/rust/tests/analyzer_transport.py workloads/satiksme-bot/rust/target/debug/examples/analyzer_probe
python3 workloads/satiksme-bot/rust/tests/analyzer_store.py workloads/satiksme-bot/rust/target/debug/examples/analyzer_probe
```

These adapters still do not activate the private worker. Collection, durable
claim recovery, finalization, effect-time freshness, populated database behavior,
restart, and the real Telegram-to-public-result journey remain separate required
acceptance steps. The retained Go worker continues to own production.
