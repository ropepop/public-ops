package main

import (
	"errors"
	"fmt"
	"io/fs"
	"math"
	"math/big"
	"os"
	"os/exec"
	"os/user"
	"path/filepath"
	"regexp"
	"runtime"
	"sort"
	"strconv"
	"strings"
	"syscall"
	"time"
)

const help = "Prune direct child release directories under a managed local release root.\n\nOptions:\n  --releases-root PATH       Managed release root (required)\n  --protect-release-id ID    Direct child release id that must never be removed; may be repeated.\n  --max-age-hours HOURS      Maximum age (default: 72)\n  --keep-per-family COUNT    Newest releases to retain per family (default: 10)\n  --dry-run                 Report without removing directories\n  --verbose                 Report each selected release\n  -h, --help                 Show this help\n"

type options struct {
	root            string
	protected       map[string]bool
	maxAge, keep    uint64
	now             float64
	dryRun, verbose bool
}

func argumentError(message string) { fmt.Fprintln(os.Stderr, "local_release_gc: "+message); os.Exit(2) }
func fail(message string)          { fmt.Fprintln(os.Stderr, message); os.Exit(1) }
func ioError(err error) string {
	var errno syscall.Errno
	if errors.As(err, &errno) {
		text := errno.Error()
		if len(text) > 0 {
			text = strings.ToUpper(text[:1]) + text[1:]
		}
		return fmt.Sprintf("%s (os error %d)", text, errno)
	}
	return err.Error()
}

func joinPath(base, child string) string {
	if base == "" {
		return child
	}
	if child == "" {
		return base
	}
	return strings.TrimRight(base, "/") + "/" + child
}

func normalizePath(path string) string {
	absolute := strings.HasPrefix(path, "/")
	var parts []string
	for i, part := range strings.Split(path, "/") {
		if part == "" || part == "." && (i > 0 || absolute) {
			continue
		}
		parts = append(parts, part)
	}
	out := strings.Join(parts, "/")
	if absolute {
		out = "/" + out
	}
	return out
}

func ageHours(now, mtime float64) string {
	age := math.Floor((now - mtime) / 3600)
	if math.IsNaN(age) || age < 0 {
		age = 0
	}
	if math.IsInf(age, 1) {
		return "inf"
	}
	return fmt.Sprintf("%.0f", age)
}

func parseFloat(value string) (float64, error) {
	special := strings.ToLower(strings.TrimLeft(value, "+-"))
	if special == "nan" && (value == special || len(value)-len(special) <= 1) {
		return math.NaN(), nil
	}
	if !regexp.MustCompile(`^[+-]?(?:[0-9]+(?:\.[0-9]*)?|\.[0-9]+)(?:[eE][+-]?[0-9]+)?$`).MatchString(value) && special != "inf" && special != "infinity" {
		return 0, errors.New("invalid float")
	}
	parsed, err := strconv.ParseFloat(value, 64)
	if errors.Is(err, strconv.ErrRange) {
		return parsed, nil
	}
	return parsed, err
}

func expandHome(path string) string {
	if !strings.HasPrefix(path, "~") {
		return path
	}
	name, rest, _ := strings.Cut(path, "/")
	var home string
	var ok bool
	if name == "~" {
		home, ok = os.LookupEnv("HOME")
	}
	if !ok {
		var entry *user.User
		var err error
		if name == "~" {
			entry, err = user.LookupId(strconv.Itoa(os.Getuid()))
		} else {
			entry, err = user.Lookup(name[1:])
		}
		if err == nil {
			home, ok = entry.HomeDir, true
		}
		if !ok && runtime.GOOS == "darwin" {
			username := name[1:]
			if name == "~" {
				data, err := exec.Command("/usr/bin/id", "-nu", strconv.Itoa(os.Getuid())).Output()
				if err == nil {
					username = strings.TrimSpace(string(data))
				}
			}
			data, err := exec.Command("/usr/bin/dscl", ".", "-read", "/Users/"+username, "NFSHomeDirectory").Output()
			if err == nil && strings.HasPrefix(string(data), "NFSHomeDirectory:") {
				home, ok = strings.TrimSpace(strings.TrimPrefix(string(data), "NFSHomeDirectory:")), true
			}
		}
	}
	if !ok {
		fail("could not determine home directory for " + path)
	}
	return joinPath(home, strings.TrimLeft(rest, "/"))
}

