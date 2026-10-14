package live

import (
	"bytes"
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"errors"
	"fmt"
	"golang.org/x/text/cases"
	"golang.org/x/text/language"
	"io"
	"math"
	"os"
	"path/filepath"
	"satiksmebot/internal/jsoncompat"
	"sort"
	"strconv"
	"strings"
	"time"
)

const liveZeroTime = "0001-01-01T00:00:00Z"

type cliVehicle struct {
	ID             string  `json:"id"`
	VehicleCode    string  `json:"vehicleCode,omitempty"`
	Mode           string  `json:"mode"`
	RouteLabel     string  `json:"routeLabel"`
	Direction      string  `json:"direction,omitempty"`
	Destination    string  `json:"destination,omitempty"`
	Latitude       float64 `json:"latitude"`
	Longitude      float64 `json:"longitude"`
	UpdatedAt      string  `json:"updatedAt"`
	Heading        int64   `json:"heading,omitempty"`
	StopID         string  `json:"stopId,omitempty"`
	StopName       string  `json:"stopName,omitempty"`
	ArrivalSeconds int64   `json:"arrivalSeconds,omitempty"`
	LowFloor       bool    `json:"lowFloor,omitempty"`
	LiveRowID      string  `json:"liveRowId,omitempty"`
	SightingCount  int64   `json:"sightingCount,omitempty"`
	Incidents      []any   `json:"incidents,omitempty"`
}
type cliInput struct {
	operation, raw, now, directory string
	catalog                        any
	vehicles                       []cliVehicle
	sightings, incidents           []any
	maxFiles                       int64
	index                          uint64
}
type cliActive struct {
	Version      string `json:"version"`
	Path         string `json:"path"`
	Hash         string `json:"hash"`
	PublishedAt  string `json:"publishedAt"`
	VehicleCount uint64 `json:"vehicleCount"`
}

