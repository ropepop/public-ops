package main

import (
	"bytes"
	"errors"
	"fmt"
	"math"
	"os"
	"os/exec"
	"os/signal"
	"path/filepath"
	"runtime"
	"sort"
	"strings"
	"syscall"
	"time"
	"unicode"
	"unicode/utf8"
)

const inventoryUsage = "usage: inventory-private-log-sources.py [-h] [--server SERVER]\n                                        [--spacetime SPACETIME]\n                                        [--spacetime-root SPACETIME_ROOT]\n                                        [--classification-file CLASSIFICATION_FILE]\n                                        [--timeout-seconds TIMEOUT_SECONDS]\n                                        [--allow-incomplete]"

type inventoryOptions struct {
	server, executable, root, classification string
	timeout                                  int64
	incomplete                               bool
	signals                                  chan os.Signal
	interrupted                              syscall.Signal
}

type inventoryEntry struct{ database, table, access, kind, note string }
type inventoryKey struct{ database, table string }

func inventoryString(v any, key, message string) string {
	s, ok := get(v, key).(string)
	require(ok, message)
	return s
}

func inventoryDecimal(value string) (int64, bool) {
	value = strings.TrimSpace(value)
	if !regex(`\A[+-]?\p{Nd}+(?:_\p{Nd}+)*\z`).MatchString(value) {
		return 0, false
	}
	var total int64
	count := 0
	for _, c := range value {
		if c == '+' || c == '-' || c == '_' {
			continue
		}
		count++
		if count > 4300 {
			return 0, false
		}
		zero := c
		for unicode.Is(unicode.Nd, zero-1) {
			zero--
		}
		digit := int64((c - zero) % 10)
		if total > (math.MaxInt64-digit)/10 {
			total = math.MaxInt64
		} else {
			total = total*10 + digit
		}
	}
	if strings.HasPrefix(value, "-") {
		total = -total
	}
	return total, true
}

func inventoryExecutable(name string) string {
	if strings.Contains(name, "/") {
		if info, err := os.Stat(name); err == nil && info.Mode().IsRegular() {
			return name
		}
		return ""
	}
	for _, directory := range filepath.SplitList(os.Getenv("PATH")) {
		path := filepath.Join(directory, name)
		if info, err := os.Stat(path); err == nil && info.Mode().IsRegular() && info.Mode().Perm()&0111 != 0 {
			return path
		}
	}
	return ""
}

func inventoryCapture(options *inventoryOptions, arguments ...string) (bool, string, string) {
	const failed = "Spacetime CLI command did not complete"
	select {
	case caught := <-options.signals:
		options.interrupted = caught.(syscall.Signal)
	default:
	}
	require(options.interrupted == 0, failed)
	if options.root != "" {
		arguments = append([]string{"--root-dir", options.root}, arguments...)
	}
	command := transport(options.executable, arguments...)
	var stdout, stderr bytes.Buffer
	command.Stdout, command.Stderr = &stdout, &stderr
	// Linux's parent-death signal belongs to the OS thread that created this child.
	runtime.LockOSThread()
	defer runtime.UnlockOSThread()
	require(command.Start() == nil, failed)
	done := make(chan error, 1)
	go func() { done <- command.Wait() }()
	timer := time.NewTimer(time.Duration(options.timeout) * time.Second)
	defer timer.Stop()
	var err error
	completed := true
	select {
	case err = <-done:
	case caught := <-options.signals:
		options.interrupted = caught.(syscall.Signal)
		completed = false
		_ = command.Process.Kill()
		err = <-done
	case <-timer.C:
		completed = false
		_ = command.Process.Kill()
		err = <-done
	}
	require(completed && utf8.Valid(stdout.Bytes()) && utf8.Valid(stderr.Bytes()), failed)
	if err != nil {
		var exit *exec.ExitError
		require(errors.As(err, &exit), failed)
	}
	return err == nil, stdout.String(), stderr.String()
}

