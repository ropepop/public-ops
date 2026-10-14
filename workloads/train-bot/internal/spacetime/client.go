package spacetime

import (
	"bytes"
	"context"
	"crypto/rand"
	"encoding/hex"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"net/http"
	"net/url"
	"sort"
	"strconv"
	"strings"
	"sync"
	"time"

	"github.com/ropepop/ops/workloads/shared-go/telegramweb"
)

const (
	trainActivityActiveWindow   = 15 * time.Minute
	stationActivityActiveWindow = 30 * time.Minute
	trainbotDBPrefix            = "trainbot_"
)

var ErrLiveSchemaOutdated = errors.New("spacetime live schema outdated")

func canonicalProcedureName(name string) string {
	clean := strings.TrimSpace(name)
	if clean == "" {
		return ""
	}
	if strings.HasPrefix(clean, trainbotDBPrefix) {
		return clean
	}
	return trainbotDBPrefix + clean
}

func canonicalReducerName(name string) string {
	return canonicalProcedureName(name)
}

func missingProcedureResponse(statusCode int, responseBody []byte) bool {
	if statusCode == http.StatusNotFound {
		return true
	}
	message := strings.ToLower(strings.TrimSpace(string(responseBody)))
	if message == "" {
		return false
	}
	return strings.Contains(message, "nonexistent reducer") ||
		strings.Contains(message, "nonexistent procedure") ||
		strings.Contains(message, "unknown reducer") ||
		strings.Contains(message, "unknown procedure")
}

func isRequiredLiveSchemaProcedure(name string) bool {
	clean := strings.TrimSpace(name)
	if clean == "" {
		return false
	}
	clean = strings.TrimPrefix(clean, trainbotDBPrefix)
	switch clean {
	case "cleanup_expired_state",
		"begin_service_day_import",
		"append_service_day_chunk",
		"commit_service_day_import",
		"abort_service_day_import",
		"upsert_rider_batch",
		"upsert_activity_batch":
		return true
	default:
		return strings.HasPrefix(clean, "service_")
	}
}

func isRequiredLiveSchemaReducer(name string) bool {
	clean := strings.TrimSpace(name)
	if clean == "" {
		return false
	}
	clean = strings.TrimPrefix(clean, trainbotDBPrefix)
	switch clean {
	case "cleanup_expired_state",
		"upsert_rider_batch",
		"upsert_activity_batch":
		return true
	default:
		return strings.HasPrefix(clean, "service_")
	}
}

func liveSchemaOutdatedError(kind string, name string) error {
	item := strings.TrimSpace(name)
	if item == "" {
		item = "unknown"
	}
	label := strings.TrimSpace(kind)
	if label == "" {
		label = "procedure"
	}
	return fmt.Errorf(
		"%w: live SpacetimeDB module is missing required %s %s; publish the train-bot Spacetime schema before running the runtime",
		ErrLiveSchemaOutdated,
		label,
		item,
	)
}

type ScheduleSnapshot struct {
	Stations []ScheduleStation `json:"stations"`
	Trains   []ScheduleTrain   `json:"trains"`
	Stops    []ScheduleStop    `json:"stops"`
}

type ScheduleStation struct {
	ID            string   `json:"id"`
	Name          string   `json:"name"`
	NormalizedKey string   `json:"normalizedKey"`
	Latitude      *float64 `json:"latitude,omitempty"`
	Longitude     *float64 `json:"longitude,omitempty"`
}

type ScheduleTrain struct {
	ID            string `json:"id"`
	ServiceDate   string `json:"serviceDate"`
	FromStation   string `json:"fromStation"`
	ToStation     string `json:"toStation"`
	DepartureAt   string `json:"departureAt"`
	ArrivalAt     string `json:"arrivalAt"`
	SourceVersion string `json:"sourceVersion"`
}

type ScheduleStop struct {
	TrainInstanceID string   `json:"trainInstanceId"`
	StationID       string   `json:"stationId"`
	StationName     string   `json:"stationName"`
	Seq             int      `json:"seq"`
	ArrivalAt       string   `json:"arrivalAt,omitempty"`
	DepartureAt     string   `json:"departureAt,omitempty"`
	Latitude        *float64 `json:"latitude,omitempty"`
	Longitude       *float64 `json:"longitude,omitempty"`
}

type ScheduleTripBatchItem struct {
	ID            string         `json:"id"`
	ServiceDate   string         `json:"serviceDate"`
	FromStation   string         `json:"fromStation"`
	ToStation     string         `json:"toStation"`
	DepartureAt   string         `json:"departureAt"`
	ArrivalAt     string         `json:"arrivalAt"`
	SourceVersion string         `json:"sourceVersion"`
	Stops         []ScheduleStop `json:"stops"`
}

type CleanupExpiredStateResult struct {
	CheckinsDeleted         int64 `json:"checkinsDeleted"`
	RouteCheckinsDeleted    int64 `json:"routeCheckinsDeleted"`
	SubscriptionsDeleted    int64 `json:"subscriptionsDeleted"`
	ReportsDeleted          int64 `json:"reportsDeleted"`
	StationSightingsDeleted int64 `json:"stationSightingsDeleted"`
	TrainStopsDeleted       int64 `json:"trainStopsDeleted"`
	TrainsDeleted           int64 `json:"trainsDeleted"`
	FeedEventsDeleted       int64 `json:"feedEventsDeleted"`
	FeedImportsDeleted      int64 `json:"feedImportsDeleted"`
	ImportChunksDeleted     int64 `json:"importChunksDeleted"`
	AnonymousViewersDeleted int64 `json:"anonymousViewersDeleted"`
}

type TrainbotStation struct {
	ID            string   `json:"id"`
	Name          string   `json:"name"`
	NormalizedKey string   `json:"normalizedKey"`
	Latitude      *float64 `json:"latitude,omitempty"`
	Longitude     *float64 `json:"longitude,omitempty"`
}

type TrainbotStop struct {
	StationID   string   `json:"stationId"`
	StationName string   `json:"stationName"`
	Seq         int      `json:"seq"`
	ArrivalAt   string   `json:"arrivalAt,omitempty"`
	DepartureAt string   `json:"departureAt,omitempty"`
	Latitude    *float64 `json:"latitude,omitempty"`
	Longitude   *float64 `json:"longitude,omitempty"`
}

