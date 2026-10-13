// Deployment policy only; Docker, HTTP, root execution and release effects stay adapters.
package main

import (
	"encoding/json"
	"fmt"
	"io"
	"os"
	"reflect"
	"regexp"
	"sort"
	"strconv"
	"strings"
	"unicode"
	"unicode/utf8"
)

type validationError string

func require(ok bool, message string) {
	if !ok {
		panic(validationError(message))
	}
}
func checked(err error) {
	if err != nil {
		panic(validationError(err.Error()))
	}
}
func get(v any, key string) any {
	if m, ok := v.(map[string]any); ok {
		return m[key]
	}
	return nil
}
func has(v any, key string) bool {
	m, ok := v.(map[string]any)
	if !ok {
		return false
	}
	_, ok = m[key]
	return ok
}
func text(v any) string { s, ok := v.(string); require(ok, "invalid deployment string"); return s }
func items(v any) []any { a, ok := v.([]any); require(ok, "invalid deployment array"); return a }
func entries(v any) map[string]any {
	m, ok := v.(map[string]any)
	require(ok, "invalid deployment object")
	return m
}
func numeric(v any) (float64, bool) {
	switch v := v.(type) {
	case bool:
		if v {
			return 1, true
		}
		return 0, true
	case json.Number:
		n, err := v.Float64()
		return n, err == nil
	case int:
		return float64(v), true
	case int64:
		return float64(v), true
	case uint64:
		return float64(v), true
	case float64:
		return v, true
	}
	return 0, false
}
func truth(v any) bool {
	switch v := v.(type) {
	case nil:
		return false
	case bool:
		return v
	case string:
		return v != ""
	case []any:
		return len(v) > 0
	case map[string]any:
		return len(v) > 0
	}
	if n, ok := numeric(v); ok {
		return n != 0
	}
	return false
}
func equal(a, b any) bool {
	if x, ok := numeric(a); ok {
		if y, ok := numeric(b); ok {
			return x == y
		}
	}
	if x, ok := a.([]any); ok {
		y, ok := b.([]any)
		if !ok || len(x) != len(y) {
			return false
		}
		for i := range x {
			if !equal(x[i], y[i]) {
				return false
			}
		}
		return true
	}
	if x, ok := a.(map[string]any); ok {
		y, ok := b.(map[string]any)
		if !ok || len(x) != len(y) {
			return false
		}
		for k, v := range x {
			w, ok := y[k]
			if !ok || !equal(v, w) {
				return false
			}
		}
		return true
	}
	return reflect.DeepEqual(a, b)
}
func strictEqual(a, b any) bool {
	if _, ok := a.(bool); ok {
		return reflect.DeepEqual(a, b)
	}
	if _, ok := b.(bool); ok {
		return false
	}
	if x, ok := a.([]any); ok {
		y, ok := b.([]any)
		if !ok || len(x) != len(y) {
			return false
		}
		for i := range x {
			if !strictEqual(x[i], y[i]) {
				return false
			}
		}
		return true
	}
	if x, ok := a.(map[string]any); ok {
		y, ok := b.(map[string]any)
		if !ok || len(x) != len(y) {
			return false
		}
		for k, v := range x {
			w, ok := y[k]
			if !ok || !strictEqual(v, w) {
				return false
			}
		}
		return true
	}
	// serde distinguishes integral numbers from floating point, and never narrows integers.
	number := func(v any) (string, bool) {
		switch n := v.(type) {
		case json.Number:
			return n.String(), true
		case int:
			return strconv.Itoa(n), true
		case int64:
			return strconv.FormatInt(n, 10), true
		case uint64:
			return strconv.FormatUint(n, 10), true
		case float64:
			return strconv.FormatFloat(n, 'g', -1, 64) + ".0", true
		}
		return "", false
	}
	if x, ok := number(a); ok {
		y, ok := number(b)
		if !ok {
			return false
		}
		xi, xe := strconv.ParseInt(x, 10, 64)
		yi, ye := strconv.ParseInt(y, 10, 64)
		if xe == nil && ye == nil {
			return xi == yi
		}
		xu, xe := strconv.ParseUint(x, 10, 64)
		yu, ye := strconv.ParseUint(y, 10, 64)
		if xe == nil && ye == nil {
			return xu == yu
		}
		if strings.ContainsAny(x, ".eE") && strings.ContainsAny(y, ".eE") {
			xf, _ := strconv.ParseFloat(x, 64)
			yf, _ := strconv.ParseFloat(y, 64)
			return xf == yf
		}
		return false
	}
	return reflect.DeepEqual(a, b)
}
func sortedKeys(m map[string]any) []string {
	out := make([]string, 0, len(m))
	for k := range m {
		out = append(out, k)
	}
	sort.Strings(out)
	return out
}
func py(v any, repr bool) string {
	switch v := v.(type) {
	case nil:
		return "None"
	case bool:
		if v {
			return "True"
		}
		return "False"
	case string:
		if !repr {
			return v
		}
		q := '\''
		if strings.ContainsRune(v, '\'') && !strings.ContainsRune(v, '"') {
			q = '"'
		}
		var out strings.Builder
		out.WriteRune(q)
		for _, c := range v {
			switch c {
			case '\\':
				out.WriteString("\\\\")
			case '\n':
				out.WriteString("\\n")
			case '\r':
				out.WriteString("\\r")
			case '\t':
				out.WriteString("\\t")
			default:
				if c == q {
					out.WriteByte('\\')
				}
				out.WriteRune(c)
			}
		}
		out.WriteRune(q)
		return out.String()
	case []any:
		a := make([]string, len(v))
		for i, x := range v {
			a[i] = py(x, true)
		}
		return "[" + strings.Join(a, ", ") + "]"
	case map[string]any:
		a := make([]string, 0, len(v))
		for _, k := range sortedKeys(v) {
			a = append(a, py(k, true)+": "+py(v[k], true))
		}
		return "{" + strings.Join(a, ", ") + "}"
	case json.Number:
		return v.String()
	default:
		return fmt.Sprint(v)
	}
}
func readUTF8(path string) string {
	b, err := os.ReadFile(path)
	checked(err)
	require(utf8.Valid(b), "stream did not contain valid UTF-8")
	return string(b)
}
func load(path string) any {
	var b []byte
	var err error
	if path == "-" {
		b, err = io.ReadAll(os.Stdin)
	} else {
		b, err = os.ReadFile(path)
	}
	checked(err)
	require(utf8.Valid(b), "stream did not contain valid UTF-8")
	return decodeJSON(b, "invalid deployment JSON")
}
func decodeJSON(b []byte, invalidMessage string) any {
	require(utf8.Valid(b), invalidMessage)
	require(jsonBoundaryOffset(b) < 0, invalidMessage)
	d := json.NewDecoder(strings.NewReader(string(b)))
	d.UseNumber()
	var v any
	err := d.Decode(&v)
	require(err == nil, invalidMessage)
	require(validJSONNumbers(v), invalidMessage)
	var extra any
	require(d.Decode(&extra) == io.EOF, invalidMessage)
	return v
}

