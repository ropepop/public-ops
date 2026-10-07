# Ticket server source and comparison boundary

The current server and Docker image build Rust. `make build` writes
`bin/ticket-remote`; `make test` covers native process, authentication, HTTP,
browser, database-module and sidecar checks. Only the four current
`internal/web/{static,diagnostic,pwa,welcome}` asset directories are embedded.

The accepted Go implementation is frozen at
`645ca9031b4a89ad3848591127fbae060bac72d5`.
`rust/tests/legacy_go.py` materializes its complete module, command, packages,
metadata helper and browser assets in an owned temporary tree. Compatibility
fixtures and `make legacy-test` use that immutable boundary. Missing history
fails the test; do not replace it with current or rewritten source.

The synthetic Go authorization and standard-library push receiver remain test
support and are not shipped in the Rust image. Authentication comparison builds
Go for AMD64, matching the production host: overflowing JWT numbers differ under
Go ARM64. ARM Macs need the appropriate executable support for that comparison.
The pinned Go toolchain remains a test dependency.

Read-only operator reports run as subcommands of the existing native executable;
see [report contracts](OPERATOR_REPORTS_VERIFICATION.md). Deployment/bootstrap
scripts remain operator tools, upstream transport/platform binaries retain their
own boundaries, and browser build scripts remain the asset-building owner.
There is no claim that every first-party script or Pixel Kotlin policy is Rust.

Source retirement is distinct from runtime deployment and live acceptance.
Historical binary/image identities, measured comparisons, source-size totals,
and exact rollback receipts are recoverable through the
[history index](../../../docs/archive/README.md). Do not infer a current deployed
version, preserved rollback image or live account/device acceptance from those
dated records. Current product limits are in [CURRENT.md](../CURRENT.md).
