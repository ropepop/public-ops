// Existing qBittorrent guards; the image launcher still executes upstream /init.
package main

import (
	"bytes"
	"errors"
	"fmt"
	"os"
	"strings"
	"syscall"
)

func diagnostic(parts ...string) { fmt.Fprintln(os.Stderr, strings.Join(parts, "")) }

func guard() int {
	const marker = "/downloads/.arbuzas-qbittorrent-volume"
	info, err := os.Stat(marker)
	link, linkErr := os.Lstat(marker)
	if err != nil || !info.Mode().IsRegular() || linkErr == nil && link.Mode()&os.ModeSymlink != 0 {
		diagnostic("Refusing to start qBittorrent: the capped /downloads volume marker is missing or invalid: ", marker)
		return 78
	}
	if syscall.Access("/init", 1) != nil {
		diagnostic("Refusing to start qBittorrent: the LinuxServer /init program is unavailable.")
		return 70
	}
	return 0
}

func nonempty(args []string, index int, fallback string) string {
	if index < len(args) && args[index] != "" {
		return args[index]
	}
	return fallback
}

func health(args []string) int {
	root, expected := nonempty(args, 0, "/sys/fs/cgroup"), nonempty(args, 1, "805306368")
	for _, file := range []string{"memory.max", "memory.swap.max", "memory.events"} {
		path := root + "/" + file
		if syscall.Access(path, 4) != nil {
			diagnostic("qBittorrent memory health: unreadable ", path)
			return 1
		}
	}
	for _, check := range [][2]string{{expected, "memory.max"}, {"0", "memory.swap.max"}, {"oom 0", "memory.events"}, {"oom_kill 0", "memory.events"}} {
		path := root + "/" + check[1]
		data, err := os.ReadFile(path)
		if err != nil {
			var errno syscall.Errno
			if !errors.As(err, &errno) {
				errno = syscall.EIO
			}
			message := errno.Error()
			if message != "" {
				message = strings.ToUpper(message[:1]) + message[1:]
			}
			diagnostic("grep: ", path, ": ", message)
			data = nil
		}
		matched := false
		for _, pattern := range strings.Split(check[0], "\n") {
			for _, line := range bytes.SplitAfter(data, []byte{'\n'}) {
				if len(line) == 0 {
					continue
				}
				if bytes.Equal(bytes.TrimSuffix(line, []byte{'\n'}), []byte(pattern)) {
					matched = true
					break
				}
			}
			if matched {
				break
			}
		}
		if !matched {
			diagnostic("qBittorrent memory health: expected '", check[0], "' in ", path)
			return 1
		}
	}
	return 0
}

func main() {
	args := os.Args[1:]
	status := 2
	if len(args) > 0 && args[0] == "entrypoint-guard" {
		status = guard()
	} else if len(args) > 0 && args[0] == "memory-health" {
		status = health(args[1:])
	} else {
		diagnostic("usage: arbuzas-qbittorrent-runtime entrypoint-guard | memory-health [cgroup-root] [memory-max]")
	}
	os.Exit(status)
}
