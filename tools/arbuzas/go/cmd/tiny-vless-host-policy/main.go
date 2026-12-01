package main

import (
	"encoding/json"
	"errors"
	"fmt"
	"os"
	"os/exec"
	"regexp"
	"strings"
	"time"
	"unicode/utf8"

	"github.com/exampleowner/ops/tools/example.invalid/internal/configutil"
)

func command(program string, args ...string) (bool, string, error) {
	output, err := exec.Command(program, args...).Output()
	if err != nil {
		var exited *exec.ExitError
		if !errors.As(err, &exited) {
			return false, "", fmt.Errorf("%s_unavailable", program)
		}
	}
	return err == nil, strings.ToValidUTF8(string(output), "\ufffd"), nil
}

func required(program string, args ...string) (string, error) {
	success, output, err := command(program, args...)
	if err != nil {
		return "", err
	}
	if !success {
		return "", fmt.Errorf("%s_failed", program)
	}
	return output, nil
}

func succeeds(program string, args ...string) bool {
	success, _, err := command(program, args...)
	return err == nil && success
}

func setting(name, fallback, pattern string) (string, error) {
	value := os.Getenv(name)
	if value == "" || !utf8.ValidString(value) {
		value = fallback
	}
	if !regexp.MustCompile(pattern).MatchString(value) {
		return "", fmt.Errorf("invalid_%s", name)
	}
	return value, nil
}

func decimal(value string, allowZero bool) bool {
	if value == "" || !allowZero && value == "0" {
		return false
	}
	for i := range value {
		if value[i] < '0' || value[i] > '9' {
			return false
		}
	}
	return true
}

type limiter struct {
	container, rate, burst, latency, ifb, sysNet string
	qdiscPattern                                 *regexp.Regexp
}

func newLimiter() (limiter, error) {
	var l limiter
	settings := []struct {
		name, fallback, pattern string
		target                  *string
	}{
		{"CONTAINER", "tiny-vless-3xui", `^[A-Za-z0-9_.-]+$`, &l.container},
		{"RATE", "100mbit", `^[1-9][0-9]*(kbit|mbit|gbit)$`, &l.rate},
		{"BURST", "2mb", `^[1-9][0-9]*(kb|mb)$`, &l.burst},
		{"LATENCY", "50ms", `^[1-9][0-9]*(us|ms|s)$`, &l.latency},
		{"IFB_IF", "ifb-tinyvless", `^[A-Za-z0-9_.-]+$`, &l.ifb},
	}
	for _, s := range settings {
		value, err := setting(s.name, s.fallback, s.pattern)
		if err != nil {
			return l, err
		}
		*s.target = value
	}
	l.sysNet = os.Getenv("SYS_CLASS_NET_ROOT")
	if l.sysNet == "" || !utf8.ValidString(l.sysNet) {
		l.sysNet = "/sys/class/net"
	}
	if !strings.HasPrefix(l.sysNet, "/") {
		return l, errors.New("invalid_SYS_CLASS_NET_ROOT")
	}
	l.qdiscPattern = regexp.MustCompile("(?i)qdisc tbf .* root .*rate " + l.rate + " .*burst " + l.burst + " .*lat " + l.latency)
	return l, nil
}

func (l limiter) veth() (string, error) {
	ready := false
	for i := 0; i < 60; i++ {
		_, output, err := command("docker", "inspect", "--format", "{{.State.Pid}}", l.container)
		if err == nil && decimal(strings.TrimRight(output, "\n"), false) {
			ready = true
			break
		}
		time.Sleep(time.Second)
	}
	if !ready {
		return "", errors.New("container_not_running")
	}
	_, output, err := command("docker", "exec", l.container, "sh", "-c", "cat /sys/class/net/eth0/iflink")
	if err != nil {
		return "", err
	}
	iflink := strings.TrimRight(output, "\n")
	if !decimal(iflink, true) {
		return "", errors.New("container_iflink_invalid")
	}
	entries, err := os.ReadDir(l.sysNet)
	if err != nil {
		return "", errors.New("sys_net_unreadable")
	}
	for _, entry := range entries {
		path := strings.TrimRight(l.sysNet, "/") + "/" + entry.Name() + "/ifindex"
		info, err := os.Stat(path)
		if err != nil || !info.Mode().IsRegular() {
			continue
		}
		raw, err := os.ReadFile(path)
		if err != nil || !utf8.Valid(raw) {
			return "", errors.New("ifindex_unreadable")
		}
		if strings.TrimRight(string(raw), "\n") != iflink {
			continue
		}
		name := entry.Name()
		if name == "eth0" || name == "tailscale0" || name == "lo" || name == l.ifb || !regexp.MustCompile(`^[A-Za-z0-9_.-]+$`).MatchString(name) {
			return "", errors.New("unsafe_veth")
		}
		return name, nil
	}
	return "", errors.New("container_veth_not_found")
}

func (l limiter) qdisc(device string) (string, error) {
	return required("tc", "qdisc", "show", "dev", device)
}

func (l limiter) qdiscMatches(device string) bool {
	output, err := l.qdisc(device)
	return err == nil && l.qdiscPattern.MatchString(output)
}

