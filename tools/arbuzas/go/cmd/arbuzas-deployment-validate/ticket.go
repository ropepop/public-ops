package main

import (
	"bytes"
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"regexp"
	"runtime"
	"strconv"
	"strings"
	"time"

	"github.com/ropepop/ops/tools/example.invalid/internal/configutil"
)

type ticketWorkload struct {
	compose                                []string
	environment, active, port, host, train string
	failed                                 bool
}

func ticketOutput(name string, args ...string) ([]byte, bool) {
	runtime.LockOSThread()
	defer runtime.UnlockOSThread()
	output, err := transport(name, args...).Output()
	if err != nil {
		if status, ok := err.(*exec.ExitError); ok {
			fmt.Fprintf(os.Stderr, "Ticket validation %s exited %d\n", name, status.ExitCode())
		} else {
			fmt.Fprintf(os.Stderr, "Ticket validation could not run %s\n", name)
		}
	}
	return output, err == nil
}

func (v *ticketWorkload) output(args ...string) ([]byte, bool) {
	return ticketOutput("docker", append(append([]string{}, v.compose...), args...)...)
}

func (v *ticketWorkload) exec(service, script string) ([]byte, bool) {
	return v.output("exec", "-T", service, "sh", "-lc", script)
}

func (v *ticketWorkload) diagnostics(services []string) {
	commands := [][]string{{"ps"}}
	for _, service := range services {
		commands = append(commands, []string{"logs", "--tail=80", service})
	}
	for _, args := range commands {
		if args[0] == "logs" {
			fmt.Fprintln(os.Stderr, "--- logs: "+args[2]+" ---")
		}
		runtime.LockOSThread()
		command := transport("docker", append(append([]string{}, v.compose...), args...)...)
		command.Stdout, command.Stderr = os.Stderr, os.Stderr
		_ = command.Run()
		runtime.UnlockOSThread()
	}
}

func (v *ticketWorkload) probe(label string, retry bool, services []string, check func() bool) {
	fmt.Println("Validate: " + label)
	deadline := time.Now().Add(90 * time.Second)
	for {
		if check() {
			return
		}
		if !retry || !time.Now().Before(deadline) {
			break
		}
		time.Sleep(5 * time.Second)
	}
	fmt.Fprintln(os.Stderr, "Validation failed: "+label)
	v.failed = true
	v.diagnostics(services)
}

func (v *ticketWorkload) environmentValues() (map[string]string, string, bool) {
	values := map[string]string{}
	metadata, err := os.Lstat(v.environment)
	if err != nil || !metadata.Mode().IsRegular() {
		return values, "", false
	}
	raw, err := configutil.ReadText(v.environment)
	for _, line := range strings.Split(raw, "\n") {
		if key, value, ok := strings.Cut(line, "="); ok {
			values[key] = value
		}
	}
	return values, raw, err == nil
}

func (v *ticketWorkload) running(services []string) bool {
	ready := func() (bool, bool) {
		raw, ok := v.output("ps", "--services", "--status", "running")
		if !ok {
			return false, false
		}
		running := strings.Fields(string(raw))
		for _, service := range services {
			found := false
			for _, name := range running {
				found = found || name == service
			}
			if !found {
				return false, true
			}
		}
		return true, true
	}
	deadline := time.Now().Add(180 * time.Second)
	for time.Now().Before(deadline) {
		isReady, ok := ready()
		if !ok {
			return false
		}
		if isReady {
			break
		}
		time.Sleep(5 * time.Second)
	}
	readyNow, ok := ready()
	return readyNow && ok
}

