# Current cloud-first ops acceptance

Status: unfinished. Private `ropepop/ops:main` is the shared source of truth,
with one source writer at a time. Use [Cloud development](CLOUD_DEVELOPMENT.md)
for setup, synchronization, deployment and browser commands. This file keeps
current acceptance short; it does not duplicate those procedures.

## Current evidence

The October 6 continuation starts from exact shared source
`4b6ec7dec1c46b3f113722e56b27c197770dd146`. Mac synchronization received that
version with no unpublished commits; unrelated `error.log` was retained.
The fresh Cursor task returned source at
`f58c7172191ab9156164c79a06bbe000f65e54b3`; Mac received all five incoming
checkpoints with no unpublished commits. Root's two documentation drafts and
unrelated `error.log` were preserved. Source ownership is handed back explicitly
for the final phone stage after this documentation checkpoint.

| Area | Verified scope | Still required |
|---|---|---|
| Repository | Pixel history, three reversal commits and all 19 historical comparisons retained; earlier isolation and source-only handover checks passed. Current disposable Git preservation suite passed | Exact source receipt at every new handover |
| Mac | October 6 shared `setup.sh all` passed twice without tracked changes | Full cloud acceptance without using Mac as an execution or deployment relay |
| Cursor readiness | Fresh private ops task booted the successful Build, received clean `4b6ec7`, delivered all nine runtime bindings, passed setup twice, the full active-component check, separate Docker, pinned server/Pixel access, fresh subscription restoration and source-only finish | Final phone installation and whole journey remain pending |
| Codex readiness | Cached source/checks/public HTTPS and earlier setup-executor browser restoration passed. Human replacement-key entry is complete and draft VPN shows Configured | Publication Retry again failed; fresh coding-task startup, runtime delivery, permitted TCP access and direct deployment remain unproved |
| Ticket server | Fresh task directly deployed release `20261005T233246Z` from clean `4b6ec7`, passed standard validation and independently matched all four browser release headers | Whole journey; independent Codex deployment |
| Pixel | Fresh task built signed APK `2be316c1` from clean `aa1d64ba`; signer matches existing production identity. Old installed `1328a425` recovery copy is preserved. Structural pre-install maps and independent quiet passed | Fresh admission immediately before one installation, installed identity/data/runtime proof; independent Codex deployment |
| Authentication | One raw Ticket token restored in cached clouds and the current fresh Cursor task; applied subscription and native signed-expiry/replacement contracts passed | Fresh Codex restoration; production-token aging/vault replacement was not exercised |
| Cloud lifecycle | Fresh task's direct deployment enrolled an ephemeral node and removed it on exit. Cached Cursor also enrolled twice and removed both. Approved 15 old offline nodes removed; seven permanent devices have expiry disabled | Interrupted-offline removal; successful Codex managed enrollment |
| Real use | Earlier Cursor activation, exact code acknowledgement, dismissal and cleanup passed; that journey's final quiet failed. Later passive quiet passed separately | One whole accepted new journey after matching preflight and deployment in each cloud |
| Local routing | ops is the shared Codex project; original Pixel recovery is retained | Obsolete Pixel project remains. Supported native control is denied by this harness; do not edit the app database. Remove shortcut/archive old private repo only after acceptance |

The current release and preparation are documented in the
[fresh Cursor receipt](../../ops/reports/2026-10-06-fresh-cursor-cloud-parity.md).
Ticket source SHA256 is
`46b74d267996a722e6031eec0b7a31505c94cb66e9a19542196f8d6bfb4d8bd1`.
The unchanged module was not republished. Later mirror/report checkpoints do
not change the deployed server source or APK build source. The earlier
[Statistics handover](../../ops/reports/2026-10-06-ticket-statistics-cloud-handover.md)
remains historical evidence for its own release.

