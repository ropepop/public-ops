package live

import (
	"context"
	"fmt"
	"io"
	"net/http"
	"strings"
	"time"

	"satiksmebot/internal/model"
)

const VehicleFeedURL = "https://www.saraksti.lv/gpsdata.ashx?gps"

func FetchVehicles(ctx context.Context, client *http.Client, sourceURL string, catalog *model.Catalog, now time.Time) ([]model.LiveVehicle, error) {
	if client == nil {
		client = &http.Client{Timeout: 15 * time.Second}
	}
	if strings.TrimSpace(sourceURL) == "" {
		sourceURL = VehicleFeedURL
	}
	req, err := http.NewRequestWithContext(ctx, http.MethodGet, sourceURL, nil)
	if err != nil {
		return nil, fmt.Errorf("build live vehicles request: %w", err)
	}
	client.CloseIdleConnections()
	req.Close = true
	req.Header.Set("Cache-Control", "no-cache")
	req.Header.Set("Pragma", "no-cache")
	if strings.Contains(sourceURL, "saraksti.lv/gpsdata.ashx") {
		req.Header.Set("Origin-Custom", "saraksti.lv")
	}
	resp, err := client.Do(req)
	if err != nil {
		return nil, fmt.Errorf("fetch live vehicles: %w", err)
	}
	defer resp.Body.Close()
	if resp.StatusCode != http.StatusOK {
		return nil, fmt.Errorf("fetch live vehicles: upstream status %d", resp.StatusCode)
	}
	body, err := io.ReadAll(io.LimitReader(resp.Body, 1<<20))
	if err != nil {
		return nil, fmt.Errorf("read live vehicles: %w", err)
	}
	return ParseVehicles(ctx, string(body), catalog, now)
}

// ParseVehicles delegates feed decisions to the packaged Rust helper. Only stop
// aliases cross this boundary; routes and the rest of the catalog are unused.
func ParseVehicles(ctx context.Context, raw string, catalog *model.Catalog, now time.Time) ([]model.LiveVehicle, error) {
	var stops []model.Stop
	if catalog != nil {
		stops = catalog.Stops
	}
	var out []model.LiveVehicle
	err := runNative(ctx, map[string]any{
		"operation": "parse", "raw": raw, "now": now,
		"catalog": map[string]any{"stops": stops},
	}, &out)
	return out, err
}

func PublicLiveVehicles(ctx context.Context, vehicles []model.LiveVehicle, sightings []model.PublicVehicleSighting, incidents []model.IncidentSummary) ([]model.LiveVehicle, error) {
	// Empty arrays deliberately request enrichment, including removal of stale
	// incidents, even when the database returns a nil slice.
	if sightings == nil {
		sightings = []model.PublicVehicleSighting{}
	}
	if incidents == nil {
		incidents = []model.IncidentSummary{}
	}
	var out []model.LiveVehicle
	err := runNative(ctx, map[string]any{
		"operation": "public", "vehicles": vehicles,
		"sightings": sightings, "incidents": incidents,
	}, &out)
	return out, err
}
