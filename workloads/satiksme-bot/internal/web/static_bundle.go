package web

import (
	"context"
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"errors"
	"fmt"
	"os"
	"path/filepath"
	"reflect"
	"strings"
	"sync"
	"syscall"
	"time"

	"satiksmebot/internal/model"
	"satiksmebot/internal/spacetime"
)

const staticBundleTransformVersion = "satiksme-static-v1"

type staticBundleSync interface {
	PublishCatalogBundle(ctx context.Context, snapshot spacetime.BundleSnapshot) error
}

type publicBundleStop struct {
	ID          string   `json:"id"`
	Name        string   `json:"name"`
	Latitude    float64  `json:"latitude"`
	Longitude   float64  `json:"longitude"`
	Modes       []string `json:"modes"`
	RouteLabels []string `json:"routeLabels"`
}

type publicBundleRoute struct {
	Label   string   `json:"label"`
	Mode    string   `json:"mode"`
	Name    string   `json:"name"`
	StopIDs []string `json:"stopIds"`
}

type publicCatalogPayload struct {
	GeneratedAt time.Time           `json:"generatedAt"`
	Stops       []publicBundleStop  `json:"stops"`
	Routes      []publicBundleRoute `json:"routes"`
}

type staticBundleManifest struct {
	Version          string               `json:"version"`
	GeneratedAt      string               `json:"generatedAt"`
	TransformVersion string               `json:"transformVersion"`
	Counts           staticBundleCounts   `json:"counts"`
	Slices           staticBundleSliceSet `json:"slices"`
}

type staticBundleCounts struct {
	Stops  int `json:"stops"`
	Routes int `json:"routes"`
}

type staticBundleSliceSet struct {
	Stops  string `json:"stops"`
	Routes string `json:"routes"`
}

type staticBundleActiveState struct {
	Version          string `json:"version"`
	GeneratedAt      string `json:"generatedAt"`
	TransformVersion string `json:"transformVersion"`
	ManifestPath     string `json:"manifestPath"`
}

type StaticBundlePublisher struct {
	dir    string
	syncer staticBundleSync
}

type staticBundleStore struct {
	dir string

	mu     sync.RWMutex
	active *staticBundleActiveState
}

func NewStaticBundlePublisher(dir string, syncer staticBundleSync) *StaticBundlePublisher {
	if isNilStaticBundleSync(syncer) {
		syncer = nil
	}
	return &StaticBundlePublisher{
		dir:    strings.TrimSpace(dir),
		syncer: syncer,
	}
}

func isNilStaticBundleSync(syncer staticBundleSync) bool {
	if syncer == nil {
		return true
	}
	value := reflect.ValueOf(syncer)
	switch value.Kind() {
	case reflect.Chan, reflect.Func, reflect.Interface, reflect.Map, reflect.Pointer, reflect.Slice:
		return value.IsNil()
	default:
		return false
	}
}

func newStaticBundleStore(dir string) *staticBundleStore {
	return &staticBundleStore{dir: strings.TrimSpace(dir)}
}

func (p *StaticBundlePublisher) Enabled() bool {
	return p != nil && strings.TrimSpace(p.dir) != ""
}

