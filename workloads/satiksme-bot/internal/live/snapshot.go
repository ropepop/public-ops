package live

import (
	"context"
	"encoding/json"
	"fmt"
	"os"
	"path/filepath"
	"strings"
	"time"

	"satiksmebot/internal/model"
)

const (
	SnapshotPublicPrefix = "transport/live"
	snapshotActiveName   = "active.json"
)

type SnapshotActiveState struct {
	Version      string    `json:"version"`
	Path         string    `json:"path"`
	Hash         string    `json:"hash"`
	PublishedAt  time.Time `json:"publishedAt"`
	VehicleCount int       `json:"vehicleCount"`
}

type SnapshotPublishResult struct {
	Version      string
	Path         string
	Hash         string
	PublishedAt  time.Time
	VehicleCount int
	Changed      bool
}

type SnapshotPublisher struct {
	dir      string
	maxFiles int
}

func NewSnapshotPublisher(dir string, maxFiles int) *SnapshotPublisher {
	return &SnapshotPublisher{
		dir:      strings.TrimSpace(dir),
		maxFiles: maxFiles,
	}
}

func (p *SnapshotPublisher) Enabled() bool {
	return p != nil && strings.TrimSpace(p.dir) != ""
}

func (p *SnapshotPublisher) ActiveState() (*SnapshotActiveState, error) {
	if !p.Enabled() {
		return nil, nil
	}
	return ReadSnapshotActiveState(p.dir)
}

func ReadSnapshotActiveState(dir string) (*SnapshotActiveState, error) {
	cleanDir := strings.TrimSpace(dir)
	if cleanDir == "" {
		return nil, nil
	}
	body, err := os.ReadFile(filepath.Join(cleanDir, snapshotActiveName))
	if err != nil {
		if os.IsNotExist(err) {
			return nil, nil
		}
		return nil, fmt.Errorf("read live snapshot active state: %w", err)
	}
	var active SnapshotActiveState
	if err := json.Unmarshal(body, &active); err != nil {
		return nil, fmt.Errorf("decode live snapshot active state: %w", err)
	}
	return &active, nil
}

// Publish commits the immutable payload before its active pointer in the native owner.
// The caller still owns the subsequent database state publication and backoff.
func (p *SnapshotPublisher) Publish(ctx context.Context, now time.Time, vehicles []model.LiveVehicle) (*SnapshotPublishResult, error) {
	if !p.Enabled() {
		return nil, nil
	}
	var result *SnapshotPublishResult
	err := runNative(ctx, map[string]any{
		"operation": "publish", "directory": p.dir, "maxFiles": p.maxFiles,
		"now": now, "vehicles": vehicles,
	}, &result)
	return result, err
}
