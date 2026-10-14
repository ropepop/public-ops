package main

import (
	"bytes"
	"fmt"
	"os"
	"strconv"
	"strings"
	"syscall"
)

const orchestratorApp = "lv.jolkins.pixelorchestrator"

func lifecycleCommand(values []string, inheritError bool) (int, []byte) {
	return commandCode(values, nil, true, inheritError)
}

func lifecycleEffect(values []string) bool {
	code, _ := lifecycleCommand(values, false)
	return code == 0
}

func lifecycleText(values []string) string {
	_, output := lifecycleCommand(values, false)
	return strings.ReplaceAll(strings.TrimRight(lossy(output), "\n"), "\r", "")
}

func pause(duration string) { lifecycleEffect([]string{"sleep", duration}) }

func number(key string, fallback uint64) uint64 {
	value := variable(key, strconv.FormatUint(fallback, 10))
	parsed, err := strconv.ParseUint(value, 10, 64)
	if wholeNumber(value) && err == nil {
		return parsed
	}
	return fallback
}

func fail(message string) int {
	fmt.Fprintln(os.Stderr, message)
	return 1
}

func fiveAttempts(seconds uint64) uint64 {
	if seconds > ^uint64(0)/5 {
		return ^uint64(0)
	}
	return seconds * 5
}

type ticketRuntime struct{ base, conf, runtime, health string }

func loadTicketRuntime() *ticketRuntime {
	stack := variable("PIXEL_STACK_ROOT", "/data/local/pixel-stack")
	base := joined(stack, "apps/ticket-screen")
	owner := &ticketRuntime{base, joined(stack, "conf/apps/ticket-screen.env"), joined(base, "env/ticket-screen.env"), variable("PIXEL_TICKET_HEALTH_BIN", joined(stack, "bin/pixel-ticket-health.sh"))}
	code, output := lifecycleCommand([]string{"sh", "-c", "set -eu; set -a; for file do if [ -r \"$file\" ]; then . \"$file\"; fi; done; env -0", "ticket-env", owner.conf, owner.runtime}, true)
	if code != 0 {
		return nil
	}
	// Existing POSIX env values stay in this private pipe, never a report.
	for _, row := range bytes.Split(output, []byte{0}) {
		if index := bytes.IndexByte(row, '='); index >= 0 {
			if os.Setenv(string(row[:index]), string(row[index+1:])) != nil {
				return nil
			}
		}
	}
	return owner
}

func (owner *ticketRuntime) ready(deep bool) bool {
	file, err := os.Open(owner.health)
	if err != nil {
		return false
	}
	file.Close()
	arguments := []string{"sh", owner.health}
	if deep {
		arguments = append(arguments, "--deep")
	}
	return lifecycleEffect(arguments)
}

func (owner *ticketRuntime) inputsCurrent() bool {
	if !regular(owner.conf) {
		return true
	}
	a, ae := os.ReadFile(owner.conf)
	b, be := os.ReadFile(owner.runtime)
	return ae == nil && be == nil && bytes.Equal(a, b)
}

func (owner *ticketRuntime) openUI() {
	switch variable("TICKET_SCREEN_OPEN_ORCHESTRATOR_ON_START", "0") {
	case "1", "true", "TRUE", "yes", "YES", "on", "ON":
		lifecycleEffect([]string{"am", "start", "-n", orchestratorApp + "/.app.MainActivity"})
	}
}

func (owner *ticketRuntime) waitReady(seconds uint64, deep bool) bool {
	for range fiveAttempts(seconds) {
		if interrupted.Load() != 0 {
			return false
		}
		if owner.ready(deep) {
			return true
		}
		pause("0.2")
	}
	return false
}

func (owner *ticketRuntime) start(force, deep bool) int {
	if !force && owner.ready(deep) && owner.inputsCurrent() {
		owner.openUI()
		return 0
	}
	for _, name := range []string{"run", "logs", "state", "env"} {
		if os.MkdirAll(joined(owner.base, name), 0777) != nil {
			return 1
		}
	}
	lifecycleEffect([]string{"chcon", "u:object_r:shell_data_file:s0", owner.base, joined(owner.base, "run"), joined(owner.base, "logs"), joined(owner.base, "state"), joined(owner.base, "env")})
	lock := acquireLifecycleLock(owner.base, number("TICKET_SCREEN_START_LOCK_WAIT_SECONDS", 10))
	if lock == nil {
		if !force && owner.waitReady(1, deep) {
			return 0
		}
		return fail("ticket start/stop is active but Ticket did not become ready")
	}
	defer lock.release()
	if !force && owner.ready(deep) && owner.inputsCurrent() {
		owner.openUI()
		return 0
	}
	if !regular(owner.runtime) && regular(owner.conf) {
		if !lifecycleEffect([]string{"cp", owner.conf, owner.runtime}) || !lifecycleEffect([]string{"chmod", "600", owner.runtime}) {
			return 1
		}
		lifecycleEffect([]string{"chcon", "u:object_r:shell_data_file:s0", owner.runtime})
	}
	code, _ := lifecycleCommand([]string{"am", "start-foreground-service", "-n", orchestratorApp + "/.app.SupervisorService", "-a", "lv.jolkins.pixelorchestrator.action.TICKET_START_SERVER", "--es", "orchestrator_action", "ticket_start_server"}, true)
	if code != 0 {
		return code
	}
	owner.openUI()
	if owner.waitReady(number("TICKET_SCREEN_START_TIMEOUT_SECONDS", 15), deep) {
		return 0
	}
	return fail("Ticket did not become ready")
}

