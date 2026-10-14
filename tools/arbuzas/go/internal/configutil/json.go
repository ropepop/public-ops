package configutil

import (
	"bytes"
	"encoding/json"
	"errors"
	"io"
	"math"
	"reflect"
	"strconv"
	"strings"
	"unicode/utf8"
)

func DecodeJSON(raw []byte) (any, error) {
	if !utf8.Valid(raw) || !validSurrogates(raw) {
		return nil, errors.New("invalid JSON encoding")
	}
	d := json.NewDecoder(bytes.NewReader(raw))
	d.UseNumber()
	var v any
	if err := d.Decode(&v); err != nil {
		return nil, err
	}
	if d.Decode(new(any)) != io.EOF {
		return nil, errors.New("trailing JSON data")
	}
	return normalizeNumbers(v)
}

// serde_json keeps integral and floating values distinct and rejects overflow.
func normalizeNumbers(v any) (any, error) {
	switch value := v.(type) {
	case []any:
		for i, item := range value {
			normalized, err := normalizeNumbers(item)
			if err != nil {
				return nil, err
			}
			value[i] = normalized
		}
	case map[string]any:
		for key, item := range value {
			normalized, err := normalizeNumbers(item)
			if err != nil {
				return nil, err
			}
			value[key] = normalized
		}
	case json.Number:
		text := value.String()
		if !strings.ContainsAny(text, ".eE") && text != "-0" {
			if _, err := strconv.ParseInt(text, 10, 64); err == nil {
				return value, nil
			}
			if _, err := strconv.ParseUint(text, 10, 64); err == nil {
				return value, nil
			}
		}
		n, err := value.Float64()
		if err != nil || math.IsInf(n, 0) || math.IsNaN(n) {
			return nil, errors.New("JSON number out of range")
		}
		format := byte('g')
		magnitude := math.Abs(n)
		if magnitude == 0 || magnitude >= 1e-5 && magnitude < 1e16 {
			format = 'f'
		}
		text = strconv.FormatFloat(n, format, -1, 64)
		if mantissa, exponent, found := strings.Cut(text, "e"); found {
			power, _ := strconv.Atoi(exponent)
			text = mantissa + "e"
			if power >= 0 {
				text += "+"
			}
			text += strconv.Itoa(power)
		} else if !strings.Contains(text, ".") {
			text += ".0"
		}
		return json.Number(text), nil
	}
	return v, nil
}

// Match the existing Go validator's rejection of unpaired UTF-16 escapes.
func validSurrogates(raw []byte) bool {
	inside := false
	depth := 0
	for i := 0; i < len(raw); i++ {
		if !inside {
			if raw[i] == '{' || raw[i] == '[' {
				depth++
				if depth >= 128 {
					return false
				}
			}
			if raw[i] == '}' || raw[i] == ']' {
				depth--
			}
		}
		if raw[i] == '"' {
			inside = !inside
			continue
		}
		if !inside || raw[i] != '\\' {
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

func Get(v any, keys ...string) any {
	for _, key := range keys {
		m, ok := v.(map[string]any)
		if !ok {
			return nil
		}
		v = m[key]
	}
	return v
}

func Equal(a, b any) bool {
	if x, ok := a.(map[string]any); ok {
		y, ok := b.(map[string]any)
		if !ok || len(x) != len(y) {
			return false
		}
		for k, v := range x {
			w, ok := y[k]
			if !ok || !Equal(v, w) {
				return false
			}
		}
		return true
	}
	if x, ok := a.([]any); ok {
		y, ok := b.([]any)
		if !ok || len(x) != len(y) {
			return false
		}
		for i, v := range x {
			if !Equal(v, y[i]) {
				return false
			}
		}
		return true
	}
	if x, ok := a.(json.Number); ok {
		y, ok := b.(json.Number)
		if !ok {
			return false
		}
		if strings.ContainsAny(x.String(), ".eE") != strings.ContainsAny(y.String(), ".eE") {
			return false
		}
		if strings.ContainsAny(x.String(), ".eE") {
			xf, xe := x.Float64()
			yf, ye := y.Float64()
			return xe == nil && ye == nil && xf == yf
		}
		xi, xe := strconv.ParseInt(x.String(), 10, 64)
		yi, ye := strconv.ParseInt(y.String(), 10, 64)
		if xe == nil && ye == nil {
			return xi == yi
		}
		xu, xe := strconv.ParseUint(x.String(), 10, 64)
		yu, ye := strconv.ParseUint(y.String(), 10, 64)
		return xe == nil && ye == nil && xu == yu
	}
	return reflect.DeepEqual(a, b)
}
