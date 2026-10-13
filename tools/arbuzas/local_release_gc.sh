#!/usr/bin/env bash
set -euo pipefail

script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
MAKEFLAGS= MAKEFILES= MFLAGS= GNUMAKEFLAGS= make --silent --no-print-directory -C "${script_dir}/go" build-local-release-gc >&2
exec "${script_dir}/go/bin/arbuzas-local-release-gc-native" "$@"
