package store

import (
	"bytes"
	"context"
	"encoding/json"
	"fmt"
	"strconv"
	"strings"
	"time"
)

// Private message state stays in the canonical database, never in public DTOs.
type ChatAnalyzerMessage struct {
	ID                 string    `json:"id"`
	ChatID             string    `json:"chatId"`
	MessageID          int64     `json:"messageId"`
	SenderID           int64     `json:"senderId"`
	SenderStableID     string    `json:"senderStableId"`
	SenderNickname     string    `json:"senderNickname"`
	Text               string    `json:"text"`
	MessageDate        time.Time `json:"messageDate"`
	ReceivedAt         time.Time `json:"receivedAt"`
	ReplyToMessageID   int64     `json:"replyToMessageId,omitempty"`
	Status             string    `json:"status"`
	Attempts           int64     `json:"attempts"`
	UnreadableAttempts int64     `json:"unreadableAttempts,omitempty"`
	AnalysisJSON       string    `json:"analysisJson,omitempty"`
	AppliedActionID    string    `json:"appliedActionId,omitempty"`
	AppliedTargetKey   string    `json:"appliedTargetKey,omitempty"`
	BatchID            string    `json:"batchId,omitempty"`
	LastError          string    `json:"lastError,omitempty"`
	ProcessedAt        time.Time `json:"processedAt"`
	NextAnalysisAt     time.Time `json:"nextAnalysisAt"`
	ContextOnly        bool      `json:"contextOnly,omitempty"`
	IncidentIDs        []string  `json:"incidentIds,omitempty"`
}

func (s *SpacetimeStore) GetChatAnalyzerCheckpoint(ctx context.Context, chat string) (int64, bool, error) {
	payload, err := s.client.CallProcedure(ctx, "satiksmebot_service_get_chat_analyzer_checkpoint", []any{strings.TrimSpace(chat)})
	if err != nil {
		return 0, false, err
	}
	var raw map[string]json.RawMessage
	if err := decodePayload(payload, &raw); err != nil {
		return 0, false, err
	}
	var last int64
	var found bool
	if value, present := raw["lastMessageId"]; present {
		if err := json.Unmarshal(value, &last); err != nil {
			return 0, false, err
		}
	}
	if value, present := raw["found"]; present {
		if err := json.Unmarshal(value, &found); err != nil {
			return 0, false, err
		}
	}
	return last, found, nil
}

func decodeAnalyzerField(payload any, name string, target any) error {
	var fields map[string]json.RawMessage
	if err := decodePayload(payload, &fields); err != nil {
		return err
	}
	raw, found := fields[name]
	if !found || bytes.Equal(bytes.TrimSpace(raw), []byte("null")) {
		return nil
	}
	return json.Unmarshal(raw, target)
}

func (s *SpacetimeStore) SetChatAnalyzerCheckpoint(ctx context.Context, chat string, message int64, at time.Time) error {
	_, err := s.client.CallProcedure(ctx, "satiksmebot_service_set_chat_analyzer_checkpoint", []any{strings.TrimSpace(chat), strconv.FormatInt(message, 10), at.UTC().Format(time.RFC3339)})
	return err
}

type ChatAnalyzerBatch struct {
	ID            string    `json:"id"`
	Status        string    `json:"status"`
	DryRun        bool      `json:"dryRun"`
	StartedAt     time.Time `json:"startedAt"`
	FinishedAt    time.Time `json:"finishedAt"`
	MessageCount  int64     `json:"messageCount"`
	ReportCount   int64     `json:"reportCount"`
	VoteCount     int64     `json:"voteCount"`
	IgnoredCount  int64     `json:"ignoredCount"`
	WouldApply    int64     `json:"wouldApply"`
	AppliedCount  int64     `json:"appliedCount"`
	ErrorCount    int64     `json:"errorCount"`
	Model         string    `json:"model"`
	SelectedModel string    `json:"selectedModel,omitempty"`
	ResultJSON    string    `json:"resultJson,omitempty"`
	Error         string    `json:"error,omitempty"`
}

type ChatAnalyzerMessageOutcome struct {
	ID               string    `json:"id"`
	Status           string    `json:"status"`
	AnalysisJSON     string    `json:"analysisJson"`
	AppliedActionID  string    `json:"appliedActionId"`
	AppliedTargetKey string    `json:"appliedTargetKey"`
	BatchID          string    `json:"batchId"`
	LastError        string    `json:"lastError"`
	ProcessedAt      time.Time `json:"processedAt"`
}

