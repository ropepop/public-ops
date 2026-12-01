package main

import (
	"errors"
	"fmt"
	"os"
	"path/filepath"
	"regexp"
	"strconv"
	"strings"

	"github.com/exampleowner/ops/tools/example.invalid/internal/configutil"
)

type pair struct{ key, value string }
type section struct {
	name   string
	values []pair
}
type config struct {
	defaults []pair
	sections []section
}

func put(values *[]pair, key, value string) {
	for i := range *values {
		if (*values)[i].key == key {
			(*values)[i].value = value
			return
		}
	}
	*values = append(*values, pair{key, value})
}
func (c *config) values(index int) *[]pair {
	if index == -1 {
		return &c.defaults
	}
	return &c.sections[index].values
}
func (c *config) section(name string) int {
	for i, s := range c.sections {
		if s.name == name {
			return i
		}
	}
	return -1
}

func load(path string) (config, error) {
	var c config
	if _, err := os.Stat(path); err != nil {
		return c, nil
	}
	info, err := os.Lstat(path)
	if err != nil {
		return c, err
	}
	if !info.Mode().IsRegular() {
		return c, fmt.Errorf("refusing non-regular qBittorrent config: %s", path)
	}
	text, err := configutil.ReadText(path)
	if err != nil {
		return c, err
	}
	text = strings.ReplaceAll(strings.ReplaceAll(text, "\r\n", "\n"), "\r", "\n")
	index, haveSection, key, indent := 0, false, "", 0
	for lineNumber, raw := range strings.Split(text, "\n") {
		line := configutil.Trim(raw)
		if line == "" || strings.HasPrefix(line, "#") || strings.HasPrefix(line, ";") {
			indent = int(^uint(0) >> 1)
			continue
		}
		depth := 0
		for _, c := range raw {
			if !configutil.Whitespace(c) {
				break
			}
			depth++
		}
		if haveSection && key != "" && depth > indent {
			values := c.values(index)
			for i := range *values {
				if (*values)[i].key == key {
					(*values)[i].value += "\n" + line
					break
				}
			}
			continue
		}
		indent = depth
		if strings.HasPrefix(line, "[") {
			if end := strings.LastIndexByte(line, ']'); end > 1 {
				name := line[1:end]
				if name == "DEFAULT" {
					index = -1
				} else {
					index = c.section(name)
					if index == -1 {
						c.sections = append(c.sections, section{name: name})
						index = len(c.sections) - 1
					}
				}
				haveSection, key = true, ""
				continue
			}
		}
		if !haveSection {
			return c, fmt.Errorf("missing section header at %s:%d", path, lineNumber+1)
		}
		name, value, found := strings.Cut(line, "=")
		if !found {
			return c, fmt.Errorf("invalid config option at %s:%d", path, lineNumber+1)
		}
		name = strings.TrimRightFunc(name, configutil.Whitespace)
		if name == "" {
			return c, fmt.Errorf("empty config option at %s:%d", path, lineNumber+1)
		}
		put(c.values(index), name, configutil.Trim(value))
		key = name
	}
	for i := range c.defaults {
		c.defaults[i].value = strings.TrimRightFunc(c.defaults[i].value, configutil.Whitespace)
	}
	for i := range c.sections {
		for j := range c.sections[i].values {
			c.sections[i].values[j].value = strings.TrimRightFunc(c.sections[i].values[j].value, configutil.Whitespace)
		}
	}
	return c, nil
}

// qBittorrent 5.3 migrates WebUI settings out of Preferences at migration 11.
func (c *config) managedSection(s section) section {
	if s.name != "Preferences" {
		return s
	}
	modern := c.section("WebUI") >= 0
	if i := c.section("Meta"); i >= 0 {
		for _, value := range c.sections[i].values {
			if value.key == "MigrationVersion" {
				version, err := strconv.Atoi(value.value)
				modern = modern || err == nil && version >= 11
			}
		}
	}
	if !modern {
		return s
	}
	out := section{name: "WebUI"}
	for _, value := range s.values {
		out.values = append(out.values, pair{strings.TrimPrefix(value.key, "WebUI\\"), value.value})
	}
	return out
}

func (c *config) managedSections(reconcile bool) []section {
	var sections []section
	for _, legacy := range managed {
		current := c.managedSection(legacy)
		if current.name != legacy.name {
			includeLegacy := reconcile
			if i := c.section(legacy.name); i >= 0 {
				for _, value := range c.sections[i].values {
					includeLegacy = includeLegacy || strings.HasPrefix(value.key, "WebUI\\")
				}
			}
			if includeLegacy {
				sections = append(sections, legacy)
			}
		}
		sections = append(sections, current)
	}
	return sections
}

func (c *config) drift() []string {
	var problems []string
	for _, s := range c.managedSections(false) {
		i := c.section(s.name)
		if i == -1 {
			problems = append(problems, "missing section ["+s.name+"]")
			continue
		}
		for _, expected := range s.values {
			actual, found := "", false
			for _, values := range [][]pair{c.sections[i].values, c.defaults} {
				for _, value := range values {
					if !found && value.key == expected.key {
						actual, found = value.value, true
					}
				}
			}
			if !found || actual != expected.value {
				got := "None"
				if found {
					got = configutil.Repr(actual)
				}
				problems = append(problems, fmt.Sprintf("[%s] %s=%s, expected %s", s.name, expected.key, got, configutil.Repr(expected.value)))
			}
		}
	}
	return problems
}