func (v *ticketWorkload) viewer(release string) bool {
	path := filepath.Join(release, "workloads/ticket-remote/internal/web/static/app.js")
	metadata, err := os.Lstat(path)
	if err != nil || !metadata.Mode().IsRegular() {
		return false
	}
	app, err := os.ReadFile(path)
	if err != nil || len(app) == 0 {
		return false
	}
	binary, ok := v.output("exec", "-T", "ticket_remote", "cat", "/usr/local/bin/ticket-remote")
	if !ok {
		return false
	}
	for _, marker := range []string{"claim-dialog", "confirmClaim", "mozBrightness", "AmbientLightSensor", "screen.brightness", "setBrightness", "ticket_remote_spacetime_token", "ticket_remote_pkce", "send({ type: 'tap', x: options.tap.x", "snapTarget: 'control_code_button'", "type: 'quick_claim_tap'", "runControlMutation", "claimControl()", "releaseControl(", "revokeControl(", "inputQueueLimit = 30", "inputDrainDelayMs = 35", "generate_control_code", "navigator.wakeLock.request", "requestFullscreen", "toolbarCollapseAnchorPx", "gesturechange", "dblclick"} {
		if bytes.Contains(binary, []byte(marker)) {
			return false
		}
	}
	for _, marker := range []string{"RTCPeerConnection", "webrtc_ice_config", "webrtcVideo", "iceTransportPolicy", "Savieno WebRTC video", "TURN", "legacy_frame_in_tsf2_stream", "version: 'legacy'", "configuredFrameEnvelope", "|| 'legacy'"} {
		if bytes.Contains(app, []byte(marker)) {
			return false
		}
	}
	for _, route := range []string{"request", "close"} {
		// The retired API is proved over HTTP; compiler output need not retain its literals.
		script := `if command -v curl >/dev/null; then curl -sS -o /dev/null -w "%{http_code}" -X POST "http://127.0.0.1:9338/api/v1/control-code/` + route + `"; else headers=$(wget -S -O /dev/null --post-data="" "http://127.0.0.1:9338/api/v1/control-code/` + route + `" 2>&1) || true; printf "%s\n" "$headers" | sed -n "s/^[[:space:]]*HTTP\/[^ ]*[[:space:]]\([0-9][0-9][0-9]\).*/\1/p" | tail -1; fi`
		status, ok := v.exec("ticket_remote", script)
		if !ok || strings.TrimRight(string(status), "\n") != "410" {
			return false
		}
	}
	for _, marker := range []string{"control_code_request", "requestControlCode", "--ticket-viewport-height", "touch-action: pan-y", "VideoDecoder", "EncodedVideoChunk", "tsf3"} {
		if !bytes.Contains(binary, []byte(marker)) {
			return false
		}
	}
	return true
}

