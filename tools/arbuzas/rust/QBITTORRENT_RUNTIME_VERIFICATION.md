# qBittorrent native image guards

The active entrypoint marker and cgroup memory health decisions now have one
native owner in the existing `arbuzas-tools` package. Upstream `/init`,
qBittorrent, curl, its ports and resource limits remain unchanged. The two shell
callers are thin native launchers. Canonical release
`rust-native-qbit-20260930-r1` is installed and verified, including exact prior
image recovery and native restoration.

Frozen baseline `ab1aab55` memory-health script SHA256 is
`6f48af2fe6804715eee90eeaf3ee5ecdbdf5ce2a1c99e7b42584c779bbfd9895`;
entrypoint SHA256 is
`8766f92b50d357e0d2909cd7c3ec38e16dfa6155cb19b2615b3b0d7bf83e64ee`.
Native source SHA256 is
`cadd192ddfe303f6cc09153af702433df9780b1b98cb21a38006833e5b0dbc75`.

The actual capped Linux build used
`rust:1.94-alpine@sha256:77237dd363a0b127bb5ef532c2d64c0deb380b738e43a9c4bdac73398d6d0a08`,
existing locked dependencies, one CPU/1GiB and selected only this binary.
It passed in126seconds. Resulting Linux musl binary SHA256 is
`3bbd63291150584f743682f37e266ebe2b0211db6d338a1e443241e76eecbda9`.
No host macOS or glibc binary was copied into Alpine.

The real native CLI and frozen shell passed37 health comparisons on both
the builder's GNU grep3.12 and a disposable container from exact active image
`sha256:93b99af2707337dc21ec8c41deaf215448eea76308f4eab30d9f35e027e185d2`.
The latter ran as UID/GID1001 with no network or production mounts. Comparisons
cover complete exit/stdout/stderr, unchanged file bytes/modes, readable
admission order, actual unreadable files, directories, missing/empty/CRLF data,
OOM precedence, custom/default allowances, extra arguments, raw NUL/invalid
UTF8, multiline patterns, symlinks and diagnostic path spelling.

A suspected trailing-pattern newline discrepancy was rejected by an actual
GNU3.12 control: raw argv bytes77726f6e670a and a blank memory.max line return
old exit0 and native exit0. Shell command substitution removes trailing
newlines and would test different input. No speculative policy change was made.

Twelve additional old/native comparisons ran inside a disposable namespace
of that exact active Alpine image with `/downloads` on an owned tmpfs and
`/init` replaced by a fixture stub before any admission. Missing/directory/
FIFO/socket/symlink/broken markers are rejected with identical code78 and
diagnostic. Valid and readonly regular markers preserve actual `/init` exec,
arguments including spaces/empty/newline/literal shell syntax, stdin and exit23.
Missing/nonexecutable init returns70; executable init symlinks are followed;
marker denial precedes init denial. No upstream daemon was started.

Local warnings-denied Clippy and `git diff --check` pass. A first container
fixture run exposed only a test path-layout assumption after the successful
musl build; the fixture now accepts an explicit repository path and all real
comparisons passed. Source activation and canonical installed-image checks
remain distinct gates. Those disposable build/proof containers used `--rm` and
did not recreate a live Compose service.

Fixtures: `tests/qbittorrent_runtime_e2e.py` and
`tests/qbittorrent_entrypoint_e2e.py`. The entrypoint fixture explicitly refuses
execution outside a flagged disposable Docker namespace because its absolute
marker/init paths are part of the actual owner contract.

## Actual scoped rollout and recovery, September 30

Canonical `deploy --services qbittorrent --validation-profile standard` used
a temporary local clone at exact clean commit
`1f97a3ec0254bcb7a8ccf65356779564aa3e3307`, with the current host mirror pulled
and audited before execution. Release source SHA256 is
`7a7805691c640abddb3dcfd41f9e5e28cfc7eaf1d9f114e3da433d9bc6a24408`.
The selected qBittorrent image is
`sha256:68cc7aa6e3bdc6e6977705dee387fd52afa25cdb78b702b59e1b82a33e3cbc2b`.
The already accepted housekeeper image remained exactly
`sha256:27decb499dab78b005342a3a8cc2a3bf2f2cbcd95c1b7ca5683f548bc1c46366`.
No torrent was added or changed for this proof.

| Actual boundary | Result |
| --- | --- |
| Build before switch | Cold native host helper installation took 96.809 s; qBittorrent image build took 243.916 s. Image build finished at 06:43:20 Riga before the selected old containers were stopped. Full scoped deployment and validation passed in 434.276 s. |
| Current native guard | The actual Alpine executable is 550,888 bytes and has the previously proved musl SHA256 `3bbd63291150584f743682f37e266ebe2b0211db6d338a1e443241e76eecbda9`. Its installed entrypoint guard and memory-health modes passed. |
| Download and storage | One existing complete torrent retained its identity, file list, completion and nondecreasing counters. All 21 payload entries retained their metadata/inodes. Image UUID, fully allocated 25 GiB geometry, loop mount/source/options, marker, ignore file, owners/modes and systemd unit bytes remained exact. |
| Other owners | All 14 actual unselected service container IDs and images remained exact, including Tiny-VLESS, Jellyfin and Satiksme. Complete Tailscale route JSON remained exact. |
| Maintenance | Six distinct real 30-second housekeeper cycles remained healthy with one admitted torrent, zero new admissions and zero requested deletions. |
| Exact old recovery | The canonical native Compose recovery owner restored old qBittorrent image `sha256:93b99af2707337dc21ec8c41deaf215448eea76308f4eab30d9f35e027e185d2` and the same housekeeper image in 6.82 s. Standard validation passed in 14.615 s. The older image's original release directory is absent; recovery used the strictly verified retained current model and saved exact image SHA, never a rebuilt alias. |
| Exact native restoration | The independently captured native receipt restored the exact accepted images in 6.73 s. Standard validation passed in 4.071 s and current pointer returned to `rust-native-qbit-20260930-r1`. Both services are healthy with zero restarts. Warm validation before recovery passed in 4.366 s. |
| Browser | The existing signed-in Brave profile rendered, searched and reloaded the same complete 7.98 GB torrent on native, old and restored native images. Ordinary no-login bootstrap, persisted search clearing and existing counters/tags worked. No cookies, sessions or storage were reset; the task tab was closed. |
| Resource policy | qBittorrent retains 768 MiB / no extra swap / 1 CPU / 256 tasks and housekeeper retains 128 MiB / no extra swap / 0.2 CPU / 64 tasks. Actual cgroup OOM counters were zero. Old/final idle working-memory samples were 18.79/18.92 MiB and housekeeper 656/664 KiB; these are point samples, not a performance or tail-latency benchmark. |
| Cleanup and permissions | Both bounded event observers exited and no owned child remained. The 731 MiB temporary clone/build/private mirror was removed only after the 1,136-file immutable bundle matched its retained canonical copy. Release env and old/native receipts remain private 0600, recovery helper 0700, and normal logs user-owned/readable. Host native artifacts are root-owned 0755. Final canonical mirror pull and audit passed. |

Sanitized receipts are under `output/rust-migration/qbit-native-*`; saved
browser images are under its `browser/` directory. Fully resolved recovery
models remain in the restricted task-owned receipt directory and are not
included in logs. A diagnostic invocation first guessed a nonexistent `.sh`
suffix and failed without effects; the actual installed health launcher then
passed. The retained previous image and both exact receipts remain available.