func inventoryClasses(path string) map[inventoryKey]inventoryEntry {
	raw, err := os.ReadFile(path)
	require(err == nil, "classification file is unreadable")
	payload := decodeJSON(raw, "classification file is unreadable")
	_, object := payload.(map[string]any)
	require(object && equal(get(payload, "schemaVersion"), 1), "classification file has an unsupported schema")
	classes, ok := get(payload, "classifications").([]any)
	require(ok, "classification file has no classifications")
	out := map[inventoryKey]inventoryEntry{}
	for _, v := range classes {
		_, ok := v.(map[string]any)
		require(ok, "classification entry is invalid")
		database := inventoryString(v, "database", "classification database name is invalid")
		require(regex(`\A[A-Za-z0-9][A-Za-z0-9_-]{0,119}\z`).MatchString(database), "classification database name is invalid")
		table := inventoryString(v, "table", "classification table name is invalid")
		require(regex(`\A[A-Za-z0-9_]{1,160}\z`).MatchString(table), "classification table name is invalid")
		kind := inventoryString(v, "kind", "classification kind is invalid")
		require(kind == "canonical_log" || kind == "legacy_log_source" || kind == "application_state" || kind == "test_log_exception", "classification kind is invalid")
		note := inventoryString(v, "note", "classification note is invalid")
		require(note != "" && utf8.RuneCountInString(note) <= 200 && !strings.Contains(note, "\n"), "classification note is invalid")
		access, ok := defaultValue(v, "expectedAccess", "").(string)
		require(ok && (access == "" || access == "private" || access == "public"), "classification expected access is invalid")
		if kind == "test_log_exception" {
			require(database == "operational-logging-prod" && table == "multimusic_test_event" && access == "private", "test log exception is limited to private operational-logging-prod.multimusic_test_event")
		}
		key := inventoryKey{database, table}
		_, exists := out[key]
		require(!exists, "classification contains a duplicate table")
		out[key] = inventoryEntry{database, table, access, kind, note}
	}
	return out
}

func inventoryDatabases(raw string) [][2]string {
	require(regex(`Associated databases for user [0-9a-fA-F]{64}`).MatchString(raw), "authenticated database list output was not recognized")
	space := `[\p{Z}\t\n\v\f\r\x85]`
	row := regex(`\A` + space + `*(.*?)` + space + `*\|` + space + `*([0-9a-fA-F]{64})` + space + `*\z`)
	name := regex(`\A[A-Za-z0-9][A-Za-z0-9_-]{0,119}\z`)
	var result [][2]string
	seen := map[string]bool{}
	for _, line := range strings.FieldsFunc(raw, func(c rune) bool { return strings.ContainsRune("\n\r\v\f\x1c\x1d\x1e\u0085\u2028\u2029", c) }) {
		m := row.FindStringSubmatch(line)
		if m == nil {
			continue
		}
		identity := strings.ToLower(m[2])
		alias := ""
		for _, part := range strings.Split(m[1], ",") {
			part = strings.TrimFunc(part, whitespace)
			if name.MatchString(part) {
				alias = part
				break
			}
		}
		require(alias != "", "an associated database has no safe usable name")
		require(!seen[identity], "database list contained a duplicate identity")
		seen[identity] = true
		result = append(result, [2]string{alias, identity})
	}
	sort.Slice(result, func(i, j int) bool {
		if result[i][0] != result[j][0] {
			return result[i][0] < result[j][0]
		}
		return result[i][1] < result[j][1]
	})
	return result
}

func inventoryTables(raw string) [][2]string {
	v := decodeJSON([]byte(raw), "database schema output was not valid JSON")
	_, object := v.(map[string]any)
	tables, ok := get(v, "tables").([]any)
	require(object && ok, "database schema output had an unsupported shape")
	var result [][2]string
	for _, table := range tables {
		_, ok := table.(map[string]any)
		require(ok, "database schema contained an invalid table")
		name := inventoryString(table, "name", "database schema contained an unsafe table name")
		require(regex(`\A[A-Za-z0-9_]{1,160}\z`).MatchString(name), "database schema contained an unsafe table name")
		access := "unknown"
		if m, ok := get(table, "table_access").(map[string]any); ok {
			if _, ok := m["Private"]; ok {
				access = "private"
			} else if _, ok := m["Public"]; ok {
				access = "public"
			}
		}
		result = append(result, [2]string{name, access})
	}
	return result
}

