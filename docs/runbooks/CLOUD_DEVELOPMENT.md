# Shared local and cloud development

Ops and Pixel use the same Git handoff and build/test entrypoints on Mac, Codex Cloud and Cursor Cloud. Their existing private repositories remain independent sources of truth. Root AGENTS.md supplies this repository's expected identity. No automatic deployment follows a commit or push.

## Start and finish every task

From the current checkout, before editing:

```bash
python3 tools/agents/sync.py start --repository ropepop/REPOSITORY --task UNIQUE_TASK_NAME
```

Replace REPOSITORY with `ops` or `pixel-phone-canonical`, as appropriate. Keep the same unique task name through the task. The helper verifies origin against a live private GitHub repository and checks that there is exactly one matching push URL; it fetches and compares the current branch. A clean checkout behind its remote fast-forwards. Dirty work is never stashed, reset, rebased or overwritten. Dirty/behind, divergent, missing remote base, detached HEAD, offline or auth failures stop synchronization and leave files intact. Do not proceed using an assumed latest state. Report the blocker; useful independent inspection can continue.

The shared Git directory records one task owner across local worktrees. Another owner cannot start or finish until the existing owner completes or explicitly releases its handoff. This prevents overlapping local worktrees from independently pushing. Across separate machines/cloud clones, coordinate one writer per branch; the helper re-fetches at finish and refuses if the remote changed. Normal push rejects racing non-fast-forward updates. Never force-push, bypass hooks or auto-merge.

Use the existing current branch; do not switch canonical Mac main or another agent's worktree unexpectedly. For an unpublished task branch, start compares against private remote `main` (or explicit `--base-branch`). Finish performs a normal branch-creation push only after auditing its entire reachable history for protected paths/content. A credential-bearing base blocks transmission; the user must handle that history. A missing remote base stops the helper. Prefer a separate task branch when concurrent work is needed. Two projects may use different branches; record both base/finish SHAs for coordinated changes.

After completing checks, review the diff and submit only the intended nonsecret files:

```bash
python3 tools/agents/sync.py finish --repository ropepop/REPOSITORY --task UNIQUE_TASK_NAME --message 'Describe completed work' -- exact/file.py exact/doc.md
```

An empty path list submits already committed safe work. Exact files/tracked deletions only: directories, wildcards, absolute paths and pre-staged changes are rejected. Unrelated work stays untouched. Hooks run normally. A hook failure can leave intended files staged; inspect and recover that index explicitly before retrying. Network/push failures retain the task owner and work/commit for retry. After a successful push, the helper verifies remote HEAD equals local HEAD and releases ownership.

The helper checks all outgoing commits, including pre-existing ahead commits, for protected paths and common credential patterns without logging matching content. It validates every historical version, not just the final tree. Two exact generated Ops metadata paths are recognized: the mirror manifest (only path/mode/size/SHA metadata) and current release.env (known scalar deployment fields, with the credential field required to be empty). Unknown fields, nonempty credentials, other mirror files and a secret later removed by a follow-up commit still block submission. It is a conservative backstop, not proof that arbitrary source/history is secret-free. Agents must review intended changes and never include credentials, private runtime state, customer data or unrelated work. Existing ahead history must be independently deemed safe before transmission. Do not use an alternate command to bypass a blocked credential check. Report completion as local-only/push-pending when transmission or connectivity is blocked. For an explicitly local preparation task with uncleared existing history, `finish --local-only` commits reviewed intended nonsecret files without transmission and retains ownership; report pending submission and release only after inspection. It is not successful cloud synchronization.

After inspecting an abandoned/blocked task, its owner can release the receipt with:

```bash
python3 tools/agents/sync.py release --repository ropepop/REPOSITORY --task UNIQUE_TASK_NAME
```

This only releases ownership; it does not discard, stage, commit or transmit work. Do not release another task's active ownership or call it synchronized. On successful tasks the helper releases automatically. No account-level permission policy is introduced: normal reviewed nonsecret task commits/pushes are part of the requested persistent workflow.

## Existing plaintext arrangement

Keep plaintext configuration in the current relative paths. Ops's `infra/example.invalid/host-mirror/` includes tracked private operational material. Pixel's `host-mirror/` remains ignored and local, matching its current protection. The agent must not unignore, stage, commit, copy, upload or push credential-bearing files or history. Pixel alignment means the same instructions/commands and mirror-first operating model, not silently changing which secrets are tracked.

**Remaining user-managed step:** choose exactly which Pixel plaintext mirror files should be present in its private cloud checkout/runtime, and personally provision/commit/upload them via an authorized credential handoff. Likewise, approve and perform transmission of existing credential-bearing Ops history before connecting cloud clones. Agents do not implement this step or change protection rules. Build-only tests generally need no runtime secrets.

Safe provisioning boundaries: Ops `infra/example.invalid/host-mirror/`, local overrides under `infra/example.invalid/docker/env/`; Pixel `host-mirror/`, `access/`, `orchestrator/configs/`; machine-local SSH identities/config and Android ADB identity; optional Android signing material; Spacetime authentication. Never dump these or log expanded Compose/env configurations. Only names, roles and required paths belong in handoffs. Device/host mirror changes retain the existing pull/audit/push procedures and require their own task authorization.