type TrainbotTripRow struct {
	ID              string         `json:"id"`
	ServiceDate     string         `json:"serviceDate"`
	FromStationID   string         `json:"fromStationId"`
	FromStationName string         `json:"fromStationName"`
	ToStationID     string         `json:"toStationId"`
	ToStationName   string         `json:"toStationName"`
	DepartureAt     string         `json:"departureAt"`
	ArrivalAt       string         `json:"arrivalAt"`
	SourceVersion   string         `json:"sourceVersion"`
	Stops           []TrainbotStop `json:"stops"`
}

type TrainbotServiceDayRow struct {
	ServiceDate   string            `json:"serviceDate"`
	SourceVersion string            `json:"sourceVersion"`
	ImportedAt    string            `json:"importedAt"`
	Stations      []TrainbotStation `json:"stations"`
}

type TrainbotSettings struct {
	AlertsEnabled bool   `json:"alertsEnabled"`
	AlertStyle    string `json:"alertStyle"`
	Language      string `json:"language"`
	UpdatedAt     string `json:"updatedAt"`
}

type TrainbotFavorite struct {
	FromStationID   string `json:"fromStationId"`
	FromStationName string `json:"fromStationName"`
	ToStationID     string `json:"toStationId"`
	ToStationName   string `json:"toStationName"`
	CreatedAt       string `json:"createdAt"`
}

type TrainbotRideState struct {
	TrainInstanceID   string `json:"trainInstanceId"`
	BoardingStationID string `json:"boardingStationId"`
	CheckedInAt       string `json:"checkedInAt"`
	AutoCheckoutAt    string `json:"autoCheckoutAt"`
}

type TrainbotRouteCheckIn struct {
	RouteID     string   `json:"routeId"`
	RouteName   string   `json:"routeName"`
	StationIDs  []string `json:"stationIds"`
	CheckedInAt string   `json:"checkedInAt"`
	ExpiresAt   string   `json:"expiresAt"`
}

type ServiceRouteCheckInRow struct {
	UserID      string   `json:"userId"`
	RouteID     string   `json:"routeId"`
	RouteName   string   `json:"routeName"`
	StationIDs  []string `json:"stationIds"`
	CheckedInAt string   `json:"checkedInAt"`
	ExpiresAt   string   `json:"expiresAt"`
	IsActive    bool     `json:"isActive"`
}

type TrainbotUndoRideState struct {
	TrainInstanceID   string `json:"trainInstanceId"`
	BoardingStationID string `json:"boardingStationId"`
	CheckedInAt       string `json:"checkedInAt"`
	AutoCheckoutAt    string `json:"autoCheckoutAt"`
	ExpiresAt         string `json:"expiresAt"`
}

type TrainbotMute struct {
	TrainInstanceID string `json:"trainInstanceId"`
	MutedUntil      string `json:"mutedUntil"`
	CreatedAt       string `json:"createdAt"`
}

type TrainbotSubscription struct {
	TrainInstanceID string `json:"trainInstanceId"`
	ExpiresAt       string `json:"expiresAt"`
	IsActive        bool   `json:"isActive"`
	CreatedAt       string `json:"createdAt"`
	UpdatedAt       string `json:"updatedAt"`
}

type TrainbotRecentActionState struct {
	UpdatedAt string `json:"updatedAt"`
}

type TrainbotRiderRow struct {
	StableID          string                     `json:"stableId"`
	TelegramUserID    string                     `json:"telegramUserId"`
	Nickname          string                     `json:"nickname"`
	CreatedAt         string                     `json:"createdAt"`
	UpdatedAt         string                     `json:"updatedAt"`
	LastSeenAt        string                     `json:"lastSeenAt"`
	Settings          TrainbotSettings           `json:"settings"`
	Favorites         []TrainbotFavorite         `json:"favorites"`
	CurrentRide       *TrainbotRideState         `json:"currentRide,omitempty"`
	UndoRide          *TrainbotUndoRideState     `json:"undoRide,omitempty"`
	Mutes             []TrainbotMute             `json:"mutes"`
	Subscriptions     []TrainbotSubscription     `json:"subscriptions"`
	RecentActionState *TrainbotRecentActionState `json:"recentActionState,omitempty"`
}

type TrainbotActivitySummary struct {
	LastReportName    string `json:"lastReportName"`
	LastReportAt      string `json:"lastReportAt"`
	LastActivityName  string `json:"lastActivityName"`
	LastActivityAt    string `json:"lastActivityAt"`
	LastActivityActor string `json:"lastActivityActor"`
	LastReporter      string `json:"lastReporter"`
}

type TrainbotActivityEvent struct {
	ID                     string   `json:"id"`
	Kind                   string   `json:"kind"`
	StableID               string   `json:"stableId"`
	Nickname               string   `json:"nickname"`
	Name                   string   `json:"name"`
	Detail                 string   `json:"detail"`
	CreatedAt              string   `json:"createdAt"`
	Signal                 string   `json:"signal"`
	TrainInstanceID        string   `json:"trainInstanceId"`
	StationID              string   `json:"stationId"`
	StationName            string   `json:"stationName"`
	DestinationStationID   string   `json:"destinationStationId"`
	DestinationStationName string   `json:"destinationStationName"`
	MatchedTrainInstanceID string   `json:"matchedTrainInstanceId"`
	Latitude               *float64 `json:"latitude,omitempty"`
	Longitude              *float64 `json:"longitude,omitempty"`
	RadiusMeters           int      `json:"radiusMeters,omitempty"`
	LocationDescription    string   `json:"locationDescription,omitempty"`
}

type TrainbotActivityComment struct {
	ID        string `json:"id"`
	StableID  string `json:"stableId"`
	Nickname  string `json:"nickname"`
	Body      string `json:"body"`
	CreatedAt string `json:"createdAt"`
}

type TrainbotActivityVote struct {
	StableID  string `json:"stableId"`
	Nickname  string `json:"nickname"`
	Value     string `json:"value"`
	CreatedAt string `json:"createdAt"`
	UpdatedAt string `json:"updatedAt"`
}

type TrainbotActivityRow struct {
	ID             string                    `json:"id"`
	ScopeType      string                    `json:"scopeType"`
	SubjectID      string                    `json:"subjectId"`
	SubjectName    string                    `json:"subjectName"`
	ServiceDate    string                    `json:"serviceDate"`
	Active         bool                      `json:"active"`
	LastActivityAt string                    `json:"lastActivityAt"`
	Summary        TrainbotActivitySummary   `json:"summary"`
	Timeline       []TrainbotActivityEvent   `json:"timeline"`
	Comments       []TrainbotActivityComment `json:"comments"`
	Votes          []TrainbotActivityVote    `json:"votes"`
}

