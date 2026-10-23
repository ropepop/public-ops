package web

import (
	"bytes"
	"encoding/json"
	"errors"
	"io"
	"strconv"
	"unicode/utf8"
)

// Reuse the accepted shared auth decoder for current serde JSON boundaries.
func decodeCurrentJSON(raw []byte, target any) error {
	if !utf8.Valid(raw) {
		return errors.New("invalid JSON encoding")
	}
	inside, depth := false, 0
	for i := 0; i < len(raw); i++ {
		if !inside {
			if raw[i] == '{' || raw[i] == '[' {
				depth++
				if depth >= 128 {
					return errors.New("JSON recursion limit exceeded")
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
			return errors.New("invalid JSON escape")
		}
		if raw[i] != 'u' {
			continue
		}
		if i+4 >= len(raw) {
			return errors.New("invalid JSON escape")
		}
		n, err := strconv.ParseUint(string(raw[i+1:i+5]), 16, 16)
		if err != nil {
			return err
		}
		i += 4
		if n >= 0xdc00 && n <= 0xdfff {
			return errors.New("invalid JSON surrogate")
		}
		if n >= 0xd800 && n <= 0xdbff {
			if i+6 >= len(raw) || raw[i+1] != '\\' || raw[i+2] != 'u' {
				return errors.New("invalid JSON surrogate")
			}
			low, err := strconv.ParseUint(string(raw[i+3:i+7]), 16, 16)
			if err != nil || low < 0xdc00 || low > 0xdfff {
				return errors.New("invalid JSON surrogate")
			}
			i += 6
		}
	}
	decoder := json.NewDecoder(bytes.NewReader(raw))
	decoder.UseNumber()
	var value any
	if err := decoder.Decode(&value); err != nil {
		return err
	}
	if decoder.Decode(new(any)) != io.EOF {
		return errors.New("trailing JSON data")
	}
	if err := finiteNumbers(value); err != nil {
		return err
	}
	if target, ok := target.(*any); ok && target != nil && *target == nil {
		*target = value
		return nil
	}
	decoder = json.NewDecoder(bytes.NewReader(raw))
	decoder.UseNumber()
	return decoder.Decode(target)
}

func finiteNumbers(value any) error {
	switch value := value.(type) {
	case json.Number:
		if _, err := value.Float64(); err != nil {
			return err
		}
	case []any:
		for _, item := range value {
			if err := finiteNumbers(item); err != nil {
				return err
			}
		}
	case map[string]any:
		for _, item := range value {
			if err := finiteNumbers(item); err != nil {
				return err
			}
		}
	}
	return nil
}
