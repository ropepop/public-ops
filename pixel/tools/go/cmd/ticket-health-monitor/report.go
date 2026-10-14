package main

import (
	"encoding/json"
	"os"
	"path/filepath"
	"sort"
	"strings"
	"syscall"
)

func atomicWrite(path string, value any) error {
	parent := filepath.Dir(path)
	if err := os.MkdirAll(parent, 0755); err != nil {
		return err
	}
	if err := os.Chmod(parent, 0755); err != nil {
		return err
	}
	staging, err := os.CreateTemp(parent, "."+filepath.Base(path)+".*.tmp")
	if err != nil {
		return err
	}
	name := staging.Name()
	defer func() { staging.Close(); os.Remove(name) }()
	encoder := json.NewEncoder(staging)
	encoder.SetEscapeHTML(false)
	encoder.SetIndent("", "  ")
	if err = encoder.Encode(value); err != nil {
		return err
	}
	if err = staging.Sync(); err != nil {
		return err
	}
	if err = staging.Chmod(0644); err != nil {
		return err
	}
	if err = staging.Close(); err != nil {
		return err
	}
	return os.Rename(name, path)
}
func managedName(name string) bool {
	return len(name) == 16 && name[8] == 'T' && name[15] == 'Z' && digits(name[:8]) && digits(name[9:15])
}
func pruneEvidence(root string, maximum int) error {
	if _, err := os.Stat(root); os.IsNotExist(err) {
		return nil
	}
	entries, err := os.ReadDir(root)
	if err != nil {
		return err
	}
	directories := []string{}
	for _, entry := range entries {
		path := filepath.Join(root, entry.Name())
		info, err := os.Stat(path)
		if err != nil || !info.IsDir() || !managedName(entry.Name()) {
			continue
		}
		contents, err := os.ReadDir(path)
		if err != nil {
			return err
		}
		summary, summaryErr := os.Stat(filepath.Join(path, "summary.json"))
		if len(contents) == 1 && summaryErr == nil && summary.Mode().IsRegular() {
			directories = append(directories, path)
		}
	}
	sort.Sort(sort.Reverse(sort.StringSlice(directories)))
	for i := maximum; i < len(directories); i++ {
		if err = syscall.Unlink(filepath.Join(directories[i], "summary.json")); err != nil {
			return err
		}
		if err = syscall.Rmdir(directories[i]); err != nil {
			return err
		}
	}
	return nil
}
func writeReport(report object, output, evidence string, maximum int) error {
	if contains("degraded blocked", str(report["status"])) {
		stamp := strings.NewReplacer("-", "", ":", "").Replace(str(report["timestamp"]))
		directory := filepath.Join(evidence, stamp)
		if err := os.MkdirAll(directory, 0755); err != nil {
			return err
		}
		if err := os.Chmod(evidence, 0755); err != nil {
			return err
		}
		if err := os.Chmod(directory, 0755); err != nil {
			return err
		}
		report["evidence_directory"] = directory
		if err := atomicWrite(filepath.Join(directory, "summary.json"), report); err != nil {
			return err
		}
	}
	if err := pruneEvidence(evidence, maximum); err != nil {
		return err
	}
	return atomicWrite(output, report)
}
