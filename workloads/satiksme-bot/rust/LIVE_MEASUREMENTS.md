# Live helper measurements — 2026-09-29

The accepted `satiksme-live` helper preserves the feed output. It does **not**
make the existing Go caller faster: launching a child and passing the catalog
through JSON adds roughly 8.5 ms to each parse on this Mac. The remaining native
server migration will call the existing parser in the same process. No temporary
alternate parser or smaller DTO was introduced for this measurement.

## Input and provenance

- Public feed captured at 2026-09-29T12:30:56.800279Z using the existing source
  request headers, including `Origin-Custom: saraksti.lv`: 16,340 bytes, 342
  vehicles; SHA-256 `04131ed78fa88eabb648a2c1eb4c275341b8816aacc76f32e771cbd7a36bc473`.
- Local catalog: 2,281 stops (the deployed catalog had 2,324); SHA-256
  `91d0e5a03d92c4d09973f951e29b96596e3c655f212040106e13e2906bca587a`.
- Exact bridge input, including complete stop objects: 453,352 bytes; SHA-256
  `619228e486f42e01ccdacddf43efb5389ff69381844e6722fce80d7d87e9c34b`.
- Retained Go parser from `e8c59de8`; CLI SHA-256
  `1d9cc2c6c0be10ffe8337eb8b9ea44b1dbf5544c8f778baf8aaf0be2c18abc0e`.
- Rust helper source unchanged from deployed `d13f78a3`; locally rebuilt with
  the current shared crate; SHA-256
  `42d977db737661783919169f9ae87db5b55d55e62659682983b8b7f4a357b074`.
  This is a new local binary, not the deployed binary's digest.
- macOS 27, arm64; 31 alternating calls per implementation. All JSON outputs
  matched. The first sample is a fresh process, **not** a cold filesystem-cache
  measurement. Raw samples and captured public input are ignored under
  `rust/target/live-{captured,caller}-benchmark-*`.

## Complete existing caller

The Go process loads the catalog once, then alternates the old inline Go parser
and the actual current Go → Rust helper → Go boundary. CPU includes parent and
child. This is the relevant comparison for the deployed helper change.

| Measurement | Old inline Go | Current Rust helper caller |
|---|---:|---:|
| First call | 0.951 ms | 12.707 ms |
| Warm median | 0.724 ms | 9.204 ms |
| Warm p95 | 0.929 ms | 9.874 ms |
| Warm maximum | 0.941 ms | 9.899 ms |
| Mean total call CPU | 1.002 ms | 9.627 ms |

The measured additional work is JSON serialization of the complete stop catalog,
child process startup, and decoding the returned vehicles. These are local
measurements, not production CPU or whole-service latency measurements.

## Standalone process comparison

For reference only: both parsers were also invoked as separate CLIs. This
comparison includes a Go process startup that the old production code did not
have, so it cannot demonstrate a service speedup.

| Measurement | Disposable Go CLI | Rust CLI |
|---|---:|---:|
| First process | 19.788 ms | 11.230 ms |
| Warm median | 9.804 ms | 9.490 ms |
| Warm p95 | 10.845 ms | 10.209 ms |
| Warm maximum | 11.797 ms | 10.514 ms |
| Mean child CPU | 9.202 ms | 7.218 ms |
| Separate peak RSS sample | 14,106,624 bytes | 11,976,704 bytes |
| Binary size | 5,696,962 bytes | 1,675,088 bytes |

The report is supporting local evidence. Root's deployment and signed-in browser
acceptance are recorded separately in `LIVE_VERIFICATION.md`.
