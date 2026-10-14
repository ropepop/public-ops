package main

import (
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"os"
	"os/signal"
	"path/filepath"
	"sort"
	"strings"
	"syscall"
	"time"
	"unicode/utf8"
)

const transform = "static-v1"

type pass struct {
	TrainID     string `json:"trainId"`
	StationID   string `json:"stationId"`
	StationName string `json:"stationName"`
	Seq         int64  `json:"seq"`
	PassAt      string `json:"passAt"`
}

type graph struct {
	Data []route `json:"data"`
}

type route struct {
	ID        string      `json:"id"`
	Train     string      `json:"train"`
	SchDate   string      `json:"schDate"`
	Name      string      `json:"name"`
	Departure string      `json:"departure"`
	Arrival   string      `json:"arrival"`
	Stops     []graphStop `json:"stops"`
}

type graphStop struct {
	ID        string              `json:"id"`
	Title     string              `json:"title"`
	Coords    [2]*json.RawMessage `json:"coords"`
	Departure *string             `json:"departure,omitempty"`
	RoutesID  string              `json:"routes_id"`
	GPSID     string              `json:"gps_id,omitempty"`
	I         int64               `json:"i"`
}

type counts struct {
	Stations      int `json:"stations"`
	Trains        int `json:"trains"`
	Stops         int `json:"stops"`
	StationPasses int `json:"stationPasses"`
}

type slices struct {
	Stations      string `json:"stations"`
	Trains        string `json:"trains"`
	Stops         string `json:"stops"`
	StationPasses string `json:"stationPasses"`
	TrainGraph    string `json:"trainGraph"`
}

type freshness struct {
	ServiceDate string `json:"serviceDate"`
	GeneratedAt string `json:"generatedAt"`
}

type manifest struct {
	Version          string    `json:"version"`
	ServiceDate      string    `json:"serviceDate"`
	TransformVersion string    `json:"transformVersion"`
	GeneratedAt      string    `json:"generatedAt"`
	Counts           counts    `json:"counts"`
	Slices           slices    `json:"slices"`
	Freshness        freshness `json:"freshness"`
}

type active struct {
	Version          string    `json:"version"`
	ServiceDate      string    `json:"serviceDate"`
	TransformVersion string    `json:"transformVersion"`
	GeneratedAt      string    `json:"generatedAt"`
	ManifestPath     string    `json:"manifestPath"`
	Freshness        freshness `json:"freshness"`
}

func utc(value string) (string, error) {
	if len(value) > 10 && (value[10] == 't' || value[10] == ' ') {
		value = value[:10] + "T" + value[11:]
	}
	if strings.HasSuffix(value, "z") {
		value = value[:len(value)-1] + "Z"
	}
	if len(value) >= 6 && (value[len(value)-6] == '+' || value[len(value)-6] == '-') {
		zone := value[len(value)-6:]
		if zone[1:3] >= "24" || zone[4:6] >= "60" {
			return "", errors.New("invalid RFC3339 offset")
		}
	}
	leapSecond := len(value) >= 19 && value[17:19] == "60"
	if leapSecond {
		value = value[:17] + "59" + value[19:]
	}
	at, err := time.Parse(time.RFC3339, value)
	if err != nil {
		return "", err
	}
	stamp := at.UTC().Format(time.RFC3339)
	if leapSecond {
		stamp = at.UTC().Format("2006-01-02T15:04:") + "60Z"
	}
	if at.UTC().Year() >= 10000 {
		stamp = "+" + stamp
	}
	return stamp, nil
}

func writeJSON(path string, body []byte) error {
	temporary := path + ".tmp"
	if err := os.WriteFile(temporary, append(body, '\n'), 0644); err != nil {
		return err
	}
	return os.Rename(temporary, path)
}

