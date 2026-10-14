package main

import (
	_ "embed"
	"fmt"
	"os"
	"os/exec"
	"os/signal"
	"path/filepath"
	"strconv"
	"strings"
	"syscall"
	"time"

	"golang.org/x/sys/unix"
)

//go:embed usage.txt
var usage string

// The source-fresh producer supplies the same checkout loader as the old owner.
var envSh string

func usageError(message string) {
	fmt.Fprintf(os.Stderr, "operational deployment reporter: %s\n%s", message, usage)
	os.Exit(2)
}

func asciiAlnum(b byte) bool {
	return b >= 'a' && b <= 'z' || b >= 'A' && b <= 'Z' || b >= '0' && b <= '9'
}

func safe(label, value string, max int) {
	ok := len(value) > 0 && len(value) <= max && asciiAlnum(value[0])
	for i := 0; i < len(value) && ok; i++ {
		ok = asciiAlnum(value[i]) || strings.ContainsRune("._:/@=-", rune(value[i]))
	}
	if !ok {
		usageError(fmt.Sprintf("%s must be a 1-%d character safe token", label, max))
	}
}

func digits(value string) bool {
	if value == "" {
		return false
	}
	for i := range len(value) {
		if value[i] < '0' || value[i] > '9' {
			return false
		}
	}
	return true
}

func millis(label, value string) {
	if !digits(value) {
		usageError(label + " must be a non-negative integer")
	}
	number, err := strconv.ParseUint(value, 10, 64)
	if len(value) > 9 || err != nil || number > 604800000 {
		usageError(label + " must not exceed seven days")
	}
}

func phaseBundle(value string) {
	if value == "-" {
		return
	}
	if value == "" || len(value) > 8256 {
		usageError("phase bundle must be a compact safe value")
	}
	if strings.HasPrefix(value, "@") || strings.HasSuffix(value, "@") || strings.Contains(value, "@@") {
		usageError("phase bundle has an empty entry")
	}
	// Preserve the original one-line admission; the database validates the bundle.
	firstLine, _, _ := strings.Cut(value, "\n")
	entries := strings.Split(firstLine, "@")
	if len(entries) > 64 {
		usageError("phase bundle must not exceed 64 entries")
	}
	for _, entry := range entries {
		fields := strings.SplitN(entry, "=", 5)
		if len(fields) < 4 || fields[0] == "" || fields[1] == "" || fields[2] == "" || fields[3] == "" || len(fields) == 5 && fields[4] != "" && fields[4] != "=" {
			usageError("phase bundle entries must be phase=status=duration=total")
		}
		safe("phase bundle phase", fields[0], 100)
		if fields[1] != "ok" && fields[1] != "failed" && fields[1] != "skipped" {
			usageError("phase bundle status must be ok, failed, or skipped")
		}
		millis("phase bundle duration", fields[2])
		millis("phase bundle total duration", fields[3])
	}
}

func setting(key, fallback string) string {
	if value := os.Getenv(key); value != "" {
		return value
	}
	return fallback
}

func boundedSetting(key, fallback string, min, max uint64) uint64 {
	raw := setting(key, fallback)
	radix := 10
	if strings.HasPrefix(raw, "0") {
		radix = 8
	}
	value, err := strconv.ParseUint(raw, radix, 64)
	if !digits(raw) || err != nil || value < min || value > max {
		usageError(fmt.Sprintf("%s must be between %d and %d", key, min, max))
	}
	return value
}

func warnOrFail(strict bool, message string) {
	mode := " (best effort)"
	if strict {
		mode = ""
	}
	fmt.Fprintf(os.Stderr, "operational deployment reporter%s: %s\n", mode, message)
	if strict {
		os.Exit(1)
	}
	os.Exit(0)
}

func executable(program string) string {
	paths := []string{program}
	if !strings.Contains(program, "/") {
		paths = nil
		for _, directory := range strings.Split(os.Getenv("PATH"), string(os.PathListSeparator)) {
			paths = append(paths, filepath.Join(directory, program))
		}
	}
	for _, path := range paths {
		info, err := os.Stat(path)
		if err == nil && info.Mode().IsRegular() && info.Mode().Perm()&0111 != 0 {
			resolved, err := filepath.Abs(path)
			if err == nil {
				return resolved
			}
		}
	}
	return ""
}

const maincloud = "https://maincloud.spacetimedb.com"
const loadPublisher = `
set +x
set -euo pipefail
for name in ${!OPS_@}; do
  case "$name" in
    OPS_SPACETIME_PUBLISH_TOKEN|OPS_SPACETIME_PUBLISH_TOKEN_FILE) ;;
    *) unset "$name" ;;
  esac
done
source "$1"
ops_load_credential OPS_SPACETIME_PUBLISH_TOKEN
if [[ -n "${OPS_SPACETIME_PUBLISH_TOKEN+x}" ]]; then
  export -n OPS_SPACETIME_PUBLISH_TOKEN
fi
unset OPS_SPACETIME_PUBLISH_TOKEN_FILE
if [[ -n "${OPS_SPACETIME_PUBLISH_TOKEN+x}" ]]; then
  printf '%s' "$OPS_SPACETIME_PUBLISH_TOKEN" | python3 -c 'import json,sys; value=sys.stdin.read(); sys.stdout.write("spacetimedb_token = "+json.dumps(value,ensure_ascii=False).replace(chr(127),"\u007f")+"\n")'
fi
`

