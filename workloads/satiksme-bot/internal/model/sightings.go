package model

import "time"

type StopSighting struct {
	ID        string    `json:"id"`
	StopID    string    `json:"stopId"`
	UserID    int64     `json:"-"`
	Hidden    bool      `json:"-"`
	CreatedAt time.Time `json:"createdAt"`
}

type VehicleSighting struct {
	PublicVehicleID  string          `json:"publicVehicleId,omitempty"`
	SightingLocation *ReportLocation `json:"sightingLocation,omitempty"`
	ID               string          `json:"id"`
	StopID           string          `json:"stopId,omitempty"`
	UserID           int64           `json:"-"`
	Mode             string          `json:"mode"`
	RouteLabel       string          `json:"routeLabel"`
	Direction        string          `json:"direction"`
	Destination      string          `json:"destination"`
	DepartureSeconds int             `json:"departureSeconds"`
	LiveRowID        string          `json:"liveRowId,omitempty"`
	ScopeKey         string          `json:"-"`
	Hidden           bool            `json:"-"`
	CreatedAt        time.Time       `json:"createdAt"`
}

type AreaReport struct {
	ID           string    `json:"id"`
	UserID       int64     `json:"-"`
	Latitude     float64   `json:"latitude"`
	Longitude    float64   `json:"longitude"`
	RadiusMeters int       `json:"radiusMeters"`
	Description  string    `json:"description"`
	ScopeKey     string    `json:"-"`
	Hidden       bool      `json:"-"`
	CreatedAt    time.Time `json:"createdAt"`
}

type VehicleReportInput struct {
	PublicVehicleID  string   `json:"publicVehicleId"`
	Latitude         *float64 `json:"latitude"`
	Longitude        *float64 `json:"longitude"`
	StopID           string   `json:"stopId,omitempty"`
	Mode             string   `json:"mode"`
	RouteLabel       string   `json:"routeLabel"`
	Direction        string   `json:"direction"`
	Destination      string   `json:"destination"`
	DepartureSeconds int      `json:"departureSeconds"`
	LiveRowID        string   `json:"liveRowId"`
}

type AreaReportInput struct {
	Latitude     float64 `json:"latitude"`
	Longitude    float64 `json:"longitude"`
	RadiusMeters int     `json:"radiusMeters"`
	Description  string  `json:"description"`
}

type PublicStopSighting struct {
	ID        string    `json:"id"`
	StopID    string    `json:"stopId"`
	StopName  string    `json:"stopName"`
	CreatedAt time.Time `json:"createdAt"`
}

type PublicVehicleSighting struct {
	PublicVehicleID  string          `json:"publicVehicleId,omitempty"`
	SightingLocation *ReportLocation `json:"sightingLocation,omitempty"`
	ID               string          `json:"id"`
	StopID           string          `json:"stopId,omitempty"`
	StopName         string          `json:"stopName,omitempty"`
	Mode             string          `json:"mode"`
	RouteLabel       string          `json:"routeLabel"`
	Direction        string          `json:"direction"`
	Destination      string          `json:"destination"`
	DepartureSeconds int             `json:"departureSeconds"`
	LiveRowID        string          `json:"liveRowId,omitempty"`
	CreatedAt        time.Time       `json:"createdAt"`
}

type PublicAreaReport struct {
	ID           string    `json:"id"`
	IncidentID   string    `json:"incidentId"`
	Latitude     float64   `json:"latitude"`
	Longitude    float64   `json:"longitude"`
	RadiusMeters int       `json:"radiusMeters"`
	Description  string    `json:"description"`
	CreatedAt    time.Time `json:"createdAt"`
}

type VisibleSightings struct {
	StopSightings    []PublicStopSighting    `json:"stopSightings"`
	VehicleSightings []PublicVehicleSighting `json:"vehicleSightings"`
	AreaReports      []PublicAreaReport      `json:"areaReports,omitempty"`
}

type ReportResult struct {
	Accepted          bool          `json:"accepted"`
	Deduped           bool          `json:"deduped"`
	Reconciled        bool          `json:"-"`
	RateLimited       bool          `json:"rateLimited,omitempty"`
	Reason            string        `json:"reason,omitempty"`
	CooldownRemaining time.Duration `json:"-"`
	CooldownSeconds   int           `json:"cooldownSeconds,omitempty"`
	IncidentID        string        `json:"incidentId,omitempty"`
}

type ReportLocation struct {
	Latitude   float64   `json:"latitude"`
	Longitude  float64   `json:"longitude"`
	ReportedAt time.Time `json:"reportedAt"`
}
