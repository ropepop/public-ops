package main

import (
	"bytes"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"math"
	"os"
	"os/exec"
	"os/signal"
	"runtime"
	"strconv"
	"strings"
	"sync/atomic"
	"syscall"
	"time"
	"unicode/utf8"
)

var stopping atomic.Bool
var stopSignal atomic.Int32

func setting(name, fallback string) string {
	v := os.Getenv(name)
	if v == "" || !utf8.ValidString(v) {
		return fallback
	}
	return v
}
func phone(name, fallback string) string { return setting("TICKET_PHONE_"+name, fallback) }
func delay(s string) (float64, error) {
	n, e := strconv.ParseFloat(s, 64)
	if strings.ContainsAny(s, "_xXpP") || e != nil || math.IsNaN(n) || math.IsInf(n, 0) || n < 0 || n >= 18446744073709551616 {
		return 0, errors.New("invalid phone bridge interval")
	}
	return n, nil
}
func pause(seconds float64) {
	start := time.Now()
	for !stopping.Load() {
		remaining := seconds - time.Since(start).Seconds()
		if remaining <= 0 {
			return
		}
		chunk := 20 * time.Millisecond
		if remaining < 0.02 {
			chunk = time.Duration(math.Round(remaining * 1e9))
		}
		time.Sleep(chunk)
	}
}
func spawn(command *exec.Cmd) error { command.SysProcAttr = childAttributes(); return command.Start() }
func terminate(command *exec.Cmd) {
	_ = syscall.Kill(-command.Process.Pid, syscall.SIGTERM)
	time.Sleep(200 * time.Millisecond)
	_ = syscall.Kill(-command.Process.Pid, syscall.SIGKILL)
	_ = command.Wait()
}
func finish(command *exec.Cmd) bool {
	_ = syscall.Kill(-command.Process.Pid, syscall.SIGKILL)
	return command.Wait() == nil
}
func invoke(command *exec.Cmd, capture, cleanup bool) (bool, []byte, error) {
	command.Stdin = nil
	command.Stderr = io.Discard
	var pipe, writer *os.File
	var err error
	if capture {
		pipe, writer, err = os.Pipe()
		if err != nil {
			return false, nil, err
		}
		command.Stdout = writer
	} else {
		command.Stdout = io.Discard
	}
	if err = spawn(command); err != nil {
		if pipe != nil {
			pipe.Close()
			writer.Close()
		}
		return false, nil, err
	}
	if writer != nil {
		writer.Close()
	}
	type result struct {
		bytes []byte
		err   error
	}
	var reader chan result
	if pipe != nil {
		reader = make(chan result, 1)
		go func() { defer pipe.Close(); b, e := io.ReadAll(pipe); reader <- result{b, e} }()
	}
	deadline := time.Now().Add(time.Second)
	success := false
	var failure error
	for {
		done, e := ended(command.Process.Pid)
		if e != nil {
			terminate(command)
			failure = e
			break
		}
		if done {
			success = finish(command)
			break
		}
		if !cleanup && stopping.Load() || cleanup && !time.Now().Before(deadline) {
			terminate(command)
			failure = errors.New("phone bridge stopped")
			break
		}
		time.Sleep(10 * time.Millisecond)
	}
	var b []byte
	if reader != nil {
		r := <-reader
		if r.err != nil {
			return false, nil, r.err
		}
		b = r.bytes
	}
	return success, b, failure
}

type healthConfig struct{ target, device, forward, timeout string }

