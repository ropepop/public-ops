package main

import (
	"io"
	"os"
	"os/exec"
	"strings"
	"sync/atomic"
	"syscall"
	"time"
	"unicode/utf8"
)

var interrupted atomic.Bool

type commandResult struct {
	code int
	out  string
}

func drain(input io.ReadCloser, done chan<- []byte) {
	defer input.Close()
	kept := make([]byte, 0, captureLimit)
	buffer := make([]byte, 8192)
	for {
		count, err := input.Read(buffer)
		if count > 0 {
			retained := min(count, captureLimit-len(kept))
			kept = append(kept, buffer[:retained]...)
		}
		if err != nil {
			break
		}
	}
	done <- kept
}
func decoded(raw []byte) string {
	var builder strings.Builder
	for len(raw) > 0 {
		r, size := utf8.DecodeRune(raw)
		if r == utf8.RuneError && size == 1 {
			// An incomplete valid prefix is one replacement, as in the current
			// Rust owner. Unrelated invalid bytes remain separate replacements.
			need := 0
			switch {
			case raw[0] >= 0xc2 && raw[0] <= 0xdf:
				need = 2
			case raw[0] >= 0xe0 && raw[0] <= 0xef:
				need = 3
			case raw[0] >= 0xf0 && raw[0] <= 0xf4:
				need = 4
			}
			if need > 0 {
				for size < need && size < len(raw) {
					b := raw[size]
					if b < 0x80 || b > 0xbf || size == 1 && (raw[0] == 0xe0 && b < 0xa0 || raw[0] == 0xed && b > 0x9f || raw[0] == 0xf0 && b < 0x90 || raw[0] == 0xf4 && b > 0x8f) {
						break
					}
					size++
				}
			}
		}
		builder.WriteRune(r)
		raw = raw[size:]
	}
	text := builder.String()
	if len(text) > captureLimit {
		end := captureLimit
		for end > 0 && !utf8.RuneStart(text[end]) {
			end--
		}
		text = text[:end]
	}
	return text
}
func run(args []string, timeout float64) commandResult {
	if interrupted.Load() {
		return commandResult{130, ""}
	}
	command := exec.Command(args[0], args[1:]...)
	command.Env = append(os.Environ(), "LC_ALL=C")
	command.SysProcAttr = &syscall.SysProcAttr{Setpgid: true}
	stdout, outWrite, err := os.Pipe()
	if err != nil {
		return commandResult{124, ""}
	}
	stderr, errWrite, err := os.Pipe()
	if err != nil {
		stdout.Close()
		outWrite.Close()
		return commandResult{124, ""}
	}
	command.Stdout = outWrite
	command.Stderr = errWrite
	if err = command.Start(); err != nil {
		stdout.Close()
		stderr.Close()
		outWrite.Close()
		errWrite.Close()
		return commandResult{124, ""}
	}
	outWrite.Close()
	errWrite.Close()
	pid := command.Process.Pid
	defer syscall.Kill(-pid, syscall.SIGKILL)
	outDone, errDone := make(chan []byte, 1), make(chan []byte, 1)
	go drain(stdout, outDone)
	go drain(stderr, errDone)
	// These pipes are ours rather than Cmd's: Wait must not close a pipe still
	// held by a child that outlived its parent.
	waitDone := make(chan error, 1)
	go func() { waitDone <- command.Wait() }()
	deadline := time.NewTimer(time.Duration(timeout * float64(time.Second)))
	defer deadline.Stop()
	poll := time.NewTicker(2 * time.Millisecond)
	defer poll.Stop()
	var out []byte
	waited, haveOut, haveErr := false, false, false
	code := 0
	for {
		if waited && haveOut && haveErr {
			return commandResult{code, decoded(out)}
		}
		select {
		case err := <-waitDone:
			waited = true
			waitDone = nil
			if err != nil {
				code = command.ProcessState.ExitCode()
				if code < 0 {
					code = 1
				}
			}
		case value := <-outDone:
			out = value
			haveOut = true
			outDone = nil
		case <-errDone:
			haveErr = true
			errDone = nil
		case <-deadline.C:
			return stopCommand(pid, out, outDone, waitDone)
		case <-poll.C:
			if interrupted.Load() {
				return stopCommand(pid, out, outDone, waitDone)
			}
		}
	}
}
func stopCommand(pid int, out []byte, outDone <-chan []byte, waitDone <-chan error) commandResult {
	syscall.Kill(-pid, syscall.SIGKILL)
	if waitDone != nil {
		<-waitDone
	}
	if outDone != nil {
		select {
		case out = <-outDone:
		case <-time.After(100 * time.Millisecond):
		}
	}
	code := 124
	if interrupted.Load() {
		code = 130
	}
	return commandResult{code, decoded(out)}
}
func timeout(c any, field string) float64 { value, _ := numeric(get(c, field)); return value }
func quote(value string) string {
	if value != "" && asciiAllowed(value, "_@%+=:,./-") {
		return value
	}
	return "'" + strings.ReplaceAll(value, "'", "'\"'\"'") + "'"
}
func ssh(c any, command string) commandResult {
	return run([]string{str(get(c, "binary")), "-o", "BatchMode=yes", "-o", "ConnectTimeout=" + integerText(int64(timeout(c, "connect_timeout_seconds"))), "-o", "ConnectionAttempts=1", str(get(c, "user")) + "@" + str(get(c, "host")), command}, timeout(c, "command_timeout_seconds"))
}
func adb(c any, tail ...string) commandResult {
	return run(append([]string{str(get(c, "adb_binary")), "-s", str(get(c, "serial"))}, tail...), timeout(c, "timeout_seconds"))
}
