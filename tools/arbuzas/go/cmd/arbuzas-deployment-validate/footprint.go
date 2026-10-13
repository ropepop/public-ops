package main

import (
	"bytes"
	"encoding/json"
	"errors"
	"fmt"
	"math"
	"os"
	"os/exec"
	"path/filepath"
	"strconv"
	"strings"
	"syscall"
	"unicode/utf16"
	"unicode/utf8"
)

const footprintUsage = "usage: source_footprint.py [-h] [--manifest MANIFEST] [--ops-repo OPS_REPO]\n                           [--pixel-repo PIXEL_REPO] [--json] [--list-files]\n                           [--check]\n"
const footprintDescription = "Measure Ticket first-party production source against immutable baselines."

type footprintMetrics struct{ files, lines, bytes int64 }

func (m *footprintMetrics) add(data []byte) {
	m.files++
	m.bytes += int64(len(data))
	for at := 0; at < len(data); {
		m.lines++
		for at < len(data) && data[at] != '\n' && data[at] != '\r' {
			at++
		}
		if at < len(data) {
			cr := data[at] == '\r'
			at++
			if cr && at < len(data) && data[at] == '\n' {
				at++
			}
		}
	}
}
func (m footprintMetrics) value() map[string]any {
	return map[string]any{"files": m.files, "lines": m.lines, "bytes": m.bytes}
}
func (m footprintMetrics) repr() string {
	return fmt.Sprintf("{'files': %d, 'lines': %d, 'bytes': %d}", m.files, m.lines, m.bytes)
}

type footprintOptions struct {
	manifest, ops, pixel string
	json, files, check   bool
}

func footprintScript() string {
	if path, ok := os.LookupEnv("SOURCE_FOOTPRINT_SCRIPT_DIR"); ok {
		return path
	}
	cwd, _ := os.Getwd()
	return filepath.Join(cwd, "tools/ticket")
}
func footprintResolve(path string) string {
	if !filepath.IsAbs(path) {
		cwd, _ := os.Getwd()
		path = cwd + "/" + path
	}
	out := "/"
	for _, part := range strings.Split(path, "/") {
		switch part {
		case "", ".":
			continue
		case "..":
			out = filepath.Dir(out)
		default:
			out = filepath.Join(out, part)
			if real, err := filepath.EvalSymlinks(out); err == nil {
				out = real
			}
		}
	}
	return out
}
func footprintParse(arguments []string) (footprintOptions, bool, string) {
	script := footprintScript()
	ops := filepath.Dir(filepath.Dir(script))
	options := footprintOptions{manifest: filepath.Join(script, "source_manifest.json"), ops: ops, pixel: filepath.Join(ops, "pixel")}
	names := []string{"--manifest", "--ops-repo", "--pixel-repo", "--json", "--list-files", "--check", "--help"}
	var unknown []string
	for at := 0; at < len(arguments); {
		raw := arguments[at]
		at++
		if raw == "--" {
			unknown = append(unknown, arguments[at-1:]...)
			break
		}
		prefix, value, explicit := strings.Cut(raw, "=")
		var matches []string
		for _, name := range names {
			if strings.HasPrefix(name, prefix) {
				matches = append(matches, name)
			}
		}
		name := ""
		if strings.HasPrefix(prefix, "-h") {
			name = "--help"
		} else if strings.HasPrefix(prefix, "--") && len(matches) == 1 {
			name = matches[0]
		} else if strings.HasPrefix(prefix, "--") && len(matches) > 1 {
			return options, false, "ambiguous option: " + prefix + " could match " + strings.Join(matches, ", ")
		} else {
			unknown = append(unknown, raw)
			continue
		}
		if name == "--help" || name == "--json" || name == "--list-files" || name == "--check" {
			if explicit {
				argument := name
				if name == "--help" {
					argument = "-h/--help"
				}
				return options, false, "argument " + argument + ": ignored explicit argument " + py(value, true)
			}
			switch name {
			case "--help":
				return options, true, ""
			case "--json":
				options.json = true
			case "--list-files":
				options.files = true
			default:
				options.check = true
			}
			continue
		}
		if !explicit {
			if at == len(arguments) {
				return options, false, "argument " + name + ": expected one argument"
			}
			value = arguments[at]
			if strings.HasPrefix(value, "-") {
				number, err := strconv.ParseFloat(value, 64)
				if err != nil || math.IsInf(number, 0) || math.IsNaN(number) {
					return options, false, "argument " + name + ": expected one argument"
				}
			}
			at++
		}
		switch name {
		case "--manifest":
			options.manifest = value
		case "--ops-repo":
			options.ops = value
		default:
			options.pixel = value
		}
	}
	if len(unknown) > 0 {
		return options, false, "unrecognized arguments: " + strings.Join(unknown, " ")
	}
	options.manifest = footprintResolve(options.manifest)
	options.ops = footprintResolve(options.ops)
	options.pixel = footprintResolve(options.pixel)
	return options, false, ""
}

