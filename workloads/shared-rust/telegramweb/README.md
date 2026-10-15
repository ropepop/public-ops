# Retained authentication comparisons

The active Train and Kontrole authentication owner is
[shared Go](../../shared-go/README.md). The superseded Rust library and compiler
inputs are retired; their original source and single eviction unit remain
recoverable from [immutable pre-retirement source](https://github.com/ropepop/ops/tree/bdf302a291cbf7df480ab6462addf6215f2a177c/workloads/shared-rust/telegramweb).

The existing `tests/auth_e2e.py` and `tests/sso_e2e.py` executable contracts remain
at these paths. They accept the current Go probe without changing their
assertions; the authentication comparison independently reconstructs its
original Go reference from Git. Ordinary source checks test the active Go owner.

`tests/native_sso_journey.py` retains its original assertions against the current
Go Train/Kontrole HTTP adapters and existing probe inputs. It builds in disposable
storage and substitutes only loopback SSO peer addresses; canonical issuers,
cookies, origins, routes and guards remain current. No live account or database
is used. From the ops root:

```sh
python3 workloads/shared-rust/telegramweb/tests/native_sso_journey.py
```

This proves paired current HTTP sign-in and sign-out contracts. Current deployed
sign-in, fresh Telegram login and physical-device behavior remain separate proof.
