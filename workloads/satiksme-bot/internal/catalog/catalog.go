package catalog

import (
	"bytes"
	"context"
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"fmt"
	"io"
	"net/http"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"sync"
	"time"

	"satiksmebot/internal/model"
	"satiksmebot/internal/runtime"
)

type Settings struct {
	StopsURL     string
	RoutesURL    string
	GTFSURL      string
	MirrorDir    string
	OutputPath   string
	RefreshAfter time.Duration
	HTTPClient   *http.Client
	RuntimeState *runtime.State
}

type Manager struct {
	settings Settings

	mu          sync.RWMutex
	current     *model.Catalog
	status      runtime.CatalogStatus
	stopIndex   map[string]model.Stop
	catalogJSON []byte
	catalogETag string
}

func NewManager(settings Settings) *Manager {
	client := settings.HTTPClient
	if client == nil {
		client = &http.Client{Timeout: 20 * time.Second}
	}
	if settings.RefreshAfter <= 0 {
		settings.RefreshAfter = 24 * time.Hour
	}
	settings.HTTPClient = client
	return &Manager{settings: settings}
}

func (m *Manager) Run(ctx context.Context) error {
	if _, err := m.LoadOrRefresh(ctx, false); err != nil {
		return err
	}
	ticker := time.NewTicker(m.settings.RefreshAfter)
	defer ticker.Stop()
	for {
		select {
		case <-ctx.Done():
			return nil
		case <-ticker.C:
			_, _ = m.Refresh(ctx, false)
		}
	}
}

func (m *Manager) LoadOrRefresh(ctx context.Context, force bool) (*model.Catalog, error) {
	catalog, err := m.Refresh(ctx, force)
	if err == nil {
		return catalog, nil
	}

	fallback, loadErr := LoadCatalog(m.settings.OutputPath)
	if loadErr != nil {
		return nil, err
	}
	status := runtime.CatalogStatus{
		Loaded:             true,
		LoadedFromFallback: true,
		GeneratedAt:        fallback.GeneratedAt.UTC(),
		LastRefreshAttempt: time.Now().UTC(),
		LastRefreshError:   err.Error(),
		StopCount:          len(fallback.Stops),
		RouteCount:         len(fallback.Routes),
	}
	if useErr := m.useCatalog(fallback, status); useErr != nil {
		return nil, useErr
	}
	return fallback, nil
}

func (m *Manager) Current() *model.Catalog {
	m.mu.RLock()
	defer m.mu.RUnlock()
	return m.current
}

func (m *Manager) Status() runtime.CatalogStatus {
	m.mu.RLock()
	defer m.mu.RUnlock()
	return m.status
}

func (m *Manager) FindStop(stopID string) (model.Stop, bool) {
	m.mu.RLock()
	defer m.mu.RUnlock()
	stop, ok := m.stopIndex[strings.TrimSpace(stopID)]
	return stop, ok
}

func (m *Manager) CatalogJSON() []byte {
	m.mu.RLock()
	defer m.mu.RUnlock()
	return m.catalogJSON
}

func (m *Manager) CatalogETag() string {
	m.mu.RLock()
	defer m.mu.RUnlock()
	return m.catalogETag
}

func (m *Manager) Refresh(ctx context.Context, force bool) (*model.Catalog, error) {
	attemptAt := time.Now().UTC()
	stopsPath := filepath.Join(m.settings.MirrorDir, "stops.txt")
	routesPath := filepath.Join(m.settings.MirrorDir, "routes.txt")
	gtfsPath := filepath.Join(m.settings.MirrorDir, "gtfs.zip")

	for _, dir := range []string{m.settings.MirrorDir, filepath.Dir(m.settings.OutputPath)} {
		if err := os.MkdirAll(dir, 0o755); err != nil {
			m.recordRefreshError(attemptAt, err)
			return nil, fmt.Errorf("create directory %s: %w", dir, err)
		}
	}

	if err := mirrorFile(ctx, m.settings.HTTPClient, m.settings.StopsURL, stopsPath, m.settings.RefreshAfter, force); err != nil {
		m.recordRefreshError(attemptAt, err)
		return nil, fmt.Errorf("mirror stops: %w", err)
	}
	if err := mirrorFile(ctx, m.settings.HTTPClient, m.settings.RoutesURL, routesPath, m.settings.RefreshAfter, force); err != nil {
		m.recordRefreshError(attemptAt, err)
		return nil, fmt.Errorf("mirror routes: %w", err)
	}
	if strings.TrimSpace(m.settings.GTFSURL) != "" {
		if err := mirrorFile(ctx, m.settings.HTTPClient, m.settings.GTFSURL, gtfsPath, m.settings.RefreshAfter, force); err != nil {
			m.recordRefreshError(attemptAt, err)
			return nil, fmt.Errorf("mirror gtfs: %w", err)
		}
	}

	catalog, err := buildCatalogFromPaths(ctx, stopsPath, routesPath, gtfsPath)
	if err != nil {
		m.recordRefreshError(attemptAt, err)
		return nil, err
	}
	if err := writeCatalog(m.settings.OutputPath, catalog); err != nil {
		m.recordRefreshError(attemptAt, err)
		return nil, err
	}

	if err := m.useCatalog(catalog, runtime.CatalogStatus{
		Loaded:             true,
		LoadedFromFallback: false,
		GeneratedAt:        catalog.GeneratedAt.UTC(),
		LastRefreshAttempt: attemptAt,
		LastRefreshSuccess: attemptAt,
		StopCount:          len(catalog.Stops),
		RouteCount:         len(catalog.Routes),
	}); err != nil {
		m.recordRefreshError(attemptAt, err)
		return nil, err
	}
	return catalog, nil
}