func (p *StaticBundlePublisher) PublishCatalog(ctx context.Context, catalog *model.Catalog, now time.Time) (*staticBundleManifest, error) {
	if !p.Enabled() || catalog == nil {
		return nil, nil
	}
	if err := os.MkdirAll(p.dir, 0755); err != nil {
		return nil, fmt.Errorf("create bundle root: %w", err)
	}
	publication, err := bundlePublicationLock(p.dir)
	if err != nil {
		return nil, fmt.Errorf("acquire bundle publication lock: %w", err)
	}
	defer publication.Close()
	publicStops := publicBundleStops(catalog.Stops)
	publicRoutes := publicBundleRoutes(catalog.Routes)
	stopsBody, err := json.Marshal(publicStops)
	if err != nil {
		return nil, fmt.Errorf("marshal bundle stops: %w", err)
	}
	routesBody, err := json.Marshal(publicRoutes)
	if err != nil {
		return nil, fmt.Errorf("marshal bundle routes: %w", err)
	}

	hasher := sha256.New()
	hasher.Write([]byte(staticBundleTransformVersion))
	hasher.Write([]byte{0})
	hasher.Write([]byte(catalog.GeneratedAt.UTC().Format(time.RFC3339)))
	hasher.Write([]byte{0})
	hasher.Write(stopsBody)
	hasher.Write([]byte{0})
	hasher.Write(routesBody)
	version := hex.EncodeToString(hasher.Sum(nil))[:12]

	manifest := &staticBundleManifest{
		Version:          version,
		GeneratedAt:      catalog.GeneratedAt.UTC().Format(time.RFC3339),
		TransformVersion: staticBundleTransformVersion,
		Counts: staticBundleCounts{
			Stops:  len(catalog.Stops),
			Routes: len(catalog.Routes),
		},
		Slices: staticBundleSliceSet{
			Stops:  "stops.json",
			Routes: "routes.json",
		},
	}
	if err := os.MkdirAll(filepath.Join(p.dir, "bundles", version), 0o755); err != nil {
		return nil, fmt.Errorf("create bundle dir: %w", err)
	}
	versionDir := filepath.Join(p.dir, "bundles", version)
	if err := writeJSONFile(filepath.Join(versionDir, "stops.json"), append(stopsBody, '\n')); err != nil {
		return nil, err
	}
	if err := writeJSONFile(filepath.Join(versionDir, "routes.json"), append(routesBody, '\n')); err != nil {
		return nil, err
	}
	manifestBody, err := json.MarshalIndent(manifest, "", "  ")
	if err != nil {
		return nil, fmt.Errorf("marshal bundle manifest: %w", err)
	}
	if err := writeJSONFile(filepath.Join(versionDir, "manifest.json"), append(manifestBody, '\n')); err != nil {
		return nil, err
	}
	active := staticBundleActiveState{
		Version:          manifest.Version,
		GeneratedAt:      manifest.GeneratedAt,
		TransformVersion: manifest.TransformVersion,
		ManifestPath:     filepath.ToSlash(filepath.Join("bundles", manifest.Version, "manifest.json")),
	}
	activeBody, err := json.MarshalIndent(active, "", "  ")
	if err != nil {
		return nil, fmt.Errorf("marshal bundle active state: %w", err)
	}
	if err := writeJSONFile(filepath.Join(p.dir, "active.json"), append(activeBody, '\n')); err != nil {
		return nil, err
	}
	if err := removeOldStaticBundleVersions(filepath.Join(p.dir, "bundles"), manifest.Version); err != nil {
		return nil, err
	}
	publication.Close()
	if p.syncer != nil {
		if err := p.syncer.PublishCatalogBundle(ctx, spacetime.BundleSnapshot{
			Version:     manifest.Version,
			GeneratedAt: manifest.GeneratedAt,
			Stops:       catalog.Stops,
			Routes:      catalog.Routes,
		}); err != nil {
			return nil, err
		}
	}
	return manifest, nil
}

func publicBundleStops(stops []model.Stop) []publicBundleStop {
	out := make([]publicBundleStop, 0, len(stops))
	for _, stop := range stops {
		out = append(out, publicBundleStop{
			ID:          stop.ID,
			Name:        stop.Name,
			Latitude:    stop.Latitude,
			Longitude:   stop.Longitude,
			Modes:       append([]string(nil), stop.Modes...),
			RouteLabels: append([]string(nil), stop.RouteLabels...),
		})
	}
	return out
}

func publicBundleRoutes(routes []model.Route) []publicBundleRoute {
	out := make([]publicBundleRoute, 0, len(routes))
	for _, route := range routes {
		out = append(out, publicBundleRoute{
			Label:   route.Label,
			Mode:    route.Mode,
			Name:    route.Name,
			StopIDs: append([]string(nil), route.StopIDs...),
		})
	}
	return out
}

