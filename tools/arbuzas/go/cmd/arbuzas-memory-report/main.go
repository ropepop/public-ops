package main

import (
	"bytes"
	"encoding/json"
	"errors"
	"fmt"
	"math"
	"math/big"
	"os"
	"os/signal"
	"path/filepath"
	"strconv"
	"strings"
	"syscall"
	"unicode"
	"unicode/utf16"
	"unicode/utf8"
)

const help = "Report Linux host memory pressure from /proc/meminfo, separating reclaimable cache.\n\nOptions:\n  --meminfo PATH        Procfs meminfo file (default: /proc/meminfo)\n  --source-label LABEL  Source label (default: meminfo path)\n  --format FORMAT       text, json, or prometheus (default: text)\n  --json                Shortcut for --format json\n  --write-dir PATH      Write latest.json, latest.txt, and latest.prom\n  -h, --help            Show this help\n"

// Floating-point JSON fields retain their existing decimal representation.
type jsonFloat float64

func (v jsonFloat) MarshalJSON() ([]byte, error) {
	f := float64(v)
	// Match the existing serializer's scientific notation thresholds.
	if f != 0 && (math.Abs(f) < 1e-5 || math.Abs(f) >= 1e16) {
		mantissa, exponent, _ := strings.Cut(strconv.FormatFloat(f, 'e', -1, 64), "e")
		power, _ := strconv.Atoi(exponent)
		return []byte(fmt.Sprintf("%se%+d", mantissa, power)), nil
	}
	value := strconv.FormatFloat(f, 'f', -1, 64)
	if !strings.Contains(value, ".") {
		value += ".0"
	}
	return []byte(value), nil
}

func report(text, source string) (map[string]any, error) {
	values := make(map[string]uint64)
	for _, line := range strings.Split(text, "\n") {
		key, raw, ok := strings.Cut(line, ":")
		if !ok {
			continue
		}
		parts := strings.Fields(raw)
		if len(parts) != 1 && !(len(parts) == 2 && parts[1] == "kB") {
			continue
		}
		digits := true
		for _, c := range []byte(parts[0]) {
			if c < '0' || c > '9' {
				digits = false
				break
			}
		}
		if value, err := strconv.ParseUint(parts[0], 10, 64); digits && err == nil {
			values[key] = value
		}
	}
	for _, key := range []string{"MemTotal", "MemFree"} {
		if _, ok := values[key]; !ok {
			return nil, fmt.Errorf("/proc/meminfo is missing required key: %s", key)
		}
	}
	total, free := values["MemTotal"], values["MemFree"]
	if total == 0 {
		return nil, errors.New("MemTotal must be greater than zero")
	}
	add := func(a, b uint64) (uint64, error) {
		if b > math.MaxUint64-a {
			return 0, errors.New("meminfo value exceeds supported range")
		}
		return a + b, nil
	}
	buffers, cached, reclaimable := values["Buffers"], values["Cached"], values["SReclaimable"]
	cache, err := add(buffers, cached)
	if err != nil {
		return nil, err
	}
	cache, err = add(cache, reclaimable)
	if err != nil {
		return nil, err
	}
	available, present := values["MemAvailable"]
	availableSource := "MemAvailable"
	if !present {
		available, err = add(free, cache)
		if err != nil {
			return nil, err
		}
		availableSource = "MemFree + Buffers + Cached + SReclaimable fallback"
	}
	anon, present := values["AnonPages"]
	if !present {
		anon, err = add(values["Active(anon)"], values["Inactive(anon)"])
		if err != nil {
			return nil, err
		}
	}
	sub := func(a, b uint64) uint64 {
		if b > a {
			return 0
		}
		return a - b
	}
	pressure, provider := sub(total, available), sub(sub(total, free), buffers)
	nonfree, used := sub(total, free), sub(sub(total, free), cache)
	cachedSlab, err := add(cached, reclaimable)
	if err != nil {
		return nil, err
	}
	swapTotal, swapFree := values["SwapTotal"], values["SwapFree"]
	swapUsed := sub(swapTotal, swapFree)
	percent := func(v uint64) jsonFloat { return jsonFloat(float64(v) * 100 / float64(total)) }
	swapPercent := jsonFloat(0)
	if swapTotal > 0 {
		swapPercent = jsonFloat(float64(swapUsed) * 100 / float64(swapTotal))
	}
	return map[string]any{
		"source": source,
		"formulas": map[string]string{
			"real_pressure":     "(MemTotal - MemAvailable) / MemTotal",
			"provider_like":     "(MemTotal - MemFree - Buffers) / MemTotal",
			"literal_nonfree":   "(MemTotal - MemFree) / MemTotal",
			"reclaimable_cache": "(Buffers + Cached + SReclaimable) / MemTotal",
		},
		"available_source": availableSource,
		"total_kb":         total, "free_kb": free, "available_kb": available,
		"buffers_kb": buffers, "cached_kb": cached, "sreclaimable_kb": reclaimable,
		"slab_kb": values["Slab"], "anon_kb": anon,
		"real_pressure_kb": pressure, "real_pressure_pct": percent(pressure),
		"provider_like_kb": provider, "provider_like_pct": percent(provider),
		"literal_nonfree_kb": nonfree, "literal_nonfree_pct": percent(nonfree),
		"reclaimable_cache_kb": cache, "reclaimable_cache_pct": percent(cache),
		"cached_and_slab_reclaimable_kb": cachedSlab, "cached_and_slab_reclaimable_pct": percent(cachedSlab),
		"used_excluding_reclaimable_kb": used, "used_excluding_reclaimable_pct": percent(used),
		"available_pct": percent(available),
		"swap_total_kb": swapTotal, "swap_free_kb": swapFree, "swap_used_kb": swapUsed,
		"swap_used_pct": swapPercent,
	}, nil
}

