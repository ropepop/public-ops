package main

import "os/exec"

func transport(name string, args ...string) *exec.Cmd {
	return exec.Command(name, args...)
}