type SyncConfig struct {
	Host              string
	Database          string
	Issuer            string
	Audience          string
	JWTPrivateKeyFile string
	ServiceSubject    string
	ServiceRoles      []string
	TokenTTL          time.Duration
	HTTPTimeout       time.Duration
}

type Syncer struct {
	baseURL  string
	database string
	client   *http.Client
	issuer   *serviceTokenIssuer

	missingRequiredProcedures sync.Map
}

type ListActivitiesFilter struct {
	Since       *time.Time
	ScopeType   string
	SubjectID   string
	ServiceDate string
}

type ServiceDeleteServiceDayResult struct {
	ServiceDate       string `json:"serviceDate"`
	TripsDeleted      int64  `json:"tripsDeleted"`
	StopsDeleted      int64  `json:"stopsDeleted"`
	ServiceDayDeleted int64  `json:"serviceDayDeleted"`
}

type ActiveBundleMetadata struct {
	Version       string `json:"version"`
	ServiceDate   string `json:"serviceDate"`
	GeneratedAt   string `json:"generatedAt"`
	SourceVersion string `json:"sourceVersion"`
}

type ServiceStationWindowTrainRow struct {
	Train       TrainbotTripRow `json:"train"`
	StationID   string          `json:"stationId"`
	StationName string          `json:"stationName"`
	PassAt      string          `json:"passAt"`
}

type ServiceRouteWindowTrainRow struct {
	Train           TrainbotTripRow `json:"train"`
	FromStationID   string          `json:"fromStationId"`
	FromStationName string          `json:"fromStationName"`
	ToStationID     string          `json:"toStationId"`
	ToStationName   string          `json:"toStationName"`
	FromPassAt      string          `json:"fromPassAt"`
	ToPassAt        string          `json:"toPassAt"`
}

type serviceTokenIssuer struct {
	issuer   string
	audience string
	subject  string
	roles    []string
	tokenTTL time.Duration
	keyID    string

	inner *telegramweb.Issuer
}

type TokenOptions struct {
	Subject string
	Roles   []string
	Claims  map[string]any
}

func NewSyncer(cfg SyncConfig) (*Syncer, error) {
	host := strings.TrimRight(strings.TrimSpace(cfg.Host), "/")
	if host == "" {
		return nil, fmt.Errorf("spacetime host is required")
	}
	database := strings.TrimSpace(cfg.Database)
	if database == "" {
		return nil, fmt.Errorf("spacetime database is required")
	}
	if cfg.HTTPTimeout <= 0 {
		cfg.HTTPTimeout = 10 * time.Second
	}
	if cfg.TokenTTL <= 0 {
		cfg.TokenTTL = 5 * time.Minute
	}
	issuer := strings.TrimSpace(cfg.Issuer)
	if issuer == "" {
		issuer = "train-bot-runtime"
	}
	audience := strings.TrimSpace(cfg.Audience)
	if audience == "" {
		audience = "spacetimedb"
	}
	subject := strings.TrimSpace(cfg.ServiceSubject)
	if subject == "" {
		subject = "service:train-bot"
	}
	roles := cfg.ServiceRoles
	if len(roles) == 0 {
		roles = []string{"train_service"}
	}
	if strings.TrimSpace(cfg.JWTPrivateKeyFile) == "" {
		return nil, fmt.Errorf("spacetime jwt private key file is required")
	}
	inner, err := telegramweb.NewIssuer(telegramweb.IssuerConfig{Issuer: issuer, Audience: audience, PrivateKeyFile: cfg.JWTPrivateKeyFile, TokenTTL: cfg.TokenTTL, Roles: roles, TokenIDPrefix: "train"}, "spacetime private key")
	if err != nil {
		return nil, err
	}
	return &Syncer{
		baseURL:  host,
		database: database,
		client:   &http.Client{Timeout: cfg.HTTPTimeout},
		issuer: &serviceTokenIssuer{
			issuer:   issuer,
			audience: audience,
			subject:  subject,
			roles:    append([]string(nil), roles...),
			tokenTTL: cfg.TokenTTL,
			keyID:    inner.KeyID(),
			inner:    inner,
		},
	}, nil
}

func (s *Syncer) CleanupExpiredState(ctx context.Context, now time.Time, retentionCutoff time.Time, oldestKeptServiceDate string) (CleanupExpiredStateResult, error) {
	args := []any{
		now.UTC().Format(time.RFC3339),
		retentionCutoff.UTC().Format(time.RFC3339),
		strings.TrimSpace(oldestKeptServiceDate),
	}
	payload, err := s.CallReducer(ctx, "cleanup_expired_state", args)
	if err != nil {
		return CleanupExpiredStateResult{}, err
	}
	return decodeCleanupExpiredStateResult(payload), nil
}

func (s *Syncer) ServiceSchedulePresent(ctx context.Context, serviceDate string) (bool, error) {
	payload, err := s.CallProcedure(ctx, "service_get_schedule", []any{strings.TrimSpace(serviceDate)})
	if err != nil {
		return false, err
	}
	var raw struct {
		ServiceDay *TrainbotServiceDayRow `json:"serviceDay"`
	}
	if err := decodeInto(payload, &raw); err != nil {
		return false, err
	}
	return raw.ServiceDay != nil, nil
}

func (s *Syncer) ServiceGetSchedule(ctx context.Context, serviceDate string) (*TrainbotServiceDayRow, []TrainbotTripRow, error) {
	payload, err := s.CallProcedure(ctx, "service_get_schedule", []any{strings.TrimSpace(serviceDate)})
	if err != nil {
		return nil, nil, err
	}
	var raw struct {
		ServiceDay *TrainbotServiceDayRow `json:"serviceDay"`
		Trips      []TrainbotTripRow      `json:"trips"`
	}
	if err := decodeInto(payload, &raw); err != nil {
		return nil, nil, err
	}
	return raw.ServiceDay, raw.Trips, nil
}

func sortTripStops(stops []TrainbotStop) {
	sort.SliceStable(stops, func(i, j int) bool {
		if stops[i].Seq == stops[j].Seq {
			return stops[i].StationID < stops[j].StationID
		}
		return stops[i].Seq < stops[j].Seq
	})
}

