# Pixel source handoff and cloud development

Canonical private source is `ropepop/pixel-phone-canonical`. Keep the current checkout/branch and preserve unrelated work. The SDR worktree is another branch of this same repository, not another cloud project. GitHub hands off tracked source checkpoints; it is not the phone's installed release or latest runtime configuration.

## Start and finish

Before editing source:

```bash
python3 tools/agents/sync.py start --repository ropepop/pixel-phone-canonical
```

Uses existing Git authentication and the expected canonical origin; no live `gh` requirement or task-wide ownership receipt. Fetch the current remote branch; clean behind work fast-forwards. Dirty/behind, divergence, detached HEAD, unpublished remote branch and auth/network failures stop without stash/reset/rebase/merge. Dirty work is preserved if no update is needed. Read-only inspection requires no synchronization lease.

After relevant checks and review:

```bash
python3 tools/agents/sync.py finish --repository ropepop/pixel-phone-canonical --message 'Task result' -- exact/source.kt exact/doc.md
```

Re-fetch, reject incoming/divergent state and unrelated pre-staged work, stage exact root-relative intended files/deletions, commit with normal hooks, push normally and verify remote SHA. No broad staging or automatic phone/deployment operation. No-path finish retries/submits already committed reviewed work. All ahead commits are submitted, not only the named files. Failed hooks retain the index for explicit inspection.

Coordinate overlapping writers on the same checkout/shared branch; only helper command execution has a short per-checkout lock. Different worktrees have independent command locks; cloud clones have no shared lease. Ordinary push rejects remote races. This is not an external-editor lock or new branch/PR policy.

## Preserve the existing plaintext and runtime model

`host-mirror/`, `state/`, private env files, generated APKs/caches and sensitive evidence remain ignored exactly as before. No alignment with Ops tracking is required. Their plaintext local paths/values stay intact. Source start/finish never pulls/pushes device configuration and never stages ignored mirror/state.

The assistant cannot stage or transmit credentials or credential-bearing history. The helper's conservative path/content checks report a user handoff without printing values; they are not repository storage policy or a proof of arbitrary source safety. For intended nonsecret work whose submission is blocked, use `finish --user-submit` with the same message/files and report the local checkpoint pending user submission. The user handles any intended credential transmission personally. No secret migration, unignore or history rewrite follows from this boundary.

## Existing operational owners

Root AGENTS.md and `docs/runbooks/ROOT_OPERATIONS.md` define current phone scope: Ticket, SSH/ADB access over existing Tailscale, management and required cleanup. `orchestrator/modules/registry/modules.yaml` is current; old starter examples are not authorization to revive bots/DNS/notifiers.

`tools/pixel/redeploy.sh` delegates to `orchestrator/scripts/android/pixel_redeploy.sh`. Preserve its smart build/redeploy/validation and installed-release/provenance handling. Configuration uses mirror-pull/audit/push/deploy-config first. Normal APK redeploy does not push pending mirror edits. Config transitions retain old files needed by the running APK, deploy/verify the new APK, then remove legacy files through a second audited push. The shared mirror engine excludes runtime artifact trees and the retired ViVi-login file. Do not restore or copy excluded credentials just because an old file remains on disk.

Operational mirror commands require a sibling `../ops` checkout: `tools/pixel/host_mirror.py` calls `../ops/tools/example.invalid/host-mirror.sh`, which builds the existing Rust mirror owner. This dependency is for operational mirror workflows; independent Pixel build-only checks do not require Ops or production credentials. When both projects are needed, preserve sibling names and review both source checkpoints. Template sync/parity commands separately maintain canonical SSH/VPN templates and embedded Android assets; they are not Git or device synchronization.

## Build-only recipes

```bash
bash tools/cloud/setup.sh jvm
bash tools/cloud/check.sh jvm
# APK source build, when SDK/NDK are provisioned:
bash tools/cloud/setup.sh apk
bash tools/cloud/check.sh apk
```

Default `jvm` prepares Pixel-health Rust dependencies and the named Gradle test classes; check runs core-config, health, root-exec, runtime-installer and supervisor JVM tests through their existing native JNI dependency. It does not require Node/npm, SSH/ADB or a sibling Ops checkout. Supply Java 17 and Rust/Cargo plus normal native build prerequisites. Existing Gradle wrapper/plugin versions remain unchanged.

`apk` additionally needs SDK platform 35, verified NDK (current Mac: 27.1.12297006), Rust `aarch64-linux-android`, and original SDK/NDK/JAVA_HOME variables. It fetches the existing keyboard dependencies (the keyboard build uses locked offline Cargo), then the check invokes `build_orchestrator_apk.sh --profile standard`, which runs tests and assembles. Existing scripts select Darwin/Linux NDK tools; setup does not install system tooling, create signing/access credentials or bootstrap a phone. Dependency preparation is not proof that every APK task can run offline; validate a fresh provider build.

## Providers and acceptance

Cursor adapter runs `setup.sh jvm`; choose `apk` explicitly if that environment needs APK builds. Codex uses the same named recipe through its available setup/install control. Verify fresh Linux toolchain/build behavior, existing Git auth and actual checkout paths before claiming cloud readiness. No provider clone of credentials or environment/access grant is performed by these files.

Ticket browser work starts in sibling Ops `workloads/ticket-remote/CURRENT.md`. Pixel-local and public viewers are separate implementations. Source checks, assembled APK, installed identity, mirror/config parity, relay/durable Ticket state, saved signed-in Brave acceptance and physical phone behavior are distinct outcomes. A passing cached test or build does not prove the current product journey. USB/rooted-phone, private SSH/ADB networking and authenticated Mac browser work retain their existing local procedures.

Rollback handoff-only changes through reviewed source commits, preserving history, ignored plaintext, installed Ticket release and all existing operational owners.
