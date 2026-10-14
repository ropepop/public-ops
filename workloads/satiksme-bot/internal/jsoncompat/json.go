// Package jsoncompat retains the current public runtime JSON admission boundaries.
package jsoncompat

import (
	"bytes"
	"encoding/json"
	"errors"
	"io"
	"strconv"
	"unicode/utf8"
)

type depthReader struct {
	io.Reader
	started, done, quoted, escaped bool
	depth                          int
}

func LimitDepth(reader io.Reader) io.Reader { return &depthReader{Reader: reader} }
func (r *depthReader) Read(p []byte) (int, error) {
	n, err := r.Reader.Read(p)
	for _, b := range p[:n] {
		if r.done {
			break
		}
		if !r.started {
			if b == ' ' || b == '\t' || b == '\r' || b == '\n' {
				continue
			}
			r.started = true
			if b != '{' && b != '[' {
				r.done = true
				break
			}
		}
		if r.quoted {
			if r.escaped {
				r.escaped = false
			} else if b == '\\' {
				r.escaped = true
			} else if b == '"' {
				r.quoted = false
			}
			continue
		}
		if b == '"' {
			r.quoted = true
		} else if b == '{' || b == '[' {
			r.depth++
			if r.depth >= 128 {
				return 0, errors.New("JSON recursion limit exceeded")
			}
		} else if b == '}' || b == ']' {
			r.depth--
			if r.depth == 0 {
				r.done = true
			}
		}
	}
	return n, err
}
func DecodeGo(raw []byte, target any) error {
	var first json.RawMessage
	if err := json.NewDecoder(LimitDepth(bytes.NewReader(raw))).Decode(&first); err != nil {
		return err
	}
	// Value boundaries reject non-finite numbers, including ignored properties.
	var finite any
	if err := json.Unmarshal(first, &finite); err != nil {
		return err
	}
	d := json.NewDecoder(bytes.NewReader(first))
	d.UseNumber()
	return d.Decode(target)
}
func DecodeFirst(raw []byte, target any) error {
	var first json.RawMessage
	if err := json.NewDecoder(LimitDepth(bytes.NewReader(raw))).Decode(&first); err != nil {
		return err
	}
	if !utf8.Valid(first) {
		return errors.New("invalid JSON encoding")
	}
	quoted := false
	raw = first
	for i := 0; i < len(raw); i++ {
		if raw[i] == '"' {
			quoted = !quoted
			continue
		}
		if !quoted || raw[i] != '\\' {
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
	return DecodeGo(raw, target)
}
func Decode(raw []byte, target any) error {
	d := json.NewDecoder(LimitDepth(bytes.NewReader(raw)))
	var first json.RawMessage
	if err := d.Decode(&first); err != nil {
		return err
	}
	if d.Decode(new(any)) != io.EOF {
		return errors.New("invalid trailing JSON")
	}
	return DecodeFirst(first, target)
}
