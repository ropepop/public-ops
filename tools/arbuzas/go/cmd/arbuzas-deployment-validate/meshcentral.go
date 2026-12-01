package main

import (
	"os"
	"path/filepath"
	"strings"
	"syscall"
)

func runMeshcentralState() {
	for _, path := range []string{
		"/etc/example.invalid/env/meshcentral.env",
		"/etc/example.invalid/env/meshcentral-config.json",
		"/etc/example.invalid/secrets/meshcentral/cloudflare-api-token",
		"/etc/example.invalid/secrets/meshcentral/webserver-cert-private.key",
	} {
		info := platformLstat(path)
		stat := info.Sys().(*syscall.Stat_t)
		require(info.Mode().IsRegular() && stat.Mode&07777 == 0600, "unsafe MeshCentral private file: "+path)
		require(stat.Uid == 0 && stat.Gid == 0, "unsafe MeshCentral private ownership: "+path)
	}
	var walk func(string)
	walk = func(path string) {
		info := platformLstat(path)
		require(info.Mode()&os.ModeSymlink == 0, "unsafe MeshCentral state link: "+path)
		mode := uint32(0)
		if info.IsDir() {
			mode = 0700
		} else if info.Mode().IsRegular() {
			mode = 0600
		} else {
			require(false, "unsafe MeshCentral state object: "+path)
		}
		stat := info.Sys().(*syscall.Stat_t)
		require(uint32(stat.Mode)&07777 == mode && stat.Uid == 0 && stat.Gid == 0, "unsafe MeshCentral state metadata: "+path)
		if info.IsDir() {
			children, err := os.ReadDir(path)
			require(err == nil, platformError(err))
			for _, child := range children {
				walk(filepath.Join(path, child.Name()))
			}
		}
	}
	for _, path := range []string{"/srv/example.invalid/meshcentral/data", "/srv/example.invalid/meshcentral/files", "/srv/example.invalid/meshcentral/web", "/srv/example.invalid/meshcentral/backups"} {
		walk(path)
	}
	config := load("/etc/example.invalid/env/meshcentral-config.json")
	settings := get(config, "settings")
	domain := get(get(config, "domains"), "")
	passwords := get(domain, "passwordRequirements")
	for _, field := range []struct {
		key      string
		expected any
	}{
		{"tlsOffload", false}, {"allowFraming", false}, {"allowLoginToken", false}, {"sessionTime", 60},
		{"maxInvalidLogin", map[string]any{"time": 10, "count": 5, "coolofftime": 30}},
		{"maxInvalid2fa", map[string]any{"time": 10, "count": 5, "coolofftime": 30}},
	} {
		actual := get(settings, field.key)
		require(equal(actual, field.expected), "MeshCentral setting "+field.key+" is "+py(actual, true)+", expected "+py(field.expected, true))
	}
	require(get(domain, "newAccounts") == false && equal(get(domain, "userSessionIdleTimeout"), 30), "MeshCentral account or idle-session policy is unsafe")
	require(equal(get(passwords, "min"), 14) && get(passwords, "banCommonPasswords") != true, "MeshCentral password policy is unsafe")
	require(get(passwords, "loginTokens") == false && get(passwords, "force2factor") == false, "MeshCentral login-token or optional-MFA policy is unsafe")
	require(get(passwords, "otp2factor") == true, "MeshCentral TOTP enrollment is disabled")
}