type analyzerWireMessage struct {
	ID                 string          `json:"id"`
	ChatID             string          `json:"chatId"`
	MessageID          json.RawMessage `json:"messageId"`
	SenderID           json.RawMessage `json:"senderId"`
	SenderStableID     string          `json:"senderStableId"`
	SenderNickname     string          `json:"senderNickname"`
	Text               string          `json:"text"`
	MessageDate        string          `json:"messageDate"`
	ReceivedAt         string          `json:"receivedAt"`
	ReplyToMessageID   json.RawMessage `json:"replyToMessageId"`
	Status             string          `json:"status"`
	Attempts           int64           `json:"attempts"`
	UnreadableAttempts int64           `json:"unreadableAttempts,omitempty"`
	AnalysisJSON       string          `json:"analysisJson"`
	AppliedActionID    string          `json:"appliedActionId"`
	AppliedTargetKey   string          `json:"appliedTargetKey"`
	BatchID            string          `json:"batchId,omitempty"`
	LastError          string          `json:"lastError"`
	ProcessedAt        string          `json:"processedAt"`
	NextAnalysisAt     string          `json:"nextAnalysisAt"`
	ContextOnly        bool            `json:"contextOnly,omitempty"`
	IncidentIDs        []string        `json:"incidentIds,omitempty"`
}

func analyzerTime(at time.Time) string {
	if at.IsZero() {
		return ""
	}
	return at.UTC().Format(time.RFC3339)
}

func analyzerID(raw json.RawMessage, field string) (int64, error) {
	raw = bytes.TrimSpace(raw)
	if len(raw) > 0 && raw[0] == '"' {
		var text string
		if err := json.Unmarshal(raw, &text); err != nil {
			return 0, err
		}
		value, err := strconv.ParseInt(strings.TrimSpace(text), 10, 64)
		if err != nil {
			return 0, fmt.Errorf("parse chat analyzer %s: %w", field, err)
		}
		return value, nil
	}
	var number float64
	if len(raw) == 0 || bytes.Equal(raw, []byte("null")) || json.Unmarshal(raw, &number) != nil {
		return 0, fmt.Errorf("parse chat analyzer %s: unsupported value", field)
	}
	// Only legacy numeric rows take the existing binary64 path; stored IDs are strings.
	value := int64(-9223372036854775808)
	if number >= -9223372036854775808.0 && number < 9223372036854775808.0 {
		value = int64(number)
	}
	if number != float64(value) {
		return 0, fmt.Errorf("parse chat analyzer %s: non-integer number", field)
	}
	return value, nil
}

func (s *SpacetimeStore) EnqueueChatAnalyzerMessage(ctx context.Context, item ChatAnalyzerMessage) (bool, error) {
	id := func(value int64) json.RawMessage { raw, _ := json.Marshal(strconv.FormatInt(value, 10)); return raw }
	status := item.Status
	if status == "" {
		status = "pending_analysis"
	}
	wire := analyzerWireMessage{ID: item.ID, ChatID: item.ChatID, MessageID: id(item.MessageID), SenderID: id(item.SenderID), SenderStableID: item.SenderStableID, SenderNickname: item.SenderNickname, Text: item.Text, MessageDate: item.MessageDate.UTC().Format(time.RFC3339), ReceivedAt: item.ReceivedAt.UTC().Format(time.RFC3339), ReplyToMessageID: id(item.ReplyToMessageID), Status: status, Attempts: item.Attempts, AnalysisJSON: item.AnalysisJSON, AppliedActionID: item.AppliedActionID, AppliedTargetKey: item.AppliedTargetKey, BatchID: item.BatchID, LastError: item.LastError, ProcessedAt: analyzerTime(item.ProcessedAt)}
	wire.NextAnalysisAt = analyzerTime(item.NextAnalysisAt)
	raw, err := json.Marshal(wire)
	if err != nil {
		return false, err
	}
	payload, err := s.client.CallProcedure(ctx, "satiksmebot_service_enqueue_chat_analyzer_message", []any{string(raw)})
	if err != nil {
		return false, err
	}
	var inserted bool
	if err := decodeAnalyzerField(payload, "inserted", &inserted); err != nil {
		return false, err
	}
	return inserted, nil
}

func (s *SpacetimeStore) ListPendingChatAnalyzerMessages(ctx context.Context, limit int64) ([]ChatAnalyzerMessage, time.Time, error) {
	payload, err := s.client.CallProcedure(ctx, "satiksmebot_service_list_pending_chat_analyzer_messages", []any{limit})
	if err != nil {
		return nil, time.Time{}, err
	}
	var rows []analyzerWireMessage
	if err := decodeAnalyzerField(payload, "messages", &rows); err != nil {
		return nil, time.Time{}, err
	}
	var next string
	if err := decodeAnalyzerField(payload, "nextRetryAt", &next); err != nil {
		return nil, time.Time{}, err
	}
	var at time.Time
	if strings.TrimSpace(next) != "" {
		at, err = time.Parse(time.RFC3339Nano, next)
		if err != nil {
			return nil, time.Time{}, fmt.Errorf("parse pending retry time: %w", err)
		}
	}
	messages, err := decodeAnalyzerMessages(rows)
	return messages, at, err
}

