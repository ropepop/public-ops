package main

import (
	"errors"
	"fmt"
	"os"
	"os/signal"
	"path/filepath"
	"regexp"
	"runtime"
	"sort"
	"strconv"
	"strings"
	"syscall"
	"unicode"
	"unicode/utf8"

	"github.com/exampleowner/ops/tools/example.invalid/internal/configutil"
)

const start = "<!-- arbuzas-native-mobile:start -->"
const end = "<!-- arbuzas-native-mobile:end -->"
const viewport = "width=device-width, initial-scale=1, viewport-fit=cover"
const usage = "Usage: arbuzas-netdata-dashboard {apply|remove|check} [--web-root PATH] [--manifest PATH] [--best-effort]"

var entries = []string{"index.html", "v3/agent.html", "v3/index.html", "v3/local-agent.html"}
var whitespace = `[\t-\r\x{1c}-\x{20}\x{85}\x{a0}\x{1680}\x{2000}-\x{200a}\x{2028}\x{2029}\x{202f}\x{205f}\x{3000}]`
var meta = regexp.MustCompile(`(?i)<meta([^>]*)>`)
var name = regexp.MustCompile(`(?i)name` + whitespace + `*=` + whitespace + `*(?:'v[iİı]ewport'|"v[iİı]ewport")`)
var content = regexp.MustCompile(`(?i)content` + whitespace + `*=` + whitespace + `*(?:'([^'"]*)'|"([^'"]*)")`)
var width = regexp.MustCompile(`(?i)w[iİı]dth` + whitespace + `*=` + whitespace + `*dev[iİı]ce-w[iİı]dth`)
var head = regexp.MustCompile(`(?i)<head(?:` + whitespace + `[^>]*)?>`)
var scriptName = regexp.MustCompile(`^native-mobile\.[A-Z0-9]{8}\.js$`)
var styleName = regexp.MustCompile(`^native-mobile\.[A-Z0-9]{8}\.css$`)
var activeName = regexp.MustCompile(`^(?:app|native-mobile)\.[A-Z0-9]{8}\.(?:js|css)$`)

func join(root, leaf string) string {
	if root == "" {
		return leaf
	}
	if strings.HasSuffix(root, "/") {
		return root + leaf
	}
	return root + "/" + leaf
}
func parent(path string) string {
	dir, _ := filepath.Split(path)
	if dir == "" {
		return "."
	}
	return dir
}

type invalid struct{ message string }

func (e invalid) Error() string             { return e.message }
func deny(format string, args ...any) error { return invalid{fmt.Sprintf(format, args...)} }
func isInvalid(err error) bool              { var e invalid; return errors.As(err, &e) }

// Python 15.1 word boundaries exclude marks and include the added CJK range.
func word(c rune) bool {
	return c == '_' || c >= 0x2ebf0 && c <= 0x2ee5d || unicode.IsLetter(c) || unicode.IsNumber(c)
}
func boundary(text string, a, b int) bool {
	before, _ := utf8.DecodeLastRuneInString(text[:a])
	after, _ := utf8.DecodeRuneInString(text[b:])
	return (a == 0 || !word(before)) && (b == len(text) || !word(after))
}
func viewports(document string) []string {
	var found []string
	for _, match := range meta.FindAllStringSubmatchIndex(document, -1) {
		attrs := document[match[2]:match[3]]
		first, _ := utf8.DecodeRuneInString(attrs)
		if len(attrs) > 0 && word(first) {
			continue
		}
		for _, n := range name.FindAllStringIndex(attrs, -1) {
			before, _ := utf8.DecodeLastRuneInString(attrs[:n[0]])
			if n[0] == 0 || !word(before) {
				found = append(found, document[match[0]:match[1]])
				break
			}
		}
	}
	return found
}
func responsive(text string) bool {
	for _, match := range content.FindAllStringSubmatchIndex(text, -1) {
		before, _ := utf8.DecodeLastRuneInString(text[:match[0]])
		if match[0] > 0 && word(before) {
			continue
		}
		a, b := match[2], match[3]
		if a < 0 {
			a, b = match[4], match[5]
		}
		value := text[a:b]
		for _, w := range width.FindAllStringIndex(value, -1) {
			if boundary(value, w[0], w[1]) {
				return true
			}
		}
	}
	return false
}
func missingViewport(document, path string) (bool, error) {
	metas := viewports(document)
	if len(metas) == 0 {
		return true, nil
	}
	if len(metas) == 1 && responsive(metas[0]) {
		return false, nil
	}
	return false, deny("unsupported existing viewport declaration in %s", path)
}

