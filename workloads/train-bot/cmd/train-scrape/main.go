package main

import (
	"archive/zip"
	"bytes"
	"encoding/csv"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"math"
	"net/http"
	"os"
	"path/filepath"
	"sort"
	"strconv"
	"strings"
	"syscall"
	"time"
	_ "time/tzdata"
	"unicode/utf8"
)

type Stop struct {
	StationName string   `json:"station_name"`
	Seq         int64    `json:"seq"`
	ArrivalAt   string   `json:"arrival_at"`
	DepartureAt string   `json:"departure_at"`
	Latitude    *float64 `json:"latitude,omitempty"`
	Longitude   *float64 `json:"longitude,omitempty"`
}

type Train struct {
	ID          string `json:"id"`
	ServiceDate string `json:"service_date"`
	FromStation string `json:"from_station"`
	ToStation   string `json:"to_station"`
	DepartureAt string `json:"departure_at"`
	ArrivalAt   string `json:"arrival_at"`
	Stops       []Stop `json:"stops"`
}

type Snapshot struct {
	SourceVersion string  `json:"source_version"`
	Trains        []Train `json:"trains"`
}

type Stats struct {
	ProvidersTried, ProvidersSucceeded, TrainsMerged, TrainsDropped, ConflictsResolved, StopsFilledFromB int
}

type table struct {
	columns map[string]int
	rows    [][]string
}

func (t table) value(row []string, column string) string {
	if index, ok := t.columns[column]; ok && index < len(row) {
		return strings.TrimSpace(row[index])
	}
	return ""
}

func readTable(files map[string]*zip.File, name string) (table, error) {
	file, ok := files[name]
	if !ok {
		return table{}, fmt.Errorf("missing file %s", name)
	}
	input, err := file.Open()
	if err != nil {
		return table{}, err
	}
	defer input.Close()
	body, err := io.ReadAll(input)
	if err != nil {
		return table{}, err
	}
	if !utf8.Valid(body) {
		return table{}, fmt.Errorf("invalid UTF-8 in %s", name)
	}
	reader := csv.NewReader(bytes.NewReader(body))
	reader.FieldsPerRecord = -1
	rows, err := reader.ReadAll()
	if err != nil {
		return table{}, fmt.Errorf("%s: %w", name, err)
	}
	result := table{columns: map[string]int{}}
	if len(rows) > 0 {
		for index, name := range rows[0] {
			result.columns[strings.ToLower(strings.TrimSpace(name))] = index
		}
		result.rows = rows[1:]
	}
	return result, nil
}

func add(a, b int64) (int64, bool) {
	if b > 0 && a > math.MaxInt64-b || b < 0 && a < math.MinInt64-b {
		return 0, false
	}
	return a + b, true
}

func gtfsTime(raw string, date time.Time, zone *time.Location) (time.Time, bool) {
	parts := strings.Split(strings.TrimSpace(raw), ":")
	if len(parts) < 2 {
		return time.Time{}, false
	}
	hour, hourErr := strconv.ParseInt(parts[0], 10, 64)
	minute, minuteErr := strconv.ParseInt(parts[1], 10, 64)
	if hourErr != nil || minuteErr != nil || hour > math.MaxInt64/3600 || hour < math.MinInt64/3600 || minute > math.MaxInt64/60 || minute < math.MinInt64/60 {
		return time.Time{}, false
	}
	var second int64
	if len(parts) > 2 {
		if parsed, err := strconv.ParseInt(parts[2], 10, 64); err == nil {
			second = parsed
		}
	}
	seconds, ok := add(hour*3600, minute*60)
	if !ok {
		return time.Time{}, false
	}
	seconds, ok = add(seconds, second)
	if !ok {
		return time.Time{}, false
	}
	// GTFS elapsed time starts at service-day noon minus twelve hours, including >24h trips.
	origin := time.Date(date.Year(), date.Month(), date.Day(), 12, 0, 0, 0, zone).Add(-12 * time.Hour)
	seconds, ok = add(origin.Unix(), seconds)
	if !ok {
		return time.Time{}, false
	}
	at := time.Unix(seconds, 0).In(zone)
	return at, at.Year() >= -262143 && at.Year() <= 262142
}

func coordinate(raw string) *float64 {
	// Match the decimal coordinate syntax of the current importer.
	if strings.ContainsAny(raw, "_xXpP") {
		return nil
	}
	value, err := strconv.ParseFloat(raw, 64)
	if err != nil {
		return nil
	}
	return &value
}