func filterMatches(output, ifb string) bool {
	v, err := configutil.DecodeJSON([]byte(output))
	if err != nil {
		return false
	}
	rows, ok := v.([]any)
	if !ok || len(rows) != 2 {
		return false
	}
	var detailed []map[string]any
	for _, row := range rows {
		for key, expected := range map[string]any{"protocol": "all", "pref": json.Number("1"), "kind": "matchall", "chain": json.Number("0")} {
			if !configutil.Equal(configutil.Get(row, key), expected) {
				return false
			}
		}
		if options, ok := configutil.Get(row, "options").(map[string]any); ok {
			detailed = append(detailed, options)
		}
	}
	if len(detailed) != 1 {
		return false
	}
	actions, ok := detailed[0]["actions"].([]any)
	if !ok || len(actions) != 1 {
		return false
	}
	for key, expected := range map[string]any{"order": json.Number("1"), "kind": "mirred", "mirred_action": "redirect", "direction": "egress", "to_dev": ifb} {
		if !configutil.Equal(configutil.Get(actions[0], key), expected) {
			return false
		}
	}
	return configutil.Equal(configutil.Get(actions[0], "control_action", "type"), "stolen")
}

func (l limiter) ingressMatches(veth string) bool {
	output, err := l.qdisc(veth)
	if err != nil || !strings.Contains(output, "qdisc ingress ffff:") {
		return false
	}
	_, output, err = command("tc", "-j", "filter", "show", "dev", veth, "parent", "ffff:")
	return err == nil && filterMatches(output, l.ifb)
}

func (l limiter) healthy(veth string) bool {
	return l.qdiscMatches(veth) && l.ingressMatches(veth) && l.qdiscMatches(l.ifb)
}

func (l limiter) ensureTBF(device string) error {
	if l.qdiscMatches(device) {
		return nil
	}
	tail := []string{"dev", device, "root", "tbf", "rate", l.rate, "burst", l.burst, "latency", l.latency}
	output, err := l.qdisc(device)
	if err == nil && regexp.MustCompile(`(?im)^qdisc tbf .* root`).MatchString(output) && succeeds("tc", append([]string{"qdisc", "change"}, tail...)...) {
		return nil
	}
	_, _, _ = command("tc", "qdisc", "del", "dev", device, "root")
	_, err = required("tc", append([]string{"qdisc", "add"}, tail...)...)
	return err
}

func (l limiter) ensureIngress(veth string) error {
	if l.ingressMatches(veth) {
		return nil
	}
	_, _, _ = command("tc", "qdisc", "del", "dev", veth, "ingress")
	if _, err := required("tc", "qdisc", "add", "dev", veth, "handle", "ffff:", "ingress"); err != nil {
		return err
	}
	_, err := required("tc", "filter", "add", "dev", veth, "parent", "ffff:", "protocol", "all", "prio", "1", "matchall", "action", "mirred", "egress", "redirect", "dev", l.ifb)
	return err
}

func (l limiter) run(check bool) error {
	veth, err := l.veth()
	if err != nil {
		return err
	}
	if !check {
		if _, err := required("modprobe", "ifb", "numifbs=4"); err != nil {
			return err
		}
		if !succeeds("ip", "link", "show", "dev", l.ifb) {
			if _, err := required("ip", "link", "add", l.ifb, "type", "ifb"); err != nil {
				return err
			}
		}
		if _, err := required("ip", "link", "set", "dev", l.ifb, "up"); err != nil {
			return err
		}
	}
	if l.healthy(veth) {
		return nil
	}
	if check {
		return errors.New("rate_limit_unhealthy")
	}
	if err := l.ensureTBF(veth); err != nil {
		return err
	}
	if err := l.ensureIngress(veth); err != nil {
		return err
	}
	if err := l.ensureTBF(l.ifb); err != nil {
		return err
	}
	if !l.healthy(veth) {
		return errors.New("rate_limit_unhealthy")
	}
	return nil
}

func abuseBlocks() error {
	const chain, source = "TINYVLESS-FILTER", "192.0.2.1/32"
	_, _, _ = command("iptables", "-w", "-N", chain)
	if _, err := required("iptables", "-w", "-F", chain); err != nil {
		return err
	}
	for succeeds("iptables", "-w", "-C", "DOCKER-USER", "-j", chain) {
		if _, err := required("iptables", "-w", "-D", "DOCKER-USER", "-j", chain); err != nil {
			return err
		}
	}
	if _, err := required("iptables", "-w", "-I", "DOCKER-USER", "1", "-j", chain); err != nil {
		return err
	}
	if _, err := required("iptables", "-w", "-A", chain, "-s", source, "-p", "tcp", "-m", "multiport", "--dports", "25,465,587", "-j", "REJECT", "--reject-with", "tcp-reset"); err != nil {
		return err
	}
	for _, destination := range []string{"0.0.0.0/8", "192.0.2.1/8", "192.0.2.1/10", "127.0.0.0/8", "192.0.2.1/16", "192.0.2.1/12", "192.0.2.1/24", "192.0.2.0/24", "192.0.2.1/16", "192.0.2.1/15", "198.51.100.0/24", "203.0.113.0/24", "192.0.2.1/4", "192.0.2.1/4"} {
		if _, err := required("iptables", "-w", "-A", chain, "-s", source, "-d", destination, "-j", "REJECT"); err != nil {
			return err
		}
	}
	_, err := required("iptables", "-w", "-A", chain, "-j", "RETURN")
	return err
}

func main() {
	args := os.Args[1:]
	var err error
	switch {
	case len(args) == 1 && args[0] == "--help":
		fmt.Println("tiny-vless-host-policy rate-limit [--check] | abuse-blocks")
	case len(args) == 1 && args[0] == "abuse-blocks":
		err = abuseBlocks()
	case len(args) == 1 && args[0] == "rate-limit", len(args) == 2 && args[0] == "rate-limit" && args[1] == "--check":
		var l limiter
		l, err = newLimiter()
		if err == nil {
			err = l.run(len(args) == 2)
		}
	default:
		err = errors.New("invalid_arguments")
	}
	if err != nil {
		fmt.Fprintf(os.Stderr, "tiny_vless_host_policy=%s\n", err)
		os.Exit(1)
	}
}
