# Analyzer decision rules: executable comparison

The inactive native analyzer now has the pure decision/location rules from
`internal/chatanalyzer/service.go` in `src/analyzer/decisions.rs`. Storage,
polling, model calls, message collection and consequential effects remain owned
by their existing service boundaries. This checkpoint does not activate a worker
or remove its Go implementation.

On 2026-09-29, `python3 rust/tests/decisions_compat.py` passed **729 actual
Go/native comparisons**. The fixture materializes original Go revision
`1e5b09bd` from Git into a temporary directory and adds a test probe using Go's
source overlay. The oracle is compiled for **amd64**, matching production's
integer conversion architecture, and runs under Rosetta on this Mac. The same
matrix also passed the native arm64 Go build before that architecture check.
Inputs are synthetic; the processes have no live credentials, all HTTP proxies
reject non-loopback traffic, and this module performs no network requests or
external effects. Every helper process and temporary checkout was removed.

The primary fixture covers:

- Confidence fences, clear/no-control phrases, multilingual transport signals,
  public area descriptions, bounds, Unicode and truncation.
- Validated stop/vehicle/area/incident identities and deduplication keys. An
  independent assertion excludes the private source description from an area
  target's public-derived key.
- Duplicate or unknown source messages, missing source lists, fallback targets,
  positive/negative scored-candidate overlap, reply-based report grounding and
  omitted-message proximity. Decisions cannot borrow an unrelated report target.
- Location rechecks, same-name stop ambiguity, route/mode disambiguation,
  nearby/replied context, 12/12/10/12 candidate caps, ordered deduplication, and
  merging only the approved recheck source IDs.
- Saved retry markers, legacy paired-attempt accounting, malformed scalar
  fields, duplicate/case-folded fields, signed 64-bit boundaries, Go float64
  rounding in generic JSON maps, unpaired surrogate handling, exact JSON text
  for stored outcomes, and stable private incident IDs.

Only the order of newly appended ignored decisions is normalized: the Go owner
iterates a map, so that order is unspecified. Report/vote/source order, identity,
text and state are compared exactly. The floating-point stored-map comparison
caught a real initial difference at integer `9007199254740993`; the native writer
now matches the established Go representation. The first failing run is not
counted as a pass.

One malformed-input difference is intentional and separately executed. Writing
an attempt marker into the JSON literal `null` panics in the old Go function
(`assignment to entry in nil map`). Rust returns the unchanged `null` and does
not fabricate a marker or perform an action. Normal callers produce JSON objects;
this is not presented as equivalent success for corrupt persisted state. The
service owner must keep missing-marker handling conservative if such a record
is observed.

`cargo check --features server --example decision_probe` and strict Clippy for
the library plus this probe passed. No production source was deleted, no worker
was started, and no model or Telegram input was sent. This proof is separate from
the required integrated worker, populated database, deployment and real outcome
checks, which remain pending with the runtime owner.