func stopKey(stop Stop) string {
	name := strings.ToLower(strings.TrimSpace(stop.StationName))
	if stop.Seq > 0 {
		return fmt.Sprintf("%04d:%s", stop.Seq, name)
	}
	return name
}

func insertStop(stops map[string]Stop, stop Stop) {
	key := stopKey(stop)
	if old, ok := stops[key]; ok {
		if old.Latitude == nil {
			old.Latitude = stop.Latitude
		}
		if old.Longitude == nil {
			old.Longitude = stop.Longitude
		}
		if old.Seq == 0 && stop.Seq > 0 {
			old.Seq = stop.Seq
		}
		stops[key] = old
	} else {
		stops[key] = stop
	}
}

func sortedStops(stops map[string]Stop) []Stop {
	keys := make([]string, 0, len(stops))
	for key := range stops {
		keys = append(keys, key)
	}
	sort.Strings(keys)
	result := make([]Stop, 0, len(keys))
	for _, key := range keys {
		result = append(result, stops[key])
	}
	return result
}

func decode(body []byte, date time.Time, zone *time.Location) (Snapshot, Stats, error) {
	archive, err := zip.NewReader(bytes.NewReader(body), int64(len(body)))
	if err != nil {
		return Snapshot{}, Stats{}, err
	}
	files := map[string]*zip.File{}
	for _, file := range archive.File {
		files[strings.ToLower(strings.TrimSpace(file.Name))] = file
	}
	tables := make([]table, 5)
	for index, name := range []string{"calendar.txt", "calendar_dates.txt", "trips.txt", "stop_times.txt", "stops.txt"} {
		tables[index], err = readTable(files, name)
		if err != nil {
			return Snapshot{}, Stats{}, err
		}
		if index != 1 && len(tables[index].columns) == 0 {
			return Snapshot{}, Stats{}, fmt.Errorf("%s is empty", name)
		}
	}
	calendar, exceptions, trips, times, stops := tables[0], tables[1], tables[2], tables[3], tables[4]
	day := date.Format("20060102")
	weekday := strings.ToLower(date.Weekday().String())
	active := map[string]bool{}
	for _, row := range calendar.rows {
		id, start, end := calendar.value(row, "service_id"), calendar.value(row, "start_date"), calendar.value(row, "end_date")
		if id != "" && start != "" && end != "" && start <= day && day <= end && calendar.value(row, weekday) == "1" {
			active[id] = true
		}
	}
	for _, row := range exceptions.rows {
		if exceptions.value(row, "date") == day {
			switch exceptions.value(row, "exception_type") {
			case "1":
				active[exceptions.value(row, "service_id")] = true
			case "2":
				delete(active, exceptions.value(row, "service_id"))
			}
		}
	}
	details := map[string]Stop{}
	for _, row := range stops.rows {
		id, name := stops.value(row, "stop_id"), stops.value(row, "stop_name")
		if id != "" && name != "" {
			details[id] = Stop{StationName: name, Latitude: coordinate(stops.value(row, "stop_lat")), Longitude: coordinate(stops.value(row, "stop_lon"))}
		}
	}
	activeTrips := map[string]bool{}
	for _, row := range trips.rows {
		id := trips.value(row, "trip_id")
		if id != "" && active[trips.value(row, "service_id")] {
			activeTrips[id] = true
		}
	}
	type stopTime struct {
		seq                int64
		station            string
		arrival, departure time.Time
	}
	tripTimes := map[string][]stopTime{}
	for _, row := range times.rows {
		trip, station := times.value(row, "trip_id"), times.value(row, "stop_id")
		if !activeTrips[trip] || station == "" {
			continue
		}
		seq, err := strconv.ParseInt(times.value(row, "stop_sequence"), 10, 64)
		arrival, arrivalOK := gtfsTime(times.value(row, "arrival_time"), date, zone)
		departure, departureOK := gtfsTime(times.value(row, "departure_time"), date, zone)
		if err == nil && arrivalOK && departureOK {
			tripTimes[trip] = append(tripTimes[trip], stopTime{seq, station, arrival, departure})
		}
	}
	tripIDs := make([]string, 0, len(tripTimes))
	for trip := range tripTimes {
		tripIDs = append(tripIDs, trip)
	}
	sort.Strings(tripIDs)
	serviceDate := date.Format("2006-01-02")
	merged := map[string]Train{}
	conflicts, rawTrains := 0, 0
	for _, trip := range tripIDs {
		times := tripTimes[trip]
		if len(times) < 2 {
			continue
		}
		sort.SliceStable(times, func(i, j int) bool { return times[i].seq < times[j].seq })
		first, last := times[0], times[len(times)-1]
		from, fromOK := details[first.station]
		to, toOK := details[last.station]
		if !fromOK || !toOK {
			continue
		}
		slug := strings.Join(strings.Fields(strings.ReplaceAll(strings.ToLower(trip), "-", " ")), "-")
		if slug == "" {
			slug = "x"
		}
		train := Train{ID: serviceDate + "-train-" + slug, ServiceDate: serviceDate, FromStation: from.StationName, ToStation: to.StationName, DepartureAt: first.departure.Format(time.RFC3339), ArrivalAt: last.arrival.Format(time.RFC3339)}
		itinerary, sequences := map[string]Stop{}, map[int64]bool{}
		for _, at := range times {
			stop, ok := details[at.station]
			if !ok {
				continue
			}
			if sequences[at.seq] {
				return Snapshot{}, Stats{}, fmt.Errorf("train %s has duplicate stop sequence %d", train.ID, at.seq)
			}
			sequences[at.seq] = true
			if stop.Latitude != nil && (math.IsInf(*stop.Latitude, 0) || math.IsNaN(*stop.Latitude)) || stop.Longitude != nil && (math.IsInf(*stop.Longitude, 0) || math.IsNaN(*stop.Longitude)) {
				return Snapshot{}, Stats{}, errors.New("unsupported non-finite coordinate")
			}
			stop.Seq, stop.ArrivalAt, stop.DepartureAt = at.seq, at.arrival.Format(time.RFC3339), at.departure.Format(time.RFC3339)
			insertStop(itinerary, stop)
		}
		key := serviceDate + "|" + strings.ToLower(trip)
		if old, ok := merged[key]; ok {
			if old.DepartureAt != train.DepartureAt || old.ArrivalAt != train.ArrivalAt {
				conflicts++
			}
			oldStops := map[string]Stop{}
			for _, stop := range old.Stops {
				oldStops[stopKey(stop)] = stop
			}
			for _, stop := range sortedStops(itinerary) {
				insertStop(oldStops, stop)
			}
			itinerary = oldStops
		}
		train.Stops = sortedStops(itinerary)
		merged[key] = train
		rawTrains++
	}
	if rawTrains == 0 {
		return Snapshot{}, Stats{}, errors.New("decode vivi_gtfs gtfs: no trains")
	}
	keys := make([]string, 0, len(merged))
	for key := range merged {
		keys = append(keys, key)
	}
	sort.Strings(keys)
	snapshot := Snapshot{SourceVersion: "agg-" + serviceDate + "-vivi_gtfs", Trains: make([]Train, 0, len(keys))}
	for _, key := range keys {
		snapshot.Trains = append(snapshot.Trains, merged[key])
	}
	return snapshot, Stats{ProvidersTried: 1, ProvidersSucceeded: 1, TrainsMerged: len(merged), ConflictsResolved: conflicts}, nil
}