func footprintIODetail(path string, err error) string {
	var errno syscall.Errno
	errors.As(err, &errno)
	reason := errno.Error()
	if errno == 0 {
		reason = err.Error()
	}
	if reason != "" {
		reason = strings.ToUpper(reason[:1]) + reason[1:]
	}
	return fmt.Sprintf("[Errno %d] %s: %s", int(errno), reason, py(path, true))
}
func footprintRead(path string) []byte {
	data, err := os.ReadFile(path)
	if err != nil {
		panic(validationError(footprintIODetail(path, err)))
	}
	return data
}
func footprintJSONDetail(raw string, err error) string {
	offset := len(raw)
	label := "Expecting value"
	var syntax *json.SyntaxError
	if errors.As(err, &syntax) {
		offset = int(syntax.Offset) - 1
		message := syntax.Error()
		switch {
		case strings.Contains(message, "unexpected end of JSON input"):
			offset = len(raw)
			if strings.HasSuffix(strings.TrimSpace(raw), "{") {
				label = "Expecting property name enclosed in double quotes"
			}
		case strings.Contains(message, "after top-level value"):
			label = "Extra data"
		case strings.Contains(message, "looking for beginning of object key string"):
			label = "Expecting property name enclosed in double quotes"
			if offset > 0 && raw[offset-1] == ',' {
				offset--
				label = "Illegal trailing comma before end of object"
			}
		case strings.Contains(message, "after object key:value pair") || strings.Contains(message, "after array element"):
			label = "Expecting ',' delimiter"
		case strings.Contains(message, "after object key"):
			label = "Expecting ':' delimiter"
		case strings.Contains(message, "looking for beginning of value") && offset > 0 && raw[offset-1] == ',' && raw[offset] == ']':
			offset--
			label = "Illegal trailing comma before end of array"
		}
	} else if strings.HasSuffix(strings.TrimSpace(raw), "{") {
		label = "Expecting property name enclosed in double quotes"
	}
	if offset < 0 {
		offset = 0
	}
	if offset > len(raw) {
		offset = len(raw)
	}
	for offset > 0 && !utf8.ValidString(raw[:offset]) {
		offset--
	}
	before := raw[:offset]
	line := strings.Count(before, "\n") + 1
	column := utf8.RuneCountInString(before[strings.LastIndex(before, "\n")+1:]) + 1
	return fmt.Sprintf("%s: line %d column %d (char %d)", label, line, column, utf8.RuneCountInString(before))
}
func footprintManifest(path string) any {
	raw, err := os.ReadFile(path)
	if err != nil {
		panic(validationError("cannot read manifest " + path + ": " + footprintIODetail(path, err)))
	}
	if !utf8.Valid(raw) {
		panic(validationError("cannot read manifest " + path + ": [Errno 0] stream did not contain valid UTF-8: " + py(path, true)))
	}
	if !json.Valid(raw) {
		var syntax any
		err = json.Unmarshal(raw, &syntax)
		panic(validationError("cannot read manifest " + path + ": " + footprintJSONDetail(string(raw), err)))
	}
	if offset := jsonBoundaryOffset(raw); offset >= 0 {
		panic(validationError("cannot read manifest " + path + ": " + footprintJSONDetail(string(raw), &json.SyntaxError{Offset: int64(offset + 1)})))
	}
	decoder := json.NewDecoder(bytes.NewReader(raw))
	decoder.UseNumber()
	var value any
	checked(decoder.Decode(&value))
	if offset := footprintSemanticOffset(raw, value); offset >= 0 {
		panic(validationError("cannot read manifest " + path + ": " + footprintJSONDetail(string(raw), &json.SyntaxError{Offset: int64(offset + 1)})))
	}
	require(equal(get(value, "schema_version"), 1), "unsupported manifest schema in "+path)
	return value
}