func (m *Manager) recordRefreshError(attemptAt time.Time, err error) {
	m.mu.Lock()
	defer m.mu.Unlock()
	status := m.status
	status.LastRefreshAttempt = attemptAt
	status.LastRefreshError = err.Error()
	if m.current != nil {
		status.Loaded = true
		status.GeneratedAt = m.current.GeneratedAt.UTC()
		status.StopCount = len(m.current.Stops)
		status.RouteCount = len(m.current.Routes)
	}
	m.status = status
	if m.settings.RuntimeState != nil {
		m.settings.RuntimeState.UpdateCatalog(status)
	}
}

func LoadCatalog(path string) (*model.Catalog, error) {
	raw, err := os.ReadFile(path)
	if err != nil {
		return nil, err
	}
	var catalog model.Catalog
	if err := json.Unmarshal(raw, &catalog); err != nil {
		return nil, err
	}
	return &catalog, nil
}

func (m *Manager) useCatalog(catalog *model.Catalog, status runtime.CatalogStatus) error {
	stopIndex, catalogJSON, catalogETag, err := buildCatalogRuntimeSnapshot(catalog)
	if err != nil {
		return err
	}

	m.mu.Lock()
	defer m.mu.Unlock()
	m.current = catalog
	m.stopIndex = stopIndex
	m.catalogJSON = catalogJSON
	m.catalogETag = catalogETag
	m.status = status
	if m.settings.RuntimeState != nil {
		m.settings.RuntimeState.UpdateCatalog(status)
	}
	return nil
}

func buildCatalogRuntimeSnapshot(catalog *model.Catalog) (map[string]model.Stop, []byte, string, error) {
	if catalog == nil {
		return map[string]model.Stop{}, nil, "", nil
	}

	stopIndex := make(map[string]model.Stop, len(catalog.Stops))
	for _, stop := range catalog.Stops {
		stopIndex[stop.ID] = stop
	}

	catalogJSON, err := json.Marshal(catalog)
	if err != nil {
		return nil, nil, "", fmt.Errorf("marshal catalog cache: %w", err)
	}
	sum := sha256.Sum256(catalogJSON)
	return stopIndex, catalogJSON, `"` + hex.EncodeToString(sum[:]) + `"`, nil
}

func buildCatalogFromPaths(ctx context.Context, stopsPath, routesPath, gtfsPath string) (*model.Catalog, error) {
	executable := strings.TrimSpace(os.Getenv("SATIKSME_CATALOG_EXECUTABLE"))
	if executable == "" {
		self, err := os.Executable()
		if err != nil {
			return nil, fmt.Errorf("locate catalog importer: %w", err)
		}
		executable = filepath.Join(filepath.Dir(self), "satiksme-catalog")
	}
	command := exec.CommandContext(ctx, executable, stopsPath, routesPath, gtfsPath)
	var stderr bytes.Buffer
	command.Stderr = &stderr
	output, err := command.Output()
	if ctx.Err() != nil {
		return nil, ctx.Err()
	}
	if err != nil {
		return nil, fmt.Errorf("Rust catalog importer: %w: %s", err, strings.TrimSpace(stderr.String()))
	}
	var result model.Catalog
	if err := json.Unmarshal(output, &result); err != nil {
		return nil, fmt.Errorf("decode Rust catalog: %w", err)
	}
	return &result, nil
}

func mirrorFile(ctx context.Context, client *http.Client, sourceURL, dst string, maxAge time.Duration, force bool) error {
	if !force {
		if info, err := os.Stat(dst); err == nil && time.Since(info.ModTime()) < maxAge {
			return nil
		}
	}
	req, err := http.NewRequestWithContext(ctx, http.MethodGet, sourceURL, nil)
	if err != nil {
		return err
	}
	resp, err := client.Do(req)
	if err != nil {
		return err
	}
	defer resp.Body.Close()
	if resp.StatusCode >= 300 {
		return fmt.Errorf("download %s: status %d", sourceURL, resp.StatusCode)
	}

	tmpPath := dst + ".tmp"
	fh, err := os.Create(tmpPath)
	if err != nil {
		return err
	}
	if _, err := io.Copy(fh, resp.Body); err != nil {
		_ = fh.Close()
		return err
	}
	if err := fh.Close(); err != nil {
		return err
	}
	return os.Rename(tmpPath, dst)
}

func writeCatalog(path string, catalog *model.Catalog) error {
	raw, err := json.MarshalIndent(catalog, "", "  ")
	if err != nil {
		return fmt.Errorf("marshal catalog: %w", err)
	}
	file, err := os.CreateTemp(filepath.Dir(path), ".catalog-*")
	if err != nil {
		return fmt.Errorf("write catalog: %w", err)
	}
	defer os.Remove(file.Name())
	defer file.Close()
	if err := file.Chmod(0o644); err != nil {
		return err
	}
	if _, err := file.Write(append(raw, '\n')); err != nil {
		return fmt.Errorf("write catalog: %w", err)
	}
	if err := file.Sync(); err != nil {
		return err
	}
	if err := file.Close(); err != nil {
		return err
	}
	return os.Rename(file.Name(), path)
}
