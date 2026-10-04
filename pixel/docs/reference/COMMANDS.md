# Command Reference

Generated from source files by `tools/generate_command_reference.sh`.

## Pixel Tools (tools)

### `tools/artifact_retention.sh`

**Usage snippets**

_No `Usage:` lines detected in source._

**Long options found in source**

- `--bin`
- `--features`
- `--locked`
- `--manifest-path`
- `--quiet`
- `--release`
- `--target-dir`

### `tools/build_dropbear_android_prebuilt.sh`

**Usage snippets**

```text
Usage: $(basename "$0") [options]
```

**Long options found in source**

- `--api-level`
- `--branch`
- `--depth`
- `--detach`
- `--disable-lastlog`
- `--disable-obsolete-api`
- `--disable-shared`
- `--disable-syslog`
- `--disable-utmp`
- `--disable-utmpx`
- `--disable-werror`
- `--disable-zlib`
- `--enable-static`
- `--help`
- `--host`
- `--keep-work-dir`
- `--ndk-root`
- `--no-checkout`
- `--out-dir`
- `--prefix`
- `--quiet`
- `--source-sha256`
- `--version`
- `--work-dir`

### `tools/build_orchestrator_apk.sh`

**Usage snippets**

```text
Usage: $(basename "$0") [options]
```

**Long options found in source**

- `--help`
- `--no-daemon`
- `--print-provenance`
- `--profile`

### `tools/build_pixel_health.sh`

**Usage snippets**

_No `Usage:` lines detected in source._

**Long options found in source**

- `--bin`
- `--lib`
- `--locked`
- `--manifest-path`
- `--release`
- `--target`
- `--target-dir`

### `tools/build_tailscale_android_bundle.sh`

**Usage snippets**

```text
Usage: $(basename "$0") [options]
```

**Long options found in source**

- `--branch`
- `--depth`
- `--help`
- `--keep-work-dir`
- `--out-dir`
- `--version`
- `--work-dir`

### `tools/build_ticket_root_keyboard.sh`

**Usage snippets**

_No `Usage:` lines detected in source._

**Long options found in source**

- `--locked`
- `--manifest-path`
- `--offline`
- `--release`
- `--target`
- `--target-dir`

### `tools/check_links.sh`

**Usage snippets**

_No `Usage:` lines detected in source._

**Long options found in source**

- _(none detected)_

### `tools/check_ssh_ready.sh`

**Usage snippets**

```text
Usage: check_ssh_ready.sh [options]
```

**Long options found in source**

- `--help`
- `--quiet`
- `--ssh-host`
- `--ssh-port`

### `tools/cleanup_workspace.sh`

**Usage snippets**

_No `Usage:` lines detected in source._

**Long options found in source**

- _(none detected)_

### `tools/deploy_orchestrator_apk.sh`

**Usage snippets**

```text
Usage: $(basename "$0") [options]
```

**Long options found in source**

- `--acme-token-file`
- `--action`
- `--admin-password-file`
- `--component`
- `--component-release-dir`
- `--config-file`
- `--ddns-token-file`
- `--device`
- `--dry-run`
- `--enable-ticket-service`
- `--es`
- `--ez`
- `--help`
- `--install-apk`
- `--ipinfo-lite-token-file`
- `--phase-bundle`
- `--profile`
- `--remote-healthcheck`
- `--remote-healthcheck-debug`
- `--run-id`
- `--runtime-bundle-dir`
- `--satiksme-bot-env-file`
- `--scope`
- `--site-notifier-env-file`
- `--skip-build`
- `--source`
- `--sqlite`
- `--ssh-host`
- `--ssh-password-hash-file`
- `--ssh-port`
- `--ssh-public-key`
- `--status`
- `--subscription-bot-env-file`
- `--target`
- `--total-duration-ms`
- `--train-bot-env-file`
- `--transport`
- `--vpn-auth-key-file`
- `--wait`

### `tools/generate_command_reference.sh`

**Usage snippets**

_No `Usage:` lines detected in source._

**Long options found in source**

- `--no-filename`
- `--no-line-number`
- `--only-matching`

### `tools/generate_config_reference.sh`

**Usage snippets**

_No `Usage:` lines detected in source._

**Long options found in source**

- _(none detected)_

### `tools/package_component_release.sh`

**Usage snippets**

```text
Usage: $(basename "$0") --component NAME --artifact FILE [--artifact-id ID] [--file-name NAME] [--release-id VALUE] [--out-dir DIR] [--full]
```

**Long options found in source**