type assets struct{ script, stylesheet string }

func regular(path string) bool { m, e := os.Lstat(path); return e == nil && m.Mode().IsRegular() }
func readText(path string) (string, error) {
	b, e := os.ReadFile(path)
	if e != nil {
		return "", e
	}
	if !utf8.Valid(b) {
		return "", deny("stream did not contain valid UTF-8")
	}
	return string(b), nil
}
func text(value any) string { s, _ := value.(string); return s }
func loadAssets(root string, supplied *string) (*assets, error) {
	path := join(root, "example.invalid/build.json")
	if supplied != nil {
		path = *supplied
	}
	if !regular(path) {
		return nil, deny("missing or unsafe native mobile manifest: %s", path)
	}
	raw, err := readText(path)
	if err != nil {
		return nil, err
	}
	value, err := configutil.DecodeJSON([]byte(raw))
	if err != nil {
		return nil, deny("invalid native mobile manifest: %s", path)
	}
	m, ok := value.(map[string]any)
	if !ok {
		return nil, errors.New("native mobile manifest is not an object")
	}
	n, ok := m["nativeMobile"].(map[string]any)
	if !ok {
		return nil, deny("manifest has no nativeMobile contract: %s", path)
	}
	a := &assets{text(n["script"]), text(n["stylesheet"])}
	for _, pair := range []struct {
		value   string
		pattern *regexp.Regexp
	}{{a.script, scriptName}, {a.stylesheet, styleName}} {
		if !pair.pattern.MatchString(pair.value) {
			return nil, deny("manifest has an unsafe native mobile asset: %q", pair.value)
		}
	}
	if text(n["viewport"]) != viewport {
		return nil, deny("manifest has an unexpected native mobile viewport")
	}
	list, ok := m["assets"].([]any)
	if !ok {
		return nil, deny("manifest native mobile files are absent from its asset list")
	}
	for _, name := range []string{a.script, a.stylesheet} {
		found := false
		for _, v := range list {
			if s, ok := v.(string); ok && s == name {
				found = true
				break
			}
		}
		if !found {
			return nil, deny("manifest native mobile files are absent from its asset list")
		}
		asset := join(parent(path), name)
		m, err := os.Stat(asset)
		if !regular(asset) || err != nil || m.Size() == 0 {
			return nil, deny("missing or unsafe native mobile asset: %s", asset)
		}
	}
	return a, nil
}
func (a *assets) block(includeViewport bool) string {
	meta := ""
	if includeViewport {
		meta = `<meta name="viewport" content="` + viewport + `">`
	}
	return start + meta + `<link rel="stylesheet" href="/example.invalid/` + a.stylesheet + `" data-kitty-netdata-mobile="stylesheet"><script defer src="/example.invalid/` + a.script + `" data-kitty-netdata-mobile="script"></script>` + end
}
func readRegular(path string) (string, os.FileInfo, error) {
	m, e := os.Lstat(path)
	if os.IsNotExist(e) {
		e = deny("missing Netdata entrypoint: %s", path)
	}
	if e != nil {
		return "", nil, e
	}
	if !m.Mode().IsRegular() {
		return "", nil, deny("refusing non-regular Netdata entrypoint: %s", path)
	}
	t, e := readText(path)
	if e != nil {
		return "", nil, e
	}
	return strings.ReplaceAll(strings.ReplaceAll(t, "\r\n", "\n"), "\r", "\n"), m, nil
}
func span(document, path string) (int, int, error) {
	s, e := strings.Count(document, start), strings.Count(document, end)
	if s == 0 && e == 0 {
		return -1, -1, nil
	}
	if s != 1 || e != 1 {
		return 0, 0, deny("malformed managed viewport markers in %s", path)
	}
	a := strings.Index(document, start)
	b := strings.Index(document[a:], end)
	if b < 0 {
		return 0, 0, deny("reversed managed viewport markers in %s", path)
	}
	return a, a + b + len(end), nil
}