func publisherConfig() ([]byte, error) {
	loader := exec.Command("bash", "-c", loadPublisher, "publisher-load", envSh)
	loader.Env = cleanEnv(false)
	return loader.Output()
}

func cleanEnv(auto bool) []string {
	result := make([]string, 0, len(os.Environ()))
	for _, pair := range os.Environ() {
		name, _, _ := strings.Cut(pair, "=")
		if name == "ARBUZAS_TICKET_REMOTE_SERVICE_EVENT_TOKEN" || auto && strings.HasPrefix(name, "OPS_") {
			continue
		}
		result = append(result, pair)
	}
	return result
}

func writeConfig(child *exec.Cmd, stdin *os.File, config []byte) bool {
	fd := int(stdin.Fd())
	err := syscall.SetNonblock(fd, true)
	n := -1
	if err == nil {
		n, err = syscall.Write(fd, config)
	}
	stdin.Close()
	if err != nil || n != len(config) {
		child.Process.Kill()
		child.Wait()
		return false
	}
	return true
}

func main() {
	args := os.Args[1:]
	if len(args) == 0 || args[0] == "" {
		usageError("a command is required")
	}
	command := args[0]
	args = args[1:]
	if command == "detach-report" {
		if len(args) == 0 || args[0] != "run-start" && args[0] != "run-complete" {
			usageError("detach-report requires run-start or run-complete")
		}
		self, err := os.Executable()
		if err != nil {
			warnOrFail(false, "detached worker unavailable")
		}
		worker := exec.Command(self, append(args, "--wait")...)
		worker.SysProcAttr = &syscall.SysProcAttr{Setsid: true}
		if err := worker.Start(); err != nil {
			warnOrFail(false, "detached worker unavailable")
		}
		worker.Process.Release()
		return
	}
	if command == "clock-millis" {
		if len(args) != 0 {
			fmt.Fprintln(os.Stderr, "operational deployment reporter: clock-millis accepts no arguments")
			os.Exit(2)
		}
		var now unix.Timespec
		if unix.ClockGettime(unix.CLOCK_MONOTONIC, &now) != nil || now.Sec < 0 || now.Nsec < 0 || now.Nsec >= 1000000000 {
			fmt.Fprintln(os.Stderr, "operational deployment reporter: monotonic clock unavailable")
			os.Exit(1)
		}
		fmt.Println(now.Sec*1000 + now.Nsec/1000000)
		return
	}
	run, source, action, status, event := "", "", "", "", ""
	release, profile, target, total := "none", "none", "none", "0"
	var bundle *string
	database := setting("OPERATIONAL_LOGGING_DATABASE", "operational-logging-prod")
	server := setting("OPERATIONAL_LOGGING_HOST", maincloud)
	programOverride := os.Getenv("OPERATIONAL_LOGGING_SPACETIME_BIN") != ""
	rootOverride := os.Getenv("OPERATIONAL_LOGGING_SPACETIME_ROOT") != ""
	program := setting("OPERATIONAL_LOGGING_SPACETIME_BIN", "spacetime")
	authRoot := setting("OPERATIONAL_LOGGING_SPACETIME_ROOT", "")
	asynchronous, strict, explicitProgram, explicitRoot := true, false, false, false
	for len(args) != 0 {
		flag := args[0]
		args = args[1:]
		switch flag {
		case "--wait":
			asynchronous = false
			continue
		case "--strict":
			strict, asynchronous = true, false
			continue
		case "-h", "--help":
			fmt.Print(usage)
			return
		}
		explicitProgram = explicitProgram || flag == "--spacetime"
		explicitRoot = explicitRoot || flag == "--spacetime-root"
		var slot *string
		switch flag {
		case "--run-id":
			slot = &run
		case "--source":
			slot = &source
		case "--action":
			slot = &action
		case "--status":
			slot = &status
		case "--release-id":
			slot = &release
		case "--profile":
			slot = &profile
		case "--target":
			slot = &target
		case "--total-duration-ms":
			slot = &total
		case "--event-id":
			slot = &event
		case "--database":
			slot = &database
		case "--server":
			slot = &server
		case "--spacetime":
			slot = &program
		case "--spacetime-root":
			slot = &authRoot
		case "--phase-bundle":
			if bundle == nil {
				bundle = new(string)
			}
			slot = bundle
		default:
			usageError("unknown option: " + flag)
		}
		if len(args) == 0 {
			usageError(flag + " requires a value")
		}
		*slot = args[0]
		args = args[1:]
	}
	retries := boundedSetting("OPERATIONAL_LOGGING_RETRY_ATTEMPTS", "7", 1, 10)
	delay := boundedSetting("OPERATIONAL_LOGGING_RETRY_BASE_DELAY_SECONDS", "1", 0, 30)
	safe("run id", run, 120)
	safe("source", source, 16)
	if source != "ops" && source != "pixel" {
		usageError("source must be ops or pixel")
	}
	for _, item := range []struct {
		name, value string
		max         int
	}{
		{"action", action, 80}, {"release id", release, 160}, {"profile", profile, 48}, {"target", target, 160}, {"database", database, 120},
	} {
		safe(item.name, item.value, item.max)
	}
	millis("total duration", total)
	quote := func(value string) string { return "\"" + value + "\"" }
	var reducer string
	var values []string
	switch command {
	case "run-start":
		if status == "" {
			status = "running"
		}
		if status != "running" {
			usageError("run-start status must be running")
		}
		if event == "" {
			event = run + ":run:started:" + total
		}
		reducer = "operationallog_append_deployment_run"
		values = []string{quote(event), quote(run), quote(source), quote(action), quote("started"), quote("running"), quote(release), quote(profile), quote(target), total}
	case "run-complete":
		if bundle == nil {
			usageError("run-complete requires --phase-bundle")
		}
		if status != "ok" && status != "failed" && status != "cancelled" {
			usageError("run-complete status must be ok, failed, or cancelled")
		}
		phaseBundle(*bundle)
		if event == "" {
			event = run + ":run:finished:" + total
		}
		reducer = "operationallog_append_deployment_completed_run"
		values = []string{quote(event), quote(run), quote(source), quote(action), quote(status), quote(release), quote(profile), quote(target), total, quote(*bundle)}
	default:
		usageError("command must be run-start or run-complete")
	}
	safe("event id", event, 180)
	resolved := executable(program)
	if resolved == "" {
		warnOrFail(strict, "spacetime CLI is unavailable: "+program)
	}
	auto := !explicitProgram && !explicitRoot && !programOverride && !rootOverride && server == maincloud
	var config []byte
	if auto {
		var err error
		config, err = publisherConfig()
		if err != nil {
			warnOrFail(strict, "publisher credential unavailable")
		}
	}
	attempts := retries
	if strict {
		attempts = 1
	}
	spawn := func() (*exec.Cmd, *os.File, error) {
		arguments := []string{}
		if authRoot != "" {
			arguments = append(arguments, "--root-dir", authRoot)
		}
		if len(config) != 0 {
			arguments = append(arguments, "--config-path", "/dev/stdin")
		}
		arguments = append(arguments, "call", "--no-config", "-y", "--server", server, database, reducer)
		arguments = append(arguments, values...)
		call := exec.Command(resolved, arguments...)
		call.Args[0] = program
		call.Env = os.Environ()
		if auto {
			call.Env = cleanEnv(true)
		} else {
			filtered := call.Env[:0]
			for _, pair := range call.Env {
				name, _, _ := strings.Cut(pair, "=")
				if name != "OPS_SPACETIME_PUBLISH_TOKEN" && name != "OPS_SPACETIME_PUBLISH_TOKEN_FILE" {
					filtered = append(filtered, pair)
				}
			}
			call.Env = filtered
		}
		if !asynchronous && len(config) == 0 {
			call.Stdin, call.Stdout, call.Stderr = os.Stdin, os.Stdout, os.Stderr
		}
		var read, write *os.File
		var err error
		if len(config) != 0 {
			read, write, err = os.Pipe()
			if err != nil {
				return nil, nil, err
			}
			call.Stdin = read
		}
		err = call.Start()
		if read != nil {
			read.Close()
		}
		if err != nil && write != nil {
			write.Close()
		}
		return call, write, err
	}
	if asynchronous {
		// Preserve nohup semantics for the single CLI child, without a retry owner.
		signal.Ignore(syscall.SIGHUP)
		child, stdin, err := spawn()
		if err != nil {
			if len(config) != 0 {
				warnOrFail(false, "SpacetimeDB call failed")
			}
			return
		}
		if len(config) != 0 && !writeConfig(child, stdin, config) {
			warnOrFail(false, "SpacetimeDB call failed")
		}
		child.Process.Release()
		return
	}
	for attempt := uint64(0); attempt < attempts; attempt++ {
		child, stdin, err := spawn()
		if err == nil {
			if len(config) == 0 || writeConfig(child, stdin, config) {
				if child.Wait() == nil {
					return
				}
			}
		} else {
			fmt.Fprintln(os.Stderr, "operational deployment reporter: cannot execute CLI: "+err.Error())
		}
		if attempt+1 == attempts {
			break
		}
		if delay != 0 {
			time.Sleep(time.Duration(delay) * time.Second)
		}
		delay = min(delay*2, 30)
	}
	warnOrFail(strict, "SpacetimeDB call failed")
}
