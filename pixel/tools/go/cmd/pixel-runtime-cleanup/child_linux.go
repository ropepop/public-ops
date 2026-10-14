//go:build linux || android

package main

import (
	"os/exec"
	"syscall"
)

func configureChild(command *exec.Cmd) {
	// Keep the executor's group so cancellation includes its shell descendants.
	command.SysProcAttr = &syscall.SysProcAttr{Pdeathsig: syscall.SIGTERM}
}