func parse() options {
	o := options{protected: map[string]bool{}, maxAge: 72, keep: 10, now: float64(time.Now().UnixNano()) / 1e9}
	integer := regexp.MustCompile(`^[+-]?[0-9]+(?:_[0-9]+)*$`)
	args := os.Args[1:]
	for i := 0; i < len(args); i++ {
		raw := args[i]
		flag, value, inline := strings.Cut(raw, "=")
		if !inline {
			switch flag {
			case "-h", "--help":
				fmt.Print(help)
				os.Exit(0)
			case "--dry-run":
				o.dryRun = true
				continue
			case "--verbose":
				o.verbose = true
				continue
			}
		}
		switch flag {
		case "--releases-root", "--protect-release-id", "--max-age-hours", "--keep-per-family", "--now":
		default:
			argumentError("unrecognized argument: " + raw)
		}
		if !inline {
			if i+1 == len(args) {
				argumentError(flag + " requires a value")
			}
			i++
			value = args[i]
			if strings.HasPrefix(value, "-") {
				if _, err := parseFloat(value); err != nil {
					argumentError(flag + " requires a value")
				}
			}
		}
		switch flag {
		case "--releases-root":
			if value == "" {
				value = "."
			}
			o.root = normalizePath(value)
		case "--protect-release-id":
			value = strings.TrimSpace(value)
			if value == "" || value == "." || value == ".." || strings.Contains(value, "/") {
				argumentError("protected release ids must be direct child names")
			}
			o.protected[value] = true
		case "--max-age-hours", "--keep-per-family":
			if !integer.MatchString(strings.TrimSpace(value)) {
				argumentError(flag + ": invalid integer: " + value)
			}
			number, ok := new(big.Int).SetString(strings.ReplaceAll(strings.TrimSpace(value), "_", ""), 10)
			if !ok || number.BitLen() > 127 && !(number.Sign() < 0 && number.BitLen() == 128 && number.Cmp(new(big.Int).Neg(new(big.Int).Lsh(big.NewInt(1), 127))) == 0) {
				argumentError(flag + ": invalid integer: " + value)
			}
			if number.Sign() < 0 {
				fail(flag + " must be a non-negative integer")
			}
			if !number.IsUint64() {
				argumentError(flag + ": integer exceeds supported range")
			}
			if flag == "--max-age-hours" {
				o.maxAge = number.Uint64()
			} else {
				o.keep = number.Uint64()
			}
		case "--now":
			parsed, err := parseFloat(value)
			if err != nil {
				argumentError(flag + ": invalid float: " + value)
			}
			o.now = parsed
		}
	}
	if o.root == "" {
		argumentError("--releases-root is required")
	}
	o.root = expandHome(o.root)
	return o
}

type release struct {
	path, family string
	mtime        float64
	reasons      []string
}

func directorySize(path string) (uint64, error) {
	entries, err := os.ReadDir(path)
	if err != nil {
		return 0, nil
	}
	var total uint64
	for _, entry := range entries {
		child := joinPath(path, entry.Name())
		meta, err := os.Lstat(child)
		if errors.Is(err, fs.ErrNotExist) {
			continue
		}
		if err != nil {
			return 0, err
		}
		if meta.IsDir() {
			size, err := directorySize(child)
			if err != nil {
				return 0, err
			}
			total += size
		} else {
			total += uint64(meta.Size())
		}
	}
	return total, nil
}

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

