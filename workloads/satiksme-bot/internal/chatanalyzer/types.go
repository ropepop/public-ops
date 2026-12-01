package chatanalyzer

import (
	"encoding/json"
	"time"

	"satiksmebot/internal/store"
)

type StopCandidate struct {
	ID          string   `json:"id"`
	Name        string   `json:"name"`
	Modes       []string `json:"modes,omitempty"`
	RouteLabels []string `json:"routeLabels,omitempty"`
	Latitude    float64  `json:"latitude,omitempty"`
	Longitude   float64  `json:"longitude,omitempty"`
	Score       int      `json:"score,omitempty"`
	Quality     string   `json:"quality,omitempty"`
}

type VehicleCandidate struct {
	PublicVehicleID  string    `json:"-"`
	SnapshotAt       time.Time `json:"-"`
	ID               string    `json:"id"`
	Mode             string    `json:"mode"`
	RouteLabel       string    `json:"routeLabel"`
	Direction        string    `json:"direction,omitempty"`
	Destination      string    `json:"destination,omitempty"`
	StopID           string    `json:"stopId,omitempty"`
	StopName         string    `json:"stopName,omitempty"`
	DepartureSeconds int       `json:"departureSeconds,omitempty"`
	LiveRowID        string    `json:"liveRowId,omitempty"`
	Latitude         float64   `json:"latitude,omitempty"`
	Longitude        float64   `json:"longitude,omitempty"`
	Score            int       `json:"score,omitempty"`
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
	Kind         string   `json:"kind,omitempty"`
	AnchorIDs    []string `json:"anchorIds,omitempty"`
	Relations    []string `json:"relations,omitempty"`
}

type BatchItem struct {
	Message     store.ChatAnalyzerMessage
	ContextOnly bool
	Speaker     string
}

// These are host interpretations, never model request or response fields.
type BatchDecision struct {
	HostOutcome string                 `json:"hostOutcome,omitempty"`
	Reports     []BatchReportDecision  `json:"reports"`
	Votes       []BatchVoteDecision    `json:"votes"`
	Ignored     []BatchIgnoredDecision `json:"ignored"`
}

type BatchReportDecision struct {
	PrimaryMessageID  int64    `json:"primaryMessageId"`
	SignalIndex       int      `json:"signalIndex"`
	Action            string   `json:"action"`
	TargetType        string   `json:"targetType"`
	TargetID          string   `json:"targetId"`
	SourceMessageIDs  []int64  `json:"sourceMessageIds"`
	TransportMode     string   `json:"transportMode"`
	StatedRouteLabels []string `json:"statedRouteLabels"`
	Language          string   `json:"language,omitempty"`
	TimeIntent        string   `json:"timeIntent"`
	LocationOutcome   string   `json:"locationOutcome"`
}

type BatchVoteDecision = BatchReportDecision

type BatchIgnoredDecision struct {
	TransportMode     string   `json:"transportMode"`
	StatedRouteLabels []string `json:"statedRouteLabels"`
	TimeIntent        string   `json:"timeIntent"`
	LocationOutcome   string   `json:"locationOutcome"`
	MessageID         int64    `json:"messageId"`
	SignalIndex       int      `json:"signalIndex"`
	Intent            string   `json:"intent"`
	Reason            string   `json:"reason,omitempty"`
}

// Answer is the whole model contract: what kind of message, whether it is current, and which offered rows.
type Answer struct {
	Kind string `json:"kind"`
	Now  bool   `json:"now"`
	Pick []int  `json:"pick"`
}

// AnswerTrace records the host rows and every raw answer, including an invalid first answer.
type AnswerTrace struct {
	Rows       []SearchRow      `json:"rows"`
	Answers    []string         `json:"answers"`
	SecondLook *SecondLookTrace `json:"secondLook,omitempty"`
}

type SecondLookTrace struct {
	Request  json.RawMessage `json:"request,omitempty"`
	Answer   string          `json:"answer,omitempty"`
	Selected string          `json:"selected,omitempty"`
	Reused   *SavedAnswer    `json:"reused,omitempty"`
	Used     bool            `json:"used"`
	Sends    int             `json:"sends"`
	Error    string          `json:"error,omitempty"`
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