func publicCatalog(catalog *model.Catalog) publicCatalogPayload {
	if catalog == nil {
		return publicCatalogPayload{}
	}
	return publicCatalogPayload{
		GeneratedAt: publicTimestamp(catalog.GeneratedAt),
		Stops:       publicBundleStops(catalog.Stops),
		Routes:      publicBundleRoutes(catalog.Routes),
	}
}

func (s *staticBundleStore) activeState() (*staticBundleActiveState, error) {
	if s == nil || strings.TrimSpace(s.dir) == "" {
		return nil, nil
	}
	raw, err := os.ReadFile(filepath.Join(s.dir, "active.json"))
	if err != nil {
		return nil, err
	}
	var active staticBundleActiveState
	if err := json.Unmarshal(raw, &active); err != nil {
		return nil, err
	}
	s.mu.Lock()
	s.active = &active
	s.mu.Unlock()
	return &active, nil
}

func (s *staticBundleStore) bundleMetadata() (map[string]any, error) {
	active, err := s.activeState()
	if err != nil || active == nil {
		return nil, err
	}
	return map[string]any{
		"version":          active.Version,
		"generatedAt":      active.GeneratedAt,
		"transformVersion": active.TransformVersion,
		"manifestPath":     active.ManifestPath,
	}, nil
}

func (s *staticBundleStore) invalidate() {
	if s == nil {
		return
	}
	s.mu.Lock()
	defer s.mu.Unlock()
	s.active = nil
}

func writeJSONFile(path string, body []byte) error {
	if err := os.WriteFile(path, body, 0o644); err != nil {
		return fmt.Errorf("write %s: %w", path, err)
	}
	return nil
}

func removeOldStaticBundleVersions(parentDir string, activeVersion string) error {
	activeVersion = strings.TrimSpace(activeVersion)
	if strings.TrimSpace(parentDir) == "" || activeVersion == "" {
		return nil
	}
	entries, err := os.ReadDir(parentDir)
	if err != nil {
		if os.IsNotExist(err) {
			return nil
		}
		return fmt.Errorf("read static bundle versions: %w", err)
	}
	for _, entry := range entries {
		if !entry.IsDir() || entry.Name() == activeVersion {
			continue
		}
		if err := removeDirectory(filepath.Join(parentDir, entry.Name())); err != nil {
			return fmt.Errorf("remove old static bundle version %s: %w", entry.Name(), err)
		}
	}
	return nil
}

func bundlePublicationLock(root string) (*os.File, error) {
	name := filepath.Join(root, ".bundle-publication.lock")
	file, err := os.OpenFile(name, os.O_RDWR|os.O_CREATE|os.O_EXCL, 0644)
	if err == nil {
		err = file.Chmod(0644)
	} else if errors.Is(err, os.ErrExist) {
		metadata, e := os.Lstat(name)
		if e != nil {
			return nil, e
		}
		if !metadata.Mode().IsRegular() {
			return nil, errors.New("unsafe bundle publication lock")
		}
		file, err = os.OpenFile(name, os.O_RDONLY|syscall.O_NOFOLLOW|syscall.O_NONBLOCK, 0)
		if err == nil {
			opened, e := file.Stat()
			if e != nil {
				err = e
			} else if !opened.Mode().IsRegular() || !os.SameFile(metadata, opened) {
				err = errors.New("bundle publication lock changed")
			}
		}
	}
	if err == nil {
		err = syscall.Flock(int(file.Fd()), syscall.LOCK_EX|syscall.LOCK_NB)
	}
	if err == nil {
		current, e := os.Lstat(name)
		if e != nil {
			err = e
		} else {
			opened, e := file.Stat()
			if e != nil {
				err = e
			} else if !current.Mode().IsRegular() || !os.SameFile(current, opened) {
				err = errors.New("bundle publication lock changed")
			}
		}
	}
	if err != nil {
		if file != nil {
			file.Close()
		}
		return nil, err
	}
	return file, nil
}
