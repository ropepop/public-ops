# Pixel runtime reference

This is an implementation and verification reference. The [Pixel context map](../../docs/CONTEXT.md)
routes operational work. Historical migration receipts are recoverable through
[the history index](../../../docs/archive/README.md); they do not establish the
currently installed version or replace device acceptance.

The current typed Kotlin health owner constructs and interprets its bounded
probe directly. Android retains the single root-command execution and unchanged
public configuration/snapshot types. Active implementation lives in the app,
runtime core and `pixel/tools/go`; this directory keeps the existing checks and
reference. Retired Rust source remains recoverable from Git.

Kotlin owns private StackStore reads and same-directory atomic replacement,
legacy alias decisions and inline token masking. StackStore retains its
synchronized methods, DTOs, JSON serialization and AppGraph-owned app-private
paths. Platform file operations create a private 0600 staging file and atomically
replace the destination. Read errors and corrupt serialized data load defaults
without repairing files. Failed writes preserve the destination and remove
only their own staging file; process death can leave an orphan that reads ignore.
No directory sweep, cross-process lock or new fsync guarantee is introduced.
Malformed UTF-16 is rejected when writing stored bytes.

Aliases retain the original values, unknown fields, key order and caller's
formatting. The current nonblank key wins. Secret masking keeps includeSecrets
behavior and masks only the existing inline DoH token. DTOs, secret locations,
configuration identities and persisted-state schemas are unchanged.

Supervisor state reductions, network observations and restart backoff execute
on the existing typed Kotlin objects. The engine retains controller effect
ordering, health rechecks, coroutines, clocks, locks and persistence. Collection
order, 100-event retention, statuses, count/timestamp rules and signed arithmetic
remain unchanged. Typed state never passes through a lossy text conversion.
Health results retain their prior sorted object order. Existing DDNS scheduling
and remote-health observations remain at their Kotlin call sites.

Artifact admission, cache checks, local source selection and private-cache
release execute on the current typed manifests. Files and MessageDigest own
streaming SHA-256. Copy/root fallback and mismatch cleanup retain their existing
owners. Source paths reject malformed UTF-16 before a copy can select a different
file. Missing-file and access-denied errors keep their named exception types;
other read failures use a bounded operational description.

Java owns Ticket access-unit assembly in the existing synchronized AutoCloseable
owner. Its private copied buffers retain the two-MiB bound, cached SPS/PPS
framing authority, partial/config/key flags, overflow recovery and reset/close
behavior. The codec session retains its existing try-with-resources lifetime.
Closed owners reject all operations and clear pending/cache references.

Java retains the record DTOs and stream transfers and now owns the same
THF2/TSF3 header bytes, bounds, flags and timestamp validation directly. Kotlin
admits the bounded private proof with strict UTF-8, JSON syntax, finite numbers
and the existing exact typed schema before picture bytes are read. These media
owners no longer call JNI. The root encoder still owns MediaCodec, Surface,
capture, HDR and network behavior. No global registry, finalizer, new worker or
second media owner is introduced.

Java owns the synchronized capture cadence clock directly, including demand
expiry/coalescing, proof bypass and the fixed one-second deadline. Its typed
methods retain the same bounds, wrapping clock arithmetic and error ordering.
The root helper's monotonic clock, waits and command wakeups are unchanged.
Capture request admission, startup recovery and proof-stream cleanup execute
directly in their existing typed Kotlin owners. The existing Java encoder owner directly
advances its restart generation with the same wrapping increment and clock
maximum; the media JNI module has no remaining entrypoints and is retired.

The fixed sparse-page/black-capture visibility guard runs directly in Java with
its prior RGB integer luminance and calibrated range, eight-bright-sample,
dark-ratio and mean thresholds. Alpha is ignored; null/empty samples remain
invisible. The root helper still supplies the same owned fixed-probe pixels.

Java directly owns the existing startup primer and typed codec input admission.
Its three-input/100-ms priming limit, suppression/newest-boundary selection and
reference cleanup are unchanged. The current proof-bearing input ledger keeps
its eight-input capacity, timestamp ordering, output retirement and sole steady
input proof association. These owners do not call JNI or add an effect/thread.