func footprintSemanticOffset(raw []byte, value any) int {
	if !validJSONNumbers(value) {
		decoder := json.NewDecoder(bytes.NewReader(raw))
		decoder.UseNumber()
		for {
			token, err := decoder.Token()
			if err != nil {
				break
			}
			if number, ok := token.(json.Number); ok {
				if _, err := number.Float64(); err != nil {
					return int(decoder.InputOffset()) - 1
				}
			}
		}
	}
	return -1
}

func footprintGit(repo string, args ...string) ([]byte, error) {
	command := exec.Command("git", append([]string{"-C", repo}, args...)...)
	var stderr bytes.Buffer
	command.Stderr = &stderr
	data, err := command.Output()
	if err != nil {
		return nil, fmt.Errorf("git %s failed in %s: %s", strings.Join(args, " "), repo, strings.TrimSpace(strings.ToValidUTF8(stderr.String(), "�")))
	}
	return data, nil
}
func footprintGitChecked(repo string, args ...string) []byte {
	data, err := footprintGit(repo, args...)
	checked(err)
	return data
}
func footprintStrings(v any) []string {
	var out []string
	if a, ok := v.([]any); ok {
		for _, v := range a {
			if s, ok := v.(string); ok {
				out = append(out, s)
			}
		}
	}
	return out
}
func footprintText(v any) string { s, _ := v.(string); return s }
func footprintObject(v any) map[string]any {
	m, _ := v.(map[string]any)
	if m == nil {
		return map[string]any{}
	}
	return m
}
func footprintArray(v any) []any { a, _ := v.([]any); return a }
func footprintSelected(paths []string, spec any) map[string]string {
	out := map[string]string{}
	for _, path := range paths {
		excluded := false
		for _, v := range footprintStrings(get(spec, "exclude_files")) {
			if v == path {
				excluded = true
			}
		}
		for _, v := range footprintStrings(get(spec, "exclude_prefixes")) {
			if strings.HasPrefix(path, v) {
				excluded = true
			}
		}
		for _, v := range footprintStrings(get(spec, "exclude_suffixes")) {
			if strings.HasSuffix(path, v) {
				excluded = true
			}
		}
		for _, v := range footprintStrings(get(spec, "exclude_path_parts")) {
			for _, part := range strings.Split(path, "/") {
				if part == v {
					excluded = true
				}
			}
		}
		if excluded {
			continue
		}
		for _, rule := range footprintArray(get(spec, "rules")) {
			matched := false
			if files := get(rule, "files"); files != nil {
				for _, v := range footprintStrings(files) {
					if v == path {
						matched = true
					}
				}
			} else {
				prefix := footprintText(get(rule, "prefix"))
				contains := footprintText(get(rule, "name_contains"))
				extensions := footprintStrings(get(rule, "extensions"))
				matched = (prefix == "" || strings.HasPrefix(path, prefix)) && (contains == "" || strings.Contains(strings.ToLower(filepath.Base(path)), strings.ToLower(contains)))
				if len(extensions) > 0 {
					suffix := false
					for _, v := range extensions {
						if strings.HasSuffix(path, v) {
							suffix = true
						}
					}
					matched = matched && suffix
				}
			}
			if matched {
				out[path] = footprintText(get(rule, "label"))
				break
			}
		}
	}
	return out
}
func footprintDecode(data []byte) string {
	require(utf8.Valid(data), "stream did not contain valid UTF-8")
	return strings.ReplaceAll(strings.ReplaceAll(string(data), "\r\n", "\n"), "\r", "\n")
}
func footprintLogical(path string, mapping any) string {
	if old, ok := get(get(mapping, "files"), path).(string); ok {
		return old
	}
	prefixes := footprintObject(get(mapping, "prefixes"))
	for _, prefix := range sortedKeys(prefixes) {
		if old, ok := prefixes[prefix].(string); ok && strings.HasPrefix(path, prefix) {
			return old + strings.TrimPrefix(path, prefix)
		}
	}
	return path
}
func footprintPhysical(path string, mapping any) string {
	files := footprintObject(get(mapping, "files"))
	for _, current := range sortedKeys(files) {
		if old, ok := files[current].(string); ok && old == path {
			return current
		}
	}
	prefixes := footprintObject(get(mapping, "prefixes"))
	for _, current := range sortedKeys(prefixes) {
		if old, ok := prefixes[current].(string); ok && strings.HasPrefix(path, old) {
			return current + strings.TrimPrefix(path, old)
		}
	}
	return path
}
func footprintRegular(path string) bool {
	info, err := os.Stat(path)
	return err == nil && info.Mode().IsRegular()
}

