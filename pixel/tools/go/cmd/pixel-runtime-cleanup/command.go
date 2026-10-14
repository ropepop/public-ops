package main

import (
	"bytes"
	"os"
	"os/exec"
	"os/signal"
	"runtime"
	"strings"
	"sync/atomic"
	"syscall"
	"time"
	"unicode/utf8"
)

var interrupted atomic.Int32

func installSignals() {
	interrupts := make(chan os.Signal, 1)
	signal.Notify(interrupts, syscall.SIGHUP, syscall.SIGINT, syscall.SIGTERM)
	// Rust's root owner ignores SIGPIPE and keeps its rollback/report decisions.
	signal.Ignore(syscall.SIGPIPE)
	go func() {
		for sig := range interrupts {
			interrupted.Store(int32(sig.(syscall.Signal)))
		}
	}()
}

// Platform tools supply effects; callers own targets and transitions.
func commandCode(args []string, output *os.File, cancellable, inheritError bool) (int, []byte) {
	if cancellable && interrupted.Load() != 0 {
		return 1, nil
	}
	// A Linux parent-death signal belongs to the thread that starts the child.
	runtime.LockOSThread()
	defer runtime.UnlockOSThread()
	command := exec.Command(args[0], args[1:]...)
	configureChild(command)
	if inheritError {
		command.Stderr = os.Stderr
	}
	var capture bytes.Buffer
	if output != nil {
		command.Stdout = output
	} else {
		command.Stdout = &capture
	}
	if command.Start() != nil {
		return 127, nil
	}
	done := make(chan error, 1)
	go func() { done <- command.Wait() }()
	ticker := time.NewTicker(10 * time.Millisecond)
	defer ticker.Stop()
	code := 1
waiting:
	for {
		select {
		case err := <-done:
			if err == nil {
				code = 0
			} else if status, ok := err.(*exec.ExitError); ok && status.ExitCode() >= 0 {
				code = status.ExitCode()
			}
			break waiting
		case <-ticker.C:
			if cancellable && interrupted.Load() != 0 {
				_ = command.Process.Signal(syscall.SIGTERM)
				timeout := time.NewTimer(500 * time.Millisecond)
				select {
				case <-done:
					timeout.Stop()
				case <-timeout.C:
					_ = command.Process.Kill()
					<-done
				}
				break waiting
			}
		}
	}
	return code, capture.Bytes()
}

func effect(args []string, cancellable bool) bool {
	code, _ := commandCode(args, nil, cancellable, false)
	return code == 0
}

func variable(key, fallback string) string {
	if value := os.Getenv(key); value != "" && utf8.ValidString(value) {
		return value
	}
	return fallback
}

func readTextFile(path string) string {
	raw, err := os.ReadFile(path)
	if err != nil || !utf8.Valid(raw) {
		return ""
	}
	return string(raw)
}

func joined(root, name string) string {
	if root == "" || strings.HasPrefix(name, "/") {
		return name
	}
	if strings.HasSuffix(root, "/") {
		return root + name
	}
	return root + "/" + name
}

func parentPath(path string) string {
	path = strings.TrimRight(path, "/")
	index := strings.LastIndexByte(path, '/')
	if index == 0 {
		return "/"
	}
	if index < 0 {
		return ""
	}
	return path[:index]
}

func exists(path string) bool {
	_, err := os.Stat(path)
	return err == nil
}

func regular(path string) bool {
	info, err := os.Stat(path)
	return err == nil && info.Mode().IsRegular()
}

func lossy(raw []byte) string { return strings.ToValidUTF8(string(raw), "\ufffd") }

func wholeNumber(value string) bool {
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
