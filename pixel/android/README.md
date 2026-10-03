# Pixel Android and native components

This Gradle workspace owns the Android app, Rust crates, native tests and bundled
runtime templates. Run shared setup and checks from the ops repository root:

```sh
bash tools/cloud/setup.sh pixel-android
bash tools/cloud/check.sh pixel-android
```

The Gradle wrapper pins 9.3.1. The shared recipe prepares Java 17, Android SDK 35,
build tools 34.0.0 and NDK r27b and refreshes dependencies on cached starts.

Use [Pixel operations](../docs/runbooks/ROOT_OPERATIONS.md) for deployment and
[the shared cloud runbook](../../docs/runbooks/CLOUD_DEVELOPMENT.md) for cloud
credentials and connectivity. Runtime references are
[configuration](../docs/reference/orchestrator/CONFIG.md) and
[filesystem/state](../docs/reference/orchestrator/FILESYSTEM_AND_STATE.md).