func liveFields(raw []byte, field func(string, json.RawMessage) (bool, error)) error {
	d := json.NewDecoder(bytes.NewReader(raw))
	token, err := d.Token()
	if err != nil {
		return err
	}
	if token != json.Delim('{') {
		return errors.New("expected JSON object")
	}
	seen := map[string]bool{}
	for d.More() {
		before := d.InputOffset()
		key, err := d.Token()
		if err != nil {
			return err
		}
		var verified string
		if err = jsoncompat.Decode(bytes.TrimLeft(raw[before:d.InputOffset()], " \t\r\n,"), &verified); err != nil {
			return err
		}
		var value json.RawMessage
		if err = d.Decode(&value); err != nil {
			return err
		}
		name := key.(string)
		known, err := field(name, value)
		if err != nil {
			return err
		}
		if known {
			if seen[name] {
				return fmt.Errorf("duplicate field %s", name)
			}
			seen[name] = true
		}
	}
	if _, err = d.Token(); err != nil {
		return err
	}
	if d.Decode(new(any)) != io.EOF {
		return errors.New("trailing JSON")
	}
	return nil
}
func liveScalar(raw []byte, target any) error {
	if bytes.Equal(bytes.TrimSpace(raw), []byte("null")) {
		return errors.New("null scalar field")
	}
	return jsoncompat.Decode(raw, target)
}
func (v *cliVehicle) UnmarshalJSON(raw []byte) error {
	v.UpdatedAt = liveZeroTime
	return liveFields(raw, func(name string, raw json.RawMessage) (bool, error) {
		var target any
		switch name {
		case "id":
			target = &v.ID
		case "vehicleCode":
			target = &v.VehicleCode
		case "mode":
			target = &v.Mode
		case "routeLabel":
			target = &v.RouteLabel
		case "direction":
			target = &v.Direction
		case "destination":
			target = &v.Destination
		case "latitude":
			target = &v.Latitude
		case "longitude":
			target = &v.Longitude
		case "updatedAt":
			target = &v.UpdatedAt
		case "heading":
			target = &v.Heading
		case "stopId":
			target = &v.StopID
		case "stopName":
			target = &v.StopName
		case "arrivalSeconds":
			target = &v.ArrivalSeconds
		case "lowFloor":
			target = &v.LowFloor
		case "liveRowId":
			target = &v.LiveRowID
		case "sightingCount":
			target = &v.SightingCount
		case "incidents":
			if bytes.Equal(bytes.TrimSpace(raw), []byte("null")) {
				return true, errors.New("null incident list")
			}
			return true, jsoncompat.Decode(raw, &v.Incidents)
		default:
			return false, nil
		}
		return true, liveScalar(raw, target)
	})
}
func (a *cliActive) UnmarshalJSON(raw []byte) error {
	a.PublishedAt = liveZeroTime
	return liveFields(raw, func(name string, raw json.RawMessage) (bool, error) {
		var target any
		switch name {
		case "version":
			target = &a.Version
		case "path":
			target = &a.Path
		case "hash":
			target = &a.Hash
		case "publishedAt":
			target = &a.PublishedAt
		case "vehicleCount":
			target = &a.VehicleCount
		default:
			return false, nil
		}
		return true, liveScalar(raw, target)
	})
}
func decodeLiveInput(raw []byte) (cliInput, error) {
	var v cliInput
	v.now = liveZeroTime
	operation := false
	err := liveFields(raw, func(name string, raw json.RawMessage) (bool, error) {
		var target any
		switch name {
		case "operation":
			target = &v.operation
			operation = true
		case "raw":
			target = &v.raw
		case "now":
			target = &v.now
		case "directory":
			target = &v.directory
		case "maxFiles":
			target = &v.maxFiles
		case "index":
			target = &v.index
		case "catalog":
			return true, jsoncompat.Decode(raw, &v.catalog)
		case "vehicles":
			return true, json.Unmarshal(raw, &v.vehicles)
		case "sightings":
			return true, jsoncompat.Decode(raw, &v.sightings)
		case "incidents":
			return true, jsoncompat.Decode(raw, &v.incidents)
		default:
			return false, nil
		}
		return true, liveScalar(raw, target)
	})
	if err == nil && !operation {
		err = errors.New("missing field operation")
	}
	return v, err
}
func liveText(value any, key string) string {
	if m, ok := value.(map[string]any); ok {
		v, _ := m[key].(string)
		return v
	}
	return ""
}
func liveInteger(value any, key string) int64 {
	if m, ok := value.(map[string]any); ok {
		if n, ok := m[key].(json.Number); ok {
			v, _ := n.Int64()
			return v
		}
	}
	return 0
}
func liveTime(raw string) (time.Time, error) {
	if raw == "" || raw == liveZeroTime {
		return time.Now().UTC(), nil
	}
	t, err := time.Parse(time.RFC3339Nano, raw)
	if err != nil {
		return t, fmt.Errorf("invalid live timestamp: %w", err)
	}
	return t, nil
}
func liveInstant(raw string) time.Time {
	t, err := time.Parse(time.RFC3339Nano, raw)
	if err != nil {
		t, _ = time.Parse(time.RFC3339, liveZeroTime)
	}
	return t
}
func liveTimeJSON(t time.Time) string {
	out := t.Format("2006-01-02T15:04:05")
	n := t.Nanosecond()
	if n != 0 {
		digits := 9
		if n%1000000 == 0 {
			digits = 3
		} else if n%1000 == 0 {
			digits = 6
		}
		out += "." + fmt.Sprintf("%09d", n)[:digits]
	}
	return out + t.Format("Z07:00")
}
func liveAlias(raw string) string {
	raw = strings.TrimSpace(raw)
	v := strings.TrimLeft(raw, "0")
	if v == "" && raw != "" {
		return "0"
	}
	return v
}
func liveDirection(raw string) string { return strings.TrimSpace(strings.ReplaceAll(raw, ">", "-")) }
func liveLower(raw string) string     { return cases.Lower(language.Und).String(raw) }
func parseLive(raw string, catalog any, now time.Time) ([]cliVehicle, error) {
	names := map[string]string{}
	if m, ok := catalog.(map[string]any); ok {
		if stops, ok := m["stops"].([]any); ok {
			for _, s := range stops {
				name := strings.TrimSpace(liveText(s, "name"))
				if name == "" {
					continue
				}
				for _, key := range []string{strings.TrimSpace(liveText(s, "id")), strings.TrimSpace(liveText(s, "liveId")), liveAlias(liveText(s, "id")), liveAlias(liveText(s, "liveId"))} {
					if key != "" {
						if _, ok := names[key]; !ok {
							names[key] = name
						}
					}
				}
			}
		}
	}
	seen := map[string]bool{}
	out := make([]cliVehicle, 0)
	current := int64(now.Hour()*3600 + now.Minute()*60 + now.Second())
	for _, line := range strings.Split(strings.ReplaceAll(raw, "\r", ""), "\n") {
		line = strings.TrimSpace(line)
		if line == "" {
			continue
		}
		p := strings.Split(line, ",")
		for len(p) > 0 && strings.TrimSpace(p[len(p)-1]) == "" {
			p = p[:len(p)-1]
		}
		if len(p) < 9 || strings.TrimSpace(p[1]) == "" {
			continue
		}
		lng, e1 := strconv.ParseFloat(strings.TrimSpace(p[2]), 64)
		lat, e2 := strconv.ParseFloat(strings.TrimSpace(p[3]), 64)
		if e1 != nil || e2 != nil {
			continue
		}
		mode := "bus"
		switch strings.TrimSpace(p[0]) {
		case "1":
			mode = "trol"
		case "3":
			mode = "tram"
		case "4":
			mode = "minibus"
		case "5":
			mode = "seasonalbus"
		case "6":
			mode = "suburbanbus"
		}
		code := ""
		for _, s := range []string{p[7], p[6], p[1]} {
			if code = strings.TrimSpace(s); code != "" {
				break
			}
		}
		route := strings.TrimSpace(p[1])
		id := mode + ":" + route + ":" + code
		if seen[id] {
			continue
		}
		seen[id] = true
		stop := ""
		if len(p) > 9 {
			stop = strings.TrimSpace(p[9])
		}
		heading, headingErr := strconv.ParseInt(strings.TrimSpace(p[5]), 10, 64)
		if headingErr != nil {
			heading = 0
		}
		arrival := int64(0)
		if len(p) > 10 {
			if delta, e := strconv.ParseInt(strings.TrimSpace(p[10]), 10, 64); e == nil {
				arrival = (current + delta) % 86400
				if arrival < 0 {
					arrival += 86400
				}
			}
		}
		out = append(out, cliVehicle{ID: id, VehicleCode: code, Mode: mode, RouteLabel: route, Direction: strings.TrimSpace(p[8]), Latitude: lat / 1e6, Longitude: lng / 1e6, UpdatedAt: liveTimeJSON(now), Heading: heading, StopID: stop, StopName: names[stop], ArrivalSeconds: arrival, LowFloor: strings.Contains(cases.Upper(language.Und).String(strings.TrimSpace(p[6])), "L"), LiveRowID: code})
	}
	sort.SliceStable(out, func(i, j int) bool {
		a, b := out[i], out[j]
		if a.Mode != b.Mode {
			return a.Mode < b.Mode
		}
		if a.RouteLabel != b.RouteLabel {
			return a.RouteLabel < b.RouteLabel
		}
		if a.VehicleCode != b.VehicleCode {
			return a.VehicleCode < b.VehicleCode
		}
		return a.ID < b.ID
	})
	for _, v := range out {
		if math.IsNaN(v.Latitude) || math.IsInf(v.Latitude, 0) || math.IsNaN(v.Longitude) || math.IsInf(v.Longitude, 0) {
			return nil, errors.New("live vehicles contain a non-finite coordinate")
		}
	}
	return out, nil
}
func livePublicID(v cliVehicle, index uint64) string {
	mode, route := liveLower(strings.TrimSpace(v.Mode)), strings.TrimSpace(v.RouteLabel)
	seed := ""
	switch {
	case strings.TrimSpace(v.ID) != "":
		seed = "id\x00" + mode + "\x00" + route + "\x00" + liveLower(strings.TrimSpace(v.ID))
	case strings.TrimSpace(v.LiveRowID) != "":
		seed = "live-row\x00" + mode + "\x00" + route + "\x00" + strings.TrimSpace(v.LiveRowID)
	case strings.TrimSpace(v.VehicleCode) != "":
		seed = "vehicle-code\x00" + mode + "\x00" + route + "\x00" + strings.TrimSpace(v.VehicleCode)
	default:
		seed = fmt.Sprintf("fallback\x00%s\x00%s\x00%s\x00%s\x00%s\x00%d\x00%d", mode, route, liveDirection(v.Direction), liveLower(strings.TrimSpace(v.Destination)), strings.TrimSpace(v.StopID), v.ArrivalSeconds, index)
	}
	hash := uint32(2166136261)
	for _, b := range []byte(seed) {
		hash = (hash ^ uint32(b)) * 16777619
	}
	return fmt.Sprintf("vehicle:pub-%08x", hash)
}
func liveValidPublicID(raw string) bool {
	s, ok := strings.CutPrefix(raw, "vehicle:pub-")
	if !ok || len(s) != 8 {
		return false
	}
	for _, c := range s {
		if c < '0' || c > '9' {
			if c < 'a' || c > 'f' {
				return false
			}
		}
	}
	return true
}
func publicLive(v cliVehicle, index uint64) cliVehicle {
	v.ID = livePublicID(v, index)
	v.VehicleCode = ""
	v.LiveRowID = ""
	v.Latitude = math.Round(v.Latitude*1e5) / 1e5
	v.Longitude = math.Round(v.Longitude*1e5) / 1e5
	if v.UpdatedAt != "" && v.UpdatedAt != liveZeroTime {
		v.UpdatedAt = liveTimeJSON(liveInstant(v.UpdatedAt).UTC().Truncate(time.Second))
	}
	for _, item := range v.Incidents {
		if m, ok := item.(map[string]any); ok {
			if liveText(m, "scope") == "vehicle" && !liveValidPublicID(liveText(m, "subjectId")) {
				delete(m, "subjectId")
			}
			if vehicle, ok := m["vehicle"].(map[string]any); ok {
				delete(vehicle, "scopeKey")
				delete(vehicle, "liveRowId")
			}
		}
	}
	return v
}
func liveBest(vehicles []cliVehicle, item any) int {
	if publicID := liveText(item, "publicVehicleId"); publicID != "" {
		for i, v := range vehicles {
			if livePublicID(v, uint64(i)) == publicID {
				return i
			}
		}
		return -1
	}
	mode, route, direction := liveLower(strings.TrimSpace(liveText(item, "mode"))), strings.TrimSpace(liveText(item, "routeLabel")), liveDirection(liveText(item, "direction"))
	best, score := -1, int64(math.MaxInt64)
	for i, v := range vehicles {
		if liveLower(strings.TrimSpace(v.Mode)) != mode || strings.TrimSpace(v.RouteLabel) != route {
			continue
		}
		n := int64(0)
		stop := strings.TrimSpace(liveText(item, "stopId"))
		if stop != "" && !(strings.TrimSpace(v.StopID) != "" && liveAlias(v.StopID) == liveAlias(stop)) {
			if v.StopID == "" {
				n += 40
			} else {
				continue
			}
		}
		vd := liveDirection(v.Direction)
		if direction == "" || vd == "" {
			n += 10
		} else if direction != vd {
			continue
		}
		departure := liveInteger(item, "departureSeconds")
		if v.ArrivalSeconds > 0 && departure > 0 {
			d := v.ArrivalSeconds - departure
			if d < 0 {
				d = -d
			}
			if d > 43200 {
				d = 86400 - d
			}
			n += d
		} else {
			n += 300
		}
		if best < 0 || n < score {
			best = i
			score = n
		}
	}
	return best
}
func enrichLive(vehicles []cliVehicle, sightings, incidents []any) {
	for _, item := range sightings {
		if i := liveBest(vehicles, item); i >= 0 {
			vehicles[i].SightingCount++
		}
	}
	for i := range vehicles {
		vehicles[i].Incidents = nil
	}
	for _, item := range incidents {
		if liveText(item, "scope") != "vehicle" {
			continue
		}
		m, ok := item.(map[string]any)
		if !ok {
			continue
		}
		if _, ok := m["vehicle"].(map[string]any); !ok {
			continue
		}
		if i := liveBest(vehicles, m["vehicle"]); i >= 0 {
			vehicles[i].Incidents = append(vehicles[i].Incidents, item)
		}
	}
	for i := range vehicles {
		sort.SliceStable(vehicles[i].Incidents, func(a, b int) bool {
			return liveInstant(liveText(vehicles[i].Incidents[a], "lastReportAt")).After(liveInstant(liveText(vehicles[i].Incidents[b], "lastReportAt")))
		})
	}
}