func (c *config) reconcile() {
	for _, s := range c.managedSections(true) {
		i := c.section(s.name)
		if i == -1 {
			c.sections = append(c.sections, section{name: s.name})
			i = len(c.sections) - 1
		}
		for _, value := range s.values {
			put(&c.sections[i].values, value.key, value.value)
		}
	}
}
func (c *config) render() string {
	var out strings.Builder
	sections := c.sections
	if len(c.defaults) > 0 {
		sections = append([]section{{"DEFAULT", c.defaults}}, sections...)
	}
	for _, s := range sections {
		fmt.Fprintf(&out, "[%s]\n", s.name)
		for _, v := range s.values {
			fmt.Fprintf(&out, "%s=%s\n", v.key, strings.ReplaceAll(v.value, "\n", "\n\t"))
		}
		out.WriteByte('\n')
	}
	return out.String()
}

func safeParent(path string, create bool) (string, error) {
	if !filepath.IsAbs(path) {
		cwd, err := os.Getwd()
		if err != nil {
			return "", err
		}
		path = cwd + "/" + path
	}
	// Inspect each original component before any lexical parent simplification.
	parent := path[:strings.LastIndex(path, "/")]
	prefix := "/"
	for _, part := range strings.Split(parent, "/") {
		if part == "" || part == "." {
			continue
		}
		if prefix != "/" {
			prefix += "/"
		}
		prefix += part
		info, err := os.Lstat(prefix)
		if os.IsNotExist(err) {
			if !create {
				return "", fmt.Errorf("missing qBittorrent config parent: %s", prefix)
			}
			if err = os.Mkdir(prefix, 0o750); err != nil && !os.IsExist(err) {
				return "", err
			}
			info, err = os.Lstat(prefix)
		}
		if err != nil {
			return "", err
		}
		if !info.IsDir() {
			return "", fmt.Errorf("refusing unsafe qBittorrent config parent: %s", prefix)
		}
	}
	return path, nil
}

func fallbackPath(path string) string {
	clean := filepath.Clean(path)
	name := filepath.Base(clean)
	stem, extension := name, ""
	if i := strings.LastIndexByte(name, '.'); i > 0 {
		stem, extension = name[:i], name[i:]
	}
	return filepath.Join(filepath.Dir(clean), stem+"_new"+extension)
}

func usageError(message string) { fmt.Fprintln(os.Stderr, message); os.Exit(2) }

func run(args []string) error {
	path := "/srv/example.invalid/qbittorrent/storage/config/qBittorrent/qBittorrent.conf"
	uid, gid, haveUID, haveGID, check := 0, 0, false, false, false
	integer := regexp.MustCompile(`^[+-]?[0-9]+(?:_[0-9]+)*$`)
	for i := 0; i < len(args); i++ {
		arg := args[i]
		if arg == "--check" {
			check = true
			continue
		}
		if arg == "--help" || arg == "-h" {
			fmt.Println("Reconcile example.invalid qBittorrent config.\n--path PATH --uid UID --gid GID [--check]")
			return nil
		}
		flag, value, inline := strings.Cut(arg, "=")
		if flag != "--path" && flag != "--uid" && flag != "--gid" {
			usageError("unrecognized argument: " + arg)
		}
		if !inline {
			i++
			if i == len(args) {
				usageError(flag + " requires a value")
			}
			value = args[i]
			if value != "-" && strings.HasPrefix(value, "-") && !integer.MatchString(configutil.Trim(value)) {
				usageError(flag + " requires a value")
			}
		}
		if flag == "--path" {
			path = value
			if path == "" {
				path = "."
			}
			continue
		}
		if !integer.MatchString(configutil.Trim(value)) {
			usageError(flag + ": invalid integer")
		}
		value = strings.ReplaceAll(configutil.Trim(value), "_", "")
		value = strings.TrimPrefix(value, "+")
		n, err := strconv.ParseUint(value, 10, 32)
		if err != nil || n == 0 {
			return errors.New("qBittorrent uid and gid must be positive integers")
		}
		if flag == "--uid" {
			uid, haveUID = int(n), true
		} else {
			gid, haveGID = int(n), true
		}
	}
	if !haveUID {
		usageError("--uid is required")
	}
	if !haveGID {
		usageError("--gid is required")
	}
	path, err := safeParent(path, !check)
	if err != nil {
		return err
	}
	paths := []string{path}
	fallback := fallbackPath(path)
	if _, err := os.Stat(fallback); err == nil {
		paths = append(paths, fallback)
	} else if info, err := os.Lstat(fallback); err == nil && info.Mode()&os.ModeSymlink != 0 {
		paths = append(paths, fallback)
	}
	var problems []string
	for _, path := range paths {
		c, err := load(path)
		if err != nil {
			return err
		}
		if check {
			for _, problem := range c.drift() {
				problems = append(problems, path+": "+problem)
			}
		} else {
			c.reconcile()
			mode := os.FileMode(0o640)
			owner := [2]int{uid, gid}
			if err := configutil.AtomicWrite(path, []byte(c.render()), &mode, &owner); err != nil {
				return err
			}
		}
	}
	if len(problems) > 0 {
		return errors.New("qBittorrent managed config drift:\n  " + strings.Join(problems, "\n  "))
	}
	return nil
}

func main() {
	if err := run(os.Args[1:]); err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
}