func (s *Syncer) ServiceGetTrip(ctx context.Context, trainID string) (*TrainbotTripRow, error) {
	payload, err := s.CallProcedure(ctx, "service_get_trip", []any{strings.TrimSpace(trainID)})
	if err != nil {
		return nil, err
	}
	var raw struct {
		Trip *TrainbotTripRow `json:"trip"`
	}
	if err := decodeInto(payload, &raw); err != nil {
		return nil, err
	}
	if raw.Trip != nil {
		sortTripStops(raw.Trip.Stops)
	}
	return raw.Trip, nil
}

func (s *Syncer) ServiceGetRider(ctx context.Context, stableID string) (*TrainbotRiderRow, error) {
	payload, err := s.CallProcedure(ctx, "service_get_rider", []any{strings.TrimSpace(stableID)})
	if err != nil {
		return nil, err
	}
	var raw struct {
		Rider *TrainbotRiderRow `json:"rider"`
	}
	if err := decodeInto(payload, &raw); err != nil {
		return nil, err
	}
	return raw.Rider, nil
}

func (s *Syncer) ServiceListRiders(ctx context.Context) ([]TrainbotRiderRow, error) {
	payload, err := s.CallProcedure(ctx, "service_list_riders", []any{})
	if err != nil {
		return nil, err
	}
	var raw struct {
		Riders []TrainbotRiderRow `json:"riders"`
	}
	if err := decodeInto(payload, &raw); err != nil {
		return nil, err
	}
	sort.SliceStable(raw.Riders, func(i, j int) bool {
		return raw.Riders[i].StableID < raw.Riders[j].StableID
	})
	return raw.Riders, nil
}

func (s *Syncer) ServiceListActivities(ctx context.Context, filter ListActivitiesFilter) ([]TrainbotActivityRow, error) {
	sinceISO := ""
	if filter.Since != nil {
		sinceISO = filter.Since.UTC().Format(time.RFC3339)
	}
	payload, err := s.CallProcedure(ctx, "service_list_activities", []any{
		sinceISO,
		strings.TrimSpace(filter.ScopeType),
		strings.TrimSpace(filter.SubjectID),
		strings.TrimSpace(filter.ServiceDate),
	})
	if err != nil {
		return nil, err
	}
	var raw struct {
		Activities []TrainbotActivityRow `json:"activities"`
	}
	if err := decodeInto(payload, &raw); err != nil {
		return nil, err
	}
	for index := range raw.Activities {
		normalizeActivity(&raw.Activities[index])
	}
	return raw.Activities, nil
}

func (s *Syncer) ServiceListWindowTrains(ctx context.Context, windowID string) ([]TrainbotTripRow, error) {
	payload, err := s.CallProcedure(ctx, "service_list_window_trains", []any{strings.TrimSpace(windowID)})
	if err != nil {
		return nil, err
	}
	var raw struct {
		Trips []TrainbotTripRow `json:"trips"`
	}
	if err := decodeInto(payload, &raw); err != nil {
		return nil, err
	}
	return raw.Trips, nil
}

func (s *Syncer) ServiceListStationWindowTrains(ctx context.Context, stationID string, start, end time.Time) ([]ServiceStationWindowTrainRow, error) {
	payload, err := s.CallProcedure(ctx, "service_list_station_window_trains", []any{
		strings.TrimSpace(stationID),
		start.UTC().Format(time.RFC3339),
		end.UTC().Format(time.RFC3339),
	})
	if err != nil {
		return nil, err
	}
	var raw struct {
		Trains []ServiceStationWindowTrainRow `json:"trains"`
	}
	if err := decodeInto(payload, &raw); err != nil {
		return nil, err
	}
	return raw.Trains, nil
}

func (s *Syncer) ServiceListRouteWindowTrains(ctx context.Context, originStationID string, destinationStationID string, start, end time.Time) ([]ServiceRouteWindowTrainRow, error) {
	payload, err := s.CallProcedure(ctx, "service_list_route_window_trains", []any{
		strings.TrimSpace(originStationID),
		strings.TrimSpace(destinationStationID),
		start.UTC().Format(time.RFC3339),
		end.UTC().Format(time.RFC3339),
	})
	if err != nil {
		return nil, err
	}
	var raw struct {
		Trains []ServiceRouteWindowTrainRow `json:"trains"`
	}
	if err := decodeInto(payload, &raw); err != nil {
		return nil, err
	}
	return raw.Trains, nil
}

func (s *Syncer) ServiceListActiveCheckinUsers(ctx context.Context, trainID string, now time.Time) ([]string, error) {
	payload, err := s.CallProcedure(ctx, "service_list_active_checkin_users", []any{
		strings.TrimSpace(trainID),
		now.UTC().Format(time.RFC3339),
	})
	if err != nil {
		return nil, err
	}
	var raw struct {
		UserIDs []string `json:"userIds"`
	}
	if err := decodeInto(payload, &raw); err != nil {
		return nil, err
	}
	out := cleanUniqueStrings(raw.UserIDs)
	sort.Strings(out)
	return out, nil
}

func (s *Syncer) ServiceListActiveSubscriptionUsers(ctx context.Context, trainID string, now time.Time) ([]string, error) {
	payload, err := s.CallProcedure(ctx, "service_list_active_subscription_users", []any{
		strings.TrimSpace(trainID),
		now.UTC().Format(time.RFC3339),
	})
	if err != nil {
		return nil, err
	}
	var raw struct {
		UserIDs []string `json:"userIds"`
	}
	if err := decodeInto(payload, &raw); err != nil {
		return nil, err
	}
	out := cleanUniqueStrings(raw.UserIDs)
	sort.Strings(out)
	return out, nil
}

func (s *Syncer) ServiceListActiveRouteCheckIns(ctx context.Context, now time.Time) ([]ServiceRouteCheckInRow, error) {
	payload, err := s.CallProcedure(ctx, "service_list_active_route_checkins", []any{
		now.UTC().Format(time.RFC3339),
	})
	if err != nil {
		return nil, err
	}
	var raw struct {
		RouteCheckIns []ServiceRouteCheckInRow `json:"routeCheckIns"`
	}
	if err := decodeInto(payload, &raw); err != nil {
		return nil, err
	}
	sort.Slice(raw.RouteCheckIns, func(i, j int) bool {
		return strings.TrimSpace(raw.RouteCheckIns[i].UserID) < strings.TrimSpace(raw.RouteCheckIns[j].UserID)
	})
	return raw.RouteCheckIns, nil
}

