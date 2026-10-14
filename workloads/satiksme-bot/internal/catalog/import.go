package catalog

import (
	"archive/zip"
	"bytes"
	"encoding/csv"
	"fmt"
	"io"
	"math"
	"satiksmebot/internal/model"
	"sort"
	"strconv"
	"strings"
	"time"
	"unicode/utf8"
)

func importLossy(raw []byte) string {
	var out strings.Builder
	for len(raw) > 0 {
		r, n := utf8.DecodeRune(raw)
		if r != utf8.RuneError || n > 1 {
			out.Write(raw[:n])
			raw = raw[n:]
			continue
		}
		n = 1
		limit := 1
		switch {
		case raw[0] >= 0xc2 && raw[0] <= 0xdf:
			limit = 2
		case raw[0] >= 0xe0 && raw[0] <= 0xef:
			limit = 3
		case raw[0] >= 0xf0 && raw[0] <= 0xf4:
			limit = 4
		}
		for n < limit && n < len(raw) {
			b := raw[n]
			if b < 0x80 || b > 0xbf || n == 1 && (raw[0] == 0xe0 && b < 0xa0 || raw[0] == 0xed && b >= 0xa0 || raw[0] == 0xf0 && b < 0x90 || raw[0] == 0xf4 && b >= 0x90) {
				break
			}
			n++
		}
		out.WriteRune(utf8.RuneError)
		raw = raw[n:]
	}
	return out.String()
}
func importNumber(raw string) float64 {
	raw = strings.TrimSpace(raw)
	if strings.ContainsAny(raw, "_xXpP") {
		return 0
	}
	u := raw
	if strings.HasPrefix(u, "+") || strings.HasPrefix(u, "-") {
		u = u[1:]
	}
	if strings.EqualFold(u, "nan") {
		return math.NaN()
	}
	n, err := strconv.ParseFloat(raw, 64)
	if err != nil {
		if e, ok := err.(*strconv.NumError); !ok || e.Err != strconv.ErrRange {
			return 0
		}
	}
	return n
}
func importCoordinate(raw string) float64 {
	value := importNumber(raw)
	if math.IsInf(value, 0) {
		u := strings.TrimLeft(strings.TrimSpace(raw), "+-")
		if !strings.EqualFold(u, "inf") && !strings.EqualFold(u, "infinity") {
			return 0
		}
	}
	if value > 1000 {
		return value / 100000
	}
	return value
}
func importIDs(raw string) []string {
	var out []string
	for _, s := range strings.Split(raw, ",") {
		if s = strings.TrimSpace(s); s != "" {
			out = append(out, s)
		}
	}
	return out
}
func importCell(row []string, i int) string {
	if i < len(row) {
		return strings.TrimSpace(row[i])
	}
	return ""
}
func importCSV(raw []byte, delimiter rune, lazy bool) *csv.Reader {
	r := csv.NewReader(strings.NewReader(importLossy(raw)))
	r.Comma = delimiter
	r.FieldsPerRecord = -1
	r.LazyQuotes = lazy
	return r
}
func importTable(raw []byte, visit func(map[string]string)) error {
	r := importCSV(raw, ',', false)
	header, err := r.Read()
	if err == io.EOF {
		return nil
	}
	if err != nil {
		return err
	}
	for i := range header {
		header[i] = strings.TrimSpace(strings.TrimLeft(header[i], "\ufeff"))
	}
	for {
		row, err := r.Read()
		if err == io.EOF {
			return nil
		}
		if err != nil {
			return err
		}
		value := make(map[string]string, len(header))
		for i, name := range header {
			value[name] = importCell(row, i)
		}
		visit(value)
	}
}
func importRouteKey(r model.Route) string {
	return strings.TrimSpace(r.Mode) + "|" + strings.TrimSpace(r.Label) + "|" + strings.TrimSpace(r.Name)
}
func importFirst(values ...string) string {
	for _, s := range values {
		if s = strings.TrimSpace(s); s != "" {
			return s
		}
	}
	return ""
}

type importGTFSStop struct {
	name     string
	lat, lon float64
}
type importSet map[string]bool

