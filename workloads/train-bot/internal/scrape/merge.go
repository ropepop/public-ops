package scrape

import (
	"fmt"
	"github.com/exampleowner/ops/workloads/train-bot/internal/domain"
	"strings"
	"time"
)

func SnapshotToDomain(snapshot SnapshotFile) ([]domain.TrainInstance, map[string][]domain.TrainStop, error) {
	trains := make([]domain.TrainInstance, 0, len(snapshot.Trains))
	stopsByTrain := make(map[string][]domain.TrainStop, len(snapshot.Trains))
	for _, t := range snapshot.Trains {
		dep, err := time.Parse(time.RFC3339, t.DepartureAt)
		if err != nil {
			return nil, nil, fmt.Errorf("parse departure for %s: %w", t.ID, err)
		}
		arr, err := time.Parse(time.RFC3339, t.ArrivalAt)
		if err != nil {
			return nil, nil, fmt.Errorf("parse arrival for %s: %w", t.ID, err)
		}
		if strings.TrimSpace(t.ID) == "" || strings.TrimSpace(t.ServiceDate) == "" {
			return nil, nil, fmt.Errorf("invalid train with empty id/service_date")
		}
		trains = append(trains, domain.TrainInstance{
			ID:            strings.TrimSpace(t.ID),
			ServiceDate:   strings.TrimSpace(t.ServiceDate),
			FromStation:   strings.TrimSpace(t.FromStation),
			ToStation:     strings.TrimSpace(t.ToStation),
			DepartureAt:   dep,
			ArrivalAt:     arr,
			SourceVersion: strings.TrimSpace(snapshot.SourceVersion),
		})
		trainStops := make([]domain.TrainStop, 0, len(t.Stops))
		seenSequences := make(map[int]bool, len(t.Stops))
		for _, s := range t.Stops {
			if strings.TrimSpace(s.StationName) == "" {
				continue
			}
			if seenSequences[s.Seq] {
				return nil, nil, fmt.Errorf("train %s has duplicate stop sequence %d", t.ID, s.Seq)
			}
			seenSequences[s.Seq] = true
			stop := domain.TrainStop{
				TrainInstanceID: strings.TrimSpace(t.ID),
				StationName:     strings.TrimSpace(s.StationName),
				Seq:             s.Seq,
				Latitude:        s.Latitude,
				Longitude:       s.Longitude,
			}
			if s.ArrivalAt != "" {
				at, err := time.Parse(time.RFC3339, s.ArrivalAt)
				if err != nil {
					return nil, nil, fmt.Errorf("parse stop arrival for %s: %w", t.ID, err)
				}
				stop.ArrivalAt = &at
			}
			if s.DepartureAt != "" {
				dt, err := time.Parse(time.RFC3339, s.DepartureAt)
				if err != nil {
					return nil, nil, fmt.Errorf("parse stop departure for %s: %w", t.ID, err)
				}
				stop.DepartureAt = &dt
			}
			trainStops = append(trainStops, stop)
		}
		stopsByTrain[strings.TrimSpace(t.ID)] = trainStops
	}
	return trains, stopsByTrain, nil
}