func run(o options) error {
	meta, err := os.Stat(o.root)
	if errors.Is(err, fs.ErrNotExist) {
		fmt.Printf("local_release_gc: root=%s dry_run=%t scanned=0 protected=0 selected=0 selected_bytes=0 removed=0 reclaimed_bytes=0 result=missing-root\n", o.root, o.dryRun)
		return nil
	}
	if err != nil {
		return err
	}
	link, err := os.Lstat(o.root)
	if err != nil {
		return err
	}
	if !meta.IsDir() || link.Mode()&os.ModeSymlink != 0 {
		fail("refusing non-directory or symlink release root: " + o.root)
	}
	patterns := []*regexp.Regexp{regexp.MustCompile(`^\p{Nd}{8}T\p{Nd}{6}Z(?:-.+)?(?:\n)?$`), regexp.MustCompile(`^(.+?)-\p{Nd}{8}(?:T\p{Nd}{4,6}Z?)?(?:-.+)?(?:\n)?$`), regexp.MustCompile(`^(.+?)-\p{Nd}{4}-\p{Nd}{2}-\p{Nd}{2}(?:-.+)?(?:\n)?$`)}
	families := map[string][]*release{}
	entries, err := os.ReadDir(o.root)
	if err != nil {
		return err
	}
	for _, entry := range entries {
		path := joinPath(o.root, entry.Name())
		meta, err := os.Lstat(path)
		if errors.Is(err, fs.ErrNotExist) {
			continue
		}
		if err != nil {
			return err
		}
		if !meta.IsDir() {
			continue
		}
		name := strings.ToValidUTF8(entry.Name(), "\ufffd")
		family := name
		if patterns[0].MatchString(name) {
			family = "timestamped"
		} else {
			for _, pattern := range patterns[1:] {
				if match := pattern.FindStringSubmatch(name); match != nil {
					value := strings.Trim(match[1], "-")
					if value != "" {
						family = value
					}
					break
				}
			}
		}
		families[family] = append(families[family], &release{path: path, family: family, mtime: float64(meta.ModTime().Unix()) + float64(meta.ModTime().Nanosecond())/1e9})
	}
	less := func(a, b *release) bool {
		if a.mtime != b.mtime {
			return a.mtime < b.mtime
		}
		return filepath.Base(a.path) < filepath.Base(b.path)
	}
	var removals []*release
	scanned, protected := 0, 0
	for _, releases := range families {
		scanned += len(releases)
		sort.Slice(releases, func(i, j int) bool { return less(releases[j], releases[i]) })
		for position, r := range releases {
			if o.protected[filepath.Base(r.path)] {
				protected++
				continue
			}
			if math.Max(0, o.now-r.mtime) > float64(o.maxAge)*3600 {
				r.reasons = append(r.reasons, "expired")
			}
			if uint64(position) >= o.keep {
				r.reasons = append(r.reasons, "over-family-limit")
			}
			if len(r.reasons) > 0 {
				removals = append(removals, r)
			}
		}
	}
	sort.Slice(removals, func(i, j int) bool { return less(removals[i], removals[j]) })
	var selectedBytes, reclaimedBytes uint64
	removed := 0
	for _, r := range removals {
		size, err := directorySize(r.path)
		if err != nil {
			return err
		}
		if o.verbose {
			action := "remove"
			if o.dryRun {
				action = "would-remove"
			}
			fmt.Printf("local_release_gc: action=%s release=%s family=%s age_hours=%s bytes=%d reasons=%s\n", action, strings.ToValidUTF8(filepath.Base(r.path), "\ufffd"), r.family, ageHours(o.now, r.mtime), size, strings.Join(r.reasons, ","))
		}
		selectedBytes += size
		if !o.dryRun {
			if err := removeDirectory(r.path); err != nil {
				fail(fmt.Sprintf("local_release_gc: failed to remove %s: %s", r.path, ioError(err)))
			}
			removed++
			reclaimedBytes += size
		}
	}
	fmt.Printf("local_release_gc: root=%s dry_run=%t scanned=%d protected=%d selected=%d selected_bytes=%d removed=%d reclaimed_bytes=%d max_age_hours=%d keep_per_family=%d\n", o.root, o.dryRun, scanned, protected, len(removals), selectedBytes, removed, reclaimedBytes, o.maxAge, o.keep)
	return nil
}

func main() {
	if err := run(parse()); err != nil {
		fail("local_release_gc: " + ioError(err))
	}
}
