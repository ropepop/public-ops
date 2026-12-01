package schedule

import (
	"context"
	"github.com/exampleowner/ops/workloads/train-bot/internal/domain"
	"time"
)

type ReadModel interface {
	Availability() (bool, error)
	LoadedServiceDate() string
	AccessContext(now time.Time) AccessContext
	IsFreshFor(now time.Time) bool
	ListByWindow(ctx context.Context, now time.Time, windowID string) ([]domain.TrainInstance, error)
	ListAllTrains(ctx context.Context, now time.Time) ([]domain.TrainInstance, error)
	ListAllStops(ctx context.Context, now time.Time) ([]domain.TrainStop, error)
	GetTrain(ctx context.Context, id string) (*domain.TrainInstance, error)
	GetStation(ctx context.Context, now time.Time, stationID string) (*domain.Station, error)
	ListStations(ctx context.Context, now time.Time) ([]domain.Station, error)
	ListByStationRange(ctx context.Context, now time.Time, stationID string, start, end time.Time) ([]domain.StationWindowTrain, error)
	ListByStationWindow(ctx context.Context, now time.Time, stationID string, d time.Duration) ([]domain.StationWindowTrain, error)
	ListReachableDestinations(ctx context.Context, now time.Time, fromStationID string) ([]domain.Station, error)
	ListTerminalDestinations(ctx context.Context, now time.Time, fromStationID string) ([]domain.Station, error)
	ListRouteWindowTrains(ctx context.Context, now time.Time, fromStationID string, toStationID string, d time.Duration) ([]domain.RouteWindowTrain, error)
}
