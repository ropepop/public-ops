# Authentication and configuration comparison

On 2026-09-29, the native authentication/configuration boundary passed 96
comparisons against the actual retained Go routines. Run:

```sh
python3 workloads/ticket-remote/rust/tests/auth_config_compat.py
```

The comparator builds Go for AMD64, matching the production host. ARM Macs need
Rosetta for that executable. This matters: an overflowing JWT number converts
differently under Go on ARM64 and AMD64. Rust preserves production rejection.
The Go auth/config source last changed in `b39b21f0`; the first Rust checkpoint
was `e7c31339`. The verified native source hashes are:

- `auth.rs`: `667bd26f207328fd171b1f68ed043828523107b9cb2d2018d2ee439b918bafcd`
- `config.rs`: `8c80b99333d9eda737ebe38241c8bacebc4dbc2766625fed86c34ffc11edad5a`

Expected and observed: member and guest issuance produced identical signed bytes,
including Unicode/HTML escaping. Existing finite/legacy sessions, case-insensitive
claim names, null scalar fields, expiry/skew boundaries, separate guest authority,
and header/cookie precedence matched. A disposable HTTP issuer proved RSA and
certificate keys, issuer/audience/email checks, precise numeric claims, cached
keys, rotation, discovery fallback, timeout fallback and closed JWKS failures.
JWT role claims remain data; current database membership owns authorization.

Configuration matched default values, accepted/rejected environments, fractional
and negative durations, production restrictions and persisted phone selection.
Rust normalizes nonpositive operational timeouts to the same defaults used by
the Go consumers; the cookie duration retains nanoseconds and its negative sentinel.
Both writers produced 0644 files/0755 directories under umask 0002, atomically
published the selection, and retained the previous file on a failed replacement.
All keys, issuers, state files and processes were disposable and cleaned afterward.
Compilation, formatting and Clippy with warnings denied also passed.

This proves the component boundary locally. It does not prove the unfinished
native service's HTTP sign-in journey, existing production browser sessions,
phone execution or deployment. The working Go service remains the production and
rollback implementation until those separate acceptance checks pass.