func runMeshcentralInspect(path, port, expected, legacy string) {
	container := first(load(path))
	host, config := get(container, "HostConfig"), get(container, "Config")
	require(get(config, "User") == "0:0", "MeshCentral runs as "+py(get(config, "User"), true)+", expected explicit root")
	image, ok := get(config, "Image").(string)
	approved := legacy == "0" && regex(`^example.invalid/meshcentral-1\.3\.1-node24\.22\.1:[A-Za-z0-9._-]+$`).MatchString(expected)
	approved = approved || legacy == "1" && expected == "ghcr.io/ylianst/meshcentral:1.2.6-slim@sha256:48f9cb31bd1e9209b043f30c2a70a0eac1595d330b1a71ab04551eefc03347e3"
	require(ok && approved && image == expected, "MeshCentral image differs from its retained release model")
	objectEqual(get(config, "Entrypoint"), []any{"/bin/bash", "-lc", "umask 077; exec /bin/bash /opt/meshcentral/entrypoint.sh"}, "MeshCentral private-file umask entrypoint is missing")
	require(get(host, "ReadonlyRootfs") == true && get(host, "Privileged") == false, "MeshCentral root filesystem or privilege policy is unsafe")
	objectEqual(get(host, "CapDrop"), []any{"ALL"}, "MeshCentral capability policy is unsafe")
	require(contains(get(host, "SecurityOpt"), "no-new-privileges:true"), "MeshCentral no-new-privileges is missing: "+py(get(host, "SecurityOpt"), true))
	objectEqual(get(host, "PidsLimit"), 256, "MeshCentral process limit is unsafe")
	log := get(host, "LogConfig")
	require(get(log, "Type") == "local" && equal(get(log, "Config"), map[string]any{"max-file": "3", "max-size": "10m"}), "MeshCentral logging is not bounded: "+py(log, true))
	tmpfs := get(host, "Tmpfs")
	safeTmpfs := setEqual(keys(tmpfs), set("/tmp"))
	flags, stringFlags := get(tmpfs, "/tmp").(string)
	for _, wanted := range []string{"rw", "noexec", "nosuid", "nodev"} {
		found := false
		for _, flag := range strings.Split(flags, ",") {
			if flag == wanted {
				found = true
			}
		}
		safeTmpfs = safeTmpfs && stringFlags && found
	}
	require(safeTmpfs, "MeshCentral tmpfs policy is unsafe: "+py(tmpfs, true))
	mounted := map[string]any{}
	for _, mount := range items(defaultValue(container, "Mounts", []any{})) {
		mounted[text(get(mount, "Destination"))] = []any{get(mount, "Source"), get(mount, "RW")}
	}
	objectEqual(mounted, map[string]any{
		"/opt/meshcentral/meshcentral-data":                            []any{"/srv/example.invalid/meshcentral/data", true},
		"/opt/meshcentral/meshcentral-files":                           []any{"/srv/example.invalid/meshcentral/files", true},
		"/opt/meshcentral/meshcentral-web":                             []any{"/srv/example.invalid/meshcentral/web", true},
		"/opt/meshcentral/meshcentral-backups":                         []any{"/srv/example.invalid/meshcentral/backups", true},
		"/opt/meshcentral/meshcentral-data/config.json":                []any{"/etc/example.invalid/env/meshcentral-config.json", false},
		"/opt/meshcentral/meshcentral-data/webserver-cert-public.crt":  []any{"/etc/example.invalid/secrets/meshcentral/webserver-cert-public.crt", false},
		"/opt/meshcentral/meshcentral-data/webserver-cert-private.key": []any{"/etc/example.invalid/secrets/meshcentral/webserver-cert-private.key", false},
	}, "unexpected MeshCentral mounts")
	network := get(container, "NetworkSettings")
	networks := keys(defaultValue(network, "Networks", map[string]any{}))
	require(setEqual(networks, set("arbuzas_meshcentral_private")), "unexpected MeshCentral networks: "+py(platformSortedKeys(networks), true))
	published := map[string]any{}
	ports := get(network, "Ports")
	if truth(ports) {
		for key, value := range entries(ports) {
			if truth(value) {
				published[key] = value
			}
		}
	}
	web := published["28443/tcp"]
	delete(published, "28443/tcp")
	safeWeb := truth(web)
	if safeWeb {
		for _, value := range items(web) {
			if get(value, "HostPort") != port {
				safeWeb = false
			}
		}
	}
	require(safeWeb, "unexpected MeshCentral HTTPS publishing: "+py(web, true))
	require(len(published) == 0, "MeshCentral publishes unexpected host ports: "+py(published, true))
}
