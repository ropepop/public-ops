# Current authentication process contracts

The active Train and Kontrole authentication owner is
[shared Go](../README.md). The superseded Rust library and compiler
inputs are retired; their original source and single eviction unit remain
recoverable from [immutable pre-retirement source](https://github.com/ropepop/ops/tree/bdf302a291cbf7df480ab6462addf6215f2a177c/workloads/shared-rust/telegramweb).

`tests/auth_e2e.py` checks current process contracts with explicit expected
session values, expiry, signatures, rate limits, proxy identity and JWKS outcomes.
`tests/sso_e2e.py` checks two current processes against loopback peers. Both use
the current `tests/go_probe` program; neither reconstructs a retired owner.
Ordinary source checks also test the active Go package.

`tests/native_sso_journey.py` retains its original assertions against the current
Go Train/Kontrole HTTP adapters and existing probe inputs. It builds in disposable
storage and substitutes only loopback SSO peer addresses; canonical issuers,
cookies, origins, routes and guards remain current. No live account or database
is used. From the ops root:

```sh
python3 workloads/shared-go/telegramweb/tests/native_sso_journey.py
```

This proves paired current HTTP sign-in and sign-out contracts. Current deployed
sign-in, fresh Telegram login and physical-device behavior remain separate proof.