func inventory(options *inventoryOptions) int {
	require(options.server != "" && utf8.RuneCountInString(options.server) <= 240 && strings.IndexFunc(options.server, whitespace) < 0, "server must be a bounded nickname or URL")
	require(options.timeout >= 5 && options.timeout <= 300, "timeout must be between 5 and 300 seconds")
	require(utf8.RuneCountInString(options.root) <= 1024, "Spacetime root path is too long")
	options.executable = inventoryExecutable(options.executable)
	require(options.executable != "", "Spacetime CLI is unavailable")
	classes := inventoryClasses(options.classification)
	success, stdout, _ := inventoryCapture(options, "list", "--server", options.server, "--yes")
	require(success, "authenticated private database list failed")
	databases := inventoryDatabases(stdout)
	token := regex(`(?i)(?:^|_)(?:log(?:ging|s)?|trace(?:s)?|audit(?:s)?|event(?:s)?|attempt(?:s)?|histor(?:y|ies)|batch(?:es)?|phase(?:s)?|run(?:s)?|telemetr(?:y|ies)|observabilit(?:y|ies)|diagnostic(?:s)?|breadcrumb(?:s)?|metric(?:s)?|activit(?:y|ies))(?:_|$)`)
	var candidates, unknown []inventoryEntry
	var paused, uninspectable []string
	described := 0
	for _, database := range databases {
		success, stdout, stderr := inventoryCapture(options, "describe", "--server", options.server, "--json", database[1])
		if !success {
			if regex(`(?i)database is paused`).MatchString(stderr) {
				paused = append(paused, database[0])
			} else {
				uninspectable = append(uninspectable, database[0])
			}
			continue
		}
		tables := inventoryTables(stdout)
		described++
		for _, table := range tables {
			if !token.MatchString(table[0]) {
				continue
			}
			key := inventoryKey{database[0], table[0]}
			if class, ok := classes[key]; ok {
				candidates = append(candidates, inventoryEntry{database[0], table[0], table[1], class.kind, class.note})
				if class.access != "" && class.access != table[1] {
					unknown = append(unknown, inventoryEntry{database[0], table[0], table[1], "access_mismatch", "expected " + class.access + " access"})
				}
			} else {
				unknown = append(unknown, inventoryEntry{database[0], table[0], table[1], "unclassified", "review required"})
			}
		}
	}
	canonical, private, legacy, application := 0, 0, 0, 0
	surfaces := map[inventoryKey]bool{}
	for _, entry := range candidates {
		surfaces[inventoryKey{entry.database, entry.table}] = true
		switch entry.kind {
		case "canonical_log":
			canonical++
			if entry.access == "private" {
				private++
			}
		case "legacy_log_source":
			legacy++
		case "application_state":
			application++
		}
	}
	for _, entry := range unknown {
		surfaces[inventoryKey{entry.database, entry.table}] = true
	}
	valid := canonical == 1 && private == 1
	incomplete := len(paused) > 0 || len(uninspectable) > 0
	status, contract := "ok", "ok"
	if len(unknown) > 0 || incomplete || !valid {
		status = "attention"
	}
	if !valid {
		contract = "violation"
	}
	fmt.Printf("status=%s\nassociated_databases=%d\ndescribed_databases=%d\npaused_databases=%d\nuninspectable_databases=%d\ncandidate_surfaces=%d\ncanonical_log_tables=%d\nprivate_canonical_log_tables=%d\ncanonical_log_data_contract=%s\nlegacy_log_sources=%d\napplication_state_candidates=%d\nunclassified_candidates=%d\n", status, len(databases), described, len(paused), len(uninspectable), len(surfaces), canonical, private, contract, legacy, application, len(unknown))
	sort.Slice(candidates, func(i, j int) bool {
		a, b := candidates[i], candidates[j]
		if a.kind != b.kind {
			return a.kind < b.kind
		}
		if a.database != b.database {
			return a.database < b.database
		}
		return a.table < b.table
	})
	sort.Slice(unknown, func(i, j int) bool {
		a, b := unknown[i], unknown[j]
		if a.database != b.database {
			return a.database < b.database
		}
		if a.table != b.table {
			return a.table < b.table
		}
		return a.kind < b.kind
	})
	for i, entries := range [][]inventoryEntry{candidates, unknown} {
		label := "classification"
		if i == 1 {
			label = "attention"
		}
		for _, entry := range entries {
			fmt.Printf("%s=%s database=%s table=%s access=%s note=%s\n", label, entry.kind, entry.database, entry.table, entry.access, entry.note)
		}
	}
	if !valid {
		fmt.Printf("attention=canonical_log_data_contract observed=%d private=%d required=exactly_one_private\n", canonical, private)
	}
	sort.Strings(paused)
	sort.Strings(uninspectable)
	for _, name := range paused {
		fmt.Printf("attention=paused_database database=%s\n", name)
	}
	for _, name := range uninspectable {
		fmt.Printf("attention=uninspectable_database database=%s\n", name)
	}
	if len(unknown) > 0 || !valid {
		return 2
	}
	if incomplete && !options.incomplete {
		return 3
	}
	return 0
}

