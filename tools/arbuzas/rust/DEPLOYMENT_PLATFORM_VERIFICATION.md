# Memory and Netdata deployment checks — 2026-09-30

The existing `arbuzas-deployment-validate` owner now includes the former memory
report JSON check and all five embedded Netdata Python owners. The source caller
replaces exactly six heredocs. Existing selectors and their branches remain
unchanged. Existing locked package dependencies are reused; no runtime flags,
parallel validator, database or framework was added.

Source identities:

- Main selector source SHA256:
  `c777324e5e2e9db20cf6d16491e45320f25eab629ed21fb8c64efdb069b96aa5`.
- New platform module SHA256:
  `8d75583258b0f7995bdca6c5bb5de6fd5a30276d7e86167ce709ba67b09815ee`.
- Final actual Linux musl executable SHA256:
  `a365c5efbe043ac082e305dd1e72cb6b23fcdc8ec9b33338218f97ac89508507`.

The frozen source is `ab1aab55:tools/example.invalid/deploy.sh`. The fixture independently
extracts and verifies the complete former public Python bodies. Memory body
SHA256 is `5239aa97e02afe965b8f89540c178e1d0a4e1c55f2cd6f034c390b8eef3d9f49`;
the five Netdata body hashes are pinned in `tests/deployment_platform_e2e.py`.

The native owner validates required memory fields, numeric ranges and ordering,
and exact MemAvailable/provider formulas. Netdata checks cover all thirteen
ordered real HTTP queries, labeled rows, finite/current timestamps, required
metrics/services/container instances, exact host labels, optional sensors,
forbidden Docker charts, and existing90second/5second chart polling. It checks
four actual HTML files for owner/group/mode/symlink safety, a unique responsive
viewport/managed block/current tags, exact dpkg changed-file set and served tags.
The dashboard check preserves exact manifest/nativeMobile/hashed asset rules,
retained assets, root ownership/modes, title/build/JavaScript/style markers,
actual served asset bytes, Expires parsing and the82,000–88,000second public-cache
window. Private Tailscale Serve validation retains its actual `tailscale status
--json` read and exact HTTPS/proxy/no-funnel policy, including Python's numeric
boolean equality.

Curl and Tailscale remain upstream read-only command adapters. On Linux each
child receives a kernel parent-death SIGTERM, with the pre-exec parent race
checked, so a terminated validator cannot leave a transport behind. No custom
supervisor, signal handler, retry process or consequential request was added.
Upstream transport failures deny before any later metric request; their former
Python traceback presentation is replaced by a bounded native diagnostic.
Controlled policy diagnostics are compared completely against the former owner.

Verification completed before the final frozen build:

- Local89 differential CLI/HTTP cases pass: memory27, API41, charts11 and route10.
  Three additional actual HTTP401, malformed JSON and truncated-transfer cases
  deny, stop after the first endpoint and do not echo the response payload.
- Initial actual Linux135 differential cases pass, including native HTML20 and
  dashboard27 root-namespace filesystem/HTTP cases. Complete exit/stdout/stderr,
  ordered HTTP paths and unchanged input bytes/modes/owners are compared.
- Local warning-denying Clippy and source/caller shell syntax pass. Existing
  selector regression passes285 comparisons, including eight actual generated
  candidate caller commands. Existing selector branches remain unchanged.
- Final Linux build uses pinned rust1.94Alpine musl, selected existing binary,
  locked dependencies and1CPU/1GiB/no swap. It completed in2m19s. Persisting the
  Cargo cache changed source paths and caused dependencies to rebuild. The
  resulting executable and stage are1001:1001:0755 and user accessible.
- A fixture accidentally launched during that build used the previous binary's
  old route ABI and was discarded. Final proof starts only after build completion
  and uses the exact executable above.

Final frozen Linux137-case differential run, three transport denials and four
actual SIGTERM/SIGKILL stalled-read closures all passed in a
disposable namespace from exact active Alpine image
`sha256:93b99af2707337dc21ec8c41deaf215448eea76308f4eab30d9f35e027e185d2`.
It uses no production mounts or external network. The real first-missing chart
case waits5seconds per owner, and the real exhausted case waits90seconds per
owner. These elapsed waits are not replaced with a virtual clock.