func envOr(key, fallback string) string {
	if value := os.Getenv(key); strings.TrimSpace(value) != "" {
		return value
	}
	return fallback
}

func run() (int, error) {
	minimum, err := strconv.ParseInt(strings.TrimSpace(envOr("SCRAPER_MIN_TRAINS", "1")), 10, 64)
	if err != nil {
		minimum = 1
	}
	options := map[string]string{"date": "", "out-dir": envOr("SCRAPER_OUTPUT_DIR", "./data/schedules"), "min-trains": strconv.FormatInt(minimum, 10), "timeout-sec": "20", "vivi-gtfs-url": envOr("SCRAPER_VIVI_GTFS_URL", "https://www.vivi.lv/uploads/GTFS.zip")}
	snapshotStdout := false
	args := os.Args[1:]
	for index := 0; index < len(args); index++ {
		arg := args[index]
		if arg == "--" || !strings.HasPrefix(arg, "-") {
			break
		}
		key := strings.TrimPrefix(strings.TrimPrefix(arg, "-"), "-")
		if key == "h" || key == "help" {
			fmt.Println("Usage: train-scrape [-date YYYY-MM-DD] [-out-dir PATH] [-min-trains N] [-timeout-sec N] [-vivi-gtfs-url URL]\nImport the official ViVi GTFS feed; TZ defaults to Europe/Riga.")
			return 0, nil
		}
		if key == "snapshot-stdout" {
			snapshotStdout = true
			continue
		}
		key, value, hasValue := strings.Cut(key, "=")
		if _, ok := options[key]; !ok {
			return 2, fmt.Errorf("flag provided but not defined: -%s", key)
		}
		if !hasValue {
			index++
			if index == len(args) {
				return 2, fmt.Errorf("flag needs an argument: -%s", key)
			}
			value = args[index]
		}
		options[key] = value
	}
	minimum, err = strconv.ParseInt(options["min-trains"], 10, 64)
	if err != nil {
		return 2, errors.New("invalid value for -min-trains")
	}
	if minimum < 1 {
		minimum = 1
	}
	timeout, err := strconv.ParseInt(options["timeout-sec"], 10, 64)
	if err != nil {
		return 2, errors.New("invalid value for -timeout-sec")
	}
	if timeout <= 0 {
		timeout = 20
	}
	zone, err := time.LoadLocation(envOr("TZ", "Europe/Riga"))
	if err != nil {
		return 1, err
	}
	date := time.Now().In(zone)
	if raw := strings.TrimSpace(options["date"]); raw != "" {
		date, err = time.Parse("2006-01-02", raw)
		if err != nil || date.Format("2006-01-02") != raw {
			return 1, errors.New("invalid date: expected YYYY-MM-DD")
		}
	}
	url := strings.TrimSpace(options["vivi-gtfs-url"])
	if url == "" {
		return 1, errors.New("SCRAPER_VIVI_GTFS_URL is required")
	}
	request, err := http.NewRequest(http.MethodGet, url, nil)
	if err != nil {
		return 1, err
	}
	request.Header.Set("User-Agent", envOr("SCRAPER_USER_AGENT", "telegram-train-bot-scraper/1.0"))
	timeoutDuration := time.Duration(math.MaxInt64)
	if timeout <= math.MaxInt64/int64(time.Second) {
		timeoutDuration = time.Duration(timeout) * time.Second
	}
	client := http.Client{Timeout: timeoutDuration}
	response, err := client.Do(request)
	if err != nil {
		return 1, err
	}
	defer response.Body.Close()
	if response.StatusCode < 200 || response.StatusCode >= 300 {
		return 1, fmt.Errorf("provider vivi_gtfs status %d", response.StatusCode)
	}
	body, err := io.ReadAll(response.Body)
	if err != nil {
		return 1, err
	}
	snapshot, stats, err := decode(body, date, zone)
	if err != nil {
		return 1, err
	}
	if int64(stats.TrainsMerged) < minimum {
		return 1, fmt.Errorf("merged %d trains below minimum %d", stats.TrainsMerged, minimum)
	}
	outputPath := ""
	if strings.TrimSpace(options["out-dir"]) != "" {
		if err := os.MkdirAll(options["out-dir"], 0755); err != nil {
			return 1, err
		}
		outputPath = filepath.Join(options["out-dir"], date.Format("2006-01-02")+".json")
		temporary := outputPath + ".tmp"
		defer syscall.Unlink(temporary)
		body, err := json.MarshalIndent(snapshot, "", "  ")
		if err != nil {
			return 1, err
		}
		if err := os.WriteFile(temporary, append(body, '\n'), 0644); err != nil {
			return 1, err
		}
		if err := os.Chmod(temporary, 0644); err != nil {
			return 1, err
		}
		if err := os.Rename(temporary, outputPath); err != nil {
			return 1, err
		}
	}
	output := map[string]any{"service_date": date.Format("2006-01-02"), "output_path": outputPath, "stats": stats}
	if snapshotStdout {
		output["snapshot"] = snapshot
	}
	encoder := json.NewEncoder(os.Stdout)
	encoder.SetIndent("", "  ")
	return 1, encoder.Encode(output)
}

func main() {
	status, err := run()
	if err != nil {
		if status == 1 {
			fmt.Fprint(os.Stderr, "scrape run failed: ")
		}
		fmt.Fprintln(os.Stderr, err)
		os.Exit(status)
	}
}
