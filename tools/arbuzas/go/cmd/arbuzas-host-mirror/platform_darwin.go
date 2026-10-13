package main

import (
	"fmt"
	"os"
	"syscall"
	"time"
	"unsafe"
)

func accessTime(meta os.FileInfo) time.Time {
	st := meta.Sys().(*syscall.Stat_t)
	return time.Unix(st.Atimespec.Sec, st.Atimespec.Nsec)
}
func exchangeDirectories(from, to string) error {
	a, err := syscall.BytePtrFromString(from)
	if err != nil {
		return err
	}
	b, err := syscall.BytePtrFromString(to)
	if err != nil {
		return err
	}
	// Darwin renameatx_np(488), AT_FDCWD(-2), RENAME_SWAP(2).
	fd := int64(-2)
	_, _, errno := syscall.Syscall6(488, uintptr(fd), uintptr(unsafe.Pointer(a)), uintptr(fd), uintptr(unsafe.Pointer(b)), 2, 0)
	if errno != 0 {
		return fmt.Errorf("atomic mirror publication failed; previous mirror retained: %s", ioError(errno))
	}
	return nil
}