type footprintMeasurement struct {
	baseline, current           footprintMetrics
	baselineFiles, currentFiles map[string]string
	protected                   map[string]any
}

func footprintMeasure(repo string, spec, mapping any, excludePixel bool) footprintMeasurement {
	commit, ok := get(spec, "baseline_commit").(string)
	require(ok, "missing baseline_commit")
	paths := footprintDecode(footprintGitChecked(repo, "ls-tree", "-r", "--full-tree", "--name-only", commit))
	var names []string
	for _, path := range strings.Split(paths, "\n") {
		if path != "" {
			names = append(names, path)
		}
	}
	baselineFiles := footprintSelected(names, spec)
	paths = footprintDecode(footprintGitChecked(repo, "ls-files", "--cached", "--others", "--exclude-standard", "-z"))
	physical := map[string]any{}
	for _, path := range strings.Split(paths, "\x00") {
		if path != "" && footprintRegular(filepath.Join(repo, path)) && !(excludePixel && strings.HasPrefix(path, "pixel/")) {
			physical[footprintLogical(path, mapping)] = path
		}
	}
	currentFiles := footprintSelected(sortedKeys(physical), spec)
	blob := func(path string) []byte { return footprintGitChecked(repo, "show", commit+":"+path) }
	var baseline, current footprintMetrics
	for path := range baselineFiles {
		baseline.add(blob(path))
	}
	for path := range currentFiles {
		current.add(footprintRead(filepath.Join(repo, physical[path].(string))))
	}
	changed := []string{}
	total := 0
	for _, path := range footprintStrings(get(spec, "protected_files")) {
		total++
		currentPath, ok := physical[path].(string)
		if !ok {
			currentPath = footprintPhysical(path, mapping)
		}
		currentPath = filepath.Join(repo, currentPath)
		if !footprintRegular(currentPath) || !bytes.Equal(footprintRead(currentPath), blob(path)) {
			changed = append(changed, path)
		}
	}
	return footprintMeasurement{baseline, current, baselineFiles, currentFiles, map[string]any{"total": total, "unchanged": total - len(changed), "changed": changed}}
}

