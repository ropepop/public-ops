package web

import (
	"bytes"
	"context"
	"encoding/json"
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"sync"
	"time"

	trainapp "github.com/exampleowner/ops/workloads/train-bot/internal/app"
	"github.com/exampleowner/ops/workloads/train-bot/internal/domain"
	"github.com/exampleowner/ops/workloads/train-bot/internal/schedule"
	"github.com/exampleowner/ops/workloads/train-bot/internal/stationsearch"
)

type activeBundleSync interface {
	PublishActiveBundle(ctx context.Context, version string, serviceDate string, generatedAt time.Time, sourceVersion string) error
}

type staticBundleManifest struct {
	Version          string                `json:"version"`
	ServiceDate      string                `json:"serviceDate"`
	SourceVersion    string                `json:"-"`
	TransformVersion string                `json:"transformVersion"`
	GeneratedAt      string                `json:"generatedAt"`
	Counts           staticBundleCounts    `json:"counts"`
	Slices           staticBundleSliceSet  `json:"slices"`
	Freshness        staticBundleFreshness `json:"freshness"`
}

type staticBundleCounts struct {
	Stations      int `json:"stations"`
	Trains        int `json:"trains"`
	Stops         int `json:"stops"`
	StationPasses int `json:"stationPasses"`
}

type staticBundleFreshness struct {
	ServiceDate string `json:"serviceDate"`
	GeneratedAt string `json:"generatedAt"`
	Source      string `json:"-"`
}

type staticBundleSliceSet struct {
	Stations      string `json:"stations"`
	Trains        string `json:"trains"`
	Stops         string `json:"stops"`
	StationPasses string `json:"stationPasses"`
	TrainGraph    string `json:"trainGraph"`
}

type staticBundleActiveState struct {
	Version          string                `json:"version"`
	ServiceDate      string                `json:"serviceDate"`
	SourceVersion    string                `json:"-"`
	TransformVersion string                `json:"transformVersion"`
	GeneratedAt      string                `json:"generatedAt"`
	ManifestPath     string                `json:"manifestPath"`
	Freshness        staticBundleFreshness `json:"freshness"`
}

type staticBundlePublisher struct {
	dir        string
	app        *trainapp.Service
	executable string
	syncer     activeBundleSync
}

type staticBundleStore struct {
	dir string

	mu             sync.RWMutex
	cachedVersion  string
	cachedManifest *staticBundleManifest
	cachedData     *staticBundleData
}

type staticBundleData struct {
	manifest   *staticBundleManifest
	stations   []domain.Station
	trainsByID map[string]domain.TrainInstance
}

func NewStaticBundlePublisher(dir string, appSvc *trainapp.Service, _ *time.Location, syncer activeBundleSync) *staticBundlePublisher {
	executable := strings.TrimSpace(os.Getenv("TRAIN_BUNDLE_EXECUTABLE"))
	if executable == "" {
		self, err := os.Executable()
		if err == nil {
			executable = filepath.Join(filepath.Dir(self), "train-bundle")
		} else {
			executable = "/usr/local/bin/train-bundle"
		}
	}
	return &staticBundlePublisher{dir: strings.TrimSpace(dir), app: appSvc, executable: executable, syncer: syncer}
}

func newStaticBundleStore(dir string) *staticBundleStore {
	return &staticBundleStore{dir: strings.TrimSpace(dir)}
}

func (p *staticBundlePublisher) Enabled() bool {
	return p != nil && p.app != nil && strings.TrimSpace(p.dir) != ""
}

func (p *staticBundlePublisher) Publish(ctx context.Context, now time.Time) error {
	_, err := p.PublishManifest(ctx, now)
	return err
}

func (p *staticBundlePublisher) PublishManifest(ctx context.Context, now time.Time) (*staticBundleManifest, error) {
	if !p.Enabled() {
		return nil, nil
	}
	base, err := p.app.StaticBundleBase(ctx, now)
	if err != nil {
		return nil, err
	}
	input, err := json.Marshal(base)
	if err != nil {
		return nil, fmt.Errorf("encode static bundle input: %w", err)
	}
	cmd := exec.CommandContext(ctx, p.executable, p.dir, now.UTC().Format(time.RFC3339Nano))
	cmd.WaitDelay = time.Second
	cmd.Stdin = bytes.NewReader(input)
	var stderr bytes.Buffer
	cmd.Stderr = &stderr
	body, err := cmd.Output()
	if err != nil {
		if ctx.Err() != nil {
			return nil, ctx.Err()
		}
		return nil, fmt.Errorf("publish static bundle: %w: %s", err, strings.TrimSpace(stderr.String()))
	}
	var manifest staticBundleManifest
	if err := json.Unmarshal(body, &manifest); err != nil {
		return nil, fmt.Errorf("decode static bundle manifest: %w", err)
	}
	// Private provenance stays with the existing single database publisher.
	manifest.SourceVersion = strings.TrimSpace(base.SourceVersion)
	manifest.Freshness.Source = manifest.SourceVersion
	if p.syncer != nil {
		if syncErr := p.syncer.PublishActiveBundle(ctx, manifest.Version, manifest.ServiceDate, now.UTC(), manifest.SourceVersion); syncErr != nil {
			return nil, syncErr
		}
	}
	return &manifest, nil
}

func (s *staticBundleStore) activeState() (*staticBundleActiveState, error) {
	if s == nil || strings.TrimSpace(s.dir) == "" {
		return nil, nil
	}
	body, err := os.ReadFile(filepath.Join(s.dir, "active.json"))
	if err != nil {
		if os.IsNotExist(err) {
			return nil, nil
		}
		return nil, fmt.Errorf("read static bundle active state: %w", err)
	}
	var state staticBundleActiveState
	if err := json.Unmarshal(body, &state); err != nil {
		return nil, fmt.Errorf("decode static bundle active state: %w", err)
	}
	if strings.TrimSpace(state.Version) == "" || strings.TrimSpace(state.ManifestPath) == "" {
		return nil, nil
	}
	return &state, nil
}