The three existing Java visual owners directly recognize date glyphs, Ticket
state/routes, popup/results, slider/input/close geometry and signature samples.
They preserve the current calibrated source sizes/crops, color/component/shape
thresholds, embedded masks, ambiguity/header phase gates and captured-picture
lifetime. Current notice dismissal and activated-only card identity stay exact.
Wider entered digits retain the current distinct-column/row safeguard rather
than borrowing blank placeholder authority. Malformed dimensions/probes fail
closed. DTOs/wire fields and the single local calendar clock are unchanged.

The original date salt file/atomic adapter and process-private control salt,
epoch, quantization/SHA-256 domains stay in Java. No pixels/text leave recognition
or enter history. No capture, dispatcher, clock, thread, input authority or new
store is introduced. Root `app_process` loads product APK classes directly;
NativeTicketMedia, packaged JNI loading and library build hooks are retired.

Kotlin directly owns the Ticket activation checkpoint transitions, dispatch ordinal
admission, failure phase, matching identity and conclusive terminal-retirement
decisions. The Kotlin store retains the single SharedPreferences slot, unchanged
file/key identities, synchronous commit and exact readback at the original
effect positions. Typed decisions return either the candidate checkpoint or a preserved
conclusive checkpoint; no internal JSON/JNI conversion remains. A failed commit or mismatching readback never proves dispatch.
Dispatching and generic attention checkpoints remain durable replay fences
after terminal delivery. The physical-touch observations, executor, visual
consensus and phone-control session/publication owner remain Android adapters
with the current pure-state native boundaries documented below.

The existing typed subscription/worker own command wire decoding, one atomic
inbox and expiry/start/priority/result decisions directly. All current scopes,
quoted-field/literal/null/duplicate rules, nanosecond deadlines, size/depth/row/
capacity bounds, stable replacement/deletion order and protocol admission remain
at the same boundary. Reconnect/cancellation, retained terminal outcomes, private
journals and physical effects retain their existing owners; no internal command
JSON/JNI conversion or second socket/snapshot remains.

The existing runtime-core RuntimeHealthChecker consumes StackConfigV1 directly,
builds the same single atomic shell probe and returns HealthSnapshot directly.
Its complete marker parser and health decisions retain required sections,
first nonblank values, enabled-module defaults, command-success admission,
listener/authentication/public-vs-local rules, sorted detail/evidence maps and
one captured epoch for every age decision. Incomplete output keeps the existing
failed-probe snapshot; coroutine cancellation and runner failures propagate.
Malformed UTF-16 in shell-quoted configuration values fails before dispatch,
without lossy path replacement or including those values in errors.
NativeHealth buildProbe/interpretProbe and the Rust config/probe/parser/decision
owner are retired; no JSON/JNI health roundtrip remains. The configured
compatibility fields and disabled historical workloads keep their existing
semantics and do not authorize new device services.

## Verification

Normal unit gates use actual current owners. `tests/run-visual-parity.sh` routes
Notice/Idle/control-pixel/control-proof cases without Git extraction, native
compilation or generated comparator classes. Small independent control cases
retain entered-value/placeholder target admission, high-resolution sparse close
proof with compact denial, static identity's metadata domain and malformed-probe
rejection. Current primary suites retain storage/health/artifact/supervisor,
media/codec/checkpoint/capture/brightness/calendar/redeploy and command replay
checks. Completed historical comparison runners and their generated legacy
classes are retired. Current media wire, proof, bounds, artifact admission,
codec lifecycle, config compatibility and telemetry limits run in the normal
app/runtime-core unit suites. Installed runtime/media/visual fixtures
remain separate from JVM and source proof; they cannot submit a phone action.

The three Go CLI owners are separate: pixel-runtime-cleanup dispatches
cleanup, ticket lifecycle, management health and access release; pixel-workspace-cleanup
owns local generated-output retention; ticket-health-monitor is strictly read-only.
The packaged Go tools retain their existing CLI, release/rollback and guarded
live acceptance owners. Their current executable comparisons and primary JVM
checks remain; ordinary APK builds do not compile Rust or load JNI.

Telemetry metadata policy executes directly in the existing typed Kotlin owner:
validation, eviction/expiry, in-flight exclusion, due priority and retry arithmetic.
Payload DTOs, the current lock, clock/entropy and transport await remain RAM-only.
The eleven-scalar external reducer body and exact UTF-8 byte accounting are
unchanged; no internal queue JSON/JNI conversion or NativeTelemetry remains.
`OrchestratorTelemetryClientTest` owns queue effects and input limits; installed
`OrchestratorTelemetryInstrumentedTest` uses synthetic RAM events and sends
nothing to a network.

