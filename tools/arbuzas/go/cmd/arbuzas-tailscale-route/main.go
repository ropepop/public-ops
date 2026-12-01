// Decisions for the existing Tailscale publication and rollback adapters.
package main

import (
	"fmt"
	"io"
	"os"
	"strconv"
	"strings"

	"github.com/exampleowner/ops/tools/example.invalid/internal/configutil"
)

const usage = "arbuzas-tailscale-route classify|exact|absent PORT HOST TARGET FILE; pre|post|remove SERVICE PORT HOST TARGET BEFORE AFTER [OWNED]"

type routeError string

func require(ok bool, message string) {
	if !ok {
		panic(routeError(message))
	}
}

func load(path string) map[string]any {
	var raw []byte
	var err error
	if path == "-" {
		raw, err = io.ReadAll(os.Stdin)
	} else {
		raw, err = os.ReadFile(path)
	}
	require(err == nil, "cannot read Tailscale Serve JSON")
	value, err := configutil.DecodeJSON(raw)
	require(err == nil, "invalid Tailscale Serve JSON")
	doc, ok := value.(map[string]any)
	require(ok, "invalid Tailscale Serve document")
	for _, key := range []string{"TCP", "Web"} {
		if v, exists := doc[key]; exists {
			_, ok := v.(map[string]any)
			require(ok, "invalid Tailscale Serve "+key+" map")
		}
	}
	return doc
}

func entries(doc map[string]any, key string) map[string]any {
	rows, _ := doc[key].(map[string]any)
	return rows
}
func isPort(key, port string) bool {
	parts := strings.Split(key, ":")
	return parts[len(parts)-1] == port
}
func view(doc map[string]any, port string) any {
	web := map[string]any{}
	for key, v := range entries(doc, "Web") {
		if isPort(key, port) {
			web[key] = v
		}
	}
	return map[string]any{"tcp": entries(doc, "TCP")[port], "web": web}
}
func others(doc map[string]any, port string) any {
	other, tcp, web := map[string]any{}, map[string]any{}, map[string]any{}
	for k, v := range doc {
		if k != "TCP" && k != "Web" {
			other[k] = v
		}
	}
	for k, v := range entries(doc, "TCP") {
		if k != port {
			tcp[k] = v
		}
	}
	for k, v := range entries(doc, "Web") {
		if !isPort(k, port) {
			web[k] = v
		}
	}
	return map[string]any{"other": other, "tcp": tcp, "web": web}
}
func absent(doc map[string]any, port string) bool {
	return configutil.Equal(view(doc, port), map[string]any{"tcp": nil, "web": map[string]any{}})
}
func proxy(doc map[string]any, port, host string) any {
	return configutil.Get(doc, "Web", host+":"+port, "Handlers", "/", "Proxy")
}
func state(doc map[string]any, port, host, target string) string {
	if absent(doc, port) {
		return "absent"
	}
	web := configutil.Get(view(doc, port), "web").(map[string]any)
	if configutil.Equal(entries(doc, "TCP")[port], map[string]any{"HTTPS": true}) && len(web) == 1 && proxy(doc, port, host) == target {
		return "exact"
	}
	return "conflict"
}
func portValue(value string) bool {
	value = strings.TrimPrefix(value, "+")
	if value == "" {
		return false
	}
	for _, c := range []byte(value) {
		if c < '0' || c > '9' {
			return false
		}
	}
	n, err := strconv.ParseUint(value, 10, 16)
	return err == nil && n > 0
}

func run(args []string) {
	if len(args) > 0 && args[0] == "--help" {
		fmt.Println(usage)
		return
	}
	require(len(args) >= 5, "usage: "+usage)
	command := args[0]
	checking := command == "pre" || command == "post" || command == "remove" || command == "validate"
	start, want := 1, 5
	if checking {
		start, want = 2, 7
	}
	if command == "remove" {
		want++
	}
	require(len(args) == want, "invalid Tailscale route arguments")
	port, host, target := args[start], args[start+1], args[start+2]
	require(portValue(port), "invalid Tailscale port")
	validHost := host != ""
	for _, c := range []byte(host) {
		if !(c >= 'a' && c <= 'z' || c >= 'A' && c <= 'Z' || c >= '0' && c <= '9' || c == '.' || c == '-') {
			validHost = false
		}
	}
	require(validHost, "invalid Tailscale hostname")
	require(strings.HasPrefix(target, "http://127.0.0.1:") && portValue(strings.TrimPrefix(target, "http://127.0.0.1:")), "invalid loopback target")
	before := load(args[start+3])
	if !checking {
		state := state(before, port, host, target)
		switch command {
		case "classify":
			fmt.Println(state)
		case "exact":
			require(state == "exact", "Tailscale route is not the exact managed route")
		case "absent":
			require(state == "absent", "Tailscale route is not absent")
		default:
			require(false, "unknown Tailscale route command")
		}
		return
	}
	service := args[1]
	require(service == "qbittorrent" || service == "jellyfin", "unknown Tailscale route service")
	if command == "validate" {
		require(!absent(before, "10000"), "existing Tailscale Serve HTTPS :10000 is missing")
		if service == "jellyfin" {
			existing := args[start+4]
			require(port != "443" && port != "10000" && port != existing, "Jellyfin uses a forbidden or occupied Tailscale port")
			require(!absent(before, existing), "existing qBittorrent Tailscale route is missing")
			require(state(before, port, host, target) == "exact", "Jellyfin Tailscale route is not the exact managed HTTPS route")
		} else {
			require(configutil.Get(before, "TCP", port, "HTTPS") == true && proxy(before, port, host) == target, "qBittorrent Tailscale HTTPS route does not match the expected target")
		}
		return
	}
	after := load(args[start+4])
	if service == "jellyfin" {
		require(configutil.Equal(others(before, port), others(after, port)), "a non-target Tailscale Serve route changed")
	} else {
		require(configutil.Equal(view(before, "10000"), view(after, "10000")), "Tailscale Serve :10000 changed")
	}
	switch command {
	case "pre":
		if service == "qbittorrent" {
			require(!absent(after, "10000"), "the existing HTTPS :10000 service is missing")
		}
		require(configutil.Equal(view(before, port), view(after, port)), "target Tailscale Serve route changed during preflight")
		require(state(after, port, host, target) != "conflict", "refusing to overwrite conflicting Tailscale Serve route")
	case "post":
		if service == "jellyfin" {
			require(state(after, port, host, target) == "exact", "Jellyfin Tailscale route is not the exact managed HTTPS route")
		} else {
			require(configutil.Get(after, "TCP", port, "HTTPS") == true && proxy(after, port, host) == target, "qBittorrent Tailscale HTTPS route does not match the expected target")
		}
	case "remove":
		owned := args[start+5]
		require(owned == "0" || owned == "1", "invalid route ownership")
		if owned == "1" {
			require(state(after, port, host, target) == "absent", "Tailscale route remained after rollback")
		} else {
			require(configutil.Equal(view(before, port), view(after, port)), "Tailscale route changed during ownership-preserving rollback")
		}
	}
}

func main() {
	defer func() {
		if value := recover(); value != nil {
			if err, ok := value.(routeError); ok {
				fmt.Fprintln(os.Stderr, string(err))
				os.Exit(1)
			}
			panic(value)
		}
	}()
	run(os.Args[1:])
}
