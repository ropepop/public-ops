package main

import (
	"encoding/binary"
	"syscall"
	"unsafe"
)

func childAttributes() *syscall.SysProcAttr { return &syscall.SysProcAttr{Setpgid: true} }
func ended(pid int) (bool, error) {
	var info [128]byte
	_, _, errno := syscall.Syscall6(syscall.SYS_WAITID, 1, uintptr(pid), uintptr(unsafe.Pointer(&info[0])), 0x20|4|1, 0, 0)
	if errno == syscall.EINTR {
		return false, nil
	}
	if errno != 0 {
		return false, errno
	}
	return binary.NativeEndian.Uint32(info[12:16]) != 0, nil
}
