package main

import (
	"syscall"
	"unsafe"
)

// AT_REMOVEDIR rejects a replacement file at the final unlink.
func unlinkDirectory(parent int, name string) error {
	p, err := syscall.BytePtrFromString(name)
	if err != nil {
		return err
	}
	_, _, errno := syscall.Syscall(syscall.SYS_UNLINKAT, uintptr(parent), uintptr(unsafe.Pointer(p)), 0x200)
	if errno != 0 {
		return errno
	}
	return nil
}
