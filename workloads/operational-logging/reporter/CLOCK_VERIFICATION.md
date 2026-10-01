# Deployment clock and detached reporting

The existing reporter now provides `clock-millis`, a read of libc
`CLOCK_MONOTONIC` in milliseconds, and `detach-report run-start|run-complete
...`, which starts the same executable in a new session with `--wait`. No
dependency, executable, logging table, schema, identity, or authorization was
added. Existing reporter commands and their exact public usage/error text stay
compatible with the frozen shell owner.

The deployment integration patch prepares the reporter through the existing
source-fresh launcher once before timing starts. Each subsequent read executes
the prepared binary directly. Reporting also uses that binary directly; its
detached worker retains the existing bounded retry owner, deterministic event
IDs, and unchanged arguments after a lost receipt. The former Python clock and
Python process-detach adapters leave this path. No Cargo invocation occurs per
phase or reporting event.

If preparation fails, timing and reporting remain best effort and cannot alter
the operation result. The coarse fallback uses Bash's existing elapsed counter;
when a later native read fails, its values retain the admitted native origin.
Its one-second precision is explicitly weaker than the normal native clock.
It is not asserted to be monotonic: the counter uses the system clock, as
documented in the [GNU Bash manual](https://www.gnu.org/software/bash/manual/html_node/Bash-Variables.html).
No machine clock was changed during verification. Compiler startup is now a
measured once-per-run cost; a cold dependency download remains toolchain setup,
not an asserted performance win.

## Local actual-process proof

`tests/clock_e2e.py` passed40 native reads bracketed by an independent monotonic
clock, four argument-denial cases, clock isolation from malformed reporter
settings/missing CLI, a genuinely empty-target build, exactly one compiler
invocation for eight subsequent reads, unavailable-compiler fallback, rebuilding
an actual source edit, a removed executable after admission, an80ms real phase,
and a real operation exit7 retained by the timing owner.

The final macOS executable SHA-256 is
`3364536fcd73c5f452b1197448eed809b08455ce9070ded69b02ce6bf6a2e65c`.
The reporter source SHA-256 is
`aa687d646268afa94e38cdbd652bb35a0bd49acdd115b6632e05e37c6d5b813e`.
The existing lockfile remains
`ad971436be80873f560f13e17b591476d7842c48b9509c0fdec9905ecb406c4d`.

On the same local host, an empty target with dependencies already present
prepared in931.343ms. Thirty warm direct reads had median2.321ms/p95 2.603ms;
the former Python clock had median20.263ms/p95 21.611ms. Six actual shell runs
with24reads each measured a warm-five median166.695ms including one source
freshness check, versus417.889ms for the former owner. These are small local
samples and do not establish production or network latency.

`tests/detached_e2e.py` passed three actual new-session journeys after SIGHUP
terminated the real calling shell: one successful call, two identical calls
after a lost receipt, and exactly three calls on bounded failure. The same
event and complete arguments reached every retry. All owned workers stopped;
three invalid detached commands were denied. No phone or network was contacted.

All143 frozen reporter comparisons still pass, including public errors,
strict/best-effort modes, lost acknowledgement, bounded retry, ordinary detached
calls, SIGHUP, and interrupted foreground calls. The established reporter
public-command test, warnings-denied Clippy, formatting, and whitespace checks
pass.

The old deployment-wrapper fixture initially failed on both unchanged source
and the candidate because its SSH stub emitted a path where the migrated mirror
owner now consumes a tar stream. The narrow replacement uses an owned empty
mirror and real empty tar, injects an actual SSH failure instead of a retired
Python failure, and preserves the phase's current failure status1. The repaired
fixture passes both old and new deployment timing: successful short phases,
failed reporting isolated from a healthy operation, actual operation failure,
rollback identity/phase bundle, and actual SIGTERM cancellation with exit143.
The separate timing-owner fixture proves exact exit7 preservation too.

## Activation and remaining verification

The parent reviewed and applied the shared deploy, test-contract, fixture, and
Makefile patches. The full canonical deployment-reporting fixture and complete
deployment contract passed after activation.

Actual canonical standard qBittorrent validation passed using source
`ad4607c2` and the exact reporter source above. A bounded read-only query through
the existing signed-in Spacetime CLI then verified exactly three private rows
for `ops-validate-20260930T041256Z-95767`: started/running at
04:12:57.417417Z, phase validate_release/ok with 4036ms duration and 4066ms
total, and finished/ok with 4075ms total. Phase and finish share the atomic
completion timestamp 04:13:01.256366Z. Their deterministic IDs are the existing
deployment run/phase IDs, their component is example.invalid:qbittorrent, and
their profile is standard. No new write, authentication/session inspection,
second reporter or broad history read was used to obtain the receipt. The
phase total and final total are distinct observations. This is actual
production reducer delivery, separate from synthetic fixture success.

The same final source built on actual Linux in the existing pinned
`rust:1.94-bookworm@sha256:6ae102bdbf528294bc79ad6e1fae682f6f7c2a6e6621506ba959f9685b308a55`
image under one CPU,1GiB/no swap, and UID1001. Initial build including an
actual libc download took4.79s. Final Linux ELF SHA-256 is
`01dcf338f22c19144a0364f26ee91308b123563ad3928d99ec7ea595ca578a1e`;
source and lockfile identities match the accepted local candidate. The image
does not include cargo-clippy; that optional step stopped the first batch
before fixtures, then the actual fixtures were run against the exact successful
build. Local warnings-denied Clippy remains passed; no absent Linux tool is
reported as a pass.

Actual Linux verification passed the same40 monotonic brackets, four argument
denials, five startup/failure journeys, one build for eight reads, real exit7,
source-edit rebuild, and three detached SIGHUP/lost-receipt/failure journeys.
An empty target with dependencies cached prepared in3511.889ms. Thirty warm
reads had native median1.186ms/p95 1.536ms versus Python median19.730ms/p95
27.523ms. Actual warm preparation plus24reads had median112.617ms versus
429.578ms for the former owner. Successful detached handoff took41.180ms;
lost-receipt and bounded-failure handoffs took41.206ms and58.113ms. The owned
proof container is absent, its executable remains user-owned0755, and the
serialized build slot was explicitly released for the next scoped deployment.

User-owned evidence is under `output/rust-migration/`: `deployment-clock-e2e.log`,
`deployment-clock-detached-e2e.log`, `deployment-clock-reporter-compatibility.log`,
`deployment-clock-reporter-public.log`, `deployment-clock-wrapper-candidate.log`
and the independently repaired baseline log. Linux evidence is
`deployment-clock-linux-e2e.log` (exact build identity and absent-tool
diagnostic) and `deployment-clock-linux-fixtures.log` (final passing journeys
and rechecked identity). Actual private delivery receipts are
`deployment-clock-live-private-receipt.sql.txt` and
`deployment-clock-live-exact-run.sql.txt`; they contain only the bounded run's
safe deployment fields. All sources, binaries, fixtures,
and logs are readable by the regular workspace user. Temporary owned fixture
trees were removed.
