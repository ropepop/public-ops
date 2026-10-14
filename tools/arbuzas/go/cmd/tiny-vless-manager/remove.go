package main

import (
	"errors"
	"os"
	"path/filepath"
	"strings"
	"syscall"
)

func removeDirectory(path string) error {
	parentName, leaf := filepath.Split(strings.TrimRight(path, "/"))
	if parentName == "" {
		parentName = "."
	}
	if leaf == "" {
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
		parentFile, err := parent.Open(".")
		if err != nil {
			return err
		}
		defer parentFile.Close()
		return unlinkFileAt(int(parentFile.Fd()), leaf)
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
	opened, err := root.Open(".")
	if err != nil {
		return err
	}
	defer opened.Close()
	first, err := directory.Stat()
	if err != nil {
		return err
	}
	second, err := opened.Stat()
	if err != nil {
		return err
	}
	if !os.SameFile(first, second) {
		return errors.New("release directory changed during removal")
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