func (s *Syncer) ServiceGetRouteCheckIn(ctx context.Context, stableID string, now time.Time) (*ServiceRouteCheckInRow, error) {
	payload, err := s.CallProcedure(ctx, "service_get_route_checkin", []any{
		strings.TrimSpace(stableID),
		now.UTC().Format(time.RFC3339),
	})
	if err != nil {
		return nil, err
	}
	var raw struct {
		RouteCheckIn *ServiceRouteCheckInRow `json:"routeCheckIn"`
	}
	if err := decodeInto(payload, &raw); err != nil {
		return nil, err
	}
	return raw.RouteCheckIn, nil
}

func (s *Syncer) ServiceUpsertRouteCheckIn(ctx context.Context, stableID string, route TrainbotRouteCheckIn) error {
	_, err := s.CallReducer(ctx, "service_upsert_route_checkin", []any{
		strings.TrimSpace(stableID),
		strings.TrimSpace(route.RouteID),
		strings.TrimSpace(route.RouteName),
		mustJSON(route.StationIDs),
		strings.TrimSpace(route.CheckedInAt),
		strings.TrimSpace(route.ExpiresAt),
	})
	return err
}

func (s *Syncer) ServiceCheckoutRouteCheckIn(ctx context.Context, stableID string) error {
	_, err := s.CallReducer(ctx, "service_checkout_route_checkin", []any{
		strings.TrimSpace(stableID),
	})
	return err
}

func (s *Syncer) ServicePutRider(ctx context.Context, rider TrainbotRiderRow) error {
	_, err := s.CallReducer(ctx, "service_put_rider", []any{mustJSON(rider)})
	return err
}

func (s *Syncer) ServicePutActivity(ctx context.Context, activity TrainbotActivityRow) error {
	_, err := s.CallReducer(ctx, "service_put_activity", []any{mustJSON(activity)})
	return err
}

func (s *Syncer) ServiceSubmitReportEvent(ctx context.Context, id string, trainID string, stableID string, nickname string, signal string) error {
	_, err := s.CallReducer(ctx, "service_submit_report", []any{
		strings.TrimSpace(id),
		strings.TrimSpace(trainID),
		strings.TrimSpace(stableID),
		strings.TrimSpace(nickname),
		strings.TrimSpace(signal),
	})
	return err
}

func (s *Syncer) ServiceSubmitStationSighting(ctx context.Context, id string, stationID string, stationName string, destinationStationID string, destinationStationName string, matchedTrainID string, stableID string, nickname string) error {
	_, err := s.CallReducer(ctx, "service_submit_station_sighting", []any{
		strings.TrimSpace(id),
		strings.TrimSpace(stationID),
		strings.TrimSpace(stationName),
		strings.TrimSpace(destinationStationID),
		strings.TrimSpace(destinationStationName),
		strings.TrimSpace(matchedTrainID),
		strings.TrimSpace(stableID),
		strings.TrimSpace(nickname),
	})
	return err
}

func (s *Syncer) ServiceSubmitLocationReport(ctx context.Context, payload any) error {
	_, err := s.CallReducer(ctx, "service_submit_location_report", []any{mustJSON(payload)})
	return err
}

func (s *Syncer) ServiceSubmitIncidentVote(ctx context.Context, eventID string, incidentID string, stableID string, nickname string, value string) error {
	_, err := s.CallReducer(ctx, "service_submit_incident_vote", []any{
		strings.TrimSpace(eventID),
		strings.TrimSpace(incidentID),
		strings.TrimSpace(stableID),
		strings.TrimSpace(nickname),
		strings.TrimSpace(value),
	})
	return err
}

func (s *Syncer) ServiceSubmitIncidentComment(ctx context.Context, id string, incidentID string, stableID string, nickname string, body string) error {
	_, err := s.CallReducer(ctx, "service_submit_incident_comment", []any{
		strings.TrimSpace(id),
		strings.TrimSpace(incidentID),
		strings.TrimSpace(stableID),
		strings.TrimSpace(nickname),
		strings.TrimSpace(body),
	})
	return err
}

func (s *Syncer) ServiceCountIncidentVoteEvents(ctx context.Context, stableID string, since time.Time) (int, error) {
	payload, err := s.CallProcedure(ctx, "service_count_incident_vote_events", []any{
		strings.TrimSpace(stableID),
		since.UTC().Format(time.RFC3339),
	})
	if err != nil {
		return 0, err
	}
	var raw struct {
		Count int `json:"count"`
	}
	if err := decodeInto(payload, &raw); err != nil {
		return 0, err
	}
	return raw.Count, nil
}

func (s *Syncer) ServiceResetTestRider(ctx context.Context, stableID string) error {
	_, err := s.CallReducer(ctx, "service_reset_test_rider", []any{strings.TrimSpace(stableID)})
	return err
}

func (s *Syncer) ServiceConsumeTestLoginTicket(ctx context.Context, nonceHash string, stableID string, expiresAt time.Time) error {
	_, err := s.CallReducer(ctx, "service_consume_test_login_ticket", []any{
		strings.TrimSpace(nonceHash),
		strings.TrimSpace(stableID),
		expiresAt.UTC().Format(time.RFC3339),
	})
	return err
}

func (s *Syncer) ServiceDeleteServiceDay(ctx context.Context, serviceDate string) (ServiceDeleteServiceDayResult, error) {
	serviceDay, trips, err := s.ServiceGetSchedule(ctx, strings.TrimSpace(serviceDate))
	if err != nil {
		return ServiceDeleteServiceDayResult{}, err
	}
	stopsDeleted := int64(0)
	for _, trip := range trips {
		stopsDeleted += int64(len(trip.Stops))
	}
	if _, err := s.CallReducer(ctx, "service_delete_service_day", []any{strings.TrimSpace(serviceDate)}); err != nil {
		return ServiceDeleteServiceDayResult{}, err
	}
	return ServiceDeleteServiceDayResult{
		ServiceDate:       strings.TrimSpace(serviceDate),
		TripsDeleted:      int64(len(trips)),
		StopsDeleted:      stopsDeleted,
		ServiceDayDeleted: boolToInt64(serviceDay != nil),
	}, nil
}