func formatText(r map[string]any) string {
	number := func(key string) float64 {
		if v, ok := r[key].(uint64); ok {
			return float64(v)
		}
		return float64(r[key].(jsonFloat))
	}
	mib := func(key string) string {
		digits := fmt.Sprintf("%.0f", number(key)/1024)
		for i := len(digits) - 3; i > 0; i -= 3 {
			digits = digits[:i] + "," + digits[i:]
		}
		return digits + " MiB"
	}
	swap := "0 MiB"
	if number("swap_total_kb") > 0 {
		swap = fmt.Sprintf("%s (%.1f%%)", mib("swap_used_kb"), number("swap_used_pct"))
	}
	formulas := r["formulas"].(map[string]string)
	return fmt.Sprintf("Memory source: %s\nSource of truth: %.1f%% real pressure (%s of %s) using %s\nProvider-style cached-inclusive line: %.1f%% (%s)\nCached/reclaimable shown separately: %.1f%% (%s)\n\nBreakdown:\n  Total: %s\n  Available: %s\n  Free: %s\n  Buffers: %s\n  Cached: %s\n  Reclaimable slab: %s\n  Anonymous/application pages: %s\n  Swap used: %s\n\nFormulas:\n  Real pressure: %s\n  Provider-style comparison: %s\n",
		r["source"], number("real_pressure_pct"), mib("real_pressure_kb"), mib("total_kb"), r["available_source"],
		number("provider_like_pct"), mib("provider_like_kb"), number("reclaimable_cache_pct"), mib("reclaimable_cache_kb"),
		mib("total_kb"), mib("available_kb"), mib("free_kb"), mib("buffers_kb"), mib("cached_kb"), mib("sreclaimable_kb"), mib("anon_kb"), swap,
		formulas["real_pressure"], formulas["provider_like"])
}

func formatPrometheus(r map[string]any) string {
	var out strings.Builder
	out.WriteString("# HELP arbuzas_memory_real_pressure_percent Corrected memory pressure using MemAvailable.\n")
	for _, item := range [][2]string{
		{"real_pressure_percent", "real_pressure_pct"}, {"provider_like_percent", "provider_like_pct"},
		{"reclaimable_cache_percent", "reclaimable_cache_pct"}, {"available_percent", "available_pct"},
		{"real_pressure_bytes", "real_pressure_kb"}, {"available_bytes", "available_kb"},
		{"reclaimable_cache_bytes", "reclaimable_cache_kb"}, {"total_bytes", "total_kb"}, {"provider_like_bytes", "provider_like_kb"},
	} {
		value := ""
		if strings.HasSuffix(item[0], "percent") {
			value = fmt.Sprintf("%.6f", float64(r[item[1]].(jsonFloat)))
		} else {
			value = new(big.Int).Lsh(new(big.Int).SetUint64(r[item[1]].(uint64)), 10).String()
		}
		fmt.Fprintf(&out, "# TYPE arbuzas_memory_%s gauge\narbuzas_memory_%s %s\n", item[0], item[0], value)
	}
	return out.String()
}

