package main

import (
	"errors"
	"os"
	"path/filepath"
	"syscall"
)

// Keep the same OS guard and inode checks used by the current publisher and cleanup owner.
func publicationLock(root string) (*os.File, error) {
	path := filepath.Join(root, ".bundle-publication.lock")
	file, err := os.OpenFile(path, os.O_RDWR|os.O_CREATE|os.O_EXCL, 0644)
	if err == nil {
		err = file.Chmod(0644)
	} else if os.IsExist(err) {
		metadata, statErr := os.Lstat(path)
		if statErr != nil {
			return nil, statErr
		}
		if !metadata.Mode().IsRegular() {
			return nil, errors.New("unsafe bundle publication lock")
		}
		fd, openErr := syscall.Open(path, syscall.O_RDONLY|syscall.O_NOFOLLOW|syscall.O_NONBLOCK, 0)
		if openErr != nil {
			return nil, openErr
		}
		file = os.NewFile(uintptr(fd), path)
		opened, statErr := file.Stat()
		if statErr != nil {
			err = statErr
		} else if !opened.Mode().IsRegular() || !os.SameFile(metadata, opened) {
			err = errors.New("bundle publication lock changed")
		} else {
			err = nil
		}
	} else {
		return nil, err
	}
	if err == nil {
		err = syscall.Flock(int(file.Fd()), syscall.LOCK_EX)
	}
	if err == nil {
		current, statErr := os.Lstat(path)
		opened, openErr := file.Stat()
		if statErr != nil {
			err = statErr
		} else if openErr != nil {
			err = openErr
		} else if !current.Mode().IsRegular() || !os.SameFile(current, opened) {
			err = errors.New("bundle publication lock changed")
		}
	}
	if err != nil {
		file.Close()
		return nil, err
	}
	return file, nil
}
