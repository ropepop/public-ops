package main

import (
	"crypto/sha256"
	"fmt"
	"io"
	"os"
	"path/filepath"
	"sort"
	"unicode/utf8"
)

var roots = []string{
	"infra/example.invalid/docker", "infra/example.invalid/qbittorrent", "infra/example.invalid/jellyfin", "infra/example.invalid/media-sftp", "infra/example.invalid/tiny-vless",
	"tools/example.invalid", "workloads/shared-go", "workloads/shared-web", "workloads/train-bot",
	"workloads/satiksme-bot", "workloads/ticket-remote", "workloads/qbittorrent-housekeeper", "workloads/tuvuma",
}

type entry struct{ path, digest string }

func collect(root, directory string, entries *[]entry) error {
	// Like the existing owner, skip unreadable scans and nested directory links.
	children, _ := os.ReadDir(directory)
	for _, child := range children {
		path := filepath.Join(directory, child.Name())
		metadata, err := os.Stat(path)
		if err == nil && metadata.Mode().IsRegular() {
			file, err := os.Open(path)
			if err != nil {
				return err
			}
			digest := sha256.New()
			_, err = io.CopyBuffer(digest, file, make([]byte, 64*1024))
			file.Close()
			if err != nil {
				return err
			}
			relative, err := filepath.Rel(root, path)
			if err != nil {
				return err
			}
			if !utf8.ValidString(relative) {
				return fmt.Errorf("release path is not UTF-8")
			}
			*entries = append(*entries, entry{relative, fmt.Sprintf("%x", digest.Sum(nil))})
		} else if child.IsDir() {
			if err := collect(root, path, entries); err != nil {
				return err
			}
		}
	}
	return nil
}

func sourceHash(root string) (string, error) {
	var entries []entry
	for _, included := range roots {
		if err := collect(root, filepath.Join(root, included), &entries); err != nil {
			return "", err
		}
	}
	sort.Slice(entries, func(i, j int) bool { return entries[i].path < entries[j].path })
	manifest := sha256.New()
	fmt.Fprint(manifest, "arbuzas-release-source-v1\n")
	for _, entry := range entries {
		fmt.Fprintf(manifest, "%s  %s\n", entry.digest, entry.path)
	}
	return fmt.Sprintf("%x", manifest.Sum(nil)), nil
}

const usage = "Usage: arbuzas-release-source RELEASE_DIRECTORY"

func main() {
	args := os.Args[1:]
	if len(args) == 1 && (args[0] == "--help" || args[0] == "-h") {
		fmt.Println(usage + "\nPrint the staged release's arbuzas-release-source-v1 SHA-256.")
		return
	}
	if len(args) != 1 {
		fmt.Fprintln(os.Stderr, usage)
		os.Exit(2)
	}
	root := args[0]
	if root == "" {
		root = "."
	}
	hash, err := sourceHash(root)
	if err == nil {
		_, err = fmt.Fprintln(os.Stdout, hash)
	}
	if err != nil {
		fmt.Fprintln(os.Stderr, "release source:", err)
		os.Exit(1)
	}
}
