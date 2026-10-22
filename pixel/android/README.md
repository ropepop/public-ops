# Pixel Android components

This Gradle workspace owns the Android app, its shared JVM core and bundled
runtime templates. Go builds the two rooted tools packaged in the app. For affected implementation, run shared checks from the ops
root; prepare dependencies only when needed:

```sh
bash tools/cloud/setup.sh pixel-android
bash tools/cloud/check.sh pixel-android
```

The Gradle wrapper pins 9.3.1. The shared recipe prepares Java 17, Android SDK 35,
build tools 34.0.0 and Go 1.26.10. The separate `pixel-access` profile uses NDK r27b
for upstream Dropbear. Documentation/read-only work needs no setup.

Use [Pixel operations](../docs/runbooks/ROOT_OPERATIONS.md) for deployment and
[the shared cloud runbook](../../docs/runbooks/CLOUD_DEVELOPMENT.md) for cloud
credentials and connectivity. Runtime references are
[configuration](../docs/reference/orchestrator/CONFIG.md) and
[filesystem/state](../docs/reference/orchestrator/FILESYSTEM_AND_STATE.md).
