package main

import "syscall"

func processAttributes() *syscall.SysProcAttr     { return &syscall.SysProcAttr{Setsid: true} }
func httpProcessAttributes() *syscall.SysProcAttr { return nil }