func footprintInteger(v any) int64 {
	if b, ok := v.(bool); ok {
		if b {
			return 1
		}
		return 0
	}
	if s, ok := v.(string); ok {
		number, err := strconv.ParseInt(s, 10, 64)
		if err != nil {
			return 0
		}
		return number
	}
	if n, ok := v.(json.Number); ok {
		if i, err := n.Int64(); err == nil {
			return i
		}
	}
	n, _ := numeric(v)
	if math.IsNaN(n) {
		return 0
	}
	if n >= math.MaxInt64 {
		return math.MaxInt64
	}
	if n <= math.MinInt64 {
		return math.MinInt64
	}
	return int64(n)
}
func footprintFloat(v any) float64 {
	if s, ok := v.(string); ok {
		n, _ := strconv.ParseFloat(s, 64)
		return n
	}
	n, _ := numeric(v)
	return n
}
func footprintCut(baseline, current int64) float64 {
	if baseline <= 0 {
		return 0
	}
	return float64(baseline-current) * 100 / float64(baseline)
}
func footprintNumber(v float64) any {
	if math.IsNaN(v) || math.IsInf(v, 0) {
		return nil
	}
	raw := strconv.FormatFloat(v, 'g', -1, 64)
	if !strings.ContainsAny(raw, ".eE") {
		raw += ".0"
	}
	return json.Number(raw)
}
func footprintCheck(name string, actual, required any, passed bool) map[string]any {
	return map[string]any{"name": name, "passed": passed, "actual": actual, "required": required}
}
func footprintPayload(options footprintOptions, manifest any) map[string]any {
	mapping := decodeJSON(footprintRead(filepath.Join(footprintScript(), "pixel_paths.json")), "invalid deployment JSON")
	measurements := map[string]footprintMeasurement{}
	for _, name := range []string{"ops", "pixel"} {
		repo := options.ops
		if name == "pixel" {
			repo = options.pixel
		}
		inside, err := footprintGit(repo, "rev-parse", "--is-inside-work-tree")
		_, dotErr := os.Stat(filepath.Join(repo, ".git"))
		require(err == nil && bytes.Equal(inside, []byte("true\n")) || dotErr == nil, name+" repository not found at "+repo)
		var paths any
		if name == "pixel" {
			paths = mapping
		}
		measurements[name] = footprintMeasure(repo, get(get(manifest, "repositories"), name), paths, name == "ops")
	}
	for _, name := range []string{"ops", "pixel"} {
		expected := get(get(get(manifest, "repositories"), name), "expected_baseline")
		actual := measurements[name].baseline
		require(equal(actual.value(), expected), fmt.Sprintf("%s baseline manifest drift: expected {'files': %v, 'lines': %v, 'bytes': %v}, measured %s", name, get(expected, "files"), get(expected, "lines"), get(expected, "bytes"), actual.repr()))
	}
	contract := get(manifest, "contract")
	ops, pixel := measurements["ops"], measurements["pixel"]
	bl, cl := ops.baseline.lines+pixel.baseline.lines, ops.current.lines+pixel.current.lines
	bb, cb := ops.baseline.bytes+pixel.baseline.bytes, ops.current.bytes+pixel.current.bytes
	minimumRepo, minimumBytes := footprintFloat(get(contract, "minimum_repo_line_reduction_percent")), footprintFloat(get(contract, "minimum_combined_byte_reduction_percent"))
	required := footprintInteger(get(contract, "baseline_lines"))
	checks := []any{footprintCheck("audited baseline", bl, required, bl == required)}
	for _, row := range []struct {
		name    string
		current int64
	}{{"ops", ops.current.lines}, {"pixel", pixel.current.lines}, {"combined", cl}} {
		required := footprintInteger(get(get(contract, "maximum_lines"), row.name))
		checks = append(checks, footprintCheck(row.name+" line cap", row.current, required, row.current <= required))
	}
	required = footprintInteger(get(contract, "minimum_line_reduction"))
	checks = append(checks, footprintCheck("combined line reduction", bl-cl, required, bl-cl >= required))
	for _, name := range []string{"ops", "pixel"} {
		m := measurements[name]
		actual := footprintCut(m.baseline.lines, m.current.lines)
		checks = append(checks, footprintCheck(name+" line reduction percent", footprintNumber(actual), footprintNumber(minimumRepo), actual >= minimumRepo))
	}
	actual := footprintCut(bb, cb)
	checks = append(checks, footprintCheck("combined byte reduction percent", footprintNumber(actual), footprintNumber(minimumBytes), actual >= minimumBytes))
	protected, repositories := map[string]any{}, map[string]any{}
	for _, name := range []string{"ops", "pixel"} {
		repo := options.ops
		if name == "pixel" {
			repo = options.pixel
		}
		m := measurements[name]
		status := m.protected
		if footprintInteger(status["total"]) != 0 {
			checks = append(checks, footprintCheck(name+" protected files unchanged", status["unchanged"], status["total"], equal(status["unchanged"], status["total"])))
		}
		protected[name] = status
		v := map[string]any{"path": repo, "baseline_commit": get(get(get(manifest, "repositories"), name), "baseline_commit"), "baseline": m.baseline.value(), "current": m.current.value(), "line_reduction": m.baseline.lines - m.current.lines, "line_reduction_percent": footprintNumber(footprintCut(m.baseline.lines, m.current.lines)), "byte_reduction": m.baseline.bytes - m.current.bytes, "byte_reduction_percent": footprintNumber(footprintCut(m.baseline.bytes, m.current.bytes))}
		if options.files {
			v["baseline_files"] = m.baselineFiles
			v["current_files"] = m.currentFiles
		}
		repositories[name] = v
	}
	passed := true
	for _, v := range checks {
		if get(v, "passed") != true {
			passed = false
		}
	}
	return map[string]any{"manifest": options.manifest, "repositories": repositories, "protected_files": protected, "passed": passed, "checks": checks, "combined": map[string]any{"baseline": map[string]any{"lines": bl, "bytes": bb}, "current": map[string]any{"lines": cl, "bytes": cb}, "line_reduction": bl - cl, "line_reduction_percent": footprintNumber(footprintCut(bl, cl)), "byte_reduction": bb - cb, "byte_reduction_percent": footprintNumber(footprintCut(bb, cb))}}
}

