# Pixel health core

Rust owns the existing health probe construction, marker parsing, decisions,
module status and evidence fields. Android retains the single root-command
execution and the public Kotlin configuration/snapshot types. No new process,
polling loop, recovery action, or persistent state is introduced.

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
