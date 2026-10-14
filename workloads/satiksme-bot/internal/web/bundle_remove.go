package web

import (
	"errors"
	"os"
	"strings"
	"syscall"
)

func removeDirectory(path string) error {
	parentName, leaf := ".", path
	if slash := strings.LastIndex(path, "/"); slash >= 0 {
		parentName, leaf = path[:slash], path[slash+1:]
		if parentName == "" {
			parentName = "/"
		}
	}
	if leaf == "" || leaf == "." || leaf == ".." {
		return syscall.EINVAL
	}
	parent, err := os.OpenRoot(parentName)
	if err != nil {
		return err
	}
	defer parent.Close()
	info, err := parent.Lstat(leaf)
	if err != nil {
		return err
	}
	if info.Mode()&os.ModeSymlink != 0 {
		return parent.Remove(leaf)
	}
	directory, err := parent.OpenFile(leaf, os.O_RDONLY|syscall.O_DIRECTORY|syscall.O_NOFOLLOW, 0)
	if err != nil {
		return err
	}
	defer directory.Close()
	root, err := parent.OpenRoot(leaf)
	if err != nil {
		return err
	}
	defer root.Close()
	first, err := directory.Stat()
	if err != nil {
		return err
	}
	second, err := root.Stat(".")
	if err != nil {
		return err
	}
	if !os.SameFile(first, second) {
		return errors.New("bundle directory changed during removal")
	}
	entries, err := directory.ReadDir(-1)
	if err != nil {
		return err
	}
	for _, entry := range entries {
		if err := root.RemoveAll(entry.Name()); err != nil {
			return err
		}
	}
	parentFile, err := parent.Open(".")
	if err != nil {
		return err
	}
	defer parentFile.Close()
	return unlinkDirectory(int(parentFile.Fd()), leaf)
}
