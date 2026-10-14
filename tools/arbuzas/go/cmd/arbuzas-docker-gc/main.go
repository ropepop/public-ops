package main

import (
	"bytes"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"math"
	"os"
	"os/exec"
	"path/filepath"
	"regexp"
	"sort"
	"strconv"
	"strings"
	"syscall"
	"time"
	"unicode/utf8"
)

type runError string

func require(ok bool, message string) {
	if !ok {
		panic(runError(message))
	}
}
func checked(err error) {
	if err != nil {
		panic(runError(err.Error()))
	}
}
func say(format string, args ...any) {
	_, err := fmt.Fprintf(os.Stdout, format+"\n", args...)
	// Rust treats an unavailable stdout descriptor as an output sink.
	if !errors.Is(err, syscall.EBADF) {
		checked(err)
	}
}

type options struct {
	current, releases, state string
	grace                    int64
	cacheUntil               string
	keep, limit              int
	now                      int64
	dryRun                   bool
}

const help = "Preview or apply the example.invalid Docker retention policy.\n\nOptions:\n  --current-link PATH\n  --releases-root PATH\n  --state-file PATH\n  --grace-seconds SECONDS     Default: 604800\n  --build-cache-until AGE    Default: 168h\n  --release-keep-per-family COUNT  Default: 10\n  --list-limit COUNT         Default: 20\n  --now UNIX_SECONDS\n  --dry-run                  No deletion, state writes or cache pruning"

func argumentError(message string) { fmt.Fprintln(os.Stderr, "docker_gc: "+message); os.Exit(2) }
func parseOptions(args []string) options {
	o := options{"/etc/example.invalid/current", "/etc/example.invalid/releases", "/etc/example.invalid/docker-gc/state.json", 604800, "168h", 10, 20, time.Now().Unix(), false}
	integer := regexp.MustCompile(`^[+-]?[0-9]+(?:_[0-9]+)*$`)
	for i := 0; i < len(args); i++ {
		arg := args[i]
		flag, value, inline := strings.Cut(arg, "=")
		if !inline {
			if flag == "--help" || flag == "-h" {
				say("%s", help)
				os.Exit(0)
			}
			if flag == "--dry-run" {
				o.dryRun = true
				continue
			}
		}
		valid := false
		for _, f := range []string{"--current-link", "--releases-root", "--state-file", "--grace-seconds", "--build-cache-until", "--release-keep-per-family", "--list-limit", "--now"} {
			valid = valid || flag == f
		}
		if !valid {
			argumentError("unrecognized argument: " + arg)
		}
		if !inline {
			i++
			if i >= len(args) {
				argumentError(flag + " requires a value")
			}
			value = args[i]
			if value != "-" && strings.HasPrefix(value, "-") && !integer.MatchString(value) {
				argumentError(flag + " requires a value")
			}
		}
		number := func() int64 {
			v := strings.TrimSpace(value)
			if !integer.MatchString(v) {
				argumentError(flag + ": invalid integer: " + value)
			}
			n, err := strconv.ParseInt(strings.ReplaceAll(v, "_", ""), 10, 64)
			if err != nil {
				argumentError(flag + ": integer exceeds supported range")
			}
			return n
		}
		path := value
		if path == "" {
			path = "."
		}
		switch flag {
		case "--current-link":
			o.current = path
		case "--releases-root":
			o.releases = path
		case "--state-file":
			o.state = path
		case "--build-cache-until":
			o.cacheUntil = value
		case "--grace-seconds":
			o.grace = max(number(), 0)
		case "--release-keep-per-family":
			o.keep = int(max(number(), 0))
		case "--list-limit":
			o.limit = int(max(number(), 0))
		case "--now":
			o.now = number()
		}
	}
	return o
}
func command(args ...string) string {
	cmd := exec.Command("docker", args...)
	var stderr bytes.Buffer
	cmd.Stderr = &stderr
	raw, err := cmd.Output()
	stdout := strings.ToValidUTF8(string(raw), "�")
	if err == nil {
		return stdout
	}
	var exit *exec.ExitError
	if !errors.As(err, &exit) {
		checked(err)
	}
	detail := strings.TrimSpace(strings.ToValidUTF8(stderr.String(), "�"))
	if detail == "" {
		detail = strings.TrimSpace(stdout)
	}
	if detail == "" {
		detail = fmt.Sprintf("exit code %d", exit.ExitCode())
	}
	panic(runError("docker " + strings.Join(args, " ") + " failed: " + detail))
}
func commandResult(args ...string) (out string, err error) {
	defer func() {
		if r := recover(); r != nil {
			if e, ok := r.(runError); ok {
				err = errors.New(string(e))
			} else {
				panic(r)
			}
		}
	}()
	out = command(args...)
	return
}
func lines(s string) []string {
	var out []string
	for _, line := range strings.Split(s, "\n") {
		line = strings.TrimSpace(strings.TrimSuffix(line, "\r"))
		if line != "" {
			out = append(out, line)
		}
	}
	return out
}