func importSorted(set importSet) []string {
	if len(set) == 0 {
		return nil
	}
	out := make([]string, 0, len(set))
	for s := range set {
		out = append(out, s)
	}
	sort.Strings(out)
	return out
}
func importZip(raw []byte) (map[string]*zip.File, error) {
	if len(raw) == 0 {
		return nil, nil
	}
	r, err := zip.NewReader(bytes.NewReader(raw), int64(len(raw)))
	if err != nil {
		return nil, fmt.Errorf("open gtfs zip: %w", err)
	}
	files := map[string]*zip.File{}
	for _, file := range r.File {
		if _, ok := files[file.Name]; !ok {
			files[file.Name] = file
		}
	}
	return files, nil
}
func importZipFile(files map[string]*zip.File, name string) ([]byte, error) {
	file := files[name]
	if file == nil {
		return nil, nil
	}
	if file.Flags&1 != 0 {
		return nil, fmt.Errorf("encrypted gtfs %s", name)
	}
	r, err := file.Open()
	if err != nil {
		return nil, fmt.Errorf("read gtfs %s: %w", name, err)
	}
	defer r.Close()
	raw, err := io.ReadAll(r)
	if err != nil {
		return nil, fmt.Errorf("read gtfs %s: %w", name, err)
	}
	return raw, nil
}
func Import(stopsRaw, routesRaw, gtfsRaw []byte) (*model.Catalog, error) {
	stops := map[string]model.Stop{}
	r := importCSV(stopsRaw, ';', true)
	for index := 0; ; index++ {
		row, err := r.Read()
		if err == io.EOF {
			break
		}
		if err != nil {
			return nil, fmt.Errorf("parse stops source: %w", err)
		}
		id := importCell(row, 0)
		if index == 0 || id == "" {
			continue
		}
		stops[id] = model.Stop{ID: id, LiveID: importCell(row, 1), Name: importCell(row, 6), Latitude: importCoordinate(importCell(row, 3)), Longitude: importCoordinate(importCell(row, 4)), NearbyStopIDs: importIDs(importCell(row, 5))}
	}
	var sourceRoutes []model.Route
	label, mode, name := "", "", ""
	text := importLossy(routesRaw)
	lines := strings.Split(text, "\n")
	if strings.HasSuffix(text, "\n") {
		lines = lines[:len(lines)-1]
	}
	for index, line := range lines {
		if len(line) >= 65536 {
			return nil, fmt.Errorf("parse routes source: token too long")
		}
		line = strings.TrimSpace(strings.TrimLeft(line, "\ufeff"))
		row := strings.Split(line, ";")
		if index == 0 || len(row) < 15 {
			continue
		}
		if s := strings.TrimSpace(row[0]); s != "" {
			label = s
		}
		if s := strings.TrimSpace(row[3]); s != "" {
			mode = s
		}
		if s := strings.TrimSpace(row[10]); s != "" {
			name = s
		}
		ids := importIDs(row[14])
		if len(ids) == 0 {
			ids = importIDs(row[13])
		}
		if label != "" && mode != "" && name != "" && len(ids) > 0 {
			sourceRoutes = append(sourceRoutes, model.Route{Label: label, Mode: mode, Name: name, StopIDs: ids})
		}
	}
	files, err := importZip(gtfsRaw)
	if err != nil {
		return nil, err
	}
	gtfsStops := map[string]importGTFSStop{}
	stopRoutes := map[string]map[string]model.Route{}
	gtfsRoutes := map[string]model.Route{}
	if files["stops.txt"] != nil {
		raw, err := importZipFile(files, "stops.txt")
		if err != nil {
			return nil, err
		}
		if err = importTable(raw, func(v map[string]string) {
			if id := v["stop_id"]; id != "" {
				gtfsStops[id] = importGTFSStop{v["stop_name"], importNumber(v["stop_lat"]), importNumber(v["stop_lon"])}
			}
		}); err != nil {
			return nil, fmt.Errorf("parse gtfs stops: %w", err)
		}
	}
	if files["routes.txt"] != nil && files["trips.txt"] != nil && files["stop_times.txt"] != nil {
		var raw [3][]byte
		for i, name := range []string{"routes.txt", "trips.txt", "stop_times.txt"} {
			raw[i], err = importZipFile(files, name)
			if err != nil {
				return nil, err
			}
		}
		byID := map[string]model.Route{}
		err = importTable(raw[0], func(v map[string]string) {
			id := v["route_id"]
			if id == "" {
				return
			}
			label := importFirst(v["route_short_name"], v["route_long_name"], id)
			mode := "unknown"
			switch v["route_type"] {
			case "0", "900":
				mode = "tram"
			case "3":
				mode = "bus"
			case "11", "800":
				mode = "trol"
			}
			byID[id] = model.Route{Label: label, Name: importFirst(v["route_long_name"], label), Mode: mode}
		})
		if err != nil {
			return nil, fmt.Errorf("parse gtfs routes: %w", err)
		}
		trips := map[string]model.Route{}
		err = importTable(raw[1], func(v map[string]string) {
			if route, ok := byID[v["route_id"]]; ok && v["trip_id"] != "" {
				trips[v["trip_id"]] = route
			}
		})
		if err != nil {
			return nil, fmt.Errorf("parse gtfs trips: %w", err)
		}
		routeStops := map[string]importSet{}
		err = importTable(raw[2], func(v map[string]string) {
			id := v["stop_id"]
			route, ok := trips[v["trip_id"]]
			if id == "" || !ok {
				return
			}
			key := importRouteKey(route)
			if routeStops[key] == nil {
				routeStops[key] = importSet{}
			}
			routeStops[key][id] = true
			gtfsRoutes[key] = route
			if stopRoutes[id] == nil {
				stopRoutes[id] = map[string]model.Route{}
			}
			stopRoutes[id][key] = route
		})
		if err != nil {
			return nil, fmt.Errorf("parse gtfs stop_times: %w", err)
		}
		for key, ids := range routeStops {
			route := gtfsRoutes[key]
			route.StopIDs = importSorted(ids)
			gtfsRoutes[key] = route
		}
	}
	for id, stop := range stops {
		if gtfs, ok := gtfsStops[id]; ok {
			numeric := true
			for _, b := range []byte(strings.TrimSpace(stop.Name)) {
				if b < '0' || b > '9' {
					numeric = false
				}
			}
			if numeric {
				stop.Name = importFirst(gtfs.name, stop.Name)
			}
			if stop.Latitude == 0 {
				stop.Latitude = gtfs.lat
			}
			if stop.Longitude == 0 {
				stop.Longitude = gtfs.lon
			}
		}
		if strings.TrimSpace(stop.Name) == "" {
			stop.Name = "Stop " + id
		}
		stops[id] = stop
	}
	for id, gtfs := range gtfsStops {
		if _, ok := stops[id]; !ok {
			stops[id] = model.Stop{ID: id, Name: gtfs.name, Latitude: gtfs.lat, Longitude: gtfs.lon}
		}
	}
	modes, labels := map[string]importSet{}, map[string]importSet{}
	registry := map[string]model.Route{}
	register := func(route model.Route) {
		key := importRouteKey(route)
		existing, ok := registry[key]
		if !ok {
			registry[key] = route
		} else if len(existing.StopIDs) == 0 {
			existing.StopIDs = route.StopIDs
			registry[key] = existing
		}
	}
	add := func(id string, route model.Route) {
		if modes[id] == nil {
			modes[id] = importSet{}
			labels[id] = importSet{}
		}
		modes[id][route.Mode] = true
		labels[id][route.Label] = true
	}
	for _, route := range sourceRoutes {
		for _, id := range route.StopIDs {
			if _, ok := stops[id]; ok {
				add(id, route)
			}
		}
		register(route)
	}
	ids := make([]string, 0, len(gtfsStops))
	for id := range gtfsStops {
		ids = append(ids, id)
	}
	sort.Strings(ids)
	for id, stop := range stops {
		matched := stopRoutes[id]
		if matched == nil && stop.Latitude != 0 && stop.Longitude != 0 {
			distance := 120.0
			for _, candidateID := range ids {
				candidate := gtfsStops[candidateID]
				if candidate.lat == 0 || candidate.lon == 0 || stopRoutes[candidateID] == nil {
					continue
				}
				d := math.Abs((stop.Latitude-candidate.lat)*111000) + math.Abs((stop.Longitude-candidate.lon)*64000)
				if d < distance {
					distance = d
					matched = stopRoutes[candidateID]
				}
			}
		}
		for _, route := range matched {
			add(id, route)
		}
	}
	keys := make([]string, 0, len(gtfsRoutes))
	for key := range gtfsRoutes {
		keys = append(keys, key)
	}
	sort.Strings(keys)
	for _, key := range keys {
		register(gtfsRoutes[key])
	}
	out := &model.Catalog{GeneratedAt: time.Now().UTC(), Stops: make([]model.Stop, 0, len(stops)), Routes: make([]model.Route, 0, len(registry))}
	for id, stop := range stops {
		if math.IsInf(stop.Latitude, 0) || math.IsNaN(stop.Latitude) || math.IsInf(stop.Longitude, 0) || math.IsNaN(stop.Longitude) {
			return nil, fmt.Errorf("non-finite stop coordinates")
		}
		stop.Modes = importSorted(modes[id])
		stop.RouteLabels = importSorted(labels[id])
		out.Stops = append(out.Stops, stop)
	}
	sort.Slice(out.Stops, func(i, j int) bool {
		a, b := out.Stops[i], out.Stops[j]
		if a.Name != b.Name {
			return a.Name < b.Name
		}
		return a.ID < b.ID
	})
	for _, route := range registry {
		out.Routes = append(out.Routes, route)
	}
	sort.Slice(out.Routes, func(i, j int) bool {
		a, b := out.Routes[i], out.Routes[j]
		if a.Mode != b.Mode {
			return a.Mode < b.Mode
		}
		if a.Label != b.Label {
			return a.Label < b.Label
		}
		return a.Name < b.Name
	})
	return out, nil
}
