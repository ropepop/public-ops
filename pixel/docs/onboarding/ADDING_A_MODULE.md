# Adding a Pixel component

Current phone scope is defined by `pixel/runtime/modules.yaml`. Server apps
belong under the shared ops `workloads/` tree. Add a phone component only for an
explicitly requested device responsibility, preserving access and ownership.

The component declaration belongs in `pixel/runtime/modules/`, configuration in
`pixel/runtime/config/`, source/tests in the Android project and runtime templates
in the Android app assets. Declare the lifecycle/redeploy owner, health signal
and failure/cleanup behavior in the registry and current operations documentation.
Run shared `pixel-android` and `pixel-runtime` checks and the affected installed
acceptance. No duplicate template folder or forwarding scaffold is required.

Historical multi-workload scaffolding is retained in
[the archived guide](../../../archive/pixel/docs/onboarding/ADDING_A_MODULE.md).
