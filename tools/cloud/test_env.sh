#!/usr/bin/env bash
set -euo pipefail
source_env="${1:-$(dirname "${BASH_SOURCE[0]}")/env.sh}"
system="$(uname -s)"
fixture="$(mktemp -d "${TMPDIR:-/tmp}/ops-cloud-env.XXXXXX")"
fixture="$(cd "$fixture" && pwd)"
trap 'chmod -R u+rwX "$fixture"; rm -rf "$fixture"' EXIT
mkdir -p "$fixture/tools/cloud" "$fixture/writable" "$fixture/nested/wrapper/dists/gradle-fixture/hash"
cp "$source_env" "$fixture/tools/cloud/env.sh"
printf 'retained cache\n' > "$fixture/writable/retained"
printf 'retained distribution\n' > "$fixture/nested/wrapper/dists/gradle-fixture/hash/retained"
uname() { printf '%s\n' Linux; }
source "$fixture/tools/cloud/env.sh"

export GRADLE_USER_HOME="$fixture/writable"
pixel_environment
[[ "$GRADLE_USER_HOME" == "$fixture/writable" ]] || exit 1
[[ "$(cat "$fixture/writable/retained")" == 'retained cache' ]] || exit 1
[[ ! -d "$fixture/.gradle" ]] || exit 1

# A path blocked by an existing file must use the workspace cache, even as root.
printf 'preserved blocker\n' > "$fixture/blocked"
export GRADLE_USER_HOME="$fixture/blocked/cache"
pixel_environment
[[ "$GRADLE_USER_HOME" == "$fixture/.gradle" ]] || { echo 'Blocked cache was not replaced with the writable workspace cache.' >&2; exit 1; }
[[ "$(cat "$fixture/blocked")" == 'preserved blocker' ]] || exit 1
printf 'warm cache\n' > "$GRADLE_USER_HOME/retained"
pixel_environment
[[ "$(cat "$GRADLE_USER_HOME/retained")" == 'warm cache' ]] || exit 1

if [[ "$(id -u)" != 0 ]]; then
  # The cache root is writable while its existing distribution lock directory is not.
  chmod 0555 "$fixture/nested/wrapper/dists/gradle-fixture/hash"
  export GRADLE_USER_HOME="$fixture/nested"
  pixel_environment
  [[ "$GRADLE_USER_HOME" == "$fixture/.gradle" ]] || exit 1
  [[ "$(cat "$fixture/nested/wrapper/dists/gradle-fixture/hash/retained")" == 'retained distribution' ]] || exit 1
  chmod 0755 "$fixture/nested/wrapper/dists/gradle-fixture/hash"
fi

rm -rf "$fixture/.gradle"
printf 'workspace blocker\n' > "$fixture/.gradle"
export GRADLE_USER_HOME="$fixture/blocked/cache"
if pixel_environment > "$fixture/failure.log" 2>&1; then
  echo 'Unusable Gradle caches were incorrectly accepted.' >&2
  exit 1
fi
[[ "$(cat "$fixture/.gradle")" == 'workspace blocker' ]] || exit 1

if [[ "$system" == Darwin ]]; then
  uname() { printf '%s\n' Darwin; }
  export GRADLE_USER_HOME="$fixture/mac-cache"
  pixel_environment
  [[ "$GRADLE_USER_HOME" == "$fixture/mac-cache" && ! -e "$fixture/mac-cache" ]] || exit 1
fi

echo 'Cloud environment cache checks passed: native reuse, bounded fallback, preserved data, clear failure, Mac unchanged.'