## Shared setup and checks

Provision toolchains through provider environment setup; the script does not install system software or alter the Mac:

```bash
bash tools/cloud/setup.sh
bash tools/cloud/check.sh quick
bash tools/cloud/check.sh full
```

Setup verifies tools, uses tracked lockfiles for active npm/Rust dependencies and skips archived/generated output. npm installation disables lifecycle scripts; explicitly run the repository build commands afterwards. Re-run setup when dependency lockfiles change. It does not fetch/push project source, log secrets, start production services, access devices or create credentials. Private-origin verification uses `gh` at task start, not a token stored in source.

Common prerequisites: Bash, Git, gh (provider-supported GitHub auth), Python 3, make, Node/npm, Rust/Cargo and native build tools/pkg-config/OpenSSL. Ops: Go 1.26.7 (modules declare 1.26.0), Rust 1.94 per existing images, and Spacetime CLI compatible with the existing 2.6 module/generation contracts, available on PATH or `~/.local/bin`. Pin Node to the version validated by the cloud Build; no untested upgrade is imposed.

Pixel: Java 17, Kotlin 2.1.10, Android plugin 8.5.2 and current Gradle 9.3.1 wrapper, SDK platform 35, verified pinned Android NDK and Rust Android arm64 target. Set `JAVA_HOME`, `ANDROID_SDK_ROOT` / `ANDROID_HOME`, `ANDROID_NDK_HOME`; install `aarch64-linux-android` through the provider tool provisioning. Current scripts already select Darwin/Linux NDK tools. Validate the plugin/wrapper combination before changing versions; no upgrade is part of this work. Prefetched Cargo dependencies allow the keyboard's existing offline build.

Quick Ops checks run Ticket web tests/build; full adds Ticket, Satiksme and Train named make test targets. Quick Pixel runs named JVM modules (and their existing native dependency); full uses the existing standard APK build/test script. These commands are build/local-test profiles, not hardware/production acceptance. Before adding other tests, classify their side effects; do not run blanket operational/live suites.

## Codex Cloud recipe (not yet cloud-tested)

Use current Codex Cloud, not the legacy Code Review environment. User connects only the two existing private repositories after completing the credential transmission boundary. Prefer one private multi-repository environment for coordinated work; separate environments also work. Have setup provision the tool versions above and invoke each repository's `tools/cloud/setup.sh` at its actual checkout path. Both recipes share repository files and existing application commands.

Set Install script to the corresponding `bash tools/cloud/setup.sh`; Start skill instructs the agent to run the start handoff with a unique task name, then the quick check when appropriate. Do not use a fixed task name or run sync during snapshot installation. A new task must run start; if source-control verification is unavailable, report the blocker. Review configuration and publish only after authorization. Verify in a fresh task; repeat setup/republish when dependencies change. No cloud environment is created by this local change.

Use package-manager destinations and add only required download hosts. No production networking, VPN, tunnel, privileged container or device access in the initial environment. Current Codex supports direct variables and HTTPS proxy network secrets; placeholders do not reproduce plaintext files or SSH/ADB keys. The user provisions any approved file-consuming config at the original relative paths; do not redesign the plaintext architecture.

## Cursor Cloud recipe (not yet cloud-tested)

The checked-in `.cursor/environment.json` calls the same setup script during Build. Provision missing toolchains through Cursor's environment setup, then build the environment. In a multi-repo environment, choose one primary configuration to call both repositories' scripts at verified paths. Do not assume both configs are combined automatically. Avoid redundant full install invocations.

No startup command is configured because build/test work needs no production service. For a requested development preview, add explicit local-only processes separately. Builds preserve disk state, not running processes or shell exports. Persist PATH/SDK locations through supported environment settings. Start each task with the handoff helper, and finish with reviewed explicit task files. A failed Build leaves the last successful Build active. Docker support has nested-container caveats and is optional, not required for initial unit/build profiles.

## Parity and rollback

Expected: identical tracked source SHA/lockfiles/instructions, the same Git synchronization policy and repository commands; Linux SDK/tool paths supplied explicitly. Runtime plaintext relative paths can match after user handoff. Byte-identical binaries, Mac absolute paths, installed phone state and Mac sessions do not automatically match.

Not cloud-verified: actual toolchain combination, resource limits, Docker daemon/storage/cgroups, browser/GPU/HDR behavior, provider authentication, remote push and multi-repo checkout layout. Mac USB/rooted Pixel effects remain local. LAN/Tailscale/SSH/ADB and external-host operations require approved connectivity and credentials; documented VPN support does not prove raw SSH/ADB compatibility. Preserve the current Brave session for required live user verification. MeshCentral is never used to bypass a denial.

Rollback these preparation files/instructions with a reviewed revert per private repository. Preserve mirrors, state and existing work. Stop task writers, release only owned receipts after inspection, return Cursor to a prior successful Build or republish the prior Codex setup. No credentials, live services or public repositories are changed by these preparation files.

Official lifecycle references checked 2026-10-02: [Codex Cloud environments](https://learn.chatgpt.com/docs/environments/cloud-environments), [Cursor environment setup](https://cursor.com/docs/cloud-agent/setup). Recipes above remain untested until approved provider execution.
