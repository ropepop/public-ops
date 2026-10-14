package main

import (
	"bytes"
	"os/exec"
	"runtime"
	"syscall"
	"time"
	"unicode/utf8"
)

func command(argv []string, capture, check bool, seconds int) string {
	cmd := exec.Command(argv[0], argv[1:]...)
	cmd.SysProcAttr = processAttributes()
	var stdout bytes.Buffer
	if capture {
		cmd.Stdout = &stdout
	}
	// Linux parent-death delivery belongs to the creating thread until Wait.
	runtime.LockOSThread()
	defer runtime.UnlockOSThread()
	if err := cmd.Start(); err != nil {
		panic(failure("command_unavailable"))
	}
	done := make(chan error, 1)
	go func() { done <- cmd.Wait() }()
	timer := time.NewTimer(time.Duration(seconds) * time.Second)
	defer timer.Stop()
	var err error
	select {
	case err = <-done:
	case <-timer.C:
		_ = syscall.Kill(-cmd.Process.Pid, syscall.SIGKILL)
		<-done
		panic(failure("command_unavailable"))
	}
	if check && err != nil {
		panic(failure("command_failed"))
	}
	require(utf8.Valid(stdout.Bytes()), "command_unavailable")
	return stdout.String()
}
func run(argv ...string)           { command(argv, false, true, 120) }
func output(argv ...string) string { return command(argv, true, true, 120) }
func succeeds(argv ...string) bool { return attempt(func() { command(argv, false, true, 30) }) == "" }
