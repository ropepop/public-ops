# Native Train operator verification

The existing `train-bot` executable now dispatches `spacetime-sync`,
`spacetime-profile` and `test-login-link` before starting the runtime. No
additional crate, database module, service or dependency was introduced. Normal
runtime invocation still follows its existing configuration and shutdown path.
The bounded commands reuse the runtime's signing/database client, schedule
SQLite owner, snapshot reader and session signing helpers.

## Preserved caller contract

After the existing native build:

```bash
./rust/target/release/train-bot spacetime-sync -help
./rust/target/release/train-bot spacetime-profile -help
make test-login-link
```

Sync/profile retain all former flag names, environment defaults, Go-style
single/double dash and equals forms, whitespace handling, exact parser exits
(`2`), help on stderr (`0`), business errors (`1`), and ordinary SIGTERM exit.
Integer flags retain Go's base-zero decimal, hexadecimal, binary, octal and
underscore grammar with signed 64-bit bounds; integer environment defaults
remain decimal, as Go's `Atoi` did.
The database client still signs service tokens using the same issuer, audience,
subject, roles and key. Sync reads an existing usable SQLite schedule before a
JSON snapshot, uses the same default cache path, and preserves the old summary
counts and database transaction sequence. Its labelled dry run **still writes
the runtime configuration** before reading the existing schedule; it does not
replace the schedule. There is no newly introduced automatic retry.

Profile retains sorted limits including duplicates, the actual local dashboard
window, two trip/activity reads per selected trip, procedure counts, payload
byte counts and output fields. Empty fanout/procedure lists remain `null`.
`Local` resolves and reports the effective process timezone as the Go command
did.

The login-link command retains the signed `iat`, `exp`, random 16-byte nonce,
HMAC and `/app?test_ticket=...` URL. It does not enable the legacy HTTP login
route in the native server, which remains `404`. Production browser verification
continues to use the saved Telegram-authenticated session.

The sole current operator caller found by the repository trace was
`Makefile:test-login-link`; it now builds and invokes the native subcommand.
Runbook and agent-login instructions still use that target. After source review,
the old Go operators, dependencies, scraper launcher and comparison wrappers
were removed. Every removal matched its exact frozen `cb71307f` bytes before
deletion. `make legacy-test` recovers the complete old module and runs its real
tests with the native scraper at the original fixture artifact path. Default
`make test` includes native operators and browser tests.
No production runtime writer, stored identity, session or schedule was changed
by this work.

## Actual disposable acceptance

Run from the repository root:

```bash
python3 workloads/train-bot/rust/tests/operator_journey.py
cargo clippy --locked --manifest-path workloads/train-bot/rust/Cargo.toml --bin train-bot -j1 -- -D warnings
```

The operator oracle is a full Git archive of Train and shared-Go at
`cb71307f943eaac3250cb4099dd2ebd5a09c6f74`, retaining its original module files.
The legacy HTTP consumer is independently recovered from the accepted old
runtime `95a32f5d46060c5e6020879ea708d283197369b9`. Its sole overlay points the
Telegram client at a disposable loopback endpoint. The actual unchanged
Spacetime module, populated SQLite cache, OIDC signer, database procedures,
transactions and HTTP handlers execute; the loopback proxy supplies only
transport failures and call observation.

The final run passed **406 checks**, including:

- Go → native → Go publication, exact summary/call sequence and identical
  stored schedule/trip/station/stop identities over one populated database.
- Exact CLI exit codes, useful help, default integers, trimmed flags, trailing
  separator cache paths and usable-cache precedence over malformed snapshots.
- Populated activity fanout and procedure counts in Riga, Tokyo and UTC, plus
  an absent historical date using `Local` and the empty output shape.
- Malformed snapshots, duplicate stop sequence, wrong date, missing key,
  unauthorized service roles, real filesystem denial and an actual exclusive
  SQLite writer refusing publication.
- Real partial-import failure/abort, retry, lost commit acknowledgement and
  SIGTERM during a held append. Served state never exposed partial rows or
  duplicated identities. After the interrupted process had exited, the fixture
  explicitly aborted its own pending import before retrying; automatic cleanup
  of a killed operator is not claimed.
- Independently verified ticket signature/lifetime/nonce, actual one-time HTTP
  consumption and replay denial for Go/native/Go minted tickets, then reuse of
  the same cookies by the native server. Disabled login, missing/short/unreadable
  secret and invalid lifetime controls refused minting.
- Normal server stops and removal of every successful fixture process, socket,
  key and state directory. The test uses no production state or credentials.

The final receipt is `output/rust-migration/train-operators-final-journey.log`.
It records the frozen revision, each of the five native source hashes and
the tested native binary SHA-256
`a20676e2a2452eec69d338d8d78baf5f2dab53dcf1f67c953f98918f2d2cbb21`.
The final strict Clippy output is
`output/rust-migration/train-operators-final-clippy.log`.

The optimized native build also passed; its actual Make login caller is checked
with disposable configuration in `train-operators-make-caller.json`.
The first targeted build/mint took 46.14 seconds; the repeated unchanged call
took 0.320 seconds. This target builds only the existing runtime and reuses
Cargo's cache, avoiding the general three-bin build's fresh metadata stamp on
every operator invocation.
`train-operators-retirement-manifest.json` records the exact frozen identity of
all 54 removed files (52 Go files and the original module/checksum files),
20,277 lines in total. SQL migrations and browser assets are retained at their
native include paths. The archived Go test result is
`train-operators-archived-legacy-tests.log`.

After removal, the entire 406-check journey passed again. The current default
`make test` also passed its optimized build, all 213 browser tests, the native
cache/hash/process checks and the complete operator journey.
`train-operators-final-make-test.log` records that last default-path acceptance;
its native binary hash is
`4abb0af2169c0a1bf18e07b9724aa51769f3bb704405ed1fd7b0eb7748ad2133`
with the same five source hashes as the earlier standalone receipt. The
standalone post-removal receipt is
`train-operators-post-retirement-journey.log`. All 17 frozen Go packages passed.
`train-operators-retained-files.json` verifies the retained SQL/assets/templates
against the same Git revision, and the exact source list is
`train-operators-owned-files.txt`.

The expanded fixture found and repaired the effective `Local` timezone label.
An earlier harness-only failure was a loop variable accidentally replacing its
own key-path variable; that failed disposable state was retained for diagnosis,
then removed after the corrected entire run passed. The initial 330-check complete run is also
retained as `train-operators-first-journey.log`. Neither failure affected any
production process or data.

## Post-freeze integer flag review

The independent review found that Go `flag.Int` uses
[`ParseInt` with base zero](https://pkg.go.dev/strconv#ParseInt), while the first
native parser accepted decimal only. The narrow repair normalizes accepted
integer flags before the existing configuration owner reads them. It leaves
environment parsing unchanged.

`train-operators-base0-journey.log` records the complete **707-check** rerun:
valid/invalid prefixes, underscores, signs, signed bounds and exact parser/help
exits, plus actual populated Go/native/Go sync and profile with hexadecimal,
binary and octal flags. All earlier database, transaction, permission, retry
and HTTP ticket checks also passed, and every owned fixture process/state was
removed. Its native binary SHA-256 is
`b20758d59c1360a13bc1e6e72438db08a7c03d1db45c59c928ee7155cb9df659`;
`operators.rs` SHA-256 is
`7462b5e5a9ee0776059bf84c486a13d01b99f7630067226beb67726904d60cb7`.
The other four source hashes retain their previous values. Strict Clippy passed
in 2.50 seconds, recorded in `train-operators-base0-clippy.log`.