func runTicketWorkload(args []string) {
	require(len(args) == 7, "ticket-workload requires release, environment, active backend, port, Ticket host, Train host and preview bit")
	port, err := strconv.Atoi(args[3])
	require(err == nil && port > 0 && port <= 65535 && filepath.IsAbs(args[0]) && filepath.IsAbs(args[1]) && filepath.IsAbs(args[2]) && (args[6] == "0" || args[6] == "1"), "invalid Ticket workload inputs")
	v := ticketWorkload{compose: []string{"compose", "--project-name", "example.invalid", "--env-file", filepath.Join(args[0], "release.env"), "-f", filepath.Join(args[0], "infra/example.invalid/docker/compose.yml")}, environment: args[1], active: args[2], port: args[3], host: args[4], train: args[5]}
	services := []string{"ticket_phone_bridge", "ticket_remote_spacetime_sidecar", "ticket_remote", "ticket_remote_tunnel"}
	declared, ok := v.output("config", "--services")
	if !ok {
		fmt.Fprintln(os.Stderr, "Validation failed: Ticket Compose service discovery")
		v.diagnostics([]string{"ticket_remote"})
		require(false, "Ticket Compose service discovery failed")
	}
	hdr := false
	for _, service := range strings.Split(string(declared), "\n") {
		hdr = hdr || service == "ticket_hdr_transformer"
	}
	if hdr {
		services = append(services, "ticket_hdr_transformer")
	}
	if args[6] == "1" {
		checked(os.Setenv("COMPOSE_PROFILES", "tuvuma-preview"))
	}
	v.probe("expected services running", false, services, func() bool { return v.running(services) })
	execCheck := func(service, script string) func() bool {
		return func() bool { _, ok := v.exec(service, script); return ok }
	}
	v.probe("ticket-phone-bridge local health", true, services, execCheck("ticket_phone_bridge", `/usr/local/bin/ticket-phone-bridge-health >/dev/null 2>/dev/null`))
	v.probe("ticket-remote direct bridge health", true, []string{"ticket_phone_bridge", "ticket_remote"}, execCheck("ticket_remote", `if command -v curl >/dev/null; then curl -fsS http://ticket_phone_bridge:9388/api/v1/health >/dev/null; else wget -q -T 8 -O /dev/null http://ticket_phone_bridge:9388/api/v1/health; fi`))
	v.probe("ticket-remote Spacetime sidecar health", true, []string{"ticket_remote_spacetime_sidecar", "ticket_remote"}, execCheck("ticket_remote_spacetime_sidecar", `if command -v node >/dev/null; then node -e 'fetch("http://127.0.0.1:9346/healthz",{signal:AbortSignal.timeout(8000),redirect:"manual"}).then(r=>{if(!r.ok)throw Error();return r.json()}).then(b=>{if(b.status!=="ok")throw Error()}).catch(()=>process.exit(1))'; else curl -fsS http://127.0.0.1:9346/healthz | grep -F '"status":"ok"' >/dev/null; fi`))
	if hdr {
		v.probe("ticket HDR transformer health", true, []string{"ticket_hdr_transformer", "ticket_remote"}, execCheck("ticket_hdr_transformer", `curl -fsS http://127.0.0.1:9352/healthz | grep -F '"output":"jpeg-iso-21496-gainmap"' >/dev/null`))
	} else {
		v.probe("retired Ticket HDR transformer is absent", false, []string{"ticket_remote"}, func() bool {
			out, ok := ticketOutput("docker", "ps", "-aq", "--filter", "label=com.docker.compose.project=example.invalid", "--filter", "label=com.docker.compose.service=ticket_hdr_transformer")
			return ok && len(bytes.TrimRight(out, "\n")) == 0
		})
	}
	localHealth := `if command -v curl >/dev/null; then curl -fsS http://127.0.0.1:` + v.port + `/api/v1/livez >/dev/null; else wget -q -T 8 -O /dev/null http://127.0.0.1:` + v.port + `/api/v1/livez; fi`
	v.probe("ticket-remote local health", true, services, execCheck("ticket_remote", localHealth))
	v.probe("ticket-remote production state backend", true, []string{"ticket_remote"}, func() bool {
		env, _, ok := v.environmentValues()
		backend := env["TICKET_REMOTE_STATE_BACKEND"]
		return ok && (backend == "" || backend == "spacetime" || backend == "spacetimedb") && execCheck("ticket_remote", `test "${TICKET_REMOTE_PRODUCTION}" = true && case "${TICKET_REMOTE_STATE_BACKEND}" in spacetime|spacetimedb) exit 0 ;; *) exit 1 ;; esac`)()
	})
	v.probe("ticket-remote public container secrets scoped", true, []string{"ticket_remote"}, execCheck("ticket_remote", `test ! -e /root/.android/adbkey && test ! -e /root/.android/adbkey.pub && test ! -e /root/.android/adb_known_hosts.pb && test ! -d /etc/example.invalid/secrets && test -d /run/secrets/ticket-remote`))
	v.probe("ticket-remote active configured backend", true, services, func() bool {
		metadata, err := os.Lstat(v.active)
		if err != nil && !os.IsNotExist(err) || err == nil && !metadata.Mode().IsRegular() {
			return false
		}
		raw, err := os.ReadFile(v.active)
		if err != nil && !os.IsNotExist(err) {
			return false
		}
		active := ""
		pattern := regexp.MustCompile(`.*"backendId"[[:space:]]*:[[:space:]]*"([^"]*)".*`)
		for _, line := range strings.Split(string(raw), "\n") {
			if match := pattern.FindStringSubmatch(line); match != nil {
				active = match[1]
				break
			}
		}
		return (active == "" || active == "pixel") && execCheck("ticket_remote", `test "${TICKET_REMOTE_PHONE_BACKEND_ID}" = pixel && test "${TICKET_REMOTE_PHONE_BASE_URL}" = "http://ticket_phone_bridge:9388" && { `+localHealth+`; }`)()
	})
	v.probe("ticket-remote public login shell", true, services, func() bool {
		out, ok := ticketOutput("curl", "-sS", "-o", "/dev/null", "-w", "%{http_code}", "https://"+v.host+"/")
		code := strings.TrimRight(string(out), "\n")
		return ok && (code == "200" || code == "302")
	})
	v.probe("ticket-remote public HTTP redirects to HTTPS", true, []string{"ticket_remote", "ticket_remote_tunnel"}, func() bool {
		out, ok := ticketOutput("curl", "-sS", "-o", "/dev/null", "-w", "%{http_code} %{redirect_url}", "http://"+v.host+"/")
		return ok && (strings.HasPrefix(string(out), "301 https://"+v.host+"/") || strings.HasPrefix(string(out), "308 https://"+v.host+"/"))
	})
	v.probe("ticket-remote public safety headers", true, []string{"ticket_remote", "ticket_remote_tunnel"}, func() bool {
		out, ok := ticketOutput("curl", "-fsSI", "https://"+v.host+"/")
		for _, header := range []string{"strict-transport-security:", "content-security-policy:", "x-frame-options:", "x-content-type-options:"} {
			ok = ok && strings.Contains(strings.ToLower(string(out)), header)
		}
		return ok
	})
	v.probe("ticket-remote auth configured", true, []string{"ticket_remote"}, func() bool {
		env, raw, ok := v.environmentValues()
		has := func(key string) bool {
			for _, line := range strings.Split(raw, "\n") {
				if strings.HasPrefix(line, key+"=") && len(line) > len(key)+1 {
					return true
				}
			}
			return false
		}
		switch env["TICKET_REMOTE_AUTH_MODE"] {
		case "", "spacetime", "spacetimeauth", "oidc":
			return ok && has("TICKET_REMOTE_SPACETIME_AUTH_CLIENT_ID") && has("TICKET_REMOTE_SESSION_SIGNING_KEY")
		case "cloudflare", "cloudflare-access", "cf-access":
			return ok && has("TICKET_REMOTE_CF_ACCESS_TEAM_DOMAIN") && has("TICKET_REMOTE_CF_ACCESS_AUDIENCE")
		}
		return false
	})
	v.probe("ticket-remote runtime OIDC issuer", true, []string{"ticket_remote"}, func() bool {
		env, _, ok := v.environmentValues()
		if !ok {
			return false
		}
		if backend := env["TICKET_REMOTE_STATE_BACKEND"]; backend != "" && backend != "spacetime" {
			return true
		}
		expected := "https://" + v.train + "/oidc"
		if env["TICKET_REMOTE_SPACETIME_OIDC_ISSUER"] != expected {
			return false
		}
		body, ok := ticketOutput("curl", "-fsS", expected+"/.well-known/openid-configuration")
		if !ok || !bytes.Contains(body, []byte(`"issuer":"`+expected+`"`)) || !bytes.Contains(body, []byte(`"jwks_uri":"`+expected+`/jwks.json"`)) {
			return false
		}
		jwks, ok := ticketOutput("curl", "-fsS", expected+"/jwks.json")
		return ok && bytes.Contains(jwks, []byte(`"keys"`))
	})
	v.probe("ticket-remote stale viewer code absent", false, []string{"ticket_remote"}, func() bool { return v.viewer(args[0]) })
	require(!v.failed, "Ticket workload validation failed")
}
