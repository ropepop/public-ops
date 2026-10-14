// Complete configuration files replace their previous version in the same directory.
package configutil

import (
	"crypto/rand"
	"encoding/hex"
	"fmt"
	"io"
	"os"
	"path/filepath"
	"unicode/utf8"
)

func ReadText(path string) (string, error) {
	data, err := os.ReadFile(path)
	if err != nil {
		return "", err
	}
	if !utf8.Valid(data) {
		return "", fmt.Errorf("stream did not contain valid UTF-8")
	}
	return string(data), nil
}

func AtomicWrite(path string, content []byte, mode *os.FileMode, owner *[2]int) error {
	var file *os.File
	var err error
	directory, leaf := filepath.Split(path)
	for {
		var random [8]byte
		if _, err = rand.Read(random[:]); err != nil {
			return err
		}
		name := directory + "." + leaf + "." + hex.EncodeToString(random[:])
		initial := os.FileMode(0o600)
		if mode == nil {
			initial = 0o666
		} // Let the kernel apply the caller's umask.
		file, err = os.OpenFile(name, os.O_RDWR|os.O_CREATE|os.O_EXCL, initial)
		if os.IsExist(err) {
			continue
		}
		if err != nil {
			return err
		}
		break
	}
	defer file.Close()
	defer os.Remove(file.Name())
	final := os.FileMode(0)
	if mode != nil {
		final = *mode
	} else {
		info, err := file.Stat()
		if err != nil {
			return err
		}
		final = info.Mode()
	}
	if err := file.Chmod(0o600); err != nil {
		return err
	}
	if n, err := file.Write(content); err != nil {
		return err
	} else if n != len(content) {
		return io.ErrShortWrite
	}
	if owner != nil {
		if err := file.Chown(owner[0], owner[1]); err != nil {
			return err
		}
	}
	if err := file.Chmod(final); err != nil {
		return err
	}
	if err := file.Sync(); err != nil {
		return err
	}
	return os.Rename(file.Name(), path)
}