func validJSONNumbers(v any) bool {
	switch value := v.(type) {
	case json.Number:
		_, err := value.Float64()
		return err == nil
	case []any:
		for _, item := range value {
			if !validJSONNumbers(item) {
				return false
			}
		}
	case map[string]any:
		for _, item := range value {
			if !validJSONNumbers(item) {
				return false
			}
		}
	}
	return true
}

// Retain serde's Unicode admission and limit of 127 nested containers.
func jsonBoundaryOffset(raw []byte) int {
	inside := false
	depth := 0
	for i := 0; i < len(raw); i++ {
		if raw[i] == '"' {
			inside = !inside
			continue
		}
		if !inside {
			switch raw[i] {
			case '{', '[':
				depth++
				if depth == 128 {
					return i
				}
			case '}', ']':
				depth--
			}
			continue
		}
		if raw[i] != '\\' {
			continue
		}
		i++
		if i >= len(raw) {
			return i
		}
		if raw[i] != 'u' {
			continue
		}
		if i+4 >= len(raw) {
			return i
		}
		n, err := strconv.ParseUint(string(raw[i+1:i+5]), 16, 16)
		if err != nil {
			return i
		}
		i += 4
		if n >= 0xdc00 && n <= 0xdfff {
			return i
		}
		if n >= 0xd800 && n <= 0xdbff {
			if i+6 >= len(raw) || raw[i+1] != '\\' || raw[i+2] != 'u' {
				return min(i+1, len(raw))
			}
			low, err := strconv.ParseUint(string(raw[i+3:i+7]), 16, 16)
			if err != nil || low < 0xdc00 || low > 0xdfff {
				return min(i+6, len(raw))
			}
			i += 6
		}
	}
	return -1
}
func first(v any) any { a := items(v); require(len(a) > 0, "empty Docker inspection"); return a[0] }
func keys(v any) map[string]bool {
	out := map[string]bool{}
	if m, ok := v.(map[string]any); ok {
		for k := range m {
			out[k] = true
		}
	} else {
		for _, x := range items(v) {
			out[text(x)] = true
		}
	}
	return out
}
func setEqual(a, b map[string]bool) bool { return reflect.DeepEqual(a, b) }
func set(words ...string) map[string]bool {
	out := map[string]bool{}
	for _, v := range words {
		out[v] = true
	}
	return out
}
func contains(v any, needle string) bool {
	if s, ok := v.(string); ok {
		return strings.Contains(s, needle)
	}
	if a, ok := v.([]any); ok {
		for _, x := range a {
			if strictEqual(x, needle) {
				return true
			}
		}
	}
	return false
}
func objectEqual(actual, expected any, message string) {
	require(equal(actual, expected), message+": "+py(actual, true))
}
func regex(pattern string) *regexp.Regexp { return regexp.MustCompile(pattern) }
func output(v any)                        { e := json.NewEncoder(os.Stdout); e.SetEscapeHTML(false); checked(e.Encode(v)) }
func whitespace(c rune) bool              { return unicode.IsSpace(c) || (c >= 0x1c && c <= 0x1f) }
func uintValue(v any) (uint64, bool) {
	n, ok := v.(json.Number)
	if ok {
		x, e := strconv.ParseUint(n.String(), 10, 64)
		return x, e == nil
	}
	switch n := v.(type) {
	case uint64:
		return n, true
	case int:
		if n >= 0 {
			return uint64(n), true
		}
	case int64:
		if n >= 0 {
			return uint64(n), true
		}
	}
	return 0, false
}
func defaultValue(v any, key string, fallback any) any {
	if has(v, key) {
		return get(v, key)
	}
	return fallback
}
