package main

import (
	"syscall"
	"unsafe"
)

// Darwin SDK: SYS_unlinkat=472, AT_REMOVEDIR=0x80.
func unlinkDirectory(parent int, name string) error {
	p, err := syscall.BytePtrFromString(name)
	if err != nil {
		return err
	}
	_, _, errno := syscall.Syscall(472, uintptr(parent), uintptr(unsafe.Pointer(p)), 0x80)
	if errno != 0 {
		return errno
	}
	return nil
}

func unlinkFileAt(parent int, name string) error {
	p, err := syscall.BytePtrFromString(name)
	if err != nil {
		return err
	}
	_, _, errno := syscall.Syscall(472, uintptr(parent), uintptr(unsafe.Pointer(p)), 0)
	if errno != 0 {
		return errno
	}
	return nil
}
