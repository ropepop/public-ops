package chatanalyzer

import (
	_ "embed"
	"encoding/json"
	"satiksmebot/internal/model"
	"sort"
	"strings"
	"time"
)

//go:embed prompt_batch.txt
var batchSystemPrompt string

//go:embed prompt_location.txt
var locationSystemPrompt string

//go:embed task_batch.txt
var taskBatch string

//go:embed task_location.txt
var taskLocation string

//go:embed batch_schema.json
var batchSchema string

type modelChatMessage struct {
	Role    string `json:"role"`
	Content string `json:"content"`
}

type completionRequest struct {
	Model          string             `json:"model"`
	Messages       []modelChatMessage `json:"messages"`
	Temperature    float64            `json:"temperature"`
	MaxTokens      int64              `json:"max_tokens"`
	ResponseFormat any                `json:"response_format"`
	Provider       any                `json:"provider,omitempty"`
}

func buildCompletionRequest(provider string, items []BatchItem, incidents []model.IncidentSummary, initial *BatchDecision, recheck []int64) completionRequest {
	var schema map[string]any
	if json.Unmarshal([]byte(batchSchema), &schema) != nil {
		panic("embedded analyzer schema")
	}
	system, content, name := batchSystemPrompt, formatBatchForModel(items, incidents), "satiksme_chat_analyzer_batch"
	if initial != nil {
		system, content, name = locationSystemPrompt, formatLocationReasoningForModel(items, incidents, *initial, recheck), "satiksme_location_deduction"
	}
	request := completionRequest{Messages: []modelChatMessage{{Role: "system", Content: system}, {Role: "user", Content: content}}, MaxTokens: 8192, ResponseFormat: map[string]any{"type": "json_schema", "json_schema": map[string]any{"name": name, "strict": true, "schema": schema}}}
	if provider == "openrouter" {
		request.Provider = map[string]bool{"require_parameters": true}
	}
	return request
}

func mustJSON(value any) string {
	body, err := json.Marshal(value)
	if err != nil {
		return "{}"
	}
	return string(body)
}

func formatBatchForModel(items []BatchItem, activeIncidents []model.IncidentSummary) string {
	type modelMessage struct {
		MessageID        int64            `json:"messageId"`
		ReplyToMessageID int64            `json:"replyToMessageId,omitempty"`
		Text             string           `json:"text"`
		Candidates       CandidateContext `json:"candidates"`
	}
	payload := struct {
		Task            string                  `json:"task"`
		AllowedActions  []string                `json:"allowedActions"`
		AllowedTargets  []string                `json:"allowedTargets"`
		StopDirectory   []StopCandidate         `json:"stopDirectory,omitempty"`
		Messages        []modelMessage          `json:"messages"`
		ActiveIncidents []model.IncidentSummary `json:"activeIncidents"`
	}{
		Task:            taskBatch,
		AllowedActions:  []string{ActionSighting, ActionNotice, ActionConfirmation, ActionDenial, ActionCleared, ActionIgnore},
		AllowedTargets:  []string{TargetStop, TargetVehicle, TargetArea, TargetIncident, "report"},
		StopDirectory:   stopDirectoryForModel(items),
		Messages:        make([]modelMessage, 0, len(items)),
		ActiveIncidents: activeIncidentsForModel(items, activeIncidents),
	}
	for _, item := range items {
		payload.Messages = append(payload.Messages, modelMessage{
			MessageID:        item.Message.MessageID,
			ReplyToMessageID: item.Message.ReplyToMessageID,
			Text:             item.Message.Text,
			Candidates:       item.Candidates,
		})
	}
	return mustJSON(payload)
}

type scoredStopForModel struct {
	score int
	stop  StopCandidate
}

func stopDirectoryForModel(items []BatchItem) []StopCandidate {
	byID := make(map[string]scoredStopForModel)
	for _, item := range items {
		needle := normalizeText(item.Message.Text)
		for _, stop := range item.Candidates.Stops {
			rememberStopForModel(byID, stop, stop.Score+100)
		}
		for _, stop := range item.StopDirectory {
			score := stopDirectoryMatchScore(needle, stop)
			if score <= 0 {
				continue
			}
			rememberStopForModel(byID, stop, score)
		}
	}
	scored := make([]scoredStopForModel, 0, len(byID))
	for _, item := range byID {
		scored = append(scored, item)
	}
	sort.SliceStable(scored, func(left, right int) bool {
		if scored[left].score != scored[right].score {
			return scored[left].score > scored[right].score
		}
		if scored[left].stop.Name == scored[right].stop.Name {
			return scored[left].stop.ID < scored[right].stop.ID
		}
		return scored[left].stop.Name < scored[right].stop.Name
	})
	if len(scored) > 120 {
		scored = scored[:120]
	}
	out := make([]StopCandidate, 0, len(scored))
	for _, item := range scored {
		out = append(out, StopCandidate{ID: item.stop.ID, Name: item.stop.Name})
	}
	return out
}

