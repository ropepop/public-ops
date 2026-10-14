// Local generated-output cleanup; no device or live-state authority.
package main

import (
	"fmt"
	"io"
	"math"
	"os"
	"os/exec"
	"path/filepath"
	"sort"
	"strconv"
	"strings"
	"syscall"
	"time"
)

func stamp() string {
	output, err := exec.Command("date", "+%Y-%m-%dT%H:%M:%S%z").Output()
	if err != nil {
		return ""
	}
	return strings.TrimSpace(strings.ToValidUTF8(string(output), "\ufffd"))
}

func write(out io.Writer, text string) {
	if _, err := io.WriteString(out, text); err != nil {
		panic("cleanup report write failed")
	}
}

func log(message string) {
	write(os.Stdout, fmt.Sprintf("[%s] cleanup_workspace: %s\n", stamp(), message))
}

func warn(message string) {
	write(os.Stderr, fmt.Sprintf("[%s] artifact retention: %s\n", stamp(), message))
}

func seconds(t time.Time) float64 {
	return float64(t.Unix()) + float64(t.Nanosecond())/1e9
}

func window(value string) (float64, error) {
	value = strings.TrimSpace(value)
	for i := range len(value) {
		if value[i] == '_' && (i == 0 || i+1 == len(value) || value[i-1] < '0' || value[i-1] > '9' || value[i+1] < '0' || value[i+1] > '9') {
			return 0, fmt.Errorf("invalid retention window")
		}
	}
	value = strings.ReplaceAll(value, "_", "")
	// Go also accepts hexadecimal floats; the existing retention input does not.
	if strings.ContainsAny(value, "xXpP") {
		return 0, fmt.Errorf("invalid retention window")
	}
	hours, err := strconv.ParseFloat(value, 64)
	if err != nil || math.IsNaN(hours) || math.IsInf(hours, 0) {
		return 0, fmt.Errorf("invalid retention window")
	}
	return hours, nil
}

func joined(root, name string) string {
	if strings.HasSuffix(root, string(os.PathSeparator)) {
		return root + name
	}
	return root + string(os.PathSeparator) + name
}

func under(path string, roots []string) bool {
	for _, root := range roots {
		if path == root || strings.HasPrefix(path, root+string(os.PathSeparator)) {
			return true
		}
	}
	return false
}

type directory struct {
	path        string
	dirs, files []string
}

// Bottom-up traversal never follows child symlinks.
func walk(root string, output *[]directory, noisy bool) {
	entries, err := os.ReadDir(root)
	if err != nil {
		if noisy {
			warn(fmt.Sprintf("unable to inspect %s: %v", root, err))
		}
		return
	}
	current := directory{path: root}
	for _, entry := range entries {
		path := joined(root, entry.Name())
		info, err := os.Stat(path)
		if err == nil && info.IsDir() {
			current.dirs = append(current.dirs, path)
			if entry.Type()&os.ModeSymlink == 0 {
				walk(path, output, noisy)
			}
		} else {
			current.files = append(current.files, path)
		}
	}
	*output = append(*output, current)
}

func old(info os.FileInfo, cutoff float64) bool { return seconds(info.ModTime()) < cutoff }

func removeFile(path string) {
	if err := syscall.Unlink(path); err != nil && !os.IsNotExist(err) {
		warn(fmt.Sprintf("failed to remove stale path %s: %v", path, err))
	}
}

func retention(roots []string, cutoff float64, protected []string) {
	for _, root := range roots {
		info, err := os.Lstat(root)
		if err != nil || info.Mode()&os.ModeSymlink != 0 {
			continue
		}
		first := []directory{}
		walk(root, &first, true)
		stale := []string{}
		for _, current := range first {
			info, err := os.Lstat(current.path)
			if err == nil && current.path != root && !under(current.path, protected) && info.IsDir() && old(info, cutoff) {
				stale = append(stale, current.path)
			}
		}
		second := []directory{}
		walk(root, &second, true)
		for _, current := range second {
			for _, path := range append(current.files, current.dirs...) {
				if under(path, protected) {
					continue
				}
				info, err := os.Lstat(path)
				if err == nil && !info.IsDir() && old(info, cutoff) {
					removeFile(path)
				} else if err != nil && !os.IsNotExist(err) {
					warn(fmt.Sprintf("unable to inspect %s: %v", path, err))
				}
			}
		}
		for _, path := range stale {
			// Remove only an empty directory; a concurrent entry remains protected.
			if err := syscall.Rmdir(path); err != nil && !os.IsNotExist(err) && err != syscall.ENOTEMPTY {
				warn(fmt.Sprintf("failed to remove stale path %s: %v", path, err))
			}
		}
	}
}