func (owner *ticketRuntime) listening() bool {
	port := variable("TICKET_SCREEN_PORT", "9388")
	_, raw := lifecycleCommand([]string{"ss", "-ltn"}, false)
	for _, line := range strings.Split(lossy(raw), "\n") {
		for _, field := range strings.Fields(line) {
			if strings.HasSuffix(field, ":"+port) || strings.HasSuffix(field, "."+port) {
				return true
			}
		}
	}
	return false
}

func (owner *ticketRuntime) serviceActive() bool {
	code, raw := lifecycleCommand([]string{"dumpsys", "activity", "services", orchestratorApp + "/.app.ticket.TicketStreamService"}, false)
	return code != 0 || bytes.Contains(raw, []byte("TicketStreamService"))
}

func (owner *ticketRuntime) stop(deep bool) int {
	if os.MkdirAll(joined(owner.base, "run"), 0777) != nil {
		return 1
	}
	lock := acquireLifecycleLock(owner.base, number("TICKET_SCREEN_STOP_LOCK_WAIT_SECONDS", 10))
	if lock == nil {
		return fail("ticket start/stop lock remained active")
	}
	defer lock.release()
	lifecycleEffect([]string{"am", "start-foreground-service", "-n", orchestratorApp + "/.app.SupervisorService", "-a", "lv.jolkins.pixelorchestrator.action.TICKET_STOP_SERVER", "--es", "orchestrator_action", "ticket_stop_server"})
	for range 25 {
		if !owner.listening() || interrupted.Load() != 0 {
			break
		}
		pause("0.2")
	}
	if owner.listening() && deep {
		lifecycleEffect([]string{"am", "force-stop", orchestratorApp})
		pause("0.2")
	}
	if owner.listening() {
		return fail("Ticket runtime did not stop cleanly")
	}
	for range number("TICKET_SCREEN_STOP_SERVICE_WAIT_ATTEMPTS", 100) {
		if !owner.serviceActive() || interrupted.Load() != 0 {
			break
		}
		pause("0.2")
	}
	if owner.serviceActive() {
		return fail("Ticket service did not quiesce; secure capture saved state was not touched")
	}
	if owner.restore() {
		return 0
	}
	return fail("Ticket secure capture settings were not exactly restored; saved state was retained")
}

func (owner *ticketRuntime) restore() bool {
	if interrupted.Load() != 0 {
		return false
	}
	record := joined(owner.base, "state/ro-debuggable-before-ticket")
	debug := func() string { return lifecycleText([]string{"getprop", "ro.debuggable"}) }
	secure := func() string { return lifecycleText([]string{"settings", "get", "secure", "disable_secure_windows"}) }
	validDebug := func(value string) bool { return value == "0" || value == "1" }
	validSecure := func(value string) bool { return value == "0" || value == "1" || value == "null" }
	if !exists(record) {
		d, s := debug(), secure()
		if !validDebug(d) || !validSecure(s) {
			return false
		}
		if s != "1" {
			return true
		}
		lifecycleEffect([]string{"settings", "put", "secure", "disable_secure_windows", "0"})
		lifecycleEffect([]string{"resetprop", "ro.debuggable", "0"})
		currentDebug, currentSecure := debug(), secure()
		return currentDebug == "0" && currentSecure == "0"
	}
	raw, err := os.ReadFile(record)
	if err != nil {
		return false
	}
	lines := strings.Split(lossy(raw), "\n")
	savedDebug := strings.ReplaceAll(lines[0], "\r", "")
	savedSecure := ""
	if len(lines) > 1 {
		savedSecure = strings.ReplaceAll(lines[1], "\r", "")
	}
	if !validDebug(savedDebug) {
		return false
	}
	if savedSecure == "" {
		savedSecure = "0"
		temporary := fmt.Sprintf("%s.tmp.%d", record, os.Getpid())
		if os.WriteFile(temporary, []byte(savedDebug+"\n"+savedSecure+"\n"), 0666) != nil {
			return false
		}
		lifecycleEffect([]string{"chmod", "600", temporary})
		if !lifecycleEffect([]string{"mv", temporary, record}) {
			lifecycleEffect([]string{"rm", "-f", temporary})
			return false
		}
	} else if !validSecure(savedSecure) {
		return false
	}
	if savedSecure == "null" {
		lifecycleEffect([]string{"settings", "delete", "secure", "disable_secure_windows"})
	} else {
		lifecycleEffect([]string{"settings", "put", "secure", "disable_secure_windows", savedSecure})
	}
	lifecycleEffect([]string{"resetprop", "ro.debuggable", savedDebug})
	currentDebug, currentSecure := debug(), secure()
	return currentDebug == savedDebug && currentSecure == savedSecure && lifecycleEffect([]string{"rm", "-f", record}) && !exists(record)
}

