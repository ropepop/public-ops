# Source admission and automatic cleanup decisions

The existing deployment validator now owns the source-admission and automatic
cleanup decisions. The deployment script retains Git reads, SSH, clock reads,
destructive cleanup and atomic cooldown-marker publication. No service, package,
dependency, daemon or alternative deployment path was added.

## Compared behavior

Frozen caller: `2762d220045464de79d2c1e9fe20f8439b9aa2b5`.
The runnable check is `tests/deployment_pure_policy_e2e.py`; its effect adapters
replace only SSH and destructive GC with owned witnesses. Git, Bash, files,
marker writes, process groups and interruption are actual operations. This is
not evidence of a forced production cleanup.

Both macOS Bash3 and Linux Bash5 passed219 complete caller comparisons:
clean/dirty/untracked/unknown source, all validation profiles and exact dirty
permission values; missing/invalid/symlink/FIFO/unterminated markers; NUL and
octal differences; signed64-bit wrap; failed/noisy transport; failed cleanup
and marker writes; TERM before clock/cleanup/publication, absent markers and
live children, followed by safe retry. macOS install's random owned temporary
basename alone is normalized. The existing malformed-octal skip behavior is
preserved with a native warning instead of a Bash-specific arithmetic error.

macOS native SHA256: `7fb2616529e45999d09c07a837dd3a30a153e14f785291ee711b2bcff3e9b5c5`.
Linux native SHA256: `3ee78d91ed4ec870f75b7b8f55aa2b28f46c04371e004c445cd901c710822ac7`.
Supporting build: macOS2.51s; Linux83s from a partially populated retained cache.
These are build measurements, not user-journey latency percentiles.

## Deployment acceptance

Accepted through canonical clean source ed14900d (implementation b615f794),
`rust-train-metadata-20260930-r3`. The actual standard deployment admitted its
clean release source, installed the native helper, built before stopping, passed
selected-service validation, and invoked the native production cooldown branch
at15:47:08Z. It correctly reported recent success and performed no destructive
GC. Installed helper SHA256
`37d996baf5b7f31512461bce7ec1dae6c2336c47418593c16833ecafdcc84016`.
Native configuration-tool staging/install121.425s; complete scoped deployment
326.338s. These include existing build/publication work, not added decision delay.
All13 unselected main-project containers, private routes and relevant session
secret metadata were unchanged. Owned positive/failure/interruption stamp
journeys passed on both operating systems; no production cleanup was forced.
The existing destructive cleanup owner and rollback releases remain retained.