func publish(input base, directory, now string) ([]byte, error) {
	if err := os.MkdirAll(directory, 0755); err != nil {
		return nil, err
	}
	guard, err := publicationLock(directory)
	if err != nil {
		return nil, err
	}
	defer guard.Close()
	serviceDate := strings.TrimSpace(input.ServiceDate)
	if _, err := time.Parse("2006-1-2", serviceDate); err != nil {
		return nil, err
	}
	trains := input.Trains
	if trains == nil {
		trains = []train{}
	}
	passes := make([]pass, 0, len(input.Stops))
	byTrain := map[string][]stop{}
	for _, stop := range input.Stops {
		at := stop.DepartureAt
		if at == nil {
			at = stop.ArrivalAt
		}
		if at != nil {
			passAt, err := utc(*at)
			if err != nil {
				return nil, err
			}
			passes = append(passes, pass{strings.TrimSpace(stop.TrainInstanceID), strings.TrimSpace(stop.StationID), stop.StationName, stop.Seq, passAt})
		}
		key := strings.TrimSpace(stop.TrainInstanceID)
		byTrain[key] = append(byTrain[key], stop)
	}
	sort.SliceStable(passes, func(i, j int) bool {
		a, b := passes[i], passes[j]
		if a.PassAt != b.PassAt {
			return a.PassAt < b.PassAt
		}
		if a.StationID != b.StationID {
			return a.StationID < b.StationID
		}
		return a.TrainID < b.TrainID
	})
	for _, stops := range byTrain {
		sort.SliceStable(stops, func(i, j int) bool { return stops[i].Seq < stops[j].Seq })
	}
	graph := graph{Data: make([]route, 0, len(trains))}
	for _, train := range trains {
		id := strings.TrimSpace(train.ID)
		routeStops := make([]graphStop, 0)
		for _, stop := range byTrain[id] {
			if stop.Latitude != nil && stop.Longitude != nil {
				var departure *string
				if stop.DepartureAt != nil {
					at, err := utc(*stop.DepartureAt)
					if err != nil {
						return nil, err
					}
					departure = &at
				}
				stationID := strings.TrimSpace(stop.StationID)
				routeStops = append(routeStops, graphStop{stationID, stop.StationName, [2]*json.RawMessage{stop.Latitude, stop.Longitude}, departure, id, stationID, stop.Seq})
			}
		}
		prefix := strings.TrimRightFunc(id, func(ch rune) bool { return ch >= '0' && ch <= '9' })
		number := id
		if len(prefix) != len(id) {
			number = id[len(prefix):]
		}
		departure, err := utc(train.DepartureAt)
		if err != nil {
			return nil, err
		}
		arrival, err := utc(train.ArrivalAt)
		if err != nil {
			return nil, err
		}
		graph.Data = append(graph.Data, route{id, number, strings.TrimSpace(train.ServiceDate), strings.TrimSpace(train.FromStation) + " → " + strings.TrimSpace(train.ToStation), departure, arrival, routeStops})
	}
	sliceValues := map[string]any{"stations.json": input.Stations, "trains.json": trains, "stops.json": input.Stops, "station-passes.json": passes, "train-graph.json": graph}
	sliceBodies := make(map[string][]byte, len(sliceValues))
	names := make([]string, 0, len(sliceValues))
	for name, value := range sliceValues {
		body, err := json.Marshal(value)
		if err != nil {
			return nil, err
		}
		sliceBodies[name] = body
		names = append(names, name)
	}
	sort.Strings(names)
	hash := sha256.New()
	hash.Write([]byte(transform + "\x00" + serviceDate + "\x00" + strings.TrimSpace(input.SourceVersion)))
	for _, name := range names {
		hash.Write([]byte("\x00" + name + "\x00"))
		hash.Write(sliceBodies[name])
	}
	version := serviceDate + "-" + hex.EncodeToString(hash.Sum(nil))[:12]
	versionDirectory := filepath.Join(directory, version)
	generatedAt, err := utc(now)
	if err != nil {
		return nil, err
	}
	var existing struct {
		Version     string `json:"version"`
		GeneratedAt string `json:"generatedAt"`
	}
	if body, err := os.ReadFile(filepath.Join(versionDirectory, "manifest.json")); err == nil && utf8.Valid(body) && jsonBoundaryOffset(body) < 0 && decodeObject(body, &existing, []string{"version", "generatedAt"}, nil) == nil && strings.TrimSpace(existing.Version) == version && strings.TrimSpace(existing.GeneratedAt) != "" {
		generatedAt = strings.TrimSpace(existing.GeneratedAt)
	}
	fresh := freshness{serviceDate, generatedAt}
	manifest := manifest{version, serviceDate, transform, generatedAt, counts{len(input.Stations), len(trains), len(input.Stops), len(passes)}, slices{"stations.json", "trains.json", "stops.json", "station-passes.json", "train-graph.json"}, fresh}
	manifestBody, err := json.MarshalIndent(manifest, "", "  ")
	if err != nil {
		return nil, err
	}
	activeBody, err := json.MarshalIndent(active{version, serviceDate, transform, generatedAt, "bundles/" + version + "/manifest.json", fresh}, "", "  ")
	if err != nil {
		return nil, err
	}
	if err := os.MkdirAll(versionDirectory, 0755); err != nil {
		return nil, err
	}
	for _, name := range names {
		if err := writeJSON(filepath.Join(versionDirectory, name), sliceBodies[name]); err != nil {
			return nil, err
		}
	}
	if err := writeJSON(filepath.Join(versionDirectory, "manifest.json"), manifestBody); err != nil {
		return nil, err
	}
	if err := writeJSON(filepath.Join(directory, "active.json"), activeBody); err != nil {
		return nil, err
	}
	entries, err := os.ReadDir(directory)
	if err != nil {
		return nil, err
	}
	for _, entry := range entries {
		if entry.Name() != version && entry.IsDir() {
			if err := os.RemoveAll(filepath.Join(directory, entry.Name())); err != nil {
				return nil, err
			}
		}
	}
	return manifestBody, nil
}

func run() error {
	if len(os.Args) != 3 {
		return errors.New("usage: train-bundle OUTPUT_DIR RFC3339_NOW (schedule base JSON on stdin)")
	}
	input, err := io.ReadAll(os.Stdin)
	if err != nil {
		return err
	}
	base, err := readBase(input)
	if err != nil {
		return err
	}
	body, err := publish(base, os.Args[1], os.Args[2])
	if err != nil {
		return err
	}
	_, err = os.Stdout.Write(append(body, '\n'))
	return err
}

func main() {
	// A lost stdout receipt must report failure after durable publication, as the current owner does.
	signal.Ignore(syscall.SIGPIPE)
	if err := run(); err != nil {
		fmt.Fprintln(os.Stderr, "train-bundle:", err)
		os.Exit(1)
	}
}
