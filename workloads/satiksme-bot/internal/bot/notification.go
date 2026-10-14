package bot

import (
	"bytes"
	"encoding/json"
	"errors"
	"fmt"
	"satiksmebot/internal/jsoncompat"
	"satiksmebot/internal/store"
	"strings"
)

func (d *DumpDispatcher) render(item *store.ReportDumpItem) (string, error) {
	var value map[string]json.RawMessage
	err := jsoncompat.Decode([]byte(item.Payload), &value)
	var marker string
	_ = json.Unmarshal(value["notification"], &marker)
	if !strings.HasPrefix(item.Payload, "{\"notification\":\"satiksme-report\"") && marker != "satiksme-report" {
		return item.Payload, nil
	}
	invalid := errors.New("invalid report notification")
	if err != nil {
		return "", invalid
	}
	field := func(name string, destination any) bool {
		raw, ok := value[name]
		return ok && !bytes.Equal(bytes.TrimSpace(raw), []byte("null")) && json.Unmarshal(raw, destination) == nil
	}
	var version uint32
	if !field("version", &version) {
		return "", invalid
	}
	if version != 1 {
		return "", errors.New("unsupported report notification version")
	}
	var kind string
	if !field("kind", &kind) {
		return "", invalid
	}
	at := item.CreatedAt.In(d.loc).Format("2006-01-02 15:04:05")
	switch kind {
	case "stop":
		var id, name string
		if !field("stopId", &id) || !field("stopName", &name) {
			return "", invalid
		}
		return fmt.Sprintf("Kontroles novērojums | %s\nPietura: %s (%s)\nTips: pietura", at, dumpValue(name), dumpValue(id)), nil
	case "vehicle":
		var mode, route, direction, destination string
		if !field("mode", &mode) || !field("routeLabel", &route) || !field("direction", &direction) || !field("destination", &destination) {
			return "", invalid
		}
		return fmt.Sprintf("Kontroles novērojums | %s\nTips: %s %s\nVirziens: %s\nGalamērķis: %s", at, localizedModeLabel(mode), dumpValue(route), dumpValue(direction), dumpValue(destination)), nil
	case "area":
		var lat, lon float64
		var radius int64
		var description string
		if !field("latitude", &lat) || !field("longitude", &lon) || !field("radiusMeters", &radius) || !field("description", &description) {
			return "", invalid
		}
		return fmt.Sprintf("Kontroles novērojums | %s\nTips: vieta kartē\nApgabals: %.5f, %.5f (%d m)\nApraksts: %s", at, lat, lon, radius, dumpValue(description)), nil
	}
	return "", invalid
}
