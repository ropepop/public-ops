package configutil

import (
	"encoding/json"
	"fmt"
	"sort"
	"strings"
	"unicode"
)

func Whitespace(c rune) bool { return unicode.IsSpace(c) || c >= 0x1c && c <= 0x1f }
func Trim(s string) string   { return strings.TrimFunc(s, Whitespace) }

func Repr(s string) string {
	q := '\''
	if strings.ContainsRune(s, '\'') && !strings.ContainsRune(s, '"') {
		q = '"'
	}
	var out strings.Builder
	out.WriteRune(q)
	for _, c := range s {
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
				out.WriteRune(c)
			} else if unicode.IsControl(c) {
				fmt.Fprintf(&out, "\\x%02x", c)
			} else {
				out.WriteRune(c)
			}
		}
	}
	out.WriteRune(q)
	return out.String()
}

func Truth(v any) bool {
	switch v := v.(type) {
	case nil:
		return false
	case bool:
		return v
	case string:
		return v != ""
	case json.Number:
		n, err := v.Float64()
		return err != nil || n != 0
	case []any:
		return len(v) != 0
	case map[string]any:
		return len(v) != 0
	}
	return false
}

func PythonString(v any, nested bool) string {
	switch v := v.(type) {
	case nil:
		return "None"
	case bool:
		if v {
			return "True"
		}
		return "False"
	case string:
		if nested {
			return Repr(v)
		}
		return v
	case json.Number:
		return v.String()
	case []any:
		items := make([]string, len(v))
		for i, item := range v {
			items[i] = PythonString(item, true)
		}
		return "[" + strings.Join(items, ", ") + "]"
	case map[string]any:
		keys := make([]string, 0, len(v))
		for key := range v {
			keys = append(keys, key)
		}
		sort.Strings(keys)
		items := make([]string, 0, len(v))
		for _, key := range keys {
			items = append(items, Repr(key)+": "+PythonString(v[key], true))
		}
		return "{" + strings.Join(items, ", ") + "}"
	}
	panic("unexpected JSON value")
}