func newHealth() healthConfig {
	return healthConfig{phone("ADB_TARGET", "192.0.2.1:5555"), phone("DEVICE_PORT", "9388"), phone("ADB_FORWARD_PORT", "19389"), phone("HEALTH_TIMEOUT", "2")}
}
func (h healthConfig) adb(args []string, capture, cleanup bool) (bool, []byte, error) {
	return invoke(exec.Command("adb", append([]string{"-s", h.target}, args...)...), capture, cleanup)
}
func (h healthConfig) ready(mode string, diagnostics bool) error {
	success, raw, e := invoke(exec.Command("curl", "--disable", "-sS", "--max-time", h.timeout, "--write-out", "\n__TICKET_HTTP_STATUS__:%{http_code}", "http://127.0.0.1:"+h.forward+"/api/v1/health"), true, false)
	var endpoint error
	if e != nil || !success {
		endpoint = errors.New("forwarded phone health endpoint is unavailable")
	} else {
		result := strings.TrimRight(strings.ToValidUTF8(string(raw), "\uFFFD"), "\n")
		i := strings.LastIndex(result, "__TICKET_HTTP_STATUS__:")
		body, status := "", result
		if i >= 0 {
			body, status = result[:i], result[i+len("__TICKET_HTTP_STATUS__:"):]
		}
		if status != "200" {
			endpoint = fmt.Errorf("forwarded phone health endpoint returned HTTP %s", status)
		} else {
			compact := strings.Map(func(c rune) rune {
				if c == ' ' || c == '\t' || c == '\n' || c == '\r' || c == '\v' || c == '\f' {
					return -1
				}
				return c
			}, body)
			if compact != "{\"ok\":true}" && !strings.HasPrefix(compact, "{\"ok\":true,") {
				endpoint = errors.New("forwarded phone health endpoint did not report ok=true")
			}
		}
	}
	if endpoint == nil && mode == "fast" {
		return nil
	}
	if stopping.Load() {
		return endpoint
	}
	if mode == "strict" || diagnostics {
		ok, _, e := h.adb([]string{"get-state"}, false, false)
		if e != nil || !ok {
			return fmt.Errorf("ADB target is not connected: %s", h.target)
		}
		expected := h.target + " tcp:" + h.forward + " tcp:" + h.device
		ok, raw, e = h.adb([]string{"forward", "--list"}, true, false)
		match := false
		for _, line := range bytes.Split(raw, []byte{'\n'}) {
			if bytes.Equal(line, []byte(expected)) {
				match = true
				break
			}
		}
		if e != nil || !ok || !match {
			return fmt.Errorf("missing ADB forward: %s", expected)
		}
	}
	return endpoint
}
func (h healthConfig) remove() {
	_, _, _ = h.adb([]string{"forward", "--remove", "tcp:" + h.forward}, false, true)
}
func health(args []string) int {
	mode := phone("HEALTH_MODE", "fast")
	if len(args) > 0 {
		switch args[0] {
		case "--strict":
			mode = "strict"
		case "--fast":
			mode = "fast"
		case "":
		default:
			fmt.Fprintln(os.Stderr, "usage: ticket-phone-bridge-health [--fast|--strict]")
			return 2
		}
	}
	if mode != "fast" && mode != "strict" {
		fmt.Fprintln(os.Stderr, "ticket phone bridge health failed: invalid health mode:", mode)
		return 2
	}
	if e := newHealth().ready(mode, phone("HEALTH_DIAGNOSTICS", "1") == "1"); e != nil {
		if !stopping.Load() {
			fmt.Fprintln(os.Stderr, "ticket phone bridge health failed:", e)
		}
		return 1
	}
	return 0
}
func quoted(s string) string {
	return `"` + strings.NewReplacer(`\`, `\\`, `"`, `\"`, "\n", `\n`, "\r", `\r`).Replace(s) + `"`
}

type reporter struct {
	url, token, connect, timeout string
	children                     []*exec.Cmd
}

func newReporter() reporter {
	return reporter{url: phone("BRIDGE_EVENT_SINK_URL", ""), token: phone("BRIDGE_EVENT_SINK_TOKEN", ""), connect: phone("BRIDGE_EVENT_CONNECT_TIMEOUT", "0.25"), timeout: phone("BRIDGE_EVENT_TIMEOUT", "1")}
}
func (r *reporter) reap() {
	kept := r.children[:0]
	for _, child := range r.children {
		if done, e := ended(child.Process.Pid); e == nil && done {
			finish(child)
		} else {
			kept = append(kept, child)
		}
	}
	r.children = kept
}
func (r *reporter) emit(cycle uint64, action, status, reason string, count uint64) {
	r.reap()
	if r.url == "" || r.token == "" || stopping.Load() {
		return
	}
	body, _ := json.Marshal(map[string]any{"source": "ticket_phone_bridge", "category": "bridge", "action": action, "status": status, "reason": reason, "backendId": "pixel", "safeState": map[string]any{"cycle": cycle}, "count": count})
	config := fmt.Sprintf("silent\nshow-error\nfail\nheader = %s\nheader = %s\nconnect-timeout = %s\nmax-time = %s\ndata = %s\nurl = %s\n", quoted("Authorization: Bearer "+r.token), quoted("Content-Type: application/json"), quoted(r.connect), quoted(r.timeout), quoted(string(body)), quoted(r.url))
	command := exec.Command("curl", "--disable", "--config", "-")
	command.Stdout = io.Discard
	command.Stderr = io.Discard
	pipe, e := command.StdinPipe()
	if e != nil {
		return
	}
	if e = spawn(command); e != nil {
		pipe.Close()
		return
	}
	_, e = io.WriteString(pipe, config)
	pipe.Close()
	if e != nil {
		terminate(command)
	} else {
		r.children = append(r.children, command)
	}
}
func (r *reporter) close() {
	seconds, e := delay(r.timeout)
	if e != nil {
		seconds = 1
	}
	started := time.Now()
	for !stopping.Load() && len(r.children) > 0 && time.Since(started).Seconds() < seconds {
		r.reap()
		time.Sleep(10 * time.Millisecond)
	}
	for _, child := range r.children {
		terminate(child)
	}
	r.children = nil
}

type bridge struct {
	health                                        healthConfig
	proxy                                         *exec.Cmd
	reporter                                      reporter
	cycle                                         uint64
	retry, interval, stableInterval, failureRetry float64
	stableAfter, failureThreshold, maxCycles      uint64
	port, healthCommand                           string
}

func newBridge() (*bridge, error) {
	b := &bridge{health: newHealth(), reporter: newReporter(), port: phone("BRIDGE_PORT", "9388"), healthCommand: phone("HEALTH_COMMAND", "/usr/local/bin/ticket-phone-bridge-health")}
	for _, v := range []struct {
		name, fallback string
		out            *float64
	}{{"RETRY_DELAY", "2", &b.retry}, {"HEALTH_INTERVAL", "5", &b.interval}, {"HEALTH_STABLE_INTERVAL", "15", &b.stableInterval}, {"HEALTH_FAILURE_RETRY_DELAY", "0.5", &b.failureRetry}} {
		n, e := delay(phone(v.name, v.fallback))
		if e != nil {
			return nil, e
		}
		*v.out = n
	}
	for _, v := range []struct {
		name, fallback string
		out            *uint64
	}{{"HEALTH_STABLE_AFTER", "3", &b.stableAfter}, {"HEALTH_FAILURE_THRESHOLD", "2", &b.failureThreshold}, {"MAX_CYCLES", "0", &b.maxCycles}} {
		s := phone(v.name, v.fallback)
		if strings.HasPrefix(s, "+") {
			s = s[1:]
		}
		n, e := strconv.ParseUint(s, 10, 64)
		if e != nil {
			return nil, errors.New("invalid phone bridge count")
		}
		*v.out = n
	}
	return b, nil
}
func (b *bridge) emit(action, status, reason string, count uint64) {
	b.reporter.emit(b.cycle, action, status, reason, count)
}
func (b *bridge) ready() bool {
	if b.healthCommand == "/usr/local/bin/ticket-phone-bridge-health" {
		mode := phone("HEALTH_MODE", "fast")
		return (mode == "fast" || mode == "strict") && b.health.ready(mode, false) == nil
	}
	command := exec.Command(b.healthCommand)
	command.Env = append(os.Environ(), "TICKET_PHONE_HEALTH_DIAGNOSTICS=0")
	ok, _, e := invoke(command, false, false)
	return e == nil && ok
}
func (b *bridge) stopProxy() {
	if b.proxy != nil {
		terminate(b.proxy)
		b.proxy = nil
	}
}
func (b *bridge) recover() bool {
	b.health.remove()
	if stopping.Load() {
		return false
	}
	if ok, _, e := b.health.adb([]string{"get-state"}, false, false); e != nil || !ok {
		_, _, _ = invoke(exec.Command("adb", "connect", b.health.target), false, false)
	}
	if stopping.Load() {
		return false
	}
	if ok, _, e := b.health.adb([]string{"get-state"}, false, false); e != nil || !ok {
		b.emit("adb_connect_failed", "failed", "adb_state_unavailable", b.cycle)
		return false
	}
	if ok, _, e := b.health.adb([]string{"forward", "tcp:" + b.health.forward, "tcp:" + b.health.device}, false, false); e != nil || !ok {
		b.emit("adb_forward_failed", "failed", "adb_forward_unavailable", b.cycle)
		return false
	}
	if !b.ready() {
		b.emit("forwarded_phone_health_failed", "failed", "phone_health_unavailable", b.cycle)
		return false
	}
	b.emit("adb_forward_ready", "ok", "phone_health_ok", b.cycle)
	return true
}
func (b *bridge) proxyRunning() bool {
	if b.proxy == nil {
		return false
	}
	done, e := ended(b.proxy.Process.Pid)
	if e != nil || done {
		ok := finish(b.proxy)
		b.proxy = nil
		if e == nil && ok {
			b.emit("proxy_process_exited", "ok", "socat_stopped", b.cycle)
		} else {
			b.emit("proxy_process_exited", "failed", "socat_exit_failed", b.cycle)
		}
		return false
	}
	return true
}
func (b *bridge) monitor() {
	interval := b.interval
	var successes, failures uint64
	for !stopping.Load() && b.proxyRunning() {
		pause(interval)
		if stopping.Load() || !b.proxyRunning() {
			break
		}
		if b.ready() {
			if failures > 0 {
				b.emit("forwarded_phone_health_recovered", "ok", "health_check_recovered", failures)
			}
			failures = 0
			successes++
			interval = b.interval
			if successes >= b.stableAfter {
				interval = b.stableInterval
			}
		} else {
			if stopping.Load() {
				break
			}
			successes = 0
			failures++
			b.emit("forwarded_phone_health_failed", "failed", "health_check_failed", failures)
			if failures >= b.failureThreshold {
				b.stopProxy()
				b.emit("proxy_process_exited", "failed", "health_failure_threshold_reached", b.cycle)
				return
			}
			interval = b.failureRetry
		}
	}
}
func (b *bridge) run() {
	for !stopping.Load() {
		b.cycle++
		b.emit("loop_cycle_started", "ok", "bridge_loop", b.cycle)
		ready := false
		if b.ready() {
			b.emit("adb_forward_ready", "ok", "existing_phone_health_ok", b.cycle)
			ready = true
		} else if !stopping.Load() {
			ready = b.recover()
		}
		if stopping.Load() {
			break
		}
		if ready {
			command := exec.Command("socat", "TCP-LISTEN:"+b.port+",fork,reuseaddr,bind=0.0.0.0", "TCP:127.0.0.1:"+b.health.forward)
			command.Stdout = os.Stdout
			command.Stderr = os.Stderr
			if spawn(command) != nil {
				b.emit("proxy_start_failed", "failed", "socat_spawn_failed", b.cycle)
			} else {
				b.proxy = command
				b.emit("proxy_process_started", "started", "socat_started", b.cycle)
				b.monitor()
			}
		}
		if b.maxCycles > 0 && b.cycle >= b.maxCycles {
			break
		}
		pause(b.retry)
	}
}
func (b *bridge) close() { b.stopProxy(); b.health.remove(); b.reporter.close() }
func main() {
	// Keep Linux's spawning thread alive until every owned group is reaped.
	runtime.LockOSThread()
	defer runtime.UnlockOSThread()
	signals := make(chan os.Signal, 1)
	signal.Notify(signals, syscall.SIGTERM, syscall.SIGINT)
	defer signal.Stop(signals)
	go func() {
		for s := range signals {
			stopSignal.Store(int32(s.(syscall.Signal)))
			stopping.Store(true)
		}
	}()
	if strings.HasSuffix(os.Args[0], "ticket-phone-bridge-health") {
		code := health(os.Args[1:])
		if stopping.Load() {
			s := syscall.Signal(stopSignal.Load())
			signal.Reset(s)
			_ = syscall.Kill(os.Getpid(), s)
			time.Sleep(time.Second)
		}
		os.Exit(code)
	}
	b, e := newBridge()
	if e != nil {
		fmt.Fprintln(os.Stderr, "ticket phone bridge failed:", e)
		os.Exit(2)
	}
	b.run()
	b.close()
}
