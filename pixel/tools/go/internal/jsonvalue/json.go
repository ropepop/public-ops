// Current serde-compatible JSON admission, using the standard decoder.
package jsonvalue

import (
	"bytes"
	"encoding/json"
	"errors"
	"io"
	"math"
	"strconv"
	"strings"
	"unicode/utf8"
)

func Decode(raw []byte, unique bool) (any, error) {
	if !utf8.Valid(raw) || !validSurrogates(raw) {
		return nil, errors.New("invalid JSON encoding")
	}
	decoder := json.NewDecoder(bytes.NewReader(raw))
	decoder.UseNumber()
	value, err := readValue(decoder, unique)
	if err != nil {
		return nil, err
	}
	if _, err := decoder.Token(); err != io.EOF {
		return nil, errors.New("trailing JSON data")
	}
	return value, nil
}

func readValue(decoder *json.Decoder, unique bool) (any, error) {
	token, err := decoder.Token()
	if err != nil {
		return nil, err
	}
	switch value := token.(type) {
	case json.Delim:
		switch value {
		case '{':
			object := map[string]any{}
			for decoder.More() {
				token, err := decoder.Token()
				if err != nil {
					return nil, err
				}
				key, ok := token.(string)
				if !ok {
					return nil, errors.New("invalid JSON key")
				}
				entry, err := readValue(decoder, unique)
				if err != nil {
					return nil, err
				}
				if _, found := object[key]; unique && found {
					return nil, errors.New("duplicate JSON key")
				}
				object[key] = entry
			}
			closing, err := decoder.Token()
			if err != nil || closing != json.Delim('}') {
				return nil, errors.New("unterminated JSON object")
			}
			return object, nil
		case '[':
			array := []any{}
			for decoder.More() {
				entry, err := readValue(decoder, unique)
				if err != nil {
					return nil, err
				}
				array = append(array, entry)
			}
			closing, err := decoder.Token()
			if err != nil || closing != json.Delim(']') {
				return nil, errors.New("unterminated JSON array")
			}
			return array, nil
		}
		return nil, errors.New("invalid JSON delimiter")
	case json.Number:
		return normalizeNumber(value)
	default:
		return token, nil
	}
}

// Preserve the existing distinction between integers and floating JSON values.
func normalizeNumber(number json.Number) (any, error) {
	text := number.String()
	if !strings.ContainsAny(text, ".eE") && text != "-0" {
		if _, err := strconv.ParseInt(text, 10, 64); err == nil {
			return number, nil
		}
		if _, err := strconv.ParseUint(text, 10, 64); err == nil {
			return number, nil
		}
	}
	numberValue, err := number.Float64()
	if err != nil || math.IsInf(numberValue, 0) || math.IsNaN(numberValue) {
		return nil, errors.New("JSON number out of range")
	}
	format := byte('g')
	magnitude := math.Abs(numberValue)
	if magnitude == 0 || magnitude >= 1e-5 && magnitude < 1e16 {
		format = 'f'
	}
	text = strconv.FormatFloat(numberValue, format, -1, 64)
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