func footprintCommas(number int64) string {
	raw := strconv.FormatInt(number, 10)
	sign := ""
	if strings.HasPrefix(raw, "-") {
		sign = "-"
		raw = raw[1:]
	}
	var out strings.Builder
	out.WriteString(sign)
	for at, c := range raw {
		if at != 0 && (len(raw)-at)%3 == 0 {
			out.WriteByte(',')
		}
		out.WriteRune(c)
	}
	return out.String()
}
func footprintHuman(value any) {
	fmt.Printf("Ticket production source footprint\nManifest: %s\n\n", footprintText(get(value, "manifest")))
	fmt.Printf("%-12s %14s %13s %10s %15s %14s %9s\n", "Repository", "Baseline lines", "Current lines", "Line cut", "Baseline bytes", "Current bytes", "Byte cut")
	for _, name := range []string{"ops", "pixel", "combined"} {
		v := get(get(value, "repositories"), name)
		if name == "combined" {
			v = get(value, name)
		}
		fmt.Printf("%-12s %14s %13s %9.2f%% %15s %14s %8.2f%%\n", name, footprintCommas(footprintInteger(get(get(v, "baseline"), "lines"))), footprintCommas(footprintInteger(get(get(v, "current"), "lines"))), footprintFloat(get(v, "line_reduction_percent")), footprintCommas(footprintInteger(get(get(v, "baseline"), "bytes"))), footprintCommas(footprintInteger(get(get(v, "current"), "bytes"))), footprintFloat(get(v, "byte_reduction_percent")))
	}
	fmt.Println("\nAcceptance")
	for _, c := range footprintArray(get(value, "checks")) {
		actual, required := get(c, "actual"), get(c, "required")
		a, r := fmt.Sprint(actual), fmt.Sprint(required)
		if n, ok := actual.(json.Number); ok && strings.ContainsAny(n.String(), ".eE") {
			a = fmt.Sprintf("%.2f%%", footprintFloat(actual))
			r = fmt.Sprintf("%.2f%%", footprintFloat(required))
		}
		status := "FAIL"
		if get(c, "passed") == true {
			status = "PASS"
		}
		fmt.Printf("[%s] %s: %s (threshold %s)\n", status, footprintText(get(c, "name")), a, r)
	}
	result := "NOT YET AT TARGET"
	if get(value, "passed") == true {
		result = "PASS"
	}
	fmt.Printf("\nRESULT: %s\n", result)
}
func footprintPrintJSON(value any) {
	var buffer bytes.Buffer
	encoder := json.NewEncoder(&buffer)
	encoder.SetEscapeHTML(false)
	encoder.SetIndent("", "  ")
	checked(encoder.Encode(value))
	for _, c := range buffer.String() {
		if c <= 127 {
			fmt.Printf("%c", c)
		} else {
			for _, u := range utf16.Encode([]rune{c}) {
				fmt.Printf("\\u%04x", u)
			}
		}
	}
}
func runFootprint(arguments []string) (code int) {
	options, help, message := footprintParse(arguments)
	if help {
		fmt.Printf("%s\n%s\n\noptions:\n  -h, --help            show this help message and exit\n  --manifest MANIFEST\n  --ops-repo OPS_REPO\n  --pixel-repo PIXEL_REPO\n  --json                emit machine-readable JSON\n  --list-files          include selected file/category maps in JSON\n  --check               exit non-zero until every reduction threshold passes\n", footprintUsage, footprintDescription)
		return 0
	}
	if message != "" {
		fmt.Fprintf(os.Stderr, "%ssource_footprint.py: error: %s\n", footprintUsage, message)
		return 2
	}
	defer func() {
		if v := recover(); v != nil {
			if problem, ok := v.(validationError); ok {
				fmt.Fprintln(os.Stderr, "source-footprint error: "+string(problem))
				code = 2
			} else {
				panic(v)
			}
		}
	}()
	value := footprintPayload(options, footprintManifest(options.manifest))
	if options.json {
		footprintPrintJSON(value)
	} else {
		footprintHuman(value)
	}
	if options.check && value["passed"] != true {
		return 1
	}
	return 0
}