func (s *Syncer) ServiceReplaceSchedule(ctx context.Context, serviceDate string, sourceVersion string, stations []ScheduleStation, trips []ScheduleTripBatchItem) error {
	snapshot := ScheduleSnapshot{Stations: stations, Trains: make([]ScheduleTrain, 0, len(trips))}
	for _, trip := range trips {
		snapshot.Trains = append(snapshot.Trains, ScheduleTrain{
			ID: trip.ID, ServiceDate: trip.ServiceDate, FromStation: trip.FromStation, ToStation: trip.ToStation,
			DepartureAt: trip.DepartureAt, ArrivalAt: trip.ArrivalAt, SourceVersion: trip.SourceVersion,
		})
		snapshot.Stops = append(snapshot.Stops, trip.Stops...)
	}
	return s.syncSingleServiceDate(ctx, "schedule-"+randomTokenID(), strings.TrimSpace(serviceDate), strings.TrimSpace(sourceVersion), snapshot)
}

func (s *Syncer) PublishActiveBundle(ctx context.Context, version string, serviceDate string, generatedAt time.Time, sourceVersion string) error {
	_, err := s.CallReducer(ctx, "service_set_active_bundle", []any{
		strings.TrimSpace(version),
		strings.TrimSpace(serviceDate),
		generatedAt.UTC().Format(time.RFC3339),
		strings.TrimSpace(sourceVersion),
	})
	return err
}

func (s *Syncer) PublishRuntimeConfig(ctx context.Context, scheduleCutoffHour int) error {
	if scheduleCutoffHour < 0 || scheduleCutoffHour > 23 {
		scheduleCutoffHour = 3
	}
	_, err := s.CallReducer(ctx, "service_set_runtime_config", []any{scheduleCutoffHour})
	return err
}

func (s *Syncer) CallReducer(ctx context.Context, name string, args []any) (any, error) {
	token, err := s.IssueToken(time.Now().UTC(), TokenOptions{})
	if err != nil {
		return nil, err
	}
	return s.callJSONReducerWithToken(ctx, name, args, token)
}

func (s *Syncer) CallReducerWithToken(ctx context.Context, name string, args []any, token string) (any, error) {
	return s.callJSONReducerWithToken(ctx, name, args, token)
}

func (s *Syncer) CallProcedure(ctx context.Context, name string, args []any) (any, error) {
	token, err := s.IssueToken(time.Now().UTC(), TokenOptions{})
	if err != nil {
		return nil, err
	}
	return s.callJSONProcedureWithToken(ctx, name, args, token)
}

func (s *Syncer) CallProcedureWithToken(ctx context.Context, name string, args []any, token string) (any, error) {
	return s.callJSONProcedureWithToken(ctx, name, args, token)
}

func (s *Syncer) IssueToken(now time.Time, opts TokenOptions) (string, error) {
	return s.issuer.issueWith(now, opts)
}

func (s *Syncer) callJSONReducerWithToken(ctx context.Context, name string, args []any, token string) (any, error) {
	canonicalName := canonicalReducerName(name)
	if canonicalName == "" {
		return nil, fmt.Errorf("spacetime reducer name is required")
	}
	required := isRequiredLiveSchemaReducer(canonicalName)
	if required {
		if _, cached := s.missingRequiredProcedures.Load("reducer:" + canonicalName); cached {
			return nil, liveSchemaOutdatedError("reducer", canonicalName)
		}
	}
	payload, err, missing := s.callJSONModuleActionExactWithToken(ctx, "reducer", canonicalName, args, token)
	if err == nil {
		return payload, nil
	}
	if required && missing {
		s.missingRequiredProcedures.Store("reducer:"+canonicalName, struct{}{})
		return nil, liveSchemaOutdatedError("reducer", canonicalName)
	}
	return nil, err
}

func (s *Syncer) callJSONProcedureWithToken(ctx context.Context, name string, args []any, token string) (any, error) {
	canonicalName := canonicalProcedureName(name)
	if canonicalName == "" {
		return nil, fmt.Errorf("spacetime procedure name is required")
	}
	required := isRequiredLiveSchemaProcedure(canonicalName)
	if required {
		if _, cached := s.missingRequiredProcedures.Load("procedure:" + canonicalName); cached {
			return nil, liveSchemaOutdatedError("procedure", canonicalName)
		}
	}
	payload, err, missing := s.callJSONModuleActionExactWithToken(ctx, "procedure", canonicalName, args, token)
	if err == nil {
		return payload, nil
	}
	if required && missing {
		s.missingRequiredProcedures.Store("procedure:"+canonicalName, struct{}{})
		return nil, liveSchemaOutdatedError("procedure", canonicalName)
	}
	return nil, err
}

func (s *Syncer) callJSONModuleActionExactWithToken(ctx context.Context, kind string, name string, args []any, token string) (any, error, bool) {
	name = strings.TrimSpace(name)
	body, err := json.Marshal(args)
	if err != nil {
		return nil, fmt.Errorf("marshal spacetime args: %w", err), false
	}
	requestURL := fmt.Sprintf("%s/v1/database/%s/call/%s", s.baseURL, url.PathEscape(s.database), url.PathEscape(strings.TrimSpace(name)))
	req, err := http.NewRequestWithContext(ctx, http.MethodPost, requestURL, bytes.NewReader(body))
	if err != nil {
		return nil, fmt.Errorf("build spacetime request: %w", err), false
	}
	req.Header.Set("Content-Type", "application/json")
	req.Header.Set("Authorization", "Bearer "+token)

	resp, err := s.client.Do(req)
	if err != nil {
		return nil, fmt.Errorf("call spacetime %s %s: %w", kind, name, err), false
	}
	defer resp.Body.Close()

	responseBody, err := io.ReadAll(resp.Body)
	if err != nil {
		return nil, fmt.Errorf("read spacetime %s response %s: %w", kind, name, err), false
	}
	if resp.StatusCode < 200 || resp.StatusCode >= 300 {
		return nil, fmt.Errorf("spacetime %s %s failed: %s", kind, name, strings.TrimSpace(string(responseBody))), missingProcedureResponse(resp.StatusCode, responseBody)
	}
	if len(bytes.TrimSpace(responseBody)) == 0 {
		return nil, nil, false
	}
	decoder := json.NewDecoder(bytes.NewReader(responseBody))
	decoder.UseNumber()
	var payload any
	if err := decoder.Decode(&payload); err != nil {
		return nil, nil, false
	}
	if text, ok := payload.(string); ok {
		if err := validateProcedureJSON(text); err != nil {
			return nil, err, false
		}
		var nested any
		nestedDecoder := json.NewDecoder(strings.NewReader(text))
		nestedDecoder.UseNumber()
		if err := nestedDecoder.Decode(&nested); err == nil {
			return nested, nil, false
		}
	}
	return payload, nil, false
}