Final counts are memory27, API41, charts12, native HTML20, dashboard27 and
route10, plus three upstream-denial controls. Actual interrupted old and native
transfers both close the observed partial HTTP connection after SIGTERM and
SIGKILL; the native curl child is absent or inactive, with no live orphan.
The fixture removes its owned filesystem roots, and the container uses`--rm`.
The build-stage identity remains1001:1001:0755. Logs are copied to normal-user
readable ignored `output/rust-migration/deployment-platform-*` files.

The source activation preserves the surrounding systemctl/Docker/HTTP readiness
calls, config-file fact checks, loopback/listener/log checks, Tailscale reachability
and the existing installer/rollback path. This report covers the six former
Python owners and does not classify all remaining deployment shell policy as
an Android/platform exception. Canonical installed-helper validation and real
prior-helper rollback/restoration belong to the release owner after this source
checkpoint. No production helper, service or configuration was changed by these
fixtures.

## Canonical installation and real acceptance

Clean source `4cf8c7bb` was installed through the existing canonical
`install-config-tools --ssh-host example.invalid --ssh-user ropepop` path at
06:29:37 Europe/Riga. The capped GNU/Linux build took1m41s. Its installed ELF
SHA256 is `91f16eb21ac543c3b4221dc8fd6f6abad1cc3272de307d1efab2e14fc5cab48a`;
the main/module source hashes above are unchanged. The different musl fixture
hash is not presented as the installed GNU executable.

The complete existing Netdata validation passed with the old owner at06:17:34,
with native at06:30:22, with the retained working old helper after actual
restoration, and again after native restoration at06:33:55. The complete
memory timer/snapshot/formula validation passed on the same four owners.
The working old ELF is `6f555d8b62f9af8b807975a59bafd6832fb3472f78832d3f8a6702c60bb024fd`.
Exact old/native backups remain in
`/var/backups/arbuzas-deployment-platform-4cf8c7bb/{prior,native}`. Installed
helper and both backups are root0:0:0755 and readable by the ordinary operator.

All15 actual main-project production container IDs/images were unchanged.
Three owned rollback fixture containers in the earlier inventory were excluded
by their explicit fixture names; they are not counted as production services.
The separately deployed VPN is outside this main-project inventory. The active
Netdata dashboard patcher remains its exact accepted `e86ee1ad…` ELF. No service,
route, configuration or Netdata dashboard installer was changed by this rollout.

Existing extension-backed Brave rendered the ordinary private HTTPS Netdata
dashboard after skipping its optional welcome guide: live CPU, memory, disk,
network and382 charts with current06:40:56 timestamps, no console warnings or
errors. Proof is `output/rust-migration/browser/netdata-platform-live.jpg`.
The displayed build-time CPU load was simultaneous qBittorrent compilation;
the validation CLI adds no resident service.

Read-only real-host comparisons use one copied actual memory snapshot and the
complete frozen old policy body. All26 invocations per owner succeed with exact
stdout/stderr equality. Native first read3.721ms, warm25 median3.888ms/p95 6.872ms,
versus Python36.234ms/35.217ms/45.485ms. The child CPU medians including the same
fork/exec harness are3.118ms versus34.678ms. Reported child maximum RSS is
11,104KiB versus11,688KiB; the inherited Python fixture memory bounds the native
value, so this is not an isolated Rust resident-memory measurement. First read
does not mean a flushed OS cache. All owned benchmark files were removed.
Full prior Netdata validation took4.90s and memory validation0.89s; native full
checks also finish in the existing roughly5second service/HTTP path. Supporting
wall times are small samples, not production tail-latency claims.

Canonical baseline/install/native/prior/restored logs and the resource receipt
are normal-user-readable `output/rust-migration/deployment-platform-live-*`.
These six migrated owners now have real installation, whole affected read
journeys, working old-helper rollback and native restoration evidence.
