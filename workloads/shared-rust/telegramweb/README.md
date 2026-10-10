# Shared Telegram web contracts

Train and Kontrole share the existing Telegram web contracts through this small
Rust library. There is no web framework here. `signing` owns the existing RSA
issuer and Go-compatible JSON encoder; `auth` owns Telegram mini-app/widget
signature checks, the existing two-part HMAC session tokens and secret loading;
`rate_limit` owns the existing client windows and trusted proxy rules. The optional
`login` feature adds the Telegram RS256 ID-token verifier and its HTTP key cache.
Workloads retain their own routes, cookie attributes, language policy, nonce
cookies and issuer claims. Do not change those identities during integration.

## Cross-site sign-in

The optional `sso` module connects Kontrole and Vilciens through their existing
native authentication owners. Each service retains its own RSA key, session
secret, Telegram verifier, and database identity. Only the fixed peer's public
keys are trusted; the database-token audience is never accepted for this flow.

Enable `SATIKSME_WEB_SSO_ENABLED` and `TRAIN_WEB_SSO_ENABLED` only after both
sites serve their expected `/oidc/jwks.json` and the new `/auth/sso/` routes.
The registered peers are `https://kontrole.info` and
`https://vilciens.kontrole.info`. Both owners need outbound HTTPS to the peer;
the bounded client identifies itself as `Kontrole-SSO/1.0`.

Sign-in uses top-level navigation, one-use authorization codes, S256 PKCE,
signed host-only flow cookies, and an assertion with a dedicated audience,
purpose, nonce, identity, and expiry. Codes last at most 60 seconds, flow cookies
five minutes, and a destination session cannot outlive its source session.
Missing peer sessions fall back to the existing Telegram login once; a different
destination account is never replaced silently. No third-party cookie probe is
required. Flow/code state is bounded and in memory; a restart fails closed.

Verified sign-in establishes a `__Host-` native cookie while SSO is enabled.
Ordinary product requests continue accepting valid legacy sessions during the
transition, but authorization to the other site requires the protected cookie.
Existing users may therefore need one fresh Telegram sign-in to begin cross-site
handoff. A unique protected cookie takes precedence over legacy cookies.

Both-site sign-out is an explicit current-browser action. Each origin clears
its own cookies and browser-held credentials after a subject-matched, one-use
logout exchange and its own-origin protected POST. A different peer account
remains intact. Other devices' stateless sessions are not globally revoked.

The two native adapters and shared core have separate real-process coverage:

```sh
python3 workloads/shared-rust/telegramweb/tests/sso_e2e.py workloads/shared-rust/telegramweb/target/debug/examples/auth_probe
python3 workloads/shared-rust/telegramweb/tests/native_sso_journey.py
```

`auth::Auth.auth_date` and the login claim dates use Unix seconds. Session and
login calls take explicit `chrono::DateTime<Utc>` and `chrono::Duration`, preserving
subsecond expiry/skew boundaries. Existing session payload order and escaping are
retained, as are RawURL base64 decoding, HMAC verification and the strict `now >
expires` session rule. Callers apply their existing language resolver before
`issue_session`; cookie path, Secure, HttpOnly, SameSite and MaxAge stay with them.
`signing::random_bytes` preserves entropy failure for authentication tokens;
`random_hex` retains its prior event-ID fallback and must not be used for nonces.

Construct the login verifier with the existing client ID, skew and a reqwest
client with the former 10-second timeout. Empty JWKS URL selects the existing
Telegram issuer. The cache lasts ten minutes, unknown-key refreshes are throttled
for five seconds, and unknown-key history is capped at 256 entries. One shared
HTTP read serves concurrent waiters and failures. That bounded read belongs to
the cache, so cancellation of one waiting request cannot strand other waiters;
it ends on the HTTP client's timeout and is aborted when the runtime shuts down.
There are no background polls, retries or provider writes.

## Verification

From the ops root:

```sh
cargo test --locked --manifest-path workloads/shared-rust/telegramweb/Cargo.toml --features login -j 1
cargo clippy --locked --manifest-path workloads/shared-rust/telegramweb/Cargo.toml --features login --all-targets -j 1 -- -D warnings
cargo build --locked --manifest-path workloads/shared-rust/telegramweb/Cargo.toml --features login --example auth_probe -j 1
python3 workloads/shared-rust/telegramweb/tests/auth_e2e.py workloads/shared-rust/telegramweb/target/debug/examples/auth_probe
```

On 2026-09-29 the real-process harness passed 274 Go/Rust comparisons. It
reconstructs original Go source from `d13f78a3` in disposable storage, generates
synthetic RSA keys and runs only a loopback HTTP provider. Checks cover exact
issued cookie bytes, old/new cross-reading, expiry, tampering, Unicode escaping,
Telegram HMACs and optional signatures, duplicate query values, proxy trust,
rate-limit windows, valid/invalid JWT claims and signatures, 20 simultaneous key
requests sharing one fetch, 300 unknown-key attempts sharing one refresh,
rotation, retry after the five-second interval, nullable/unrelated/leading-zero
RSA keys, malformed responses, HTTP failure, timeout and recovery. Disposable
keys, servers and processes are removed. A separate test verifies the 256-entry
unknown-key cap and deterministic eviction.

These are library and process compatibility checks. Workload integration,
existing signed-in browser sessions, actual Telegram login and deployed request
journeys remain separate acceptance steps owned by each service rollout. No live
provider, session, cookie, database or phone was used by this harness.