type stringSet map[string]bool

func sorted(s stringSet) []string {
	out := make([]string, 0, len(s))
	for v := range s {
		out = append(out, v)
	}
	sort.Strings(out)
	return out
}
func imageIDs(s string) stringSet {
	out := stringSet{}
	for _, line := range lines(s) {
		if line != "<none>" && line != "IMAGE ID" {
			out[line] = true
		}
	}
	return out
}
func get(v any, k string) any {
	if m, ok := v.(map[string]any); ok {
		return m[k]
	}
	return nil
}
func has(v any, k string) bool {
	m, ok := v.(map[string]any)
	if !ok {
		return false
	}
	_, ok = m[k]
	return ok
}
func field(v any, k string) string {
	s, ok := get(v, k).(string)
	require(ok && s != "", "container inspection missing "+k)
	return s
}
func readUTF8(path string) (string, error) {
	raw, err := os.ReadFile(path)
	if err != nil {
		return "", err
	}
	if !utf8.Valid(raw) {
		return "", errors.New("stream did not contain valid UTF-8")
	}
	return string(raw), nil
}
func readReleaseID(path string) string {
	info, err := os.Stat(path)
	if err != nil || !info.Mode().IsRegular() {
		return ""
	}
	s, err := readUTF8(path)
	checked(err)
	for _, line := range strings.Split(s, "\n") {
		k, v, ok := strings.Cut(strings.TrimSpace(line), "=")
		if ok && strings.TrimSpace(k) == "ARBUZAS_RELEASE_ID" {
			return strings.TrimSpace(v)
		}
	}
	return ""
}
func pathName(path string) string {
	parts := pathParts(path)
	if len(parts) == 0 || parts[len(parts)-1] == "/" || parts[len(parts)-1] == "." || parts[len(parts)-1] == ".." {
		return ""
	}
	return strings.ToValidUTF8(parts[len(parts)-1], "�")
}
func pathString(parts []string) string {
	if len(parts) > 0 && parts[0] == "/" {
		return "/" + strings.Join(parts[1:], "/")
	}
	return strings.Join(parts, "/")
}
func pathParent(path string) string {
	parts := pathParts(path)
	if len(parts) == 0 || len(parts) == 1 && parts[0] == "/" {
		return ""
	}
	return pathString(parts[:len(parts)-1])
}
func joinPath(base, child string) string {
	if strings.HasPrefix(child, "/") {
		return child
	}
	if base == "" {
		return child
	}
	if strings.HasSuffix(base, "/") {
		return base + child
	}
	return base + "/" + child
}
func resolved(path string) string {
	p, err := filepath.EvalSymlinks(path)
	if err != nil {
		return path
	}
	p, err = filepath.Abs(p)
	if err != nil {
		return path
	}
	return p
}
func pathKey(path string) string { return pathString(pathParts(path)) }
func token(s string) bool {
	if s == "" || s == "." || s == ".." {
		return false
	}
	for _, b := range []byte(s) {
		if !(b >= 'a' && b <= 'z' || b >= 'A' && b <= 'Z' || b >= '0' && b <= '9' || strings.ContainsRune("._-", rune(b))) {
			return false
		}
	}
	return true
}
func normalSuffix(parts []string) []string {
	require(len(parts) > 0, "invalid release bind suffix")
	for _, p := range parts {
		require(p != "/" && p != "." && p != "..", "invalid release bind suffix")
	}
	return parts
}
func identity(info os.FileInfo) (uint64, uint64) {
	s := info.Sys().(*syscall.Stat_t)
	return uint64(s.Dev), uint64(s.Ino)
}
func sameIdentity(a, b os.FileInfo) bool {
	ad, ai := identity(a)
	bd, bi := identity(b)
	return ad == bd && ai == bi
}
func bindSuffix(source, base string) ([]string, bool) {
	if suffix, ok := pathSuffix(source, base); ok {
		return suffix, true
	}
	parent := pathParent(base)
	require(parent != "", "invalid bind prefix")
	baseInfo, err := os.Stat(parent)
	if os.IsNotExist(err) {
		return nil, false
	}
	if err != nil {
		panic(runError("cannot inspect bind prefix: " + err.Error()))
	}
	parts := pathParts(source)
	for n := len(parts) - 1; n > 0; n-- {
		ancestor := pathString(parts[:n])
		if pathName(ancestor) != pathName(base) {
			continue
		}
		m, err := os.Stat(pathParent(ancestor))
		if err == nil && sameIdentity(baseInfo, m) {
			suffix, ok := pathSuffix(source, ancestor)
			return suffix, ok
		}
	}
	return nil, false
}
func releaseParts(relative []string) (string, []string) {
	require(len(relative) > 0 && token(relative[0]), "invalid release bind")
	return relative[0], normalSuffix(relative[1:])
}
func mountedRelease(container, host, destination string, suffix []string, root, processRoot string) string {
	actual, err := retainedSource(container, host, destination, root)
	checked(err)
	relative, ok := pathSuffix(actual, root)
	require(ok, "bind outside retained releases")
	id, actualSuffix := releaseParts(relative)
	require(strings.Join(actualSuffix, "/") == strings.Join(suffix, "/"), "retained bind suffix disagrees")
	retained, err := os.Stat(actual)
	if err != nil {
		panic(runError("retained bind unavailable: " + err.Error()))
	}
	relativeDestination, ok := pathSuffix(destination, "/")
	require(ok, "invalid bind destination")
	mounted, err := os.Stat(joinPath(processRoot, pathString(relativeDestination)))
	if err != nil {
		panic(runError("container bind unavailable: " + err.Error()))
	}
	require(sameIdentity(retained, mounted), "retained bind inode disagrees")
	return id
}
func containerProtection(ids []string, root, current string) (stringSet, stringSet) {
	used, releases := stringSet{}, stringSet{}
	if len(ids) == 0 {
		return used, releases
	}
	cwd, err := os.Getwd()
	checked(err)
	root, current = joinPath(cwd, root), joinPath(cwd, current)
	expected := stringSet{}
	for _, id := range ids {
		expected[id] = true
	}
	require(len(expected) == len(ids), "duplicate container inventory")
	args := append([]string{"inspect"}, ids...)
	payload, err := decodeJSON([]byte(command(args...)))
	if err != nil {
		panic(runError("invalid container inspection: " + err.Error()))
	}
	containers, ok := payload.([]any)
	require(ok && len(containers) == len(ids), "incomplete container inspection")
	seen := stringSet{}
	hostMountinfo := ""
	hostLoaded := false
	for _, container := range containers {
		id := field(container, "Id")
		require(expected[id] && !seen[id], "container inspection inventory disagrees")
		seen[id] = true
		used[field(container, "Image")] = true
		config := get(container, "Config")
		original := field(config, "Image")
		if strings.HasPrefix(original, "example.invalid/") {
			i := strings.LastIndexByte(original, ':')
			require(i >= 0, "owned image has no release tag")
			repository, tag := original[:i], original[i+1:]
			require(!strings.Contains(repository, "@") && token(tag), "invalid owned image release tag")
			releases[tag] = true
		}
		require(has(config, "Labels"), "container inspection missing Labels")
		labels := get(config, "Labels")
		if labels != nil {
			_, ok := labels.(map[string]any)
			require(ok, "invalid container labels")
		}
		if has(labels, "id.lv.jolkins.compose-rollback.origin") {
			origin, ok := get(labels, "id.lv.jolkins.compose-rollback.origin").(string)
			require(ok && token(origin), "invalid rollback origin")
			releases[origin] = true
		}
		mounts, ok := get(container, "Mounts").([]any)
		require(ok, "container inspection missing Mounts")
		state := get(container, "State")
		pidNumber, ok := get(state, "Pid").(json.Number)
		require(ok && !strings.ContainsAny(string(pidNumber), "-.eE"), "container inspection missing State.Pid")
		pid, err := strconv.ParseUint(string(pidNumber), 10, 64)
		require(err == nil, "container inspection missing State.Pid")
		running, ok := get(state, "Running").(bool)
		require(ok, "container inspection missing State.Running")
		mountinfo := ""
		loaded := false
		for _, mount := range mounts {
			if field(mount, "Type") != "bind" {
				continue
			}
			source, destination := field(mount, "Source"), field(mount, "Destination")
			validPath := func(p string) bool {
				if !strings.HasPrefix(p, "/") {
					return false
				}
				for _, part := range pathParts(p)[1:] {
					if part == "." || part == ".." || part == "/" {
						return false
					}
				}
				return true
			}
			require(validPath(source) && validPath(destination), "invalid container bind path")
			explicit := ""
			suffix, owned := bindSuffix(source, current)
			if owned {
				suffix = normalSuffix(suffix)
			} else if relative, ok := bindSuffix(source, root); ok {
				explicit, suffix = releaseParts(relative)
				owned = true
			}
			if !owned {
				continue
			}
			if !running && pid == 0 {
				require(explicit != "", "cannot prove retained binds of a stopped current alias")
				_, err := os.Stat(source)
				if err != nil {
					panic(runError("stopped retained bind unavailable: " + err.Error()))
				}
				releases[explicit] = true
				continue
			}
			require(running && pid != 0, "container bind process state disagrees")
			if !loaded {
				mountinfo, err = readUTF8(fmt.Sprintf("/proc/%d/mountinfo", pid))
				if err != nil {
					panic(runError("cannot inspect container bind mounts: " + err.Error()))
				}
				loaded = true
			}
			if !hostLoaded {
				hostMountinfo, err = readUTF8("/proc/self/mountinfo")
				if err != nil {
					panic(runError("cannot inspect host bind mounts: " + err.Error()))
				}
				hostLoaded = true
			}
			retained, err := filepath.EvalSymlinks(root)
			if err != nil {
				panic(runError("retained root unavailable: " + err.Error()))
			}
			retained, err = filepath.Abs(retained)
			if err != nil {
				panic(runError("retained root unavailable: " + err.Error()))
			}
			actual := mountedRelease(mountinfo, hostMountinfo, destination, suffix, retained, fmt.Sprintf("/proc/%d/root", pid))
			require(explicit == "" || explicit == actual, "explicit retained bind origin disagrees")
			releases[actual] = true
		}
	}
	return used, releases
}