type change struct{ path, original, updated, status string }

func plan(action, path string, a *assets) (change, error) {
	doc, _, e := readRegular(path)
	if e != nil {
		return change{}, e
	}
	c := change{path: path, original: doc, updated: doc}
	i, j, e := span(doc, path)
	if e != nil {
		return c, e
	}
	if action == "remove" {
		c.status = "unchanged"
		if i >= 0 {
			c.updated = doc[:i] + doc[j:]
			c.status = "removed"
		}
		return c, nil
	}
	if action == "check" && i < 0 {
		return c, deny("Netdata entrypoint has no managed native mobile assets: %s", path)
	}
	outside := doc
	if i >= 0 {
		outside = doc[:i] + doc[j:]
	}
	missing, e := missingViewport(outside, path)
	if e != nil {
		return c, e
	}
	block := a.block(missing)
	if i >= 0 {
		if action == "check" {
			if doc[i:j] != block {
				return c, deny("stale managed viewport block in %s", path)
			}
			if len(viewports(doc)) != 1 || strings.Count(doc, `data-kitty-netdata-mobile="stylesheet"`) != 1 || strings.Count(doc, `data-kitty-netdata-mobile="script"`) != 1 {
				return c, deny("managed entrypoint has duplicate or missing declarations: %s", path)
			}
			c.status = "managed-responsive"
		} else {
			c.updated = doc[:i] + block + doc[j:]
			if len(viewports(c.updated)) != 1 {
				return c, deny("managed entrypoint has duplicate viewport declarations: %s", path)
			}
			c.status = "refreshed"
			if c.updated == c.original {
				c.status = "unchanged"
			}
		}
	} else {
		heads := head.FindAllStringIndex(doc, -1)
		if len(heads) != 1 {
			return c, deny("expected exactly one HTML head in %s", path)
		}
		i := heads[0][1]
		c.updated = doc[:i] + block + doc[i:]
		c.status = "injected"
	}
	return c, nil
}
func unixMode(bits uint32) os.FileMode {
	m := os.FileMode(bits & 0777)
	if bits&04000 != 0 {
		m |= os.ModeSetuid
	}
	if bits&02000 != 0 {
		m |= os.ModeSetgid
	}
	if bits&01000 != 0 {
		m |= os.ModeSticky
	}
	return m
}
func execute(action, root string, manifest *string, best bool) error {
	var a *assets
	var e error
	if action != "remove" {
		a, e = loadAssets(root, manifest)
		if e != nil {
			if best && isInvalid(e) {
				fmt.Fprintln(os.Stderr, "warning:", e)
				return nil
			}
			return e
		}
	}
	var changes []change
	var problems []string
	for _, relative := range entries {
		c, e := plan(action, join(root, relative), a)
		if e == nil {
			changes = append(changes, c)
		} else if isInvalid(e) {
			problems = append(problems, e.Error())
		} else {
			return e
		}
	}
	if !best && len(problems) > 0 {
		return deny("%s", strings.Join(problems, "; "))
	}
	if action != "check" {
		for _, c := range changes {
			if c.original == c.updated {
				continue
			}
			_, m, e := readRegular(c.path)
			if e != nil {
				return e
			}
			s := m.Sys().(*syscall.Stat_t)
			bits := uint32(s.Mode) & 07777 &^ 04000
			if runtime.GOOS != "linux" || bits&0010 != 0 {
				bits &^= 02000
			}
			mode := unixMode(bits)
			owner := [2]int{int(s.Uid), int(s.Gid)}
			if e = configutil.AtomicWrite(c.path, []byte(c.updated), &mode, &owner); e != nil {
				return e
			}
		}
	}
	for _, c := range changes {
		if _, e = fmt.Fprintf(os.Stdout, "%s: %s\n", c.status, c.path); e != nil {
			return e
		}
	}
	for _, problem := range problems {
		fmt.Fprintln(os.Stderr, "warning:", problem)
	}
	return nil
}
func activeAssets(path string) error {
	raw, e := os.ReadFile(path)
	if e != nil {
		return e
	}
	v, e := configutil.DecodeJSON(raw)
	if e != nil {
		return e
	}
	m, ok := v.(map[string]any)
	if !ok {
		return deny("invalid Netdata asset manifest")
	}
	var names []string
	switch a := m["assets"].(type) {
	case nil:
		if _, present := m["assets"]; present {
			return deny("invalid Netdata assets iterable")
		}
	case []any:
		for _, v := range a {
			if s, ok := v.(string); ok {
				names = append(names, s)
			}
		}
	case map[string]any:
		for k := range a {
			names = append(names, k)
		}
		sort.Strings(names)
	case string:
	default:
		return deny("invalid Netdata assets iterable")
	}
	for _, name := range names {
		if activeName.MatchString(name) {
			if _, e = fmt.Fprintln(os.Stdout, name); e != nil {
				return e
			}
		}
	}
	return nil
}
func main() {
	args := os.Args[1:]
	if len(args) == 2 && args[0] == "active-assets" {
		if e := activeAssets(args[1]); e != nil {
			fmt.Fprintln(os.Stderr, "error:", e)
			os.Exit(1)
		}
		return
	}
	var action string
	var manifest *string
	root := "/usr/share/netdata/web"
	best, positional := false, false
	for i := 0; i < len(args); i++ {
		flag, value, inline := strings.Cut(args[i], "=")
		option := ""
		if !positional && strings.HasPrefix(flag, "--") && len(flag) > 2 {
			for _, full := range []string{"--help", "--best-effort", "--web-root", "--manifest"} {
				if strings.HasPrefix(full, flag) {
					option = full
					break
				}
			}
		} else if !positional && flag == "-h" {
			option = "--help"
		}
		if !positional && flag == "--" {
			positional = true
		} else if option == "--help" && !inline {
			fmt.Println(usage)
			return
		} else if option == "--best-effort" && !inline {
			best = true
		} else if option == "--web-root" || option == "--manifest" {
			if !inline {
				i++
				if i == len(args) {
					fmt.Fprintln(os.Stderr, usage)
					os.Exit(2)
				}
				value = args[i]
				_, e := strconv.ParseFloat(value, 64)
				if strings.HasPrefix(value, "-") && value != "-" && (e != nil || strings.ContainsAny(value, "_xXpP")) {
					fmt.Fprintln(os.Stderr, usage)
					os.Exit(2)
				}
			}
			if option == "--web-root" {
				root = value
			} else {
				manifest = &value
			}
		} else if action == "" && (args[i] == "apply" || args[i] == "remove" || args[i] == "check") {
			action = args[i]
		} else {
			fmt.Fprintln(os.Stderr, usage)
			os.Exit(2)
		}
	}
	if action == "" {
		fmt.Fprintln(os.Stderr, usage)
		os.Exit(2)
	}
	signal.Ignore(syscall.SIGXFSZ)
	if e := execute(action, root, manifest, best); e != nil {
		fmt.Fprintln(os.Stderr, "error:", e)
		os.Exit(1)
	}
}
