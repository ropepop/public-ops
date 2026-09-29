# Pixel native core

Rust owns the existing health probe construction, marker parsing, decisions,
module status and evidence fields. Android retains the single root-command
execution and the public Kotlin configuration/snapshot types. No new process,
polling loop or recovery action is introduced. The library also owns the existing
StackStore file reads/atomic replacement, legacy alias decisions and inline
token masking. The deployed library name remains pixel_health so this migration
does not add another loader or native package.

Kotlin retains synchronized StackStore methods, DTOs and JSON serialization.
AppGraph still supplies its existing app-private stack-store paths; external
root config import remains in OrchestratorFacade. Rust reads UTF-8 and writes a
0600 same-directory temporary file, then atomically replaces the destination.
Read errors and corrupt serialized data preserve the existing default behavior
without repairing files. Native loading/bridge failures remain visible.
Failed writes preserve the destination and remove only their own temporary
file; process death may leave a staging file that reads ignore. No directory
sweep, cross-process lock or new fsync guarantee is introduced.

Legacy aliases return key selections to Kotlin, which retains the original
values, unknown fields, key order and caller's formatting behavior. The current
nonblank key wins. Secret masking keeps includeSecrets behavior and only masks
the existing inline DoH token. No DTO, config identity, secret location or
stored-state schema changed.

The native interface accepts default-inclusive StackConfigV1 JSON. Probe
construction returns the same shell command used by the installed Android
helpers. Interpretation takes command success, complete stdout and an explicit
epoch second; missing required sections invalidate the whole sample. Invalid
configuration and native bridge errors throw, while incomplete probe output
retains the existing failed-probe snapshot.

The interface exports buildProbe and interpretProbe on
lv.jolkins.pixelorchestrator.health.NativeHealth. JSON values and raw probe
contents are never included in native error messages.

## Verification

Run cargo fmt --check and cargo clippy --locked -- -D warnings in this directory.
Run bash tests/run-parity.sh from any directory for the original Kotlin checker
versus Rust comparison and the existing health suite. It reads the original
checker from the committed baseline (default 2dc9085), materializes it only under
ignored health/build/rust-parity, and uses a fixed clock. No root command is
executed. Tests execute the public JNI boundary and compare every snapshot
field, command text, disabled-module contracts, incomplete reports, timing
boundaries, Unicode input and local/public remote health distinctions.

Run bash tests/run-store-parity.sh for the former configuration owners at
d953ff9 versus the native replacement, plus the core-config suite. The former
sources exist only in ignored build output. Cases cover alias precedence,
non-string/Unicode values, unknown large numbers, formatting, malformed data,
exact saved bytes and populated records. StackStorePersistenceTest checks
private permissions, unreadable/corrupt data, strict UTF-16 writing, denied
writes, symlink replacement, concurrent atomic readers, fresh JVM reloads and
a real OS file-size limit interrupting a partial write. Set
PIXEL_STORE_MEASURE=1 for fresh-process and 250 paired warm full config/state
save/read measurements using disposable files. No live state is used.

After deployment, run only
lv.jolkins.pixelorchestrator.app.health.StackStoreInstrumentedTest with
store_phase=write, then in a separate instrumentation invocation with
store_phase=read. Distinct reported process IDs prove that synthetic config and
populated state survived a process restart. Tests check installed JNI loading,
exact serialization, permissions, corruption defaults, ignored partial staging,
legacy config and secret masking in app-private disposable files. The read
phase removes its fixture. store_phase=cleanup removes only this named fixture
if an interrupted test requires cleanup. The default roundtrip phase is a
single-process check and does not establish restart proof.

Instrumentation stops the supervisor owner. Restore the existing
SupervisorService null-action resume path after testing, then require normal
service health and the AppGraph-owned saved health to agree. A HEALTH action
alone does not resume supervision. Verify the test package and fixture are
removed. Until that device acceptance passes, this persistence migration is
locally verified only.

Set PIXEL_HEALTH_MEASURE=1 to also measure separate fresh-JVM first calls and
500 paired warm calls. These measurements include the complete checker and
JNI/JSON conversion but substitute a synthetic root response. They exclude
the actual device/root-command latency and are not phone resource evidence.

After installing the product and test APK, run only
lv.jolkins.pixelorchestrator.app.health.RuntimeHealthInstrumentedTest with
the existing AndroidJUnitRunner. It reads the installed config, invokes the
real root probe once, checks root/report integrity and observed listener state,
and verifies config bytes remain unchanged. Android instrumentation stops the
target app and its Ticket listener, so this test does not require that stopped
owner to be healthy. Normal running-service health must pass separately after
instrumentation exits. Passing health_parity_capture=true returns a redacted sample in
the instrumentation status, without writing it on the phone. Save the JSON
value from health_parity_sample to a caller-owned restricted file, then run
PIXEL_HEALTH_PARITY_SAMPLE=/absolute/sample.json bash tests/run-parity.sh to
compare the installed snapshot, original checker and native host library.
Without that captured file, the actual-device comparison is explicitly skipped.

The old implementation is retained in Git for rollback and parity only; it
must not remain a second production health owner after integration. The
baseline can be selected with tests/run-parity.sh COMMIT.

This local comparison does not establish actual-device acceptance. APK library
loading, root probe execution, supervisor/displayed health, restart continuity,
and the final quiet state must be verified on the Pixel after deployment.
