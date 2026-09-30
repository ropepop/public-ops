# Native session operator, September 30, 2026

`satiksme-analyzer session` owns flags/environment admission, private API-ID/hash
file checks, terminal prompts, same-directory staging and promotion, and chat
descriptor display. It dispatches before the worker configuration, database or
worker lock startup. The existing `satiksme-mtproto` child adds only SDK
authentication/status/dialog RPC operations over its inherited private pipes.
Session bytes, credentials and prompt answers are absent from child arguments
and provider error messages. SDK encryption and key serialization stay in Go.
The existing collector `configure/start/history/finish` path is unchanged.
No dependency, framework, crate, executable, mount or database was added.

Original enrollment callers were traced in `Makefile`,
`infra/arbuzas/docker/images/satiksme-bot.Dockerfile` and the README's two helper
recipes. The original Go helper remains built and shipped. Native source is an
additional operator entrypoint, not a production enrollment acceptance claim.

## Actual local proof

```sh
make session-native-test
cargo clippy --locked --manifest-path rust/Cargo.toml --features server \
  --bin satiksme-analyzer -j1 -- -D warnings
```

The complete original Go module is reconstructed from immutable
`be01e299bf068e5805064776d05c5a6d93c10269`, including its unchanged module and SDK
versions. The retained `cmd/chat-analyzer-session/main.go` matches that commit:
`a0b87ea13167dc3d474c46fb4844e979edd150519ebf901f7f0d290ba529f863`.
The actual run passed **250 checks**. This count includes explicit expected exit,
file and process assertions; it is not 250 fresh Telegram enrollments.

- Actual original/native CLI checks cover help, unknown/missing/malformed
  flags, base-0 integer and underscore syntax, boolean values, positional/`--`
  stopping, required inputs, file-value precedence, regular-file-only secret
  admission, private modes, empty files, directories and denied reads. Help and
  flag errors retain exit 0/2; operational failures retain exit 1.
- Actual gotd code executes for absent, empty, corrupt and unsupported disposable
  sessions and cancellation. Owned Go overlays replace only SDK dialing with a
  reserved non-listening loopback address and reduce its timeout to 300 ms.
  Overlay construction is checked before compilation; neither executable can
  reach Telegram in this fixture. Existing selected bytes and modification times
  survive failed authentication and validation, and placeholders are cleaned up.
- Frozen original filesystem/memory-storage tests run unchanged. Added tests in
  that disposable archive invoke the original prompt and dialog functions with
  SDK dialog types, checking independent expected formatting, filtering and
  nonpositive limits. They are typed local SDK boundary controls.
- Separate native private-pipe controls verify successful local promotion to
  mode 0600, missing-file handling, rejected empty persistence, partial-write and
  lost-response rollback, memory-only validation payloads, dialog filtering,
  prompted versus preset input, trimming, EOF and the exact 65,535-byte scanner
  token boundary. Their positive session bytes and authorization responses are
  fixture data, **not a real Telegram authorization result**.
- A waiting native terminal prompt is interrupted without closing its input.
  The command closes and reaps its adapter, removes staging, and exits 143 within
  the bounded cleanup deadline, including an uncooperative child. The actual SDK
  cancellation control also preserves the original's conventional signal
  outcome (Go raw SIGTERM, native shell status 143). No surviving owned child was
  found. Normal failure and success likewise await/reap their child.

Native setup uses one shared five-minute deadline across authentication and
post-promotion listing. A successful save followed by failed listing retains
the saved file and reports the original separate listing-failure prefix.
Help omits credential-valued environment defaults; provider failures use bounded
labels. Native signals additionally perform orderly child/staging cleanup rather
than relying on raw process termination.

The final cached analyzer build passed in 4.14 seconds and scoped strict Clippy
passed in 2.44 seconds. Tested Mac debug executable SHA-256:
`aabb1f816bcfc318997ea298849cc4a936d3d588034bb6efbf906bf7569f4e40`.
Private user-owned receipts are under `rust/target/session-operator-proof/`:
`proof.json`, `frozen-go-tests.log`, frozen sources, SDK overlays and binaries.
Temporary sessions and pipe children are removed when the run ends; the receipt
directory is user-owned 0700 and its generated receipts are 0600.

## Remaining acceptance boundary

No live session was opened, copied or inspected; no production account operation,
worker restart, deployment or phone/browser effect occurred. Fresh native
enrollment still needs a separately authorized account and verification code,
including its real phone/code/2FA flow and successful SDK-authorized promotion.
The working original enrollment path and adapter must remain until that proof.
Read-only validation of the existing production session can occur only during
the root coordinator's controlled stopped-worker gap, with sole session
ownership. It has **not** been performed for this operator.
