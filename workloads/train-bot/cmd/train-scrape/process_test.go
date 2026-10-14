package main

import (
	"archive/zip"
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"net/http"
	"net/http/httptest"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"sync"
	"testing"
	"time"
)

func gtfsFixture(t *testing.T, duplicate bool, exception string, edits ...map[string]string) []byte {
	t.Helper()
	files := map[string]string{
		"calendar.txt":       "service_id,monday,tuesday,wednesday,thursday,friday,saturday,sunday,start_date,end_date\nsvc,1,1,1,1,1,1,1,20260101,20261231\n",
		"calendar_dates.txt": "service_id,date,exception_type\n" + exception,
		"trips.txt":          "route_id,service_id,trip_id,trip_headsign\nr1,svc,6501,Jelgava\n",
		"stops.txt":          "stop_id,stop_name,stop_lat,stop_lon\ns1,Rīga,56.943,24.118\ns2,Jelgava,56.639,23.749\n",
		"stop_times.txt":     "trip_id,arrival_time,departure_time,stop_id,stop_sequence\n6501,08:00:00,08:00:00,s1,1\n6501,24:45:00,24:45:00,s2,2\n",
	}
	if duplicate {
		files["stop_times.txt"] = strings.ReplaceAll(files["stop_times.txt"], "s2,2", "s2,1")
	}
	for _, edit := range edits {
		for name, body := range edit {
			files[name] = body
		}
	}
	var body bytes.Buffer
	archive := zip.NewWriter(&body)
	for name, content := range files {
		writer, err := archive.Create(name)
		if err != nil {
			t.Fatal(err)
		}
		if _, err := writer.Write([]byte(content)); err != nil {
			t.Fatal(err)
		}
	}
	if err := archive.Close(); err != nil {
		t.Fatal(err)
	}
	return body.Bytes()
}

