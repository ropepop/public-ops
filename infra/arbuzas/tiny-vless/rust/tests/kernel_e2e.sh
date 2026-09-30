#!/usr/bin/env bash
# Real Linux network effects, strictly inside a fresh disposable namespace.
set -euo pipefail
native="$(realpath "$1")"
source_dir="$(realpath "$2")"
if [[ "${3:-}" != --inside ]]; then
  export TINY_TEST_PARENT_NETNS="$(readlink /proc/self/ns/net)"
  exec unshare -n bash "$0" "$native" "$source_dir" --inside
fi
[[ "$(readlink /proc/self/ns/net)" != "$TINY_TEST_PARENT_NETNS" ]]
fixture="$(mktemp -d /tmp/tiny-host-kernel.XXXXXX)"
trap 'rm -rf -- "$fixture"' EXIT
mkdir "$fixture/bin"
cat > "$fixture/bin/docker" <<'SH'
#!/bin/sh
case "$1" in
  inspect) printf '1\n' ;;
  exec) cat "$TINY_TEST_IFINDEX" ;;
  *) exit 90 ;;
esac
SH
chmod 0755 "$fixture/bin/docker"
export PATH="$fixture/bin:$PATH" CONTAINER=fixture IFB_IF=ifb-tv
ip link add tv-test type veth peer name tv-peer
ip link set tv-test up
ip link set tv-peer up
# The host-mounted sysfs belongs to the outer namespace. Supply only the
# disposable interface metadata, read from this actual namespace's kernel.
mkdir -p "$fixture/sys/tv-test"
export SYS_CLASS_NET_ROOT="$fixture/sys" TINY_TEST_IFINDEX="$fixture/sys/tv-test/ifindex"
ip -j link show dev tv-test | python3 -c 'import json,sys; print(json.load(sys.stdin)[0]["ifindex"])' > "$TINY_TEST_IFINDEX"
# The old CLI establishes the baseline against actual tc and kernel interfaces.
sh "$source_dir/host/tiny-vless-rate-limit"
snapshot() {
  tc -j qdisc show dev tv-test
  tc -j filter show dev tv-test parent ffff:
  tc -j qdisc show dev ifb-tv
}
snapshot > "$fixture/before"
"$native" rate-limit --check
"$native" rate-limit
"$native" rate-limit
snapshot > "$fixture/after"
cmp "$fixture/before" "$fixture/after"
# Repair existing old geometry in place, then prove the actual kernel is healthy.
tc qdisc change dev tv-test root tbf rate 100mbit burst 512kb latency 50ms
"$native" rate-limit
"$native" rate-limit --check
tc qdisc del dev tv-test ingress
"$native" rate-limit
"$native" rate-limit --check
snapshot > "$fixture/repaired"
"$native" rate-limit
snapshot > "$fixture/healthy-repeat"
cmp "$fixture/repaired" "$fixture/healthy-repeat"
# Invalid configuration cannot mutate even these disposable interfaces.
if RATE='100.mbit' "$native" rate-limit; then exit 1; fi
snapshot > "$fixture/invalid"
cmp "$fixture/repaired" "$fixture/invalid"
iptables -w -N DOCKER-USER
iptables -w -A DOCKER-USER -s 198.51.100.1/32 -j RETURN
sh "$source_dir/host/tiny-vless-abuse-blocks"
iptables -w -S DOCKER-USER > "$fixture/jumps-before"
iptables -w -S TINYVLESS-FILTER > "$fixture/rules-before"
"$native" abuse-blocks
iptables -w -S DOCKER-USER > "$fixture/jumps-after"
iptables -w -S TINYVLESS-FILTER > "$fixture/rules-after"
cmp "$fixture/jumps-before" "$fixture/jumps-after"
cmp "$fixture/rules-before" "$fixture/rules-after"
iptables -w -I DOCKER-USER 1 -j TINYVLESS-FILTER
iptables -w -I DOCKER-USER 1 -j TINYVLESS-FILTER
"$native" abuse-blocks
iptables -w -S DOCKER-USER > "$fixture/jumps-repaired"
cmp "$fixture/jumps-before" "$fixture/jumps-repaired"
iptables -w -S TINYVLESS-FILTER > "$fixture/rules-repeat"
cmp "$fixture/rules-before" "$fixture/rules-repeat"
printf 'PASS: real namespace tc healthy no-op/repair/invalid settings, firewall parity/duplicate cleanup and unrelated rule preservation\n'