func (s *Syncer) syncSingleServiceDate(ctx context.Context, importID string, serviceDate string, sourceVersion string, snapshot ScheduleSnapshot) error {
	if _, err := s.CallProcedure(ctx, "begin_service_day_import", []any{importID, strings.TrimSpace(serviceDate), sourceVersion}); err != nil {
		return err
	}
	aborted := false
	abortImport := func(cause error) error {
		if aborted {
			return cause
		}
		aborted = true
		if _, abortErr := s.CallProcedure(ctx, "abort_service_day_import", []any{importID}); abortErr != nil {
			return fmt.Errorf("%w (abort failed: %v)", cause, abortErr)
		}
		return cause
	}
	for _, batch := range batchScheduleStations(snapshot.Stations, 250) {
		if _, err := s.CallProcedure(ctx, "append_service_day_chunk", []any{importID, "stations", mustJSON(batch)}); err != nil {
			return abortImport(err)
		}
	}
	for _, batch := range batchScheduleTrains(snapshot.Trains, 250) {
		if _, err := s.CallProcedure(ctx, "append_service_day_chunk", []any{importID, "trips", mustJSON(batch)}); err != nil {
			return abortImport(err)
		}
	}
	for _, batch := range batchScheduleStops(snapshot.Stops, 1000) {
		if _, err := s.CallProcedure(ctx, "append_service_day_chunk", []any{importID, "stops", mustJSON(batch)}); err != nil {
			return abortImport(err)
		}
	}
	if _, err := s.CallProcedure(ctx, "commit_service_day_import", []any{importID}); err != nil {
		return abortImport(err)
	}
	return nil
}

func batchScheduleStations(items []ScheduleStation, batchSize int) [][]ScheduleStation {
	if batchSize <= 0 || len(items) == 0 {
		return nil
	}
	out := make([][]ScheduleStation, 0, (len(items)+batchSize-1)/batchSize)
	for start := 0; start < len(items); start += batchSize {
		end := start + batchSize
		if end > len(items) {
			end = len(items)
		}
		out = append(out, items[start:end])
	}
	return out
}

func batchScheduleTrains(items []ScheduleTrain, batchSize int) [][]ScheduleTrain {
	if batchSize <= 0 || len(items) == 0 {
		return nil
	}
	out := make([][]ScheduleTrain, 0, (len(items)+batchSize-1)/batchSize)
	for start := 0; start < len(items); start += batchSize {
		end := start + batchSize
		if end > len(items) {
			end = len(items)
		}
		out = append(out, items[start:end])
	}
	return out
}

func batchScheduleStops(items []ScheduleStop, batchSize int) [][]ScheduleStop {
	if batchSize <= 0 || len(items) == 0 {
		return nil
	}
	out := make([][]ScheduleStop, 0, (len(items)+batchSize-1)/batchSize)
	for start := 0; start < len(items); start += batchSize {
		end := start + batchSize
		if end > len(items) {
			end = len(items)
		}
		out = append(out, items[start:end])
	}
	return out
}

func normalizeActivity(activity *TrainbotActivityRow) {
	if activity == nil {
		return
	}
	sortByTimeDesc(activity.Timeline, func(item TrainbotActivityEvent) string { return item.CreatedAt })
	sortByTimeDesc(activity.Comments, func(item TrainbotActivityComment) string { return item.CreatedAt })
	dedupedVotes := make(map[string]TrainbotActivityVote, len(activity.Votes))
	for _, vote := range activity.Votes {
		if vote.StableID == "" {
			continue
		}
		existing, ok := dedupedVotes[vote.StableID]
		if !ok || compareTime(vote.UpdatedAt, existing.UpdatedAt) > 0 {
			dedupedVotes[vote.StableID] = vote
		}
	}
	activity.Votes = activity.Votes[:0]
	for _, vote := range dedupedVotes {
		activity.Votes = append(activity.Votes, vote)
	}
	sortByTimeDesc(activity.Votes, func(item TrainbotActivityVote) string { return item.UpdatedAt })

	var latestReport *TrainbotActivityEvent
	for i := range activity.Timeline {
		if activity.Timeline[i].Kind == "report" || activity.Timeline[i].Kind == "station_sighting" || activity.Timeline[i].Kind == "location_report" {
			latestReport = &activity.Timeline[i]
			break
		}
	}
	lastActivityName := ""
	lastActivityAt := ""
	lastActivityActor := ""
	if latestReport != nil {
		activity.Summary.LastReportName = latestReport.Name
		activity.Summary.LastReportAt = latestReport.CreatedAt
		activity.Summary.LastReporter = latestReport.Nickname
		lastActivityName = latestReport.Name
		lastActivityAt = latestReport.CreatedAt
		lastActivityActor = latestReport.Nickname
	}

	if len(activity.Comments) > 0 && compareTime(activity.Comments[0].CreatedAt, lastActivityAt) > 0 {
		lastActivityName = "Comment"
		lastActivityAt = activity.Comments[0].CreatedAt
		lastActivityActor = activity.Comments[0].Nickname
	}

	for _, vote := range activity.Votes {
		if strings.ToUpper(strings.TrimSpace(vote.Value)) != "ONGOING" {
			continue
		}
		if compareTime(vote.UpdatedAt, lastActivityAt) > 0 {
			lastActivityName = "Still there"
			lastActivityAt = vote.UpdatedAt
			lastActivityActor = vote.Nickname
		}
		break
	}

	activity.Summary.LastActivityName = lastActivityName
	activity.Summary.LastActivityAt = lastActivityAt
	activity.Summary.LastActivityActor = lastActivityActor
	activity.LastActivityAt = lastActivityAt
	activity.Active = isActivityActive(*activity)
}

func isActivityActive(activity TrainbotActivityRow) bool {
	if activity.Summary.LastReportAt == "" {
		return false
	}
	reportAt, err := time.Parse(time.RFC3339, activity.Summary.LastReportAt)
	if err != nil {
		return false
	}
	cutoff := trainActivityActiveWindow
	if activity.ScopeType == "station" {
		cutoff = stationActivityActiveWindow
	}
	return time.Since(reportAt) <= cutoff
}