func TestImporterHTTPProcessSnapshotAndFailures(t *testing.T) {
	binary, err := filepath.Abs("../../bin/train-scrape")
	if err != nil {
		t.Fatal(err)
	}
	if _, err := os.Stat(binary); err != nil {
		t.Fatalf("run make scraper-build before Go tests: %v", err)
	}
	var mu sync.Mutex
	body := gtfsFixture(t, false, "")
	status := http.StatusOK
	delay := false
	requests := 0
	server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		mu.Lock()
		response, code, wait := body, status, delay
		requests++
		mu.Unlock()
		if r.Header.Get("User-Agent") != "train-migration-test" {
			t.Errorf("user agent = %q", r.Header.Get("User-Agent"))
		}
		if wait {
			<-r.Context().Done()
			return
		}
		w.WriteHeader(code)
		_, _ = w.Write(response)
	}))
	defer server.Close()
	zone, err := time.LoadLocation("Europe/Riga")
	if err != nil {
		t.Fatal(err)
	}
	date := time.Date(2026, 9, 29, 0, 0, 0, 0, zone)
	output := t.TempDir()
	importer := newTestImporter(binary, server.URL, "train-migration-test", time.Second, output, 1)
	result, err := importer.Run(context.Background(), date)
	if err != nil {
		t.Fatal(err)
	}
	if result.Stats.TrainsMerged != 1 || result.Stats.ProvidersSucceeded != 1 || result.Snapshot.SourceVersion != "agg-2026-09-29-vivi_gtfs" {
		t.Fatalf("result = %+v", result)
	}
	train := result.Snapshot.Trains[0]
	if train.ID != "2026-09-29-train-6501" || train.FromStation != "Rīga" || train.ToStation != "Jelgava" || train.DepartureAt != "2026-09-29T08:00:00+03:00" || train.ArrivalAt != "2026-09-30T00:45:00+03:00" {
		t.Fatalf("train = %+v", train)
	}
	if len(train.Stops) != 2 || train.Stops[0].Latitude == nil || *train.Stops[0].Latitude != 56.943 {
		t.Fatalf("stops = %+v", train.Stops)
	}
	if result.OutputPath != filepath.Join(output, "2026-09-29.json") {
		t.Fatal(result.OutputPath)
	}
	original, err := os.ReadFile(result.OutputPath)
	if err != nil {
		t.Fatal(err)
	}
	var persisted Snapshot
	if err := json.Unmarshal(original, &persisted); err != nil {
		t.Fatal(err)
	}
	if persisted.Trains[0].ID != train.ID {
		t.Fatal("persisted train differs")
	}
	if info, err := os.Stat(result.OutputPath); err != nil || info.Mode().Perm() != 0o644 {
		t.Fatalf("snapshot permissions: %v %v", info, err)
	}

	// The public CLI keeps its flags, env defaults, metric fields and no-write mode.
	command := exec.Command(binary, "-date=2026-09-29", "-out-dir=", "-vivi-gtfs-url", server.URL)
	command.Env = append(os.Environ(), "TZ=Europe/Riga", "SCRAPER_USER_AGENT=train-migration-test")
	cliOutput, err := command.Output()
	if err != nil {
		t.Fatal(err)
	}
	var metrics struct {
		ServiceDate string `json:"service_date"`
		OutputPath  string `json:"output_path"`
		Stats       Stats  `json:"stats"`
	}
	if err := json.Unmarshal(cliOutput, &metrics); err != nil {
		t.Fatal(err)
	}
	if metrics.ServiceDate != "2026-09-29" || metrics.OutputPath != "" || metrics.Stats.TrainsMerged != 1 {
		t.Fatalf("metrics = %+v", metrics)
	}

	// GTFS elapsed hours start at service-day noon minus twelve hours.
	autumn, err := importer.Run(context.Background(), time.Date(2026, 10, 25, 0, 0, 0, 0, zone))
	if err != nil {
		t.Fatal(err)
	}
	if autumn.Snapshot.Trains[0].DepartureAt != "2026-10-25T08:00:00+02:00" || autumn.Snapshot.Trains[0].ArrivalAt != "2026-10-26T00:45:00+02:00" {
		t.Fatalf("DST times = %+v", autumn.Snapshot.Trains[0])
	}

	for _, scenario := range []struct {
		name          string
		data          []byte
		code, minimum int
		failure       string
	}{
		{"duplicate stop", gtfsFixture(t, true, ""), 200, 1, "duplicate stop sequence"},
		{"removed service", gtfsFixture(t, false, "svc,20260929,2\n"), 200, 1, "no trains"},
		{"malformed zip", []byte("invalid"), 200, 1, "zip"},
		{"malformed CSV", gtfsFixture(t, false, "\"unterminated"), 200, 1, "calendar_dates.txt"},
		{"invalid UTF8", gtfsFixture(t, false, "", map[string]string{"stops.txt": "stop_id,stop_name,stop_lat,stop_lon\ns1,R\xffga,56.943,24.118\ns2,Jelgava,56.639,23.749\n"}), 200, 1, "invalid utf-8"},
		{"nonfinite coordinate", gtfsFixture(t, false, "", map[string]string{"stops.txt": "stop_id,stop_name,stop_lat,stop_lon\ns1,Rīga,NaN,24.118\ns2,Jelgava,56.639,23.749\n"}), 200, 1, "non-finite coordinate"},
		{"HTTP failure", nil, 503, 1, "provider vivi_gtfs status 503"},
		{"minimum", gtfsFixture(t, false, ""), 200, 2, "below minimum 2"},
	} {
		t.Run(scenario.name, func(t *testing.T) {
			mu.Lock()
			body, status = scenario.data, scenario.code
			mu.Unlock()
			importer.minTrains = scenario.minimum
			if _, err := importer.Run(context.Background(), date); err == nil || !strings.Contains(strings.ToLower(err.Error()), scenario.failure) {
				t.Fatalf("expected failure %q, got %v", scenario.failure, err)
			}
			after, err := os.ReadFile(result.OutputPath)
			if err != nil {
				t.Fatal(err)
			}
			if !bytes.Equal(after, original) {
				t.Fatal("failed import replaced last valid snapshot")
			}
		})
	}
	mu.Lock()
	body, status, delay = gtfsFixture(t, false, ""), 200, true
	mu.Unlock()
	importer.minTrains = 1
	started := time.Now()
	if _, err := importer.Run(context.Background(), date); err == nil {
		t.Fatal("expected HTTP timeout")
	}
	if time.Since(started) > 3*time.Second {
		t.Fatal("HTTP timeout was not bounded")
	}
	ctx, cancel := context.WithTimeout(context.Background(), 100*time.Millisecond)
	defer cancel()
	if _, err := importer.Run(ctx, date); !errors.Is(err, context.DeadlineExceeded) {
		t.Fatalf("cancellation: %v", err)
	}
	mu.Lock()
	before := requests
	mu.Unlock()
	canceled, stop := context.WithCancel(context.Background())
	stop()
	if _, err := importer.Run(canceled, date); !errors.Is(err, context.Canceled) {
		t.Fatalf("already canceled: %v", err)
	}
	mu.Lock()
	after := requests
	mu.Unlock()
	if after != before {
		t.Fatal("canceled import made a request")
	}
	afterContent, err := os.ReadFile(result.OutputPath)
	if err != nil || !bytes.Equal(original, afterContent) {
		t.Fatal("interrupted import replaced valid snapshot")
	}
	for _, args := range [][]string{{"-unknown"}, {"-min-trains", "invalid"}, {"-date"}} {
		err := exec.Command(binary, args...).Run()
		var exit *exec.ExitError
		if !errors.As(err, &exit) || exit.ExitCode() != 2 {
			t.Fatalf("invalid CLI %v: %v", args, err)
		}
	}
}
