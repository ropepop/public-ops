package operators

import (
	"encoding/json"
	"fmt"
	"github.com/exampleowner/ops/workloads/train-bot/internal/spacetime"
	"sort"
	"strconv"
	"strings"
	"time"
)

type scheduleTiming struct {
	ServiceDate      string  `json:"serviceDate"`
	DurationMs       float64 `json:"durationMs"`
	TripsReturned    int     `json:"tripsReturned"`
	StationsReturned int     `json:"stationsReturned"`
	WindowTrips      int     `json:"windowTrips"`
}

type dashboardFanoutTiming struct {
	Limit              int     `json:"limit"`
	TrainCount         int     `json:"trainCount"`
	TripCalls          int     `json:"tripCalls"`
	ActivityCalls      int     `json:"activityCalls"`
	TotalCalls         int     `json:"totalCalls"`
	ActivitiesReturned int     `json:"activitiesReturned"`
	DurationMs         float64 `json:"durationMs"`
	AvgCallMs          float64 `json:"avgCallMs"`
}

type dashboardProcedureTiming struct {
	Limit          int     `json:"limit"`
	TrainCount     int     `json:"trainCount"`
	TrainsReturned int     `json:"trainsReturned"`
	PayloadBytes   int     `json:"payloadBytes"`
	DurationMs     float64 `json:"durationMs"`
}

type profileResult struct {
	GeneratedAtUTC      string                     `json:"generatedAtUtc"`
	NowLocal            string                     `json:"nowLocal"`
	Timezone            string                     `json:"timezone"`
	Host                string                     `json:"host"`
	Database            string                     `json:"database"`
	Schedule            scheduleTiming             `json:"schedule"`
	DashboardFanout     []dashboardFanoutTiming    `json:"dashboardFanout"`
	DashboardProcedures []dashboardProcedureTiming `json:"dashboardProcedures"`
}

func dashboardWindowTrips(trips []spacetime.TrainbotTripRow, nowLocal time.Time, loc *time.Location) ([]spacetime.TrainbotTripRow, error) {
	start := nowLocal.Add(-30 * time.Minute).UTC()
	end := time.Date(nowLocal.Year(), nowLocal.Month(), nowLocal.Day(), 23, 59, 59, 0, loc).UTC()
	out := make([]spacetime.TrainbotTripRow, 0, len(trips))
	for _, trip := range trips {
		departureAt, err := time.Parse(time.RFC3339, strings.TrimSpace(trip.DepartureAt))
		if err != nil {
			return nil, fmt.Errorf("parse departure %s: %w", trip.ID, err)
		}
		if departureAt.Before(start) || departureAt.After(end) {
			continue
		}
		out = append(out, trip)
	}
	sort.Slice(out, func(i, j int) bool {
		return out[i].DepartureAt < out[j].DepartureAt
	})
	return out, nil
}

func stationCount(day *spacetime.TrainbotServiceDayRow) int {
	if day == nil {
		return 0
	}
	return len(day.Stations)
}

func dashboardPayloadStats(payload any) (int, int) {
	body, err := json.Marshal(payload)
	if err != nil {
		return 0, 0
	}
	decoded := struct {
		Trains []any `json:"trains"`
	}{}
	if err := json.Unmarshal(body, &decoded); err != nil {
		return 0, len(body)
	}
	return len(decoded.Trains), len(body)
}

func parseLimits(raw string) ([]int, error) {
	items := strings.Split(strings.TrimSpace(raw), ",")
	out := make([]int, 0, len(items))
	for _, item := range items {
		trimmed := strings.TrimSpace(item)
		if trimmed == "" {
			continue
		}
		parsed, err := strconv.Atoi(trimmed)
		if err != nil {
			return nil, fmt.Errorf("invalid limit %q", trimmed)
		}
		if parsed <= 0 {
			return nil, fmt.Errorf("limit must be positive, got %d", parsed)
		}
		out = append(out, parsed)
	}
	if len(out) == 0 {
		return nil, fmt.Errorf("at least one limit is required")
	}
	sort.Ints(out)
	return out, nil
}

func durationMs(d time.Duration) float64 {
	return float64(d) / float64(time.Millisecond)
}