func datePart(value string) string {
	if len(strings.TrimSpace(value)) >= 10 {
		return strings.TrimSpace(value)[:10]
	}
	return ""
}

func decodeCleanupExpiredStateResult(payload any) CleanupExpiredStateResult {
	raw, ok := payload.(map[string]any)
	if !ok {
		return CleanupExpiredStateResult{}
	}
	return CleanupExpiredStateResult{
		CheckinsDeleted:         decodeInt64(raw["checkinsDeleted"]),
		RouteCheckinsDeleted:    decodeInt64(raw["routeCheckinsDeleted"]),
		SubscriptionsDeleted:    decodeInt64(raw["subscriptionsDeleted"]),
		ReportsDeleted:          decodeInt64(raw["reportsDeleted"]),
		StationSightingsDeleted: decodeInt64(raw["stationSightingsDeleted"]),
		TrainStopsDeleted:       decodeInt64(raw["trainStopsDeleted"]),
		TrainsDeleted:           decodeInt64(raw["trainsDeleted"]),
		FeedEventsDeleted:       decodeInt64(raw["feedEventsDeleted"]),
		FeedImportsDeleted:      decodeInt64(raw["feedImportsDeleted"]),
		ImportChunksDeleted:     decodeInt64(raw["importChunksDeleted"]),
		AnonymousViewersDeleted: decodeInt64(raw["anonymousViewersDeleted"]),
	}
}

func cleanUniqueStrings(values []string) []string {
	out := make([]string, 0, len(values))
	seen := make(map[string]struct{}, len(values))
	for _, value := range values {
		clean := strings.TrimSpace(value)
		if clean == "" {
			continue
		}
		if _, ok := seen[clean]; ok {
			continue
		}
		seen[clean] = struct{}{}
		out = append(out, clean)
	}
	return out
}

func decodeInt64(value any) int64 {
	switch typed := value.(type) {
	case nil:
		return 0
	case int:
		return int64(typed)
	case int64:
		return typed
	case float64:
		return int64(typed)
	case json.Number:
		parsed, _ := typed.Int64()
		return parsed
	case string:
		parsed, _ := strconv.ParseInt(strings.TrimSpace(typed), 10, 64)
		return parsed
	default:
		return 0
	}
}

func boolToInt64(value bool) int64 {
	if value {
		return 1
	}
	return 0
}

func decodeInto(payload any, out any) error {
	body, err := json.Marshal(payload)
	if err != nil {
		return fmt.Errorf("marshal procedure payload: %w", err)
	}
	if len(bytes.TrimSpace(body)) == 0 || string(bytes.TrimSpace(body)) == "null" {
		return nil
	}
	if err := json.Unmarshal(body, out); err != nil {
		return fmt.Errorf("decode procedure payload: %w", err)
	}
	return nil
}

func validateProcedureJSON(raw string) error {
	if strings.TrimSpace(raw) == "" {
		return nil
	}
	var payload any
	return json.Unmarshal([]byte(raw), &payload)
}

func mustJSON(value any) string {
	body, err := json.Marshal(value)
	if err != nil {
		panic(err)
	}
	return string(body)
}

func (i *serviceTokenIssuer) issue(now time.Time) (string, error) {
	return i.issueWith(now, TokenOptions{})
}

func (i *serviceTokenIssuer) issueWith(now time.Time, opts TokenOptions) (string, error) {
	expiresAt := now.Add(i.tokenTTL)
	subject := strings.TrimSpace(opts.Subject)
	if subject == "" {
		subject = i.subject
	}
	roles := append([]string(nil), i.roles...)
	if len(opts.Roles) > 0 {
		roles = append([]string(nil), opts.Roles...)
	}
	claims := map[string]any{
		"iss":   i.issuer,
		"sub":   subject,
		"aud":   []string{i.audience},
		"iat":   now.Unix(),
		"nbf":   now.Unix(),
		"exp":   expiresAt.Unix(),
		"jti":   randomTokenID(),
		"roles": roles,
	}
	for key, value := range opts.Claims {
		claims[key] = value
	}
	return i.inner.SignClaims(claims)
}

func randomTokenID() string {
	raw := make([]byte, 16)
	if _, err := rand.Read(raw); err != nil {
		return fmt.Sprintf("train-%d", time.Now().UnixNano())
	}
	return hex.EncodeToString(raw)
}

func JWKSForPrivateKey(path string) (map[string]any, error) {
	inner, err := telegramweb.NewIssuer(telegramweb.IssuerConfig{Issuer: "train-bot-runtime", Audience: "spacetimedb", PrivateKeyFile: path}, "spacetime private key")
	if err != nil {
		return nil, err
	}
	return inner.JWKS(), nil
}

func StableIDForTelegramUser(userID int64) string {
	return "telegram:" + strconv.FormatInt(userID, 10)
}

func TelegramUserIDFromStableID(stableID string) (int64, bool) {
	if !strings.HasPrefix(strings.TrimSpace(stableID), "telegram:") {
		return 0, false
	}
	parsed, err := strconv.ParseInt(strings.TrimPrefix(strings.TrimSpace(stableID), "telegram:"), 10, 64)
	if err != nil {
		return 0, false
	}
	return parsed, true
}

func telegramUserIDForStableID(stableID string) string {
	if userID, ok := TelegramUserIDFromStableID(stableID); ok {
		return strconv.FormatInt(userID, 10)
	}
	return strings.TrimSpace(stableID)
}

func normalizeLanguage(value string) string {
	switch strings.ToUpper(strings.TrimSpace(value)) {
	case "LV":
		return "LV"
	case "EN":
		return "EN"
	default:
		return "LV"
	}
}

func normalizeAlertStyle(value string) string {
	switch strings.ToUpper(strings.TrimSpace(value)) {
	case "DISCREET":
		return "DISCREET"
	default:
		return "DETAILED"
	}
}

func compareTime(left string, right string) int {
	leftTime, _ := time.Parse(time.RFC3339, strings.TrimSpace(left))
	rightTime, _ := time.Parse(time.RFC3339, strings.TrimSpace(right))
	switch {
	case leftTime.Before(rightTime):
		return -1
	case leftTime.After(rightTime):
		return 1
	default:
		return 0
	}
}

func sortByTimeDesc[T any](items []T, ts func(T) string) {
	sort.Slice(items, func(i, j int) bool {
		return compareTime(ts(items[i]), ts(items[j])) > 0
	})
}