func (s *staticBundleStore) activeManifest() (*staticBundleManifest, error) {
	state, err := s.activeState()
	if err != nil || state == nil {
		return nil, err
	}
	s.mu.RLock()
	if s.cachedManifest != nil && s.cachedVersion == state.Version {
		defer s.mu.RUnlock()
		return s.cachedManifest, nil
	}
	s.mu.RUnlock()
	manifestPath := filepath.Join(s.dir, state.Version, "manifest.json")
	body, err := os.ReadFile(manifestPath)
	if err != nil {
		return nil, fmt.Errorf("read static bundle manifest: %w", err)
	}
	var manifest staticBundleManifest
	if err := json.Unmarshal(body, &manifest); err != nil {
		return nil, fmt.Errorf("decode static bundle manifest: %w", err)
	}
	s.mu.Lock()
	s.cachedVersion = state.Version
	s.cachedManifest = &manifest
	s.cachedData = nil
	s.mu.Unlock()
	return &manifest, nil
}

func (s *staticBundleStore) bundleAssetURL(basePath string) string {
	state, err := s.activeState()
	if err != nil || state == nil {
		return ""
	}
	return strings.TrimRight(basePath, "/") + "/assets/" + strings.TrimLeft(state.ManifestPath, "/")
}

func (s *staticBundleStore) bundleMetadata() (*staticBundleActiveState, error) {
	return s.activeState()
}

func (s *staticBundleStore) loadData() (*staticBundleData, error) {
	manifest, err := s.activeManifest()
	if err != nil || manifest == nil {
		return nil, err
	}
	s.mu.RLock()
	if s.cachedData != nil && s.cachedVersion == manifest.Version {
		defer s.mu.RUnlock()
		return s.cachedData, nil
	}
	s.mu.RUnlock()
	loadSlice := func(relativePath string, dest any) error {
		body, readErr := os.ReadFile(filepath.Join(s.dir, manifest.Version, relativePath))
		if readErr != nil {
			return fmt.Errorf("read static bundle slice %s: %w", relativePath, readErr)
		}
		if unmarshalErr := json.Unmarshal(body, dest); unmarshalErr != nil {
			return fmt.Errorf("decode static bundle slice %s: %w", relativePath, unmarshalErr)
		}
		return nil
	}
	var stations []domain.Station
	var trains []domain.TrainInstance
	if err := loadSlice(manifest.Slices.Stations, &stations); err != nil {
		return nil, err
	}
	if err := loadSlice(manifest.Slices.Trains, &trains); err != nil {
		return nil, err
	}
	data := newStaticBundleData(manifest, stations, trains)
	s.mu.Lock()
	s.cachedData = data
	s.mu.Unlock()
	return data, nil
}

func newStaticBundleData(manifest *staticBundleManifest, stations []domain.Station, trains []domain.TrainInstance) *staticBundleData {
	data := &staticBundleData{
		manifest:   manifest,
		stations:   append([]domain.Station(nil), stations...),
		trainsByID: make(map[string]domain.TrainInstance, len(trains)),
	}
	for _, train := range trains {
		data.trainsByID[strings.TrimSpace(train.ID)] = train
	}
	return data
}

func (d *staticBundleData) schedulePayload(now time.Time) schedule.AccessContext {
	serviceDate := strings.TrimSpace(d.manifest.ServiceDate)
	localNow := now
	requestedServiceDate := localNow.Format("2006-01-02")
	return schedule.AccessContext{
		RequestedServiceDate: requestedServiceDate,
		EffectiveServiceDate: serviceDate,
		LoadedServiceDate:    serviceDate,
		FallbackActive:       serviceDate != "" && serviceDate != requestedServiceDate,
		CutoffHour:           3,
		Available:            serviceDate != "",
		SameDayFresh:         serviceDate != "" && serviceDate == requestedServiceDate,
	}
}

func (d *staticBundleData) withSchedule(payload map[string]any, now time.Time) map[string]any {
	if payload == nil {
		payload = map[string]any{}
	}
	payload["schedule"] = d.schedulePayload(now)
	return payload
}

func (d *staticBundleData) publicNetworkMap(now time.Time) map[string]any {
	stations := make([]domain.Station, 0, len(d.stations))
	for _, station := range d.stations {
		if station.Latitude == nil || station.Longitude == nil {
			continue
		}
		stations = append(stations, station)
	}
	return d.withSchedule(map[string]any{
		"stations":         stations,
		"recentSightings":  []any{},
		"sameDaySightings": []any{},
	}, now)
}

func (d *staticBundleData) searchStations(now time.Time, query string) map[string]any {
	return d.withSchedule(map[string]any{
		"stations": filterBundleStations(d.stations, query),
	}, now)
}

func filterBundleStations(stations []domain.Station, query string) []domain.Station {
	normalizedQuery := stationsearch.Normalize(query)
	if normalizedQuery == "" {
		return append([]domain.Station(nil), stations...)
	}
	out := make([]domain.Station, 0, len(stations))
	for _, station := range stations {
		normalizedKey := stationsearch.Normalize(station.NormalizedKey)
		normalizedName := stationsearch.Normalize(station.Name)
		if strings.HasPrefix(normalizedKey, normalizedQuery) || strings.HasPrefix(normalizedName, normalizedQuery) {
			out = append(out, station)
		}
	}
	return out
}