type scanResult struct {
	tracked map[string]bool
	files   map[string]uint64
	dirs    map[string]bool
}

func (s scanResult) count() int { return len(s.files) + len(s.dirs) }
func (s scanResult) bytes() uint64 {
	var total uint64
	for _, size := range s.files {
		total += size
	}
	return total
}

func scan(repo string, roots, protected []string, cutoff float64, tracked bool) (scanResult, error) {
	result := scanResult{map[string]bool{}, map[string]uint64{}, map[string]bool{}}
	for _, root := range roots {
		if tracked {
			relative, err := filepath.Rel(repo, root)
			if err != nil {
				relative = root
			}
			output, err := exec.Command("git", "-C", repo, "ls-files", "--", relative).Output()
			if err != nil {
				return result, fmt.Errorf("unable to inspect tracked generated paths: %w", err)
			}
			for _, line := range strings.Split(strings.ToValidUTF8(string(output), "\ufffd"), "\n") {
				line = strings.TrimSpace(line)
				if line != "" {
					path := joined(repo, line)
					if !under(path, protected) {
						result.tracked[path] = true
					}
				}
			}
		}
		info, err := os.Lstat(root)
		if err != nil || info.Mode()&os.ModeSymlink != 0 || !info.IsDir() {
			continue
		}
		walked := []directory{}
		walk(root, &walked, false)
		for _, current := range walked {
			if under(current.path, protected) {
				continue
			}
			paths := append([]string{}, current.files...)
			for _, path := range current.dirs {
				if info, err := os.Lstat(path); err == nil && info.Mode()&os.ModeSymlink != 0 {
					paths = append(paths, path)
				}
			}
			for _, path := range paths {
				if info, err := os.Lstat(path); !under(path, protected) && err == nil && old(info, cutoff) {
					result.files[path] = uint64(info.Size())
				}
			}
			if current.path == root {
				continue
			}
			info, err := os.Lstat(current.path)
			if err != nil || info.Mode()&os.ModeSymlink != 0 || !old(info, cutoff) {
				continue
			}
			entries, err := os.ReadDir(current.path)
			if err != nil {
				continue
			}
			removable := true
			for _, entry := range entries {
				path := joined(current.path, entry.Name())
				_, file := result.files[path]
				if entry.IsDir() {
					file = result.dirs[path]
				}
				if under(path, protected) || !file {
					removable = false
					break
				}
			}
			if removable {
				result.dirs[current.path] = true
			}
		}
	}
	return result, nil
}

func sortedKeys[V any](values map[string]V) []string {
	keys := make([]string, 0, len(values))
	for key := range values {
		keys = append(keys, key)
	}
	sort.Strings(keys)
	return keys
}

func usage(stderr bool) {
	output := io.Writer(os.Stdout)
	if stderr {
		output = os.Stderr
	}
	write(output, "Usage: cleanup_workspace.sh [--dry-run | --check]\n\nConservatively manages generated workspace garbage under approved scratch,\noutput, and artifact roots.\n\nOptions:\n  --dry-run   Report stale candidates and tracked-path violations without deleting\n  --check     Fail if stale garbage exists or tracked files appear in managed roots\n  -h, --help  Show help\n")
}

