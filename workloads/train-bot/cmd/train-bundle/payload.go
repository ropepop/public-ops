package main

import (
	"bytes"
	"encoding/json"
	"errors"
	"fmt"
	"strconv"
	"unicode/utf8"
)

type base struct {
	ServiceDate   string    `json:"serviceDate"`
	SourceVersion string    `json:"sourceVersion"`
	Stations      []station `json:"stations"`
	Trains        []train   `json:"trains"`
	Stops         []stop    `json:"stops"`
}

type station struct {
	ID            string           `json:"id"`
	Name          string           `json:"name"`
	NormalizedKey string           `json:"normalizedKey"`
	Latitude      *json.RawMessage `json:"latitude,omitempty"`
	Longitude     *json.RawMessage `json:"longitude,omitempty"`
}

type train struct {
	ID          string `json:"id"`
	ServiceDate string `json:"serviceDate"`
	FromStation string `json:"fromStation"`
	ToStation   string `json:"toStation"`
	DepartureAt string `json:"departureAt"`
	ArrivalAt   string `json:"arrivalAt"`
}

type stop struct {
	TrainInstanceID string           `json:"trainInstanceId"`
	StationID       string           `json:"stationId"`
	StationName     string           `json:"stationName"`
	Seq             int64            `json:"seq"`
	ArrivalAt       *string          `json:"arrivalAt,omitempty"`
	DepartureAt     *string          `json:"departureAt,omitempty"`
	Latitude        *json.RawMessage `json:"latitude,omitempty"`
	Longitude       *json.RawMessage `json:"longitude,omitempty"`
}

func (v *base) UnmarshalJSON(data []byte) error {
	type plain base
	return decodeObject(data, (*plain)(v), []string{"serviceDate", "sourceVersion"}, []string{"stations", "trains", "stops"})
}
func (v *station) UnmarshalJSON(data []byte) error {
	type plain station
	return decodeObject(data, (*plain)(v), []string{"id", "name", "normalizedKey"}, []string{"latitude", "longitude"})
}
func (v *train) UnmarshalJSON(data []byte) error {
	type plain train
	return decodeObject(data, (*plain)(v), []string{"id", "serviceDate", "fromStation", "toStation", "departureAt", "arrivalAt"}, nil)
}
func (v *stop) UnmarshalJSON(data []byte) error {
	type plain stop
	return decodeObject(data, (*plain)(v), []string{"trainInstanceId", "stationId", "stationName", "seq"}, []string{"arrivalAt", "departureAt", "latitude", "longitude"})
}

// Match serde's exact field names, required fields and duplicate-field rejection.
func decodeObject(data []byte, out any, required, optional []string) error {
	decoder := json.NewDecoder(bytes.NewReader(data))
	first, err := decoder.Token()
	if err != nil {
		return err
	}
	if first != json.Delim('{') {
		return errors.New("expected JSON object")
	}
	known := make(map[string]bool, len(required)+len(optional))
	for _, key := range required {
		known[key] = true
	}
	for _, key := range optional {
		known[key] = true
	}
	fields := map[string]json.RawMessage{}
	for decoder.More() {
		token, err := decoder.Token()
		if err != nil {
			return err
		}
		key := token.(string)
		var value json.RawMessage
		if err := decoder.Decode(&value); err != nil {
			return err
		}
		if known[key] {
			if _, found := fields[key]; found {
				return fmt.Errorf("duplicate field %s", key)
			}
			fields[key] = value
		}
	}
	if _, err := decoder.Token(); err != nil {
		return err
	}
	for _, key := range required {
		if value, ok := fields[key]; !ok || bytes.Equal(bytes.TrimSpace(value), []byte("null")) {
			return fmt.Errorf("missing or null field %s", key)
		}
	}
	filtered, err := json.Marshal(fields)
	if err != nil {
		return err
	}
	return json.Unmarshal(filtered, out)
}

// Reuse the established Ops admission check for serde's Unicode and depth limits.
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

func readBase(data []byte) (base, error) {
	if !utf8.Valid(data) || jsonBoundaryOffset(data) >= 0 {
		return base{}, errors.New("invalid JSON input")
	}
	var out base
	err := json.Unmarshal(data, &out)
	return out, err
}
