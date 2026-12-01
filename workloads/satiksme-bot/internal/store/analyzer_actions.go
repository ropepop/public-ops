package store

import (
	"context"
	"encoding/json"
	"time"

	"satiksmebot/internal/model"
)

// An accepted request is immutable. Its effect and terminal receipt share a database transaction.
type ChatAnalyzerActionRequest struct {
	Action            string                    `json:"action"`
	TargetType        string                    `json:"targetType"`
	Confidence        float64                   `json:"confidence"`
	StopID            string                    `json:"stopId"`
	IncidentID        string                    `json:"incidentId"`
	VehicleSnapshotAt string                    `json:"vehicleSnapshotAt"`
	Vehicle           *model.VehicleReportInput `json:"vehicle,omitempty"`
	Area              *model.AreaReportInput    `json:"area,omitempty"`
}

type ChatAnalyzerAction struct {
	ID                string                     `json:"id"`
	PrimaryMessageID  string                     `json:"primaryMessageId"`
	SignalIndex       int                        `json:"signalIndex"`
	SourceMessageIDs  []string                   `json:"sourceMessageIds"`
	BatchID           string                     `json:"batchId"`
	State             string                     `json:"state"`
	Request           *ChatAnalyzerActionRequest `json:"request,omitempty"`
	DependsOnActionID string                     `json:"dependsOnActionId"`
	TargetKey         string                     `json:"targetKey"`
	ObservedAt        time.Time                  `json:"observedAt"`
	AcceptedAt        time.Time                  `json:"acceptedAt"`
	CompletedAt       string                     `json:"completedAt"`
	IncidentID        string                     `json:"incidentId"`
	LastError         string                     `json:"lastError"`
}

type ChatAnalyzerSourcePlan struct {
	ID             string `json:"id"`
	Attempt        int64  `json:"attempt"`
	Status         string `json:"status,omitempty"`
	AnalysisJSON   string `json:"analysisJson"`
	LastError      string `json:"lastError"`
	NextAnalysisAt string `json:"nextAnalysisAt,omitempty"`
}

type ChatAnalyzerAcceptedPlan struct {
	Batch      ChatAnalyzerBatch        `json:"batch"`
	Sources    []ChatAnalyzerSourcePlan `json:"sources"`
	ContextIDs []string                 `json:"contextIds"`
	Actions    []ChatAnalyzerAction     `json:"actions"`
}

func (s *SpacetimeStore) PrepareChatAnalyzerWork(ctx context.Context, limit int64) ([]ChatAnalyzerAction, error) {
	payload, err := s.client.CallProcedure(ctx, "satiksmebot_service_prepare_chat_analyzer_work", []any{limit})
	if err != nil {
		return nil, err
	}
	var actions []ChatAnalyzerAction
	err = decodeAnalyzerField(payload, "actions", &actions)
	return actions, err
}

func (s *SpacetimeStore) ChatAnalyzerContext(ctx context.Context, sources []string) ([]ChatAnalyzerMessage, error) {
	raw, err := json.Marshal(sources)
	if err != nil {
		return nil, err
	}
	payload, err := s.client.CallProcedure(ctx, "satiksmebot_service_chat_analyzer_context", []any{string(raw)})
	if err != nil {
		return nil, err
	}
	var rows []analyzerWireMessage
	if err := decodeAnalyzerField(payload, "messages", &rows); err != nil {
		return nil, err
	}
	return decodeAnalyzerMessages(rows)
}

func (s *SpacetimeStore) BeginChatAnalyzerAnalysis(ctx context.Context, sources []string) ([]ChatAnalyzerMessage, error) {
	raw, err := json.Marshal(sources)
	if err != nil {
		return nil, err
	}
	payload, err := s.client.CallProcedure(ctx, "satiksmebot_service_begin_chat_analyzer_analysis", []any{string(raw)})
	if err != nil {
		return nil, err
	}
	var rows []analyzerWireMessage
	if err := decodeAnalyzerField(payload, "messages", &rows); err != nil {
		return nil, err
	}
	return decodeAnalyzerMessages(rows)
}

func (s *SpacetimeStore) AcceptChatAnalyzerPlan(ctx context.Context, plan ChatAnalyzerAcceptedPlan) error {
	raw, err := json.Marshal(plan)
	if err != nil {
		return err
	}
	_, err = s.client.CallProcedure(ctx, "satiksmebot_service_accept_chat_analyzer_plan", []any{string(raw)})
	return err
}

func (s *SpacetimeStore) FailChatAnalyzerAnalysis(ctx context.Context, batch ChatAnalyzerBatch, sources []ChatAnalyzerSourcePlan) error {
	raw, err := json.Marshal(struct {
		Batch   ChatAnalyzerBatch        `json:"batch"`
		Sources []ChatAnalyzerSourcePlan `json:"sources"`
	}{batch, sources})
	if err != nil {
		return err
	}
	_, err = s.client.CallProcedure(ctx, "satiksmebot_service_fail_chat_analyzer_analysis", []any{string(raw)})
	return err
}

type ChatAnalyzerVehicleCheck struct {
	CheckedAt       time.Time `json:"checkedAt"`
	UpdatedAt       time.Time `json:"updatedAt"`
	PublicVehicleID string    `json:"publicVehicleId"`
	Mode            string    `json:"mode"`
	RouteLabel      string    `json:"routeLabel"`
	Direction       string    `json:"direction"`
}

func (s *SpacetimeStore) ApplyChatAnalyzerAction(ctx context.Context, id string, maxAge time.Duration, dedupe time.Duration, minConfidence float64, vehicle *ChatAnalyzerVehicleCheck) (ChatAnalyzerAction, error) {
	validation := ""
	if vehicle != nil {
		raw, err := json.Marshal(vehicle)
		if err != nil {
			return ChatAnalyzerAction{}, err
		}
		validation = string(raw)
	}
	payload, err := s.client.CallProcedure(ctx, "satiksmebot_service_apply_chat_analyzer_action", []any{id, int64(maxAge / time.Second), int64(dedupe / time.Second), minConfidence, validation})
	if err != nil {
		return ChatAnalyzerAction{}, err
	}
	var action ChatAnalyzerAction
	err = decodeAnalyzerField(payload, "action", &action)
	return action, err
}