func formatJSON(r map[string]any) string {
	var encoded bytes.Buffer
	encoder := json.NewEncoder(&encoded)
	encoder.SetEscapeHTML(false)
	encoder.SetIndent("", "  ")
	_ = encoder.Encode(r)
	var out strings.Builder
	for _, c := range encoded.String() {
		if c <= 127 {
			out.WriteRune(c)
		} else {
			for _, unit := range utf16.Encode([]rune{c}) {
				fmt.Fprintf(&out, "\\u%04x", unit)
			}
		}
	}
	return out.String()
}

func writeAtomic(path, content string) error {
	if err := os.MkdirAll(filepath.Dir(path), 0o777); err != nil {
		return err
	}
	temporary := filepath.Join(filepath.Dir(path), fmt.Sprintf(".%s.%d.tmp", filepath.Base(path), os.Getpid()))
	if err := os.WriteFile(temporary, []byte(content), 0o666); err != nil {
		_ = os.Remove(temporary)
		return err
	}
	if err := os.Chmod(temporary, 0o644); err != nil {
		_ = os.Remove(temporary)
		return err
	}
	if err := syscall.Rename(temporary, path); err != nil {
		_ = os.Remove(temporary)
		return err
	}
	return nil
}

func ioError(err error) string {
	var errno syscall.Errno
	if errors.As(err, &errno) {
		message := []rune(errno.Error())
		message[0] = unicode.ToUpper(message[0])
		return fmt.Sprintf("%s (os error %d)", string(message), errno)
	}
	return err.Error()
}

func run(args []string) (int, string) {
	options := map[string]string{"--meminfo": "/proc/meminfo", "--source-label": "", "--format": "text", "--write-dir": ""}
	jsonOutput := false
	for i := 0; i < len(args); i++ {
		arg := args[i]
		if arg == "--help" || arg == "-h" {
			fmt.Print(help)
			return 0, ""
		}
		if arg == "--json" {
			jsonOutput = true
			continue
		}
		key, value, inline := strings.Cut(arg, "=")
		if _, ok := options[key]; !ok {
			return 2, "unrecognized arguments: " + arg
		}
		if !inline {
			if i+1 >= len(args) || strings.HasPrefix(args[i+1], "--") {
				return 2, fmt.Sprintf("argument %s: expected one argument", key)
			}
			i++
			value = args[i]
		}
		options[key] = value
	}
	format := options["--format"]
	if format != "text" && format != "json" && format != "prometheus" {
		return 2, "argument --format: invalid choice: " + format
	}
	meminfo, source := options["--meminfo"], options["--source-label"]
	if source == "" {
		source = meminfo
	}
	failure := func(message string) (int, string) { return 1, "memory-report failed: " + message }
	data, err := os.ReadFile(meminfo)
	if err != nil {
		return failure(meminfo + ": " + ioError(err))
	}
	if !utf8.Valid(data) {
		return failure(meminfo + ": stream did not contain valid UTF-8")
	}
	r, err := report(string(data), source)
	if err != nil {
		return failure(err.Error())
	}
	outputs := [][2]string{{"latest.json", formatJSON(r)}, {"latest.txt", formatText(r)}, {"latest.prom", formatPrometheus(r)}}
	if options["--write-dir"] != "" {
		for _, item := range outputs {
			if err := writeAtomic(filepath.Join(options["--write-dir"], item[0]), item[1]); err != nil {
				return failure(ioError(err))
			}
		}
	}
	output := outputs[1][1]
	if jsonOutput || format == "json" {
		output = outputs[0][1]
	} else if format == "prometheus" {
		output = outputs[2][1]
	}
	if _, err := os.Stdout.WriteString(output); err != nil {
		return failure(ioError(err))
	}
	return 0, ""
}

func main() {
	signal.Ignore(syscall.SIGPIPE)
	status, message := run(os.Args[1:])
	if status != 0 {
		fmt.Fprintln(os.Stderr, message)
	}
	os.Exit(status)
}