type directory struct {
	path  string
	mtime time.Time
}

func children(root string, includeSymlinks bool) []directory {
	info, err := os.Stat(root)
	if err != nil || !info.IsDir() {
		return nil
	}
	f, err := os.Open(root)
	checked(err)
	defer f.Close()
	entries, err := f.ReadDir(-1)
	checked(err)
	var out []directory
	for _, entry := range entries {
		path := joinPath(root, entry.Name())
		if !includeSymlinks && entry.Type()&os.ModeSymlink != 0 {
			continue
		}
		m, err := os.Stat(path)
		if err != nil || !m.IsDir() {
			continue
		}
		out = append(out, directory{path, m.ModTime()})
	}
	return out
}

const decimalDigits = `[\p{Nd}\x{10d40}-\x{10d49}\x{116d0}-\x{116e3}\x{11bf0}-\x{11bf9}\x{16130}-\x{16139}\x{16d70}-\x{16d79}\x{1ccf0}-\x{1ccf9}\x{1e5f1}-\x{1e5fa}]`

func selectedReleases(root, current, currentID, rollback string, keep int, containerReleases stringSet) []string {
	patterns := []*regexp.Regexp{regexp.MustCompile(`^` + decimalDigits + `{8}T` + decimalDigits + `{6}Z(?:-.+)?(?:\n)?$`), regexp.MustCompile(`^(.+?)-` + decimalDigits + `{8}(?:T` + decimalDigits + `{4,6}Z?)?(?:-.+)?(?:\n)?$`), regexp.MustCompile(`^(.+?)-` + decimalDigits + `{4}-` + decimalDigits + `{2}-` + decimalDigits + `{2}(?:-.+)?(?:\n)?$`)}
	dirs := children(root, false)
	families := map[string][]directory{}
	for _, d := range dirs {
		id := pathName(d.path)
		family := "legacy"
		if patterns[0].MatchString(id) {
			family = "timestamped"
		} else {
			for _, p := range patterns[1:] {
				m := p.FindStringSubmatch(id)
				if len(m) > 1 {
					family = strings.Trim(m[1], "-")
					if family == "" {
						family = id
					}
					break
				}
			}
		}
		families[family] = append(families[family], d)
	}
	retained := stringSet{}
	for _, values := range families {
		sort.SliceStable(values, func(i, j int) bool { return values[i].mtime.After(values[j].mtime) })
		for _, d := range values[:min(keep, len(values))] {
			retained[pathKey(d.path)] = true
			retained[pathKey(resolved(d.path))] = true
		}
	}
	protected := stringSet{}
	if current != "" {
		protected[pathKey(current)] = true
	}
	if rollback != "" {
		protected[pathKey(rollback)] = true
	}
	for id := range containerReleases {
		path := joinPath(root, id)
		protected[pathKey(path)] = true
		protected[pathKey(resolved(path))] = true
	}
	rollbackID := pathName(rollback)
	sort.SliceStable(dirs, func(i, j int) bool { return dirs[i].mtime.Before(dirs[j].mtime) })
	var out []string
	for _, d := range dirs {
		id := pathName(d.path)
		target := pathKey(resolved(d.path))
		path := pathKey(d.path)
		if id != currentID && id != rollbackID && !containerReleases[id] && !protected[path] && !protected[target] && !retained[path] && !retained[target] {
			out = append(out, d.path)
		}
	}
	return out
}
func validJSONWire(raw []byte) bool {
	if !utf8.Valid(raw) {
		return false
	}
	inside, depth := false, 0
	for i := 0; i < len(raw); i++ {
		if raw[i] == '"' {
			inside = !inside
			continue
		}
		if !inside {
			if raw[i] == '{' || raw[i] == '[' {
				depth++
				if depth >= 128 {
					return false
				}
			} else if raw[i] == '}' || raw[i] == ']' {
				depth--
			}
			continue
		}
		if raw[i] != '\\' {
			continue
		}
		i++
		if i >= len(raw) {
			return false
		}
		if raw[i] != 'u' {
			continue
		}
		if i+4 >= len(raw) {
			return false
		}
		n, err := strconv.ParseUint(string(raw[i+1:i+5]), 16, 16)
		if err != nil {
			return false
		}
		i += 4
		if n >= 0xdc00 && n <= 0xdfff {
			return false
		}
		if n >= 0xd800 && n <= 0xdbff {
			if i+6 >= len(raw) || raw[i+1] != '\\' || raw[i+2] != 'u' {
				return false
			}
			low, err := strconv.ParseUint(string(raw[i+3:i+7]), 16, 16)
			if err != nil || low < 0xdc00 || low > 0xdfff {
				return false
			}
			i += 6
		}
	}
	return true
}
func validJSONNumbers(v any) bool {
	switch v := v.(type) {
	case json.Number:
		_, err := v.Float64()
		return err == nil
	case []any:
		for _, c := range v {
			if !validJSONNumbers(c) {
				return false
			}
		}
	case map[string]any:
		for _, c := range v {
			if !validJSONNumbers(c) {
				return false
			}
		}
	}
	return true
}
func decodeJSON(raw []byte) (any, error) {
	if !validJSONWire(raw) {
		return nil, errors.New("invalid JSON encoding or nesting")
	}
	d := json.NewDecoder(bytes.NewReader(raw))
	d.UseNumber()
	var v any
	if err := d.Decode(&v); err != nil {
		return nil, err
	}
	var extra any
	if d.Decode(&extra) != io.EOF || !validJSONNumbers(v) {
		return nil, errors.New("invalid JSON value")
	}
	return v, nil
}
func loadState(path string) map[string]int64 {
	out := map[string]int64{}
	if _, err := os.Stat(path); os.IsNotExist(err) {
		return out
	}
	s, err := readUTF8(path)
	var payload any
	if err == nil {
		payload, err = decodeJSON([]byte(s))
	}
	if err != nil {
		fmt.Fprintf(os.Stderr, "docker_gc: state reset because %s is unreadable: %s\n", path, err)
		return out
	}
	images, ok := get(payload, "images").(map[string]any)
	if !ok {
		fmt.Fprintf(os.Stderr, "docker_gc: state reset because %s does not contain an images object\n", path)
		return out
	}
	for id, v := range images {
		first := get(v, "first_seen_unused_at")
		var timestamp int64
		valid := false
		switch first := first.(type) {
		case bool:
			valid = true
			if first {
				timestamp = 1
			}
		case json.Number:
			if n, err := first.Int64(); err == nil {
				timestamp, valid = n, true
			} else if n, err := first.Float64(); err == nil && !math.IsNaN(n) && !math.IsInf(n, 0) && n >= 0 && n < float64(math.MaxInt64) {
				timestamp, valid = int64(n), true
			}
		}
		if valid && timestamp >= 0 {
			out[id] = timestamp
		}
	}
	return out
}
func writeState(path string, state map[string]int64, now int64) error {
	if info, err := os.Lstat(path); err == nil && info.Mode()&os.ModeSymlink != 0 {
		var e error
		path, e = filepath.EvalSymlinks(path)
		if e != nil {
			return e
		}
		path, e = filepath.Abs(path)
		if e != nil {
			return e
		}
	}
	parent := pathParent(path)
	if parent == "" {
		parent = "."
	}
	if err := os.MkdirAll(parent, 0777); err != nil {
		return err
	}
	images := map[string]any{}
	for id, first := range state {
		images[id] = map[string]int64{"first_seen_unused_at": first}
	}
	payload := map[string]any{"version": 1, "updated_at": now, "images": images}
	var content bytes.Buffer
	encoder := json.NewEncoder(&content)
	encoder.SetIndent("", "  ")
	encoder.SetEscapeHTML(false)
	if err := encoder.Encode(payload); err != nil {
		return err
	}
	metadata, _ := os.Stat(path)
	temporary := joinPath(parent, fmt.Sprintf(".%s.%d-%d.tmp", pathName(path), os.Getpid(), time.Now().UnixNano()))
	file, err := os.OpenFile(temporary, os.O_WRONLY|os.O_CREATE|os.O_EXCL, 0666)
	if err != nil {
		return err
	}
	defer file.Close()
	success := false
	defer func() {
		if !success {
			os.Remove(temporary)
		}
	}()
	if _, err = file.Write(content.Bytes()); err != nil {
		return err
	}
	if metadata != nil {
		s := metadata.Sys().(*syscall.Stat_t)
		if err = file.Chown(int(s.Uid), int(s.Gid)); err != nil {
			return err
		}
		if err = file.Chmod(metadata.Mode()); err != nil {
			return err
		}
	}
	if err = file.Sync(); err != nil {
		return err
	}
	if err = os.Rename(temporary, path); err != nil {
		return err
	}
	success = true
	return nil
}
func printList(label string, values []string, limit int) {
	sort.Strings(values)
	shown := min(len(values), limit)
	if shown > 0 {
		say("docker_gc: %s=%s", label, strings.Join(values[:shown], ","))
	}
	if shown < len(values) {
		say("docker_gc: %s_omitted=%d", label, len(values)-shown)
	}
}
func removeDirectory(path string) error {
	parentName := pathParent(path)
	if parentName == "" {
		parentName = "."
	}
	parts := pathParts(path)
	if len(parts) == 0 {
		return syscall.EINVAL
	}
	leaf := parts[len(parts)-1]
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
func run(o options) bool {
	current := ""
	if p, err := filepath.EvalSymlinks(o.current); err == nil {
		if absolute, err := filepath.Abs(p); err == nil {
			current = absolute
		}
	}
	currentID := readReleaseID(joinPath(o.current, "release.env"))
	if currentID == "" {
		currentID = pathName(current)
	}
	candidates := children(o.releases, true)
	filtered := candidates[:0]
	for _, d := range candidates {
		if (current == "" || pathKey(current) != pathKey(resolved(d.path))) && (currentID == "" || pathName(d.path) != currentID) {
			filtered = append(filtered, d)
		}
	}
	candidates = filtered
	sort.SliceStable(candidates, func(i, j int) bool { return candidates[i].mtime.After(candidates[j].mtime) })
	rollback := ""
	if len(candidates) > 0 {
		rollback = candidates[0].path
	}
	rollbackID := pathName(rollback)
	releases := stringSet{}
	if currentID != "" {
		releases[currentID] = true
	}
	if rollbackID != "" {
		releases[rollbackID] = true
	}
	all := imageIDs(command("image", "ls", "--all", "--no-trunc", "--format", "{{.ID}}"))
	containers := lines(command("ps", "-aq", "--no-trunc"))
	used, containerReleases := containerProtection(containers, o.releases, o.current)
	for id := range containerReleases {
		releases[id] = true
	}
	protected := stringSet{}
	if len(releases) > 0 {
		for _, line := range lines(command("image", "ls", "--all", "--no-trunc", "--format", "{{.Repository}}|{{.Tag}}|{{.ID}}")) {
			repository, rest, ok := strings.Cut(line, "|")
			if !ok {
				continue
			}
			tag, image, ok := strings.Cut(rest, "|")
			if ok && strings.HasPrefix(repository, "example.invalid/") && releases[tag] && strings.TrimSpace(image) != "" {
				protected[strings.TrimSpace(image)] = true
			}
		}
	}
	eligibleSet := stringSet{}
	for id := range all {
		if !used[id] && !protected[id] {
			eligibleSet[id] = true
		}
	}
	eligible := sorted(eligibleSet)
	existing := loadState(o.state)
	selectedPaths := selectedReleases(o.releases, current, currentID, rollback, o.keep, containerReleases)
	var selectedReleaseIDs, deletedReleaseIDs, failures []string
	for _, path := range selectedPaths {
		selectedReleaseIDs = append(selectedReleaseIDs, pathName(path))
		if !o.dryRun {
			if err := removeDirectory(path); err != nil {
				failures = append(failures, "failed to remove release bundle "+path+": "+err.Error())
			} else {
				deletedReleaseIDs = append(deletedReleaseIDs, pathName(path))
			}
		}
	}
	next := map[string]int64{}
	var selected, deleted, newlyTracked []string
	for _, id := range eligible {
		first, exists := existing[id]
		if !exists {
			first = o.now
			newlyTracked = append(newlyTracked, id)
		}
		age := int64(0)
		if o.now >= first {
			age = o.now - first
			if age < 0 {
				age = math.MaxInt64
			}
		}
		if exists && age >= o.grace {
			selected = append(selected, id)
			if o.dryRun {
				continue
			}
			if _, err := commandResult("image", "rm", "--force", id); err != nil {
				failures = append(failures, err.Error())
				next[id] = first
			} else {
				deleted = append(deleted, id)
			}
		} else {
			next[id] = first
		}
	}
	if !o.dryRun {
		if err := writeState(o.state, next, o.now); err != nil {
			failures = append(failures, "failed to write state file "+o.state+": "+err.Error())
		}
		if _, err := commandResult("builder", "prune", "-af", "--filter", "until="+o.cacheUntil); err != nil {
			failures = append(failures, err.Error())
		}
	}
	mode := "apply"
	if o.dryRun {
		mode = "preview"
	}
	display := func(s string) string {
		if s == "" {
			return "-"
		}
		return s
	}
	say("docker_gc: mode=%s current_release=%s rollback_release=%s used_images=%d protected_images=%d eligible_images=%d tracked_images=%d selected_image_count=%d deleted_images=%d release_keep_per_family=%d selected_release_count=%d deleted_releases=%d", mode, display(currentID), display(rollbackID), len(used), len(protected), len(eligible), len(next), len(selected), len(deleted), o.keep, len(selectedReleaseIDs), len(deletedReleaseIDs))
	for _, entry := range []struct {
		label  string
		values []string
	}{{"newly_tracked", newlyTracked}, {"deleted", deleted}, {"selected_images", selected}, {"selected_releases", selectedReleaseIDs}, {"deleted_releases", deletedReleaseIDs}} {
		printList(entry.label, entry.values, o.limit)
	}
	cacheMode := "pruned"
	if o.dryRun {
		cacheMode = "preview"
	}
	say("docker_gc: build_cache_%s=until=%s", cacheMode, o.cacheUntil)
	for _, failure := range failures {
		fmt.Fprintln(os.Stderr, "docker_gc: "+failure)
	}
	return len(failures) == 0
}
func main() {
	defer func() {
		if r := recover(); r != nil {
			if e, ok := r.(runError); ok {
				fmt.Fprintln(os.Stderr, "docker_gc: "+string(e))
				os.Exit(1)
			}
			panic(r)
		}
	}()
	if !run(parseOptions(os.Args[1:])) {
		os.Exit(1)
	}
}