func rememberStopForModel(byID map[string]scoredStopForModel, stop StopCandidate, score int) {
	id := strings.TrimSpace(stop.ID)
	name := strings.TrimSpace(stop.Name)
	if id == "" || name == "" {
		return
	}
	current, ok := byID[id]
	if ok && current.score >= score {
		return
	}
	byID[id] = scoredStopForModel{
		score: score,
		stop:  StopCandidate{ID: id, Name: name},
	}
}

func stopDirectoryMatchScore(needle string, stop StopCandidate) int {
	if needle == "" {
		return 0
	}
	candidateText := normalizeText(strings.Join(append([]string{stop.ID, stop.Name}, stopLocationAliases(stop.Name)...), " "))
	score := fuzzyScore(needle, candidateText)
	stopName := normalizeText(stop.Name)
	if len([]rune(stopName)) >= 4 && strings.Contains(needle, stopName) {
		score += 20
	}
	score += stopNameTokenBoost(needle, stopName)
	return score
}

func formatLocationReasoningForModel(items []BatchItem, activeIncidents []model.IncidentSummary, initial BatchDecision, recheckMessageIDs []int64) string {
	type modelMessage struct {
		MessageID        int64            `json:"messageId"`
		ReplyToMessageID int64            `json:"replyToMessageId,omitempty"`
		MessageDate      string           `json:"messageDate,omitempty"`
		Text             string           `json:"text"`
		Candidates       CandidateContext `json:"candidates"`
		Recheck          bool             `json:"recheck,omitempty"`
	}
	recheck := make(map[int64]struct{}, len(recheckMessageIDs))
	for _, messageID := range recheckMessageIDs {
		recheck[messageID] = struct{}{}
	}
	payload := struct {
		Task              string                  `json:"task"`
		RecheckMessageIDs []int64                 `json:"recheckMessageIds"`
		AllowedActions    []string                `json:"allowedActions"`
		AllowedTargets    []string                `json:"allowedTargets"`
		StopDirectory     []StopCandidate         `json:"stopDirectory,omitempty"`
		Messages          []modelMessage          `json:"messages"`
		ActiveIncidents   []model.IncidentSummary `json:"activeIncidents"`
		InitialDecision   BatchDecision           `json:"initialDecision"`
	}{
		Task:              taskLocation,
		RecheckMessageIDs: append([]int64(nil), recheckMessageIDs...),
		AllowedActions:    []string{ActionSighting, ActionNotice, ActionConfirmation, ActionDenial, ActionCleared, ActionIgnore},
		AllowedTargets:    []string{TargetStop, TargetVehicle, TargetArea, TargetIncident, "report"},
		StopDirectory:     stopDirectoryForModel(items),
		Messages:          make([]modelMessage, 0, len(items)),
		ActiveIncidents:   activeIncidentsForModel(items, activeIncidents),
		InitialDecision:   initial,
	}
	for _, item := range items {
		_, isRecheck := recheck[item.Message.MessageID]
		messageDate := ""
		if !item.Message.MessageDate.IsZero() {
			messageDate = item.Message.MessageDate.UTC().Format(time.RFC3339)
		}
		payload.Messages = append(payload.Messages, modelMessage{
			MessageID:        item.Message.MessageID,
			ReplyToMessageID: item.Message.ReplyToMessageID,
			MessageDate:      messageDate,
			Text:             item.Message.Text,
			Candidates:       item.Candidates,
			Recheck:          isRecheck,
		})
	}
	return mustJSON(payload)
}

func activeIncidentsForModel(items []BatchItem, activeIncidents []model.IncidentSummary) []model.IncidentSummary {
	if len(items) == 0 || len(activeIncidents) == 0 {
		return nil
	}
	allowed := make(map[string]struct{})
	for _, item := range items {
		for _, incident := range item.Candidates.Incidents {
			id := strings.TrimSpace(incident.ID)
			if id != "" {
				allowed[id] = struct{}{}
			}
		}
	}
	if len(allowed) == 0 {
		return nil
	}
	out := make([]model.IncidentSummary, 0, len(activeIncidents))
	for _, incident := range activeIncidents {
		if _, ok := allowed[strings.TrimSpace(incident.ID)]; ok {
			out = append(out, incident)
		}
	}
	return out
}
