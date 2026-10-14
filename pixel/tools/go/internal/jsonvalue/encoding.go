package jsonvalue

import "strconv"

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