Capture checks use current typed primary suites through
`tests/run-capture-parity.sh`; phone-control comparisons still use
`tests/run-phone-control-parity.sh`. Capture request field/literal/safe-integer
bounds, wrapping monotonic TTL admission, helper acceptance before generation
consumption, parked/first-useful grace and exact no-viewer cleanup leases remain
unchanged. Android owns the existing socket, locked helper delivery, encoder
recheck/restart and lazy cleanup job. NativeTicketCapture and its Rust owner
are retired; dated comparisons remain migration evidence.

Visual action decision comparison: `tests/run-visual-policy-parity.sh`.

Weekly cleanup calendar and alarm mode decisions execute directly in Kotlin
with Java time, preserving timezone gaps/overlaps, nanosecond equality and the
strictly following occurrence. Android retains cancellation, PendingIntent,
exact-alarm permission admission and the existing cleanup effect. No maintenance
JNI owner remains. Run `tests/run-maintenance-parity.sh` for the current
BackoffPolicyTest and WeeklyCleanup primary suites; dated migration comparisons
remain evidence rather than an ordinary Rust/history bootstrap.

Brightness numeric conversion and the existing private restore/target/panel
verification helpers execute directly in Kotlin. Current Float comparisons,
NaN/infinity handling, integer wrapping, two-value/half-percent tolerances and
20-percent visible fallback remain unchanged. Android retains raw-touch and
lease arbitration, cancellation/join, restore checkpoints, sysfs/settings
scripts and verified effect ordering. Saved panel paths reject malformed UTF-16
before a write can select a repaired path. No NativeTouchBrightness remains.
Run `tests/run-brightness-parity.sh` for current primary device/runtime/brightness
suites. `BrightnessPolicyInstrumentedTest` reads actual panel state without a
brightness/touch/power mutation; it does not establish physical light behavior.

Redeploy admission, neighbor/stability health waits, route specs and rollback
reasons execute directly in the existing OrchestratorFacade typed private owner.
The current SSH/VPN previous-release rollback strategy, disabled-gate behavior,
active component set, effect/cancellation order and health snapshot schemas
remain unchanged. No NativeRedeployPolicy or internal JSON/JNI roundtrip remains.
Run `tests/run-redeploy-parity.sh` for current Facade primary journeys; historical
comparisons remain retained migration evidence rather than ordinary bootstrap.

Cleanup protection, script-record parsing, summaries/outcomes and existing-report
health execute directly in NightlyCleanupSupport and RuntimeCleanupComponentController.
The existing typed public report/config schemas, wrapping byte sums, UTF-16 ordering,
protected-generation order, preview capability/pruning isolation and path-free
durable summaries are preserved. Malformed artifact source text fails closed
before a protected list or cleanup invocation. NativeCleanupPolicy and its Rust
JNI export/module are retired. The current cleanup Facade journeys and read-only
installed report check remain; dated migration comparisons stay private. This
port does not change standalone cleanup target admission or physical deletion.

Command wire decoding and inbox/expiry/start/priority/terminal-ACK policy execute
directly in TicketSpacetimeCommandSubscription and TicketSpacetimeWorker. Their
current typed schemas, scoped strings/literal primitives, size/depth bounds,
command snapshot ordering/capacity, single captured snapshot time, reconnect
authority and retained terminal outcomes are preserved. Incoming malformed
Unicode fails closed. NativeTicketCommand, its two exports and command-state
Rust owner are retired. The shared command/action parser helpers retire with the complete typed
Action/Control family below. Normal command checks use current socket/expiry/replay journeys;
dated native migration comparisons remain private.

The remaining phone context/evidence/clock/publication and visual-action metadata
policy execute directly in their existing TicketPhoneControlState and
TicketVisualAction typed Kotlin owners. Current fences, journals, replay/outcome
identity, geometry agreement, lifecycle/cancellation and protected-input action
ordering are preserved. NativeTicketControl/NativeTicketAction, both exports and
all remaining command/control/action Rust policy modules are retired. Known
action/proof identity strings reject malformed UTF-16 before admission. Normal
checks keep current publisher/evidence/terminal/idle recovery journeys; native
migration comparisons remain private. All sixteen visual interfaces execute
in the original Java semantic owners; no Android native library remains. The
Go root/local commands are built and packaged by their existing owners. Source
retirement preserves all current checks and does not claim physical touch,
emitted brightness, capture calibration or installed-iPhone acceptance. Those
remain separate product verification boundaries.