func decodeAnalyzerMessages(rows []analyzerWireMessage) ([]ChatAnalyzerMessage, error) {
	items := make([]ChatAnalyzerMessage, 0, len(rows))
	for _, wire := range rows {
		if wire.UnreadableAttempts < 0 || wire.UnreadableAttempts > wire.Attempts {
			return nil, fmt.Errorf("invalid chat analyzer unreadable-attempt count")
		}
		message, err := analyzerID(wire.MessageID, "messageId")
		if err != nil {
			return nil, err
		}
		sender, err := analyzerID(wire.SenderID, "senderId")
		if err != nil {
			return nil, err
		}
		reply, err := analyzerID(wire.ReplyToMessageID, "replyToMessageId")
		if err != nil {
			return nil, err
		}
		date, err := time.Parse(time.RFC3339Nano, strings.TrimSpace(wire.MessageDate))
		if err != nil {
			return nil, fmt.Errorf("parse chat analyzer messageDate: %w", err)
		}
		received, err := time.Parse(time.RFC3339Nano, strings.TrimSpace(wire.ReceivedAt))
		if err != nil {
			return nil, fmt.Errorf("parse chat analyzer receivedAt: %w", err)
		}
		var processed time.Time
		if strings.TrimSpace(wire.ProcessedAt) != "" {
			processed, err = time.Parse(time.RFC3339Nano, strings.TrimSpace(wire.ProcessedAt))
			if err != nil {
				return nil, fmt.Errorf("parse chat analyzer processedAt: %w", err)
			}
		}
		var nextAnalysis time.Time
		if strings.TrimSpace(wire.NextAnalysisAt) != "" {
			nextAnalysis, err = time.Parse(time.RFC3339Nano, strings.TrimSpace(wire.NextAnalysisAt))
			if err != nil {
				return nil, fmt.Errorf("parse chat analyzer nextAnalysisAt: %w", err)
			}
		}
		items = append(items, ChatAnalyzerMessage{ID: strings.TrimSpace(wire.ID), ChatID: strings.TrimSpace(wire.ChatID), MessageID: message, SenderID: sender, SenderStableID: strings.TrimSpace(wire.SenderStableID), SenderNickname: strings.TrimSpace(wire.SenderNickname), Text: wire.Text, MessageDate: date, ReceivedAt: received, ReplyToMessageID: reply, Status: strings.TrimSpace(wire.Status), Attempts: wire.Attempts, UnreadableAttempts: wire.UnreadableAttempts, AnalysisJSON: wire.AnalysisJSON, AppliedActionID: strings.TrimSpace(wire.AppliedActionID), AppliedTargetKey: strings.TrimSpace(wire.AppliedTargetKey), BatchID: strings.TrimSpace(wire.BatchID), LastError: wire.LastError, ProcessedAt: processed, NextAnalysisAt: nextAnalysis, ContextOnly: wire.ContextOnly, IncidentIDs: wire.IncidentIDs})
	}
	return items, nil
}

func (s *SpacetimeStore) MarkChatAnalyzerMessageProcessed(ctx context.Context, item ChatAnalyzerMessageOutcome) error {
	_, err := s.client.CallProcedure(ctx, "satiksmebot_service_mark_chat_analyzer_message_processed", []any{strings.TrimSpace(item.ID), item.Status, strings.TrimSpace(item.AnalysisJSON), strings.TrimSpace(item.AppliedActionID), strings.TrimSpace(item.AppliedTargetKey), strings.TrimSpace(item.BatchID), strings.TrimSpace(item.LastError), item.ProcessedAt.UTC().Format(time.RFC3339)})
	return err
}

func (s *SpacetimeStore) SaveChatAnalyzerBatch(ctx context.Context, batch ChatAnalyzerBatch) error {
	status := batch.Status
	if status == "" {
		status = "running"
	}
	wire := struct {
		ID            string `json:"id"`
		Status        string `json:"status"`
		DryRun        bool   `json:"dryRun"`
		StartedAt     string `json:"startedAt"`
		FinishedAt    string `json:"finishedAt"`
		MessageCount  int64  `json:"messageCount"`
		ReportCount   int64  `json:"reportCount"`
		VoteCount     int64  `json:"voteCount"`
		IgnoredCount  int64  `json:"ignoredCount"`
		WouldApply    int64  `json:"wouldApply"`
		AppliedCount  int64  `json:"appliedCount"`
		ErrorCount    int64  `json:"errorCount"`
		Model         string `json:"model"`
		SelectedModel string `json:"selectedModel"`
		ResultJSON    string `json:"resultJson"`
		Error         string `json:"error"`
	}{strings.TrimSpace(batch.ID), status, batch.DryRun, batch.StartedAt.UTC().Format(time.RFC3339), analyzerTime(batch.FinishedAt), batch.MessageCount, batch.ReportCount, batch.VoteCount, batch.IgnoredCount, batch.WouldApply, batch.AppliedCount, batch.ErrorCount, strings.TrimSpace(batch.Model), strings.TrimSpace(batch.SelectedModel), batch.ResultJSON, batch.Error}
	raw, err := json.Marshal(wire)
	if err != nil {
		return err
	}
	_, err = s.client.CallProcedure(ctx, "satiksmebot_service_save_chat_analyzer_batch", []any{string(raw)})
	return err
}