type lifecycleLock struct{ directory, owner string }

func acquireLifecycleLock(base string, seconds uint64) *lifecycleLock {
	directory := joined(base, "run/ticket-screen-start-stop.lock")
	lock := &lifecycleLock{directory, joined(directory, "owner.pid")}
	attempts := fiveAttempts(seconds)
	if attempts == 0 {
		attempts = 1
	}
	for range attempts {
		if interrupted.Load() != 0 {
			return nil
		}
		if os.Mkdir(lock.directory, 0777) != nil {
			pause("0.1")
			before := lock.readOwner()
			if lock.active(before) || before != lock.readOwner() || !lifecycleEffect([]string{"rm", "-f", lock.owner}) || syscall.Rmdir(lock.directory) != nil || os.Mkdir(lock.directory, 0777) != nil {
				pause("0.2")
				continue
			}
		}
		if os.WriteFile(lock.owner, []byte(strconv.Itoa(os.Getpid())+"\n"), 0666) != nil {
			syscall.Rmdir(lock.directory)
			return nil
		}
		return lock
	}
	return nil
}

func (lock *lifecycleLock) readOwner() string {
	return strings.Split(readTextFile(lock.owner), "\n")[0]
}

func lifecycleAlive(pid string) bool {
	return wholeNumber(pid) && lifecycleEffect([]string{"sh", "-c", "kill -0 \"$1\"", "ticket-owner", pid})
}

func (lock *lifecycleLock) active(pid string) bool {
	if !lifecycleAlive(pid) {
		return false
	}
	cmdline := joined(joined(variable("TICKET_LOCK_PROC_ROOT", "/proc"), pid), "cmdline")
	if !lifecycleEffect([]string{"sh", "-c", "test -r \"$1\"", "ticket-owner", cmdline}) {
		return true
	}
	code, raw := lifecycleCommand([]string{variable("TICKET_LOCK_TIMEOUT_BIN", "timeout"), "1", "sh", "-c", "tr '\\000' ' ' < \"$1\"", "ticket-owner", cmdline}, false)
	if code != 0 {
		return lifecycleAlive(pid)
	}
	command := lossy(raw)
	return strings.Contains(command, "pixel-ticket-start.sh") || strings.Contains(command, "pixel-ticket-stop.sh")
}

func (lock *lifecycleLock) release() {
	if lock.readOwner() == strconv.Itoa(os.Getpid()) {
		code, _ := commandCode([]string{"rm", "-f", lock.owner}, nil, false, false)
		if code == 0 {
			syscall.Rmdir(lock.directory)
		}
	}
}

func available(tool string) bool {
	return lifecycleEffect([]string{"sh", "-c", "command -v \"$1\" >/dev/null", "ticket-tool", tool})
}

func (owner *ticketRuntime) healthCode() int {
	port := variable("TICKET_SCREEN_PORT", "9388")
	numeric, err := strconv.ParseUint(port, 10, 32)
	if !wholeNumber(port) || err != nil || numeric < 1 || numeric > 65535 {
		return 1
	}
	if available("curl") {
		if lifecycleText([]string{"curl", "-sS", "-o", "/dev/null", "-w", "%{http_code}", "--connect-timeout", "1", "--max-time", "1", "http://127.0.0.1:" + port + "/api/v1/health"}) == "200" {
			return 0
		}
		return 1
	}
	if available("nc") {
		prefix := ""
		if available("timeout") {
			prefix = "timeout 2 "
		}
		response := lifecycleText([]string{"sh", "-c", "printf 'GET /api/v1/health HTTP/1.1\\r\\nHost: 127.0.0.1\\r\\nConnection: close\\r\\n\\r\\n' | " + prefix + "nc -w 1 127.0.0.1 \"$1\"", "ticket-http", port})
		first := strings.Split(response, "\n")[0]
		if strings.HasPrefix(first, "HTTP/") && strings.Contains(first, " 200 ") {
			return 0
		}
		return 1
	}
	if available("ss") && owner.listening() {
		return 0
	}
	return 1
}

func lifecycleMain(mode string) int {
	installSignals()
	force, deep := false, false
	action := strings.TrimSuffix(strings.TrimPrefix(mode, "pixel-ticket-"), ".sh")
	for _, argument := range os.Args[2:] {
		switch {
		case argument == "--force" && action == "start":
			force = true
		case argument == "--deep" || argument == "--full":
			deep = true
			if action == "start" {
				force = true
			}
		default:
			fmt.Fprintf(os.Stderr, "unsupported ticket %s argument: %s\n", action, argument)
			return 2
		}
	}
	owner := loadTicketRuntime()
	if owner == nil {
		return 1
	}
	code := 0
	switch action {
	case "start":
		code = owner.start(force, deep)
	case "stop":
		code = owner.stop(deep)
	default:
		code = owner.healthCode()
	}
	if interrupted.Load() != 0 {
		return 143
	}
	return code
}
