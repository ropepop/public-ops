# Shared Telegram web contracts

Train and Kontrole use the `telegramweb` package in this Go module. The standard
library owns RSA signing, JSON, Telegram Mini App/widget signature checks,
two-part HMAC session tokens, bounded login verification and HTTP key caching.
Workloads retain their routes, cookie attributes, language policy, nonce cookies
and issuer claims. There is no additional authentication service or framework.

## Cross-site sign-in

Kontrole and Vilciens retain their own RSA key, session secret, Telegram verifier
and database identity. Only the fixed peer's public keys are trusted; the
database-token audience is never accepted for this flow.

Enable `SATIKSME_WEB_SSO_ENABLED` and `TRAIN_WEB_SSO_ENABLED` only after both sites
serve their expected `/oidc/jwks.json` and `/auth/sso/` routes. Registered peers
are `https://kontrole.info` and `https://vilciens.kontrole.info`. Both owners need
outbound HTTPS to the peer; the bounded client identifies itself as
`Kontrole-SSO/1.0`.

Sign-in uses top-level navigation, one-use authorization codes, S256 PKCE,
signed host-only flow cookies and an assertion with a dedicated audience,
purpose, nonce, identity and expiry. Codes last at most 60 seconds, flow cookies
five minutes, and a destination session cannot outlive its source session.
Missing peer sessions fall back to Telegram login once; a different destination
account is never replaced silently. Flow/code state is bounded and in memory;
a restart fails closed. No third-party cookie probe is required.

Verified sign-in establishes a `__Host-` native cookie while SSO is enabled.
Ordinary product requests continue accepting valid legacy sessions during the
transition, but authorization to the other site requires the protected cookie.
Existing users may need one fresh Telegram sign-in to begin cross-site handoff.
A unique protected cookie takes precedence over legacy cookies.

Both-site sign-out is an explicit current-browser action. Each origin clears its
own cookies and browser-held credentials after a subject-matched, one-use logout
exchange and an own-origin protected POST. A different peer account remains
intact. Other devices' stateless sessions are not globally revoked.

## Session and login boundaries

Session and login calls take explicit `time.Time` and `time.Duration`, retaining
subsecond expiry/skew boundaries. Existing session payload order and escaping,
RawURL base64 decoding, HMAC verification and the strict `now > expires` session
rule stay unchanged. Callers retain language resolution and cookie path,
Secure, HttpOnly, SameSite and MaxAge. Authentication nonces fail on entropy
failure; event-ID fallbacks must not be used for authentication.

Use the existing client ID, skew and bounded HTTP client. An empty JWKS URL uses
the Telegram issuer. The cache lasts ten minutes, unknown-key refreshes are
throttled for five seconds, and unknown-key history is capped at 256 entries
with deterministic oldest-first eviction. One cache-owned HTTP read serves
concurrent waiters and failures. Cancellation of one waiter cannot strand other
waiters; the read ends on the client's timeout or owner shutdown. There are no
background polls, retries or provider writes.

## Verification

From the ops root, use the existing owner checks:

```sh
(cd workloads/shared-go && GOTOOLCHAIN=go1.26.10 go test -mod=readonly -p=1 ./telegramweb)
```

The retained executable authentication and SSO contracts are documented in
[retained comparisons](../shared-rust/telegramweb/README.md). Build
`./telegramweb/tests/go_probe` from this module in disposable storage and pass
that executable to `tests/auth_e2e.py` and `tests/sso_e2e.py` in the retained
comparison directory. Synthetic keys and loopback peers are cleaned afterward.
These checks prove library/process contracts. The retained
`tests/native_sso_journey.py` also exercises both current workload HTTP adapters
with disposable keys, sessions and loopback peers. Actual Telegram login,
signed-in browser continuity and deployed workload journeys remain separate
service-owned acceptance.
