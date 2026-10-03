# Public runtime measurements — 2026-09-29

These are paired local process measurements, not production or whole-host
claims. Both real public runtimes use disposable HTTP state and the public
feed in [LIVE_MEASUREMENTS.md](LIVE_MEASUREMENTS.md): 2,281 stops, 342 vehicles and
one fixture route. Each publishes an initial bundle/live snapshot, serves its
first full public catalog, serves 31 warm requests and shuts down. Seven pairs
alternate execution order. No live provider or database is contacted.

| Measurement | Retained Go | Rust candidate |
|---|---:|---:|
| First-response median | 50.44 ms | 59.05 ms |
| First-response p95 (7 samples; maximum) | 94.14 ms | 296.38 ms |
| Warm median | 2.94 ms | 3.03 ms |
| Warm p95 | 3.67 ms | 3.42 ms |
| Warm successes / failures | 217 / 0 | 217 / 0 |
| Median parent RSS | 40,336 KiB | 23,968 KiB |
| Median parent user CPU per run | 76.57 ms | 70.55 ms |
| Median parent system CPU per run | 25.82 ms | 8.95 ms |
| Local binary size | 71,296,242 bytes | 11,857,312 bytes |

The first pair remains in the distribution. Rust's first process took 296 ms;
later fresh processes took 58.7–60.4 ms. This does not force cold filesystem
caches. Background local work and first executable access can affect the first
sample. The roughly 9 ms median startup difference remains recorded. Rust
prepares a typed catalog plus the JSON view used by the existing live parser
before serving; no startup speedup is claimed.

The first candidate had a real regression: Rust warm median 5.80 ms versus Go
2.88 ms, and parent user CPU 173 ms versus 75 ms. It built an intermediate JSON
tree and copied each string fragment five times even without escaping.
Borrowed serialization and a no-escape fast path removed this work. The same
paired journey produced the table above; Go number/order/hash/escaping tests
passed and the final public response bytes match.

CPU/RSS describe parents. Go's transient Rust helper is excluded from its
parent samples, so these are not complete service totals. Go's binary also
contains the retained private analyzer and SQLite fallback. Both binaries stay
packaged; these sizes do not imply a smaller deployed image.

Exact tested local binary SHA-256 values:

- Go: `f9d5953d57cabb9ec6253548d4e4b717fbe6369031d9dbde6dff30271ddf2121`.
- Rust: `54f7b079bf5ec44f500ba32d182ac6dfc00644183a3aa3ea84ee339d77e60702`.

These are work-in-progress candidate binaries, not a production release. Raw
samples/hashes are in ignored `rust/target/server-measurements.json`; the initial
regression is preserved in `server-measurements-before-direct-json.json`.

```sh
cargo build --locked --manifest-path rust/Cargo.toml --features server --release --bin satiksme-server -j1
go build -o rust/target/satiksme-go-baseline ./cmd/bot
python3 rust/tests/http_compat.py rust/target/debug/examples/http_probe \
  --measure rust/target/live-captured-benchmark-input.json
```

Canonical deployed resources and user-journey latency require separate proof.