- `--action`
- `--artifact`
- `--artifact-id`
- `--component`
- `--component-release-dir`
- `--fast`
- `--file-name`
- `--full`
- `--help`
- `--out-dir`
- `--reflink`
- `--release-id`
- `--strict`
- `--timings-file`

### `tools/package_runtime_bundle.sh`

Fast packaging should only resolve artifacts that the caller selected.  The

**Usage snippets**

```text
Usage: $(basename "$0") [options]
```

**Long options found in source**

- `--action`
- `--dropbear-artifact-dir`
- `--fast`
- `--full`
- `--help`
- `--include-workloads`
- `--manifest-version`
- `--out-dir`
- `--platform-only`
- `--print-inputs`
- `--reflink`
- `--runtime-bundle-dir`
- `--satiksme-bot-bundle`
- `--site-notifier-bundle`
- `--strict`
- `--subscription-bot-bundle`
- `--tailscale-bundle`
- `--timings-file`
- `--train-bot-bundle`

### `tools/pixel-production-interference-report.sh`

**Usage snippets**

```text
Usage: $(basename "$0") [options]
```

**Long options found in source**

- `--adb-serial`
- `--arg`
- `--argjson`
- `--baseline-json`
- `--dot-port`
- `--help`
- `--host`
- `--https-port`
- `--output-dir`
- `--timeout`

### `tools/redeploy.sh`

**Usage snippets**

```text
Usage: $(basename "$0") [options]
```

**Long options found in source**

- `--acme-token-file`
- `--action`
- `--admin-password-file`
- `--changed-paths-file`
- `--component`
- `--component-release-dir`
- `--config-file`
- `--ddns-token-file`
- `--destructive-e2e`
- `--device`
- `--full`
- `--help`
- `--install-apk`
- `--ipinfo-lite-token-file`
- `--manifest-version`
- `--max-time`
- `--mirror-root`
- `--mode`
- `--out-dir`
- `--package-only`
- `--platform-only`
- `--profile`
- `--release-id`
- `--remote-healthcheck`
- `--remote-healthcheck-debug`
- `--remote-root`
- `--rootfs-tarball`
- `--runtime-bundle-dir`
- `--satiksme-bot-bundle`
- `--satiksme-bot-env-file`
- `--scope`
- `--site-notifier-bundle`
- `--site-notifier-env-file`
- `--skip-build`
- `--ssh-host`
- `--ssh-password-hash-file`
- `--ssh-port`
- `--ssh-public-key`
- `--subscription-bot-bundle`
- `--subscription-bot-env-file`
- `--train-bot-bundle`
- `--train-bot-env-file`
- `--transport`
- `--validate-only`
- `--vpn-auth-key-file`

### `tools/restart-stability-report.sh`

**Usage snippets**

```text
Usage: $(basename "$0") [options]
```

**Long options found in source**

- `--adb-serial`
- `--days`
- `--dns-log-file`
- `--help`
- `--json-out`
- `--logcat-file`
- `--markdown-out`
- `--now`
- `--output-dir`
- `--redeploy-log-glob`
- `--satiksme-log-file`
- `--site-notifier-log-file`
- `--ssh-log-file`
- `--timezone`
- `--train-loop-log-file`
- `--window-minutes`

### `tools/runtime_asset_freshness.sh`

**Usage snippets**

```text
Usage: runtime_asset_freshness.sh [options]
```

**Long options found in source**

- `--device`
- `--help`
- `--print-specs`
- `--scope`
- `--ssh-host`
- `--ssh-port`
- `--timings-file`
- `--transport`

### `tools/service-availability-report.sh`

**Usage snippets**

```text
Usage: service-availability-report.sh [options]
```

**Long options found in source**

- `--adb-connect`
- `--adb-serial`
- `--arg`
- `--benchmark-requests`
- `--config-file`
- `--dns-domain`
- `--doh-endpoint-mode`
- `--doh-token`
- `--doh-url`
- `--dot-port`
- `--expect-lan-client-ip`
- `--expect-router-lan-ip`
- `--expect-router-public-ip`
- `--fqdn`
- `--help`
- `--host`
- `--https-port`
- `--include-internal-querylog`
- `--internal-probe-domains`
- `--internal-querylog-clients`
- `--json-out`
- `--lan-gateway-ip`
- `--max-lan-gateway-share-pct`
- `--max-router-lan-doh-count`
- `--max-time`
- `--querylog-json-file`
- `--querylog-limit`
- `--require-lan-visible`
- `--require-remote`
- `--rooted-pixel-checks`
- `--skip-network-checks`
- `--skip-root-checks`
- `--ssh-port`
- `--timeout`

### `tools/sign_runtime_manifest.sh`

**Usage snippets**

```text
Usage: $(basename "$0") --manifest FILE --private-key-pem FILE [--out FILE]
```

