package chatanalyzer

import "satiksmebot/internal/store"

type Decision struct {
	Action     string  `json:"action"`
	TargetType string  `json:"targetType"`
	TargetID   string  `json:"targetId"`
	Confidence float64 `json:"confidence"`
	Language   string  `json:"language,omitempty"`
	Reason     string  `json:"reason,omitempty"`
}

type StopCandidate struct {
	ID          string   `json:"id"`
	Name        string   `json:"name"`
	Modes       []string `json:"modes,omitempty"`
	RouteLabels []string `json:"routeLabels,omitempty"`
	Latitude    float64  `json:"latitude,omitempty"`
	Longitude   float64  `json:"longitude,omitempty"`
	Score       int      `json:"score,omitempty"`
}

type VehicleCandidate struct {
	PublicVehicleID  string  `json:"-"`
	ID               string  `json:"id"`
	Mode             string  `json:"mode"`
	RouteLabel       string  `json:"routeLabel"`
	Direction        string  `json:"direction,omitempty"`
	Destination      string  `json:"destination,omitempty"`
	StopID           string  `json:"stopId,omitempty"`
	StopName         string  `json:"stopName,omitempty"`
	DepartureSeconds int     `json:"departureSeconds,omitempty"`
	LiveRowID        string  `json:"liveRowId,omitempty"`
	Latitude         float64 `json:"latitude,omitempty"`
	Longitude        float64 `json:"longitude,omitempty"`
	MatchedStopID    string  `json:"matchedStopId,omitempty"`
	MatchedStopName  string  `json:"matchedStopName,omitempty"`
	DistanceMeters   int     `json:"distanceMeters,omitempty"`
	Score            int     `json:"score,omitempty"`
}

type IncidentCandidate struct {
	ID          string `json:"id"`
	Scope       string `json:"scope"`
	SubjectName string `json:"subjectName"`
	SubjectID   string `json:"subjectId,omitempty"`
	StopID      string `json:"stopId,omitempty"`
	Score       int    `json:"score,omitempty"`
}

type AreaCandidate struct {
	ID           string   `json:"id"`
	Label        string   `json:"label"`
	Latitude     float64  `json:"latitude"`
	Longitude    float64  `json:"longitude"`
	RadiusMeters int      `json:"radiusMeters"`
	Description  string   `json:"description"`
	Anchors      []string `json:"anchors,omitempty"`
	Score        int      `json:"score,omitempty"`
}

type CandidateContext struct {
	Stops     []StopCandidate     `json:"stops"`
	Vehicles  []VehicleCandidate  `json:"vehicles"`
	Areas     []AreaCandidate     `json:"areas,omitempty"`
	Incidents []IncidentCandidate `json:"incidents"`
}

type BatchItem struct {
	Message       store.ChatAnalyzerMessage
	Candidates    CandidateContext
	StopDirectory []StopCandidate
}

type BatchDecision struct {
	Reports   []BatchReportDecision  `json:"reports"`
	Votes     []BatchVoteDecision    `json:"votes"`
	Ignored   []BatchIgnoredDecision `json:"ignored"`
	ModelMeta BatchModelMeta         `json:"modelMeta"`
}

type BatchReportDecision struct {
	ID               string  `json:"id"`
	Action           string  `json:"action"`
	TargetType       string  `json:"targetType"`
	TargetID         string  `json:"targetId"`
	Confidence       float64 `json:"confidence"`
	Reason           string  `json:"reason"`
	Language         string  `json:"language,omitempty"`
	SourceMessageIDs []int64 `json:"sourceMessageIds"`
}

type BatchVoteDecision struct {
	Action           string  `json:"action"`
	TargetType       string  `json:"targetType"`
	TargetID         string  `json:"targetId"`
	Confidence       float64 `json:"confidence"`
	Reason           string  `json:"reason"`
	Language         string  `json:"language,omitempty"`
	SourceMessageIDs []int64 `json:"sourceMessageIds"`
}

type BatchIgnoredDecision struct {
	MessageID int64  `json:"messageId"`
	Reason    string `json:"reason"`
}

type BatchModelMeta struct {
	SelectedModel string `json:"selectedModel,omitempty"`
	Provider      string `json:"provider,omitempty"`
}

const (
	ActionSighting     = "sighting"
	ActionNotice       = "notice"
	ActionCleared      = "cleared"
	ActionConfirmation = "confirmation"
	ActionDenial       = "denial"
	ActionIgnore       = "ignore"

	TargetStop     = "stop"
	TargetVehicle  = "vehicle"
	TargetArea     = "area"
	TargetIncident = "incident"
	TargetNone     = "none"
)