func runInventory(defaultClassification string, arguments []string) (code int) {
	options := inventoryOptions{server: "https://maincloud.spacetimedb.com", executable: "spacetime", classification: defaultClassification, timeout: 60}
	parseError := func(message string) int {
		fmt.Fprintf(os.Stderr, "%s\ninventory-private-log-sources.py: error: %s\n", inventoryUsage, message)
		return 2
	}
	flags := []string{"--help", "--server", "--spacetime", "--spacetime-root", "--classification-file", "--timeout-seconds", "--allow-incomplete"}
	var unknown []string
	ended := false
	for index := 0; index < len(arguments); {
		argument := arguments[index]
		index++
		if ended || argument == "--" {
			ended = true
			unknown = append(unknown, argument)
			continue
		}
		name, value, explicit := strings.Cut(argument, "=")
		help := strings.HasPrefix(name, "-h") && !strings.HasPrefix(name, "--")
		if help && len(name) > 2 {
			explicit = false
		}
		var matching []string
		exact := false
		for _, flag := range flags {
			if flag == name {
				exact = true
			}
		}
		for _, flag := range flags {
			if exact && flag == name || !exact && strings.HasPrefix(name, "--") && len(name) > 2 && strings.HasPrefix(flag, name) {
				matching = append(matching, flag)
			}
		}
		if len(matching) > 1 {
			return parseError("ambiguous option: " + name + " could match " + strings.Join(matching, ", "))
		}
		flag := ""
		if help {
			flag = "--help"
		} else if len(matching) == 1 {
			flag = matching[0]
		} else {
			unknown = append(unknown, argument)
			continue
		}
		if flag == "--help" || flag == "--allow-incomplete" {
			if explicit {
				label := flag
				if flag == "--help" {
					label = "-h/--help"
				}
				return parseError("argument " + label + ": ignored explicit argument " + py(value, true))
			}
			if flag == "--help" {
				fmt.Printf("%s\n\nSchema-only inventory of associated private log-like tables.\n\noptions:\n  -h, --help            show this help message and exit\n  --server SERVER\n  --spacetime SPACETIME\n  --spacetime-root SPACETIME_ROOT\n  --classification-file CLASSIFICATION_FILE\n  --timeout-seconds TIMEOUT_SECONDS\n  --allow-incomplete    Return success when databases are paused or otherwise\n                        uninspectable.\n", inventoryUsage)
				return 0
			}
			options.incomplete = true
			continue
		}
		if !explicit {
			if index == len(arguments) {
				return parseError("argument " + flag + ": expected one argument")
			}
			value = arguments[index]
			negative := `\A-\p{Nd}+|\A-\p{Nd}*\.\p{Nd}+\z`
			if runtime.GOOS == "linux" {
				negative = `\A-\p{Nd}+\n?\z|\A-\p{Nd}*\.\p{Nd}+\n?\z`
			}
			if strings.HasPrefix(value, "-") && !strings.Contains(value, " ") && !regex(negative).MatchString(value) {
				return parseError("argument " + flag + ": expected one argument")
			}
			index++
		}
		switch flag {
		case "--server":
			options.server = value
		case "--spacetime":
			options.executable = value
		case "--spacetime-root":
			options.root = value
		case "--classification-file":
			options.classification = value
		case "--timeout-seconds":
			number, ok := inventoryDecimal(value)
			if !ok {
				return parseError("argument --timeout-seconds: invalid int value: " + py(value, true))
			}
			options.timeout = number
		}
	}
	if len(unknown) > 0 {
		return parseError("unrecognized arguments: " + strings.Join(unknown, " "))
	}
	options.signals = make(chan os.Signal, 1)
	signal.Notify(options.signals, syscall.SIGTERM, syscall.SIGINT)
	defer signal.Stop(options.signals)
	defer func() {
		if caught := recover(); caught != nil {
			if problem, ok := caught.(validationError); ok {
				if options.interrupted == 0 {
					fmt.Fprintln(os.Stderr, "private log-source inventory: "+string(problem))
				}
				code = 4
			} else {
				panic(caught)
			}
		}
		select {
		case caught := <-options.signals:
			options.interrupted = caught.(syscall.Signal)
		default:
		}
		if options.interrupted != 0 {
			signal.Stop(options.signals)
			signal.Reset(options.interrupted)
			_ = syscall.Kill(os.Getpid(), options.interrupted)
			time.Sleep(time.Second)
			code = 128 + int(options.interrupted)
		}
	}()
	return inventory(&options)
}