type cliCanonical struct {
	ID             string  `json:"id"`
	VehicleCode    string  `json:"vehicleCode,omitempty"`
	Mode           string  `json:"mode"`
	RouteLabel     string  `json:"routeLabel"`
	Direction      string  `json:"direction,omitempty"`
	Destination    string  `json:"destination,omitempty"`
	Latitude       float64 `json:"latitude"`
	Longitude      float64 `json:"longitude"`
	Heading        int64   `json:"heading,omitempty"`
	StopID         string  `json:"stopId,omitempty"`
	StopName       string  `json:"stopName,omitempty"`
	ArrivalSeconds int64   `json:"arrivalSeconds,omitempty"`
	LowFloor       bool    `json:"lowFloor,omitempty"`
	LiveRowID      string  `json:"liveRowId,omitempty"`
}

func liveAtomic(path string, body []byte) error {
	if err := os.MkdirAll(filepath.Dir(path), 0777); err != nil {
		return fmt.Errorf("create live snapshot parent dir: %w", err)
	}
	tmp := path + ".tmp"
	file, err := os.OpenFile(tmp, os.O_WRONLY|os.O_CREATE|os.O_TRUNC, 0644)
	if err != nil {
		return fmt.Errorf("write live snapshot: %w", err)
	}
	_, err = file.Write(body)
	file.Close()
	if err != nil {
		return fmt.Errorf("write live snapshot: %w", err)
	}
	if err = os.Rename(tmp, path); err != nil {
		return fmt.Errorf("commit live snapshot: %w", err)
	}
	return nil
}
func liveResult(a cliActive, count int, changed bool) any {
	return map[string]any{"Version": a.Version, "Path": a.Path, "Hash": a.Hash, "PublishedAt": a.PublishedAt, "VehicleCount": count, "Changed": changed}
}
func publishLive(directory string, maxFiles int64, vehicles []cliVehicle, now time.Time) (any, error) {
	directory = strings.TrimSpace(directory)
	if directory == "" {
		return nil, nil
	}
	canonical := make([]cliCanonical, 0, len(vehicles))
	for _, v := range vehicles {
		canonical = append(canonical, cliCanonical{strings.TrimSpace(v.ID), strings.TrimSpace(v.VehicleCode), strings.TrimSpace(v.Mode), strings.TrimSpace(v.RouteLabel), strings.TrimSpace(v.Direction), strings.TrimSpace(v.Destination), v.Latitude, v.Longitude, v.Heading, strings.TrimSpace(v.StopID), strings.TrimSpace(v.StopName), v.ArrivalSeconds, v.LowFloor, strings.TrimSpace(v.LiveRowID)})
	}
	raw, err := json.Marshal(canonical)
	if err != nil {
		return nil, fmt.Errorf("serialize live snapshot: %w", err)
	}
	h := sha256.New()
	h.Write([]byte("satiksme-live-snapshot-v2\x00"))
	h.Write(raw)
	hash := hex.EncodeToString(h.Sum(nil))
	activePath := filepath.Join(directory, "active.json")
	previous, err := os.ReadFile(activePath)
	if err == nil {
		var active cliActive
		if err = json.Unmarshal(previous, &active); err != nil {
			return nil, fmt.Errorf("decode live snapshot active state: %w", err)
		}
		if strings.EqualFold(strings.TrimSpace(active.Hash), hash) {
			return liveResult(active, len(vehicles), false), nil
		}
	} else if !errors.Is(err, os.ErrNotExist) {
		return nil, fmt.Errorf("read live snapshot active state: %w", err)
	}
	now = now.UTC()
	version := now.Format("20060102T150405Z") + "-" + hash[:12]
	publicNow := liveTimeJSON(now.Truncate(time.Second))
	out := make([]cliVehicle, 0, len(vehicles))
	for i, v := range vehicles {
		v.UpdatedAt = publicNow
		v.SightingCount = 0
		v.Incidents = nil
		out = append(out, publicLive(v, uint64(i)))
	}
	file := version + ".json.js"
	body, err := json.MarshalIndent(map[string]any{"version": version, "generatedAt": publicNow, "vehicles": out}, "", "  ")
	if err != nil {
		return nil, err
	}
	if err = liveAtomic(filepath.Join(directory, file), append(body, '\n')); err != nil {
		return nil, err
	}
	active := cliActive{version, "transport/live/" + file, hash, liveTimeJSON(now), uint64(len(vehicles))}
	body, err = json.MarshalIndent(active, "", "  ")
	if err != nil {
		return nil, err
	}
	if err = liveAtomic(activePath, append(body, '\n')); err != nil {
		return nil, err
	}
	if maxFiles > 0 {
		entries, err := os.ReadDir(directory)
		if err != nil {
			return nil, fmt.Errorf("list live snapshot dir: %w", err)
		}
		files := []string{}
		for _, entry := range entries {
			if entry.IsDir() {
				continue
			}
			name := strings.TrimSpace(entry.Name())
			if name != "active.json" && (strings.HasSuffix(name, ".json.js") || strings.HasSuffix(name, ".json")) {
				files = append(files, name)
			}
		}
		sort.Strings(files)
		excess := int64(len(files)) - maxFiles
		for i := int64(0); i < excess; i++ {
			if err = os.Remove(filepath.Join(directory, files[i])); err != nil && !errors.Is(err, os.ErrNotExist) {
				return nil, fmt.Errorf("remove old live snapshot: %w", err)
			}
		}
	}
	return liveResult(active, len(vehicles), true), nil
}
func RunCLI(input io.Reader, output io.Writer) error {
	raw, err := io.ReadAll(io.LimitReader(input, 16*1024*1024+1))
	if err != nil {
		return err
	}
	if len(raw) > 16*1024*1024 {
		return errors.New("live request too large")
	}
	q, err := decodeLiveInput(raw)
	if err != nil {
		return fmt.Errorf("decode live request: %w", err)
	}
	var value any
	switch q.operation {
	case "parse":
		now, err := liveTime(q.now)
		if err != nil {
			return err
		}
		value, err = parseLive(q.raw, q.catalog, now)
		if err != nil {
			return err
		}
		return json.NewEncoder(output).Encode(value)
	case "public":
		if q.sightings != nil || q.incidents != nil {
			enrichLive(q.vehicles, q.sightings, q.incidents)
		}
		v := make([]cliVehicle, 0, len(q.vehicles))
		for i, item := range q.vehicles {
			v = append(v, publicLive(item, uint64(i)+q.index))
		}
		value = v
	case "publish":
		now, err := liveTime(q.now)
		if err != nil {
			return err
		}
		value, err = publishLive(q.directory, q.maxFiles, q.vehicles, now)
		if err != nil {
			return err
		}
	default:
		return errors.New("unknown live operation")
	}
	return json.NewEncoder(output).Encode(value)
}