The fresh Cursor task is
[Fresh cursor ops readiness](https://cursor.com/agents/bc-00000000-0000-4000-8000-000000000000),
private ops environment `00000000-0000-4000-8000-000000000000`, actual boot Build
`bld-20261005-00000000-0000-4000-8000-000000000000`.
Runtime presence is recorded only as name/presence/nonempty booleans; it does
not establish credential validity or production access.

Cursor's original setup exits were zero at `22:21:04–22:21:26` and
`22:21:39–22:21:52` UTC, measured at 22 and 13 seconds. Mac's original setup
exits were zero within clock observation windows `22:24:56–22:25:17` and
`22:25:23–22:25:46`; exact elapsed durations were not instrumented. Its separate
`python3 tools/agents/test_sync.py` passed on this continuation. These runs did
not deploy or act on the phone.

The fresh Cursor task's original `check.sh all` ran October 5 at
`22:22:09–23:24:16` UTC, 3,727 seconds, exit zero. Its native completion receipt
includes cleanup isolation preserving server files, private mirrors, evidence
and state. The separate keyboard container ran `23:24:36–23:25:06` UTC,
30 seconds, exit zero, with 36 command cases and owner/child cancellation.
Pinned server access ran `23:25:34–23:25:40` and Pixel access
`23:25:51–23:25:56`, both exit zero. Each owner removed its daemon and
temporary credential directory. Fresh Ticket subscription restoration ran
`23:26:39–23:26:46`, seven seconds, exit zero: authenticated, HTTP 200,
subscription ready, no console/page errors. Its private screenshot and owned
profile were removed. Source-only finish at `23:27:28–23:27:29` verified clean
`4b6ec7` on GitHub. The task reported READY/IDLE. These checks do not establish
activation/code completion. The later server deploy and independent passive
quiet have their own receipts; neither passes a new whole journey.

The phone admission collector preserved its original exit 127 (`ss` missing)
after the health write. The first corrected saved-health reparse at 00:09:06 UTC
exited 1 because structural XML maps were unavailable; that STOP is retained at
[the immutable review checkpoint](https://github.com/ropepop/ops/blob/9dc0cee25fbb710be0b5b338832e474fb7c5858e/ops/reports/2026-10-06-fresh-cursor-cloud-parity.md).
The later structural read at 00:13:02–00:13:25 UTC exited zero: action and
activation maps empty, visual cleanup false, retained reauth terminal history
preserved. Exact health types and canonical passive quiet passed. These facts
permit preparing the next stage; installation still requires fresh current
admission and settled owner evidence.

The expanded Tailscale replacement-key row confirms Reusable/Ephemeral,
`tag:ops-codex`, description `OpsCodexCloudEphemeral`, created October 6, 2026
and expiry **January 3, 2027**. Replace it before that date using the accepted
human creation/entry procedure. This verifies the saved key's metadata; it
does not prove that the failed Codex publisher consumed that credential.

## Actual blockers and remaining gates

1. The original fresh Cursor readiness run passed. `check.sh all`
   covers twelve active profiles and excludes the separate
   `pixel-keyboard-container`, Git preservation and exact browser-journey gates.
   Its original exits/timings and cleanup were reviewed; no generated changes
   remained. Proceed only through the separately authorized production stage.
2. Fresh Cursor directly deployed and validated Ticket; its host mirror was
   reconciled and saved. Complete the one prebuilt Pixel installation, preserve
   its old recovery APK and data, then independently validate the actual
   installed artifact and runtime. Report-only commits do not require rebuilding
   or redeploying unchanged product files. Keep saved source, server release and
   installed artifact separate.
3. After matching `/api/v1/livez` release headers in the actual cloud browser,
   complete one new bounded activation, ordinary control-code and dismissal.
   Require exact durable completion, fresh displayed result, normal cleanup and
   natural final quiet. Do not replay a failed or ambiguous prior action.
4. Recover Codex through supported provider controls. The existing Edit ops
   conversation `00000000-0000-4000-8000-000000000000` again reported
   “Couldn’t publish environment” and “Your settings are saved. Try publishing
   again” after one native Retry on October 5 around 22:17 UTC (October 6 Riga).
   No new publisher/runtime/version or inner failing stage was exposed. This
   generic publication failure is separate from the earlier proven
   `vpn_enrollment/command_failed` startup failure. More keys, dummy environments,
   cache resets or executor-side tunnels are not a verified fix.
5. Support case `16533296` is escalated; no specialist diagnosis was available
   at this recheck. The native page report was accepted, with no separate ID,
   and the confirmed CLI feedback reference is
   `00000000-0000-4000-8000-000000000000`. OpenAI's
   [incident notice](https://status.openai.com/incidents/01M46KED6KQ6PR195KZYYVNY8W)
   reports Monitoring at this recheck; it does not establish this failure's cause. Require
   the provider's actual failed command/exit/readiness and supported recovery,
   saved-key consumption, fresh coding-task selection and managed TCP proof.
   A sanitized follow-up containing the latest Retry and uncorrelated persistent
   node observation was sent through Gmail and read back with its SENT label;
   messages `1a10e370d406d1a8` and `1a10e744812be9b4`, existing thread
   `1a10dbd6cff701c4`. The second includes the newly observed uncorrelated
   22:45 UTC persistent node and the replacement key's January 3 expiry.
   Neither asserts which credential the failed publisher used. The October 6
   00:08 UTC thread recheck found no specialist diagnosis.
6. After Codex recovery, repeat its independent setup/access/deployment/journey
   gates and the exact Mac → fresh Codex coding task → Cursor → Mac handover.
   Earlier exact handover used a Codex setup executor. Save sanitized receipts
   on GitHub, synchronize Mac and explicitly return source ownership.

## Keep these safeguards

One raw Ticket token in each provider's existing private runtime vault owns
authentication; the product owns expiry and renewal. Preserve Mac's profile and
unrelated cookies. Use normal sign-in and
the user's passkey when available. Do not copy profiles, add a session store or
weaken HTTPS/browser protections. Live production-token aging was not exercised;
waiting for its natural expiry is not an additional acceptance gate.

Keep server/phone host pins, the installed Android signer, application data,
recovery copies, saved terminal results, journals, device ownership and mirror
conflict checks. Fresh health alone is not a pre-install drain; stop on active,
ambiguous or unknown required work. A safely admitted ordinary Ticket restart
must stop successfully before starting, then obtain a new populated report and
new quiet proof. No deep/forced restart, timer cancellation, journal clearing or
installer wrapper may substitute for admission or quiet.

Private runtime material stays outside Git, Build snapshots, logs and exported
artifacts. Remove owned browser screenshots/profiles and temporary credentials;
leave non-secret outputs accessible to the regular user.

## Retained history and inherited failures

The [complete immutable pre-continuation ledger](https://github.com/ropepop/ops/blob/4b6ec7dec1c46b3f113722e56b27c197770dd146/docs/runbooks/CLOUD_UNIFIED_TRIAL.md)
retains every previous failure, timing, identity and admission limit. The
[October 5 report](../archive/cloud/CLOUD_BROWSER_TRIAL_2026-10-05.md),
[October 4 archive](../archive/cloud/CLOUD_UNIFIED_TRIAL_2026-10-04.md) and
[October 6 lifecycle receipt](../archive/cloud/CLOUD_DEVICE_LIFECYCLE_2026-10-06.md)
remain unchanged. Later passive quiet does not retrospectively pass an earlier
failed journey. Cached changed-dependency tests in both clouds passed with that
limited scope; they do not prove fresh coding-task setup.

Eight inherited reduction requirements still fail. The native check at exact
`4b6ec7` reports 63,976 active lines / 2,572,686 bytes against the 37,622-line cap;
Ops has 37,640 lines and Pixel 26,336. Protected originals remain 0/10. The old
63,975-line receipt remains historical. Archive/generated paths and identical
copies are excluded. Keep comparison commits and limits unchanged; restoring
retired code or changing limits would manufacture a pass, not repair cloud
setup. These failures and any required access/verification gap keep acceptance
unfinished.