func workspace(args []string) (int, error) {
	if len(args) == 0 {
		return 0, fmt.Errorf("repository is required")
	}
	repo, err := filepath.Abs(args[0])
	if err != nil {
		return 0, err
	}
	mode := "prune"
	for _, argument := range args[1:] {
		switch argument {
		case "--dry-run":
			mode = "dry-run"
		case "--check":
			mode = "check"
		case "--help", "-h":
			usage(false)
			return 0, nil
		default:
			write(os.Stderr, "Unsupported argument: "+argument+"\n")
			usage(true)
			return 2, nil
		}
	}
	_, err = exec.Command("git", "-C", repo, "rev-parse", "--is-inside-work-tree").Output()
	if err != nil {
		if _, failed := err.(*exec.ExitError); !failed {
			return 0, fmt.Errorf("cleanup_workspace.sh requires git")
		}
		log("git metadata unavailable; skipping generated-output cleanup")
		return 0, nil
	}
	hours, configured := os.LookupEnv("PIXEL_ARTIFACT_RETENTION_HOURS")
	if !configured {
		hours = "72"
	}
	retainedHours, err := window(hours)
	if err != nil {
		return 0, err
	}
	cutoff := func() float64 { return seconds(time.Now()) - retainedHours*3600 }
	roots := []string{}
	for _, relative := range []string{".codex-tmp", "output", ".artifacts", "orchestrator/.artifacts"} {
		roots = append(roots, joined(repo, relative))
	}
	if entries, err := os.ReadDir(joined(repo, "workloads")); err == nil {
		for _, entry := range entries {
			if entry.IsDir() && entry.Type()&os.ModeSymlink == 0 {
				workload := joined(joined(repo, "workloads"), entry.Name())
				roots = append(roots, joined(workload, ".artifacts"), joined(workload, "output"))
			}
		}
	}
	protected := []string{}
	for _, relative := range []string{"ops/evidence", "state", "host-mirror", "access", ".artifacts/host-mirror", ".artifacts/evidence", ".artifacts/state", ".artifacts/access", ".artifacts/secrets", ".artifacts/recovery"} {
		protected = append(protected, joined(repo, relative))
	}
	before, err := scan(repo, roots, protected, cutoff(), true)
	if err != nil {
		return 0, err
	}
	for _, path := range sortedKeys(before.tracked) {
		log("tracked_violation path=" + path)
	}
	for _, path := range sortedKeys(before.files) {
		log(fmt.Sprintf("stale_candidate kind=file bytes=%d path=%s", before.files[path], path))
	}
	for _, path := range sortedKeys(before.dirs) {
		log("stale_candidate kind=dir bytes=0 path=" + path)
	}
	summary := fmt.Sprintf("mode=%s tracked=%d stale=%d stale_bytes=%d", mode, len(before.tracked), before.count(), before.bytes())
	if mode != "prune" {
		log(summary)
		if mode == "check" && (len(before.tracked) != 0 || before.count() != 0) {
			return 1, nil
		}
		return 0, nil
	}
	if len(before.tracked) != 0 {
		log(summary)
		log("refusing to prune managed roots while tracked-path violations exist")
		return 1, nil
	}
	if before.count() == 0 {
		log(summary)
		log("no stale generated output found")
		return 0, nil
	}
	retention(roots, cutoff(), protected)
	after, err := scan(repo, roots, protected, cutoff(), false)
	if err != nil {
		return 0, err
	}
	reclaimed := strconv.FormatUint(before.bytes()-after.bytes(), 10)
	if after.bytes() > before.bytes() {
		reclaimed = "-" + strconv.FormatUint(after.bytes()-before.bytes(), 10)
	}
	log(fmt.Sprintf("mode=%s tracked=%d stale_before=%d stale_after=%d reclaimed_bytes=%s", mode, len(before.tracked), before.count(), after.count(), reclaimed))
	if after.count() != 0 {
		log("stale generated output remains after pruning")
		return 1, nil
	}
	return 0, nil
}

func main() {
	arguments := os.Args[1:]
	code, err := 0, error(nil)
	if len(arguments) != 0 {
		switch arguments[0] {
		case "workspace":
			code, err = workspace(arguments[1:])
		case "retention":
			if len(arguments) >= 3 {
				hours, invalid := window(arguments[1])
				if invalid != nil {
					warn("invalid retention window; skipping stale artifact cleanup")
				} else {
					roots := []string{}
					for _, root := range arguments[2:] {
						if root != "" {
							roots = append(roots, root)
						}
					}
					retention(roots, seconds(time.Now())-hours*3600, nil)
				}
			}
		default:
			err = fmt.Errorf("expected workspace or retention action")
		}
	} else {
		err = fmt.Errorf("expected workspace or retention action")
	}
	if err != nil {
		write(os.Stderr, err.Error()+"\n")
		code = 2
	}
	os.Exit(code)
}
