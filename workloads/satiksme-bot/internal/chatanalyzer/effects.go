package chatanalyzer

import (
	"context"
	"time"

	"satiksmebot/internal/config"
	"satiksmebot/internal/live"
	"satiksmebot/internal/model"
	"satiksmebot/internal/reports"
	"satiksmebot/internal/store"
)

// Product effects and their receipts are committed together by the database owner.
type Effects struct {
	Database *store.SpacetimeStore
	Reports  *reports.Service
	Options  config.Config
}

type EffectStats struct{ Expired, Applied, Errors int64 }

func (e *Effects) ApplyReady(ctx context.Context, actions []store.ChatAnalyzerAction, vehicles []model.LiveVehicle) (EffectStats, error) {
	var stats EffectStats
	for _, action := range actions {
		var check *store.ChatAnalyzerVehicleCheck
		if action.Request != nil && action.Request.TargetType == TargetVehicle && vehicles != nil {
			check = &store.ChatAnalyzerVehicleCheck{CheckedAt: time.Now().UTC()}
			for _, vehicle := range vehicles {
				if live.PublicVehicleID(vehicle, 0) == action.Request.Vehicle.PublicVehicleID {
					check.PublicVehicleID, check.UpdatedAt = live.PublicVehicleID(vehicle, 0), vehicle.UpdatedAt
					check.Mode, check.RouteLabel, check.Direction = vehicle.Mode, vehicle.RouteLabel, vehicle.Direction
					break
				}
			}
		}
		result, err := e.Database.ApplyChatAnalyzerAction(ctx, action.ID, e.Options.SatiksmeChatAnalyzerMaxMessageAge,
			time.Duration(e.Options.ReportDedupeSeconds)*time.Second, e.Options.SatiksmeChatAnalyzerMinConfidence, check)
		if err != nil {
			return stats, err
		}
		switch result.State {
		case "applied":
			stats.Applied++
		case "skipped":
			if result.LastError == "source_expired" {
				stats.Expired++
			} else if result.LastError != "dry_run" {
				stats.Errors++
			}
		}
	}
	return stats, nil
}