**Long options found in source**

- `--help`
- `--manifest`
- `--out`
- `--private-key-pem`
- `--timings-file`

### `tools/ssh-performance-report.sh`

**Usage snippets**

```text
Usage: $(basename "$0") [options]
```

**Long options found in source**

- `--adb-serial`
- `--arg`
- `--argjson`
- `--baseline-json`
- `--help`
- `--host`
- `--local-host`
- `--output-dir`
- `--password-env`
- `--ping-count`
- `--port`
- `--samples`
- `--timeout`
- `--user`

### `tools/ssh_monitor_smoke.sh`

**Usage snippets**

```text
Usage: ssh_monitor_smoke.sh [options]
```

**Long options found in source**

- `--device`
- `--help`
- `--report`
- `--ssh-host`
- `--ssh-port`
- `--transport`

### `tools/sync_component_registry.py`

**Usage snippets**

_No `Usage:` lines detected in source._

**Long options found in source**

- `--check`

### `tools/test_adb_boot.py`

**Usage snippets**

_No `Usage:` lines detected in source._

**Long options found in source**

- _(none detected)_

### `tools/test_forward_native.py`

**Usage snippets**

_No `Usage:` lines detected in source._

**Long options found in source**

- _(none detected)_

### `tools/test_mirror_pull.py`

Only the remote command boundary is substituted. The CLI, transport owner,

**Usage snippets**

_No `Usage:` lines detected in source._

**Long options found in source**

- `--device`
- `--ssh-host`
- `--transport`

### `tools/test_transport.sh`

!/usr/bin/env bash

**Usage snippets**

_No `Usage:` lines detected in source._

**Long options found in source**

- `--json`
- `--report`

### `tools/tests/test_control_code_cleanup_handoff.py`

**Usage snippets**

_No `Usage:` lines detected in source._

**Long options found in source**

- `--caller`
- `--source`

### `tools/tests/test_ticket_health_monitor.py`

Frozen migration oracle; production has only the native launcher.

**Usage snippets**

_No `Usage:` lines detected in source._

**Long options found in source**

- `--anonymous`
- `--no-stream`
- `--token`

### `tools/tests/test_ticket_health_monitor_rust.py`

**Usage snippets**

_No `Usage:` lines detected in source._

**Long options found in source**

- `--bin`
- `--check-config`
- `--config`
- `--dry-run`
- `--evaluate-snapshot`
- `--evidence-root`
- `--features`
- `--no-stream`
- `--output`

### `tools/tests/test_workspace_cleanup_rust.py`

**Usage snippets**

_No `Usage:` lines detected in source._

**Long options found in source**

- `--bad`
- `--check`
- `--dry-run`
- `--help`

### `tools/ticket_first_setup.sh`

**Usage snippets**

```text
echo "Usage: ticket_first_setup.sh [--transport MODE] [--device SERIAL] [--ssh-host HOST] [--ssh-port PORT]"
```

**Long options found in source**

- `--device`
- `--help`
- `--ssh-host`
- `--ssh-port`
- `--transport`

### `tools/ticket_health_monitor.py`

**Usage snippets**

_No `Usage:` lines detected in source._

**Long options found in source**

- `--bin`
- `--features`
- `--locked`
- `--manifest-path`
- `--release`

### `tools/transport.sh`

**Usage snippets**

_No `Usage:` lines detected in source._

**Long options found in source**

- `--1`
- `--device`
- `--json`
- `--remove`
- `--report`
- `--ssh-host`
- `--ssh-port`
- `--transport`

### `tools/validate_contracts.py`

**Usage snippets**

_No `Usage:` lines detected in source._

**Long options found in source**

- _(none detected)_

### `tools/validate_evidence.sh`

**Usage snippets**

_No `Usage:` lines detected in source._

**Long options found in source**

- _(none detected)_

### `tools/verify_apk_signer.sh`

**Usage snippets**

_No `Usage:` lines detected in source._

**Long options found in source**

- `--print-certs`

### `tools/vpn-ssh-memory-report.sh`

**Usage snippets**

```text
Usage: $(basename "$0") [options]
```

**Long options found in source**

- `--adb-serial`
- `--arg`
- `--argjson`
- `--enforce-thresholds`
- `--help`
- `--output-dir`
- `--tailscaled-max-kb`
- `--total-max-kb`

### `tools/vpn_break_glass_ssh.sh`

**Usage snippets**

```text
Usage: $(basename "$0") [options]
```

**Long options found in source**

- `--adb-serial`
- `--comment`
- `--dport`
- `--duration-sec`
- `--help`
- `--ssh-port`

