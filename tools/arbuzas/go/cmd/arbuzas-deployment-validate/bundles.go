package main

import (
	"bytes"
	"encoding/json"
	"fmt"
	"io"
	"os"
	"path/filepath"
	"strconv"
	"strings"
	"syscall"
	"unicode/utf8"
)

func safeBundleDirectory(path string) bool {
	for parent := path; ; parent = filepath.Dir(parent) {
		m, e := os.Lstat(parent)
		if e == nil {
			require(m.IsDir() && m.Mode()&os.ModeSymlink == 0, "unsafe bundle directory: "+parent)
		} else if !os.IsNotExist(e) {
			require(false, "read bundle directory "+parent+": "+e.Error())
		}
		if filepath.Dir(parent) == parent {
			break
		}
	}
	m, e := os.Stat(path)
	return e == nil && m.IsDir()
}
func bundleDirectories(root string) []string {
	if !safeBundleDirectory(root) {
		return nil
	}
	children, e := os.ReadDir(root)
	require(e == nil, fmt.Sprintf("read bundle versions: %v", e))
	out := []string{}
	for _, child := range children {
		require(child.Type()&os.ModeSymlink == 0, "unsafe bundle version link: "+filepath.Join(root, child.Name()))
		if child.IsDir() {
			out = append(out, filepath.Join(root, child.Name()))
		}
	}
	return out
}
func sameInode(a, b os.FileInfo) bool {
	x, y := a.Sys().(*syscall.Stat_t), b.Sys().(*syscall.Stat_t)
	return x.Dev == y.Dev && x.Ino == y.Ino
}
func publicationLock(root string) *os.File {
	path := filepath.Join(root, ".bundle-publication.lock")
	file, e := os.OpenFile(path, os.O_RDWR|os.O_CREATE|os.O_EXCL, 0644)
	if e == nil {
		checked(file.Chmod(0644))
	} else if os.IsExist(e) {
		metadata, e := os.Lstat(path)
		checked(e)
		require(metadata.Mode().IsRegular(), "unsafe bundle publication lock")
		fd, e := syscall.Open(path, syscall.O_RDONLY|syscall.O_NOFOLLOW|syscall.O_NONBLOCK, 0)
		checked(e)
		file = os.NewFile(uintptr(fd), path)
		opened, e := file.Stat()
		checked(e)
		require(opened.Mode().IsRegular() && sameInode(metadata, opened), "bundle publication lock changed")
	} else {
		checked(e)
	}
	checked(syscall.Flock(int(file.Fd()), syscall.LOCK_EX))
	current, e := os.Lstat(path)
	checked(e)
	opened, e := file.Stat()
	checked(e)
	require(current.Mode().IsRegular() && sameInode(current, opened), "bundle publication lock changed")
	return file
}
func cleanupBundle(workload, root string) {
	name := workload + "_bot"
	versions := root
	if workload == "satiksme" {
		versions = filepath.Join(root, "bundles")
	}
	if !safeBundleDirectory(root) {
		fmt.Printf("public bundle cleanup target=%s result=skipped reason=missing-active-no-versions\n", name)
		return
	}
	var lock *os.File
	func() {
		defer func() {
			if v := recover(); v != nil {
				if e, ok := v.(validationError); ok {
					panic(validationError("acquire bundle cleanup lock: " + string(e)))
				}
				panic(v)
			}
		}()
		lock = publicationLock(root)
	}()
	defer lock.Close()
	active := filepath.Join(root, "active.json")
	meta, e := os.Lstat(active)
	absent := ""
	if os.IsNotExist(e) {
		absent = "missing"
	} else {
		require(e == nil, fmt.Sprintf("public bundle cleanup target=%s failed to read active version: %v", name, e))
		require(meta.Mode().IsRegular(), "public bundle cleanup target="+name+" failed: unsafe active pointer")
	}
	dirs := bundleDirectories(versions)
	raw := []byte{}
	version := ""
	if absent == "" {
		raw, e = os.ReadFile(active)
		require(e == nil, fmt.Sprintf("public bundle cleanup target=%s failed to read active version: %v", name, e))
		require(utf8.Valid(raw), "public bundle cleanup target="+name+" failed to read active version: invalid UTF-8")
		require(jsonBoundaryOffset(raw) < 0, "public bundle cleanup target="+name+" failed to read active version: invalid JSON")
		var value any
		decoder := json.NewDecoder(bytes.NewReader(raw))
		decoder.UseNumber()
		e = decoder.Decode(&value)
		require(e == nil, fmt.Sprintf("public bundle cleanup target=%s failed to read active version: %v", name, e))
		require(validJSONNumbers(value), "public bundle cleanup target="+name+" failed to read active version: number out of range")
		var extra any
		e = decoder.Decode(&extra)
		require(e == io.EOF, "public bundle cleanup target="+name+" failed to read active version: trailing characters")
		object, ok := value.(map[string]any)
		require(ok, "public bundle cleanup target="+name+" failed to read active version: not an object")
		if v, ok := object["version"]; ok {
			switch v := v.(type) {
			case string:
				version = strings.TrimSpace(v)
			case nil, bool, json.Number:
				version = py(v, false)
			default:
				require(false, "public bundle cleanup target="+name+" failed: invalid active version")
			}
		}
	}
	if version == "" {
		reason := absent
		if reason == "" {
			reason = "empty"
		}
		if len(dirs) > 0 {
			names := []string{}
			for _, path := range dirs {
				if len(names) == 5 {
					break
				}
				names = append(names, strconv.Quote(filepath.Base(path)))
			}
			require(false, fmt.Sprintf("public bundle cleanup target=%s failed: %s active while version dirs exist: [%s]", name, reason, strings.Join(names, ", ")))
		}
		fmt.Printf("public bundle cleanup target=%s result=skipped reason=%s-active-no-versions\n", name, reason)
		return
	}
	require(version != "." && version != ".." && !strings.Contains(version, "/"), "public bundle cleanup target="+name+" failed: invalid active version")
	if !safeBundleDirectory(versions) {
		fmt.Printf("public bundle cleanup target=%s result=skipped reason=missing-version-root\n", name)
		return
	}
	require(safeBundleDirectory(filepath.Join(versions, version)), "public bundle cleanup target="+name+" failed: active version directory is missing: "+version)
	removed := 0
	for _, path := range dirs {
		if filepath.Base(path) == version {
			continue
		}
		meta, e := os.Lstat(active)
		require(e == nil, fmt.Sprintf("read active pointer: %v", e))
		current, e := os.ReadFile(active)
		require(e == nil, fmt.Sprintf("read active pointer: %v", e))
		require(meta.Mode().IsRegular() && bytes.Equal(current, raw), "public bundle cleanup target="+name+" failed: active pointer changed during cleanup")
		safeBundleDirectory(path)
		e = os.RemoveAll(path)
		require(e == nil, fmt.Sprintf("public bundle cleanup target=%s failed to remove %s: %v", name, path, e))
		removed++
	}
	fmt.Printf("public bundle cleanup target=%s active=%s removed=%d\n", name, version, removed)
}
func runBundleCleanup(args []string) {
	require(len(args) > 0 && len(args)%2 == 0, "bundle-cleanup requires train|satiksme ABSOLUTE_ROOT pairs")
	for i := 0; i < len(args); i += 2 {
		require(set("train", "satiksme")[args[i]] && filepath.IsAbs(args[i+1]), "invalid bundle cleanup target")
	}
	for i := 0; i < len(args); i += 2 {
		cleanupBundle(args[i], args[i+1])
	}
}
