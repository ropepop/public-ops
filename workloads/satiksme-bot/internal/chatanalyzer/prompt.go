package chatanalyzer

import (
	_ "embed"
	"encoding/json"
	"fmt"
	"slices"
	"strings"
	"time"
)

//go:embed prompt_batch.txt
var batchSystemPrompt string

var googleMinimalThinkingModels = [...]string{"gemma-4-31b-it", "gemma-4-26b-a4b-it"}

type modelChatMessage struct {
	Role    string `json:"role"`
	Content string `json:"content"`
}
type completionRequest struct {
	Model          string             `json:"model"`
	Messages       []modelChatMessage `json:"messages"`
	Temperature    float64            `json:"temperature"`
	MaxTokens      int64              `json:"max_tokens"`
	ResponseFormat any                `json:"response_format,omitempty"`
	ExtraBody      any                `json:"extra_body,omitempty"`
}

func buildCompletionRequest(modelID string, items []BatchItem, rows []SearchRow, correction string) completionRequest {
	request := completionRequest{Model: modelID, Messages: []modelChatMessage{{Role: "system", Content: batchSystemPrompt}, {Role: "user", Content: formatModelInput(items, rows, correction)}}, MaxTokens: 300, ResponseFormat: map[string]any{"type": "json_object"}}
	if slices.Contains(googleMinimalThinkingModels[:], modelID) {
		request.ResponseFormat = nil
		request.ExtraBody = map[string]any{"google": map[string]any{"thinking_config": map[string]string{"thinking_level": "minimal"}}}
	}
	return request
}

// Keep the ordinary prompt authoritative; only the three reviewed alighting sentences differ.
func alightingPrompt() string {
	return strings.NewReplacer(
		"(сели, зашли, зашёл, iekāpa),", "(сели, зашли, зашёл, iekāpa) or got off at a stop (вышли, izkāpa),",
		"clear: no inspectors there, or they got off and left (чисто, tīrs, ok, вышли, ушли, izkāpa, aizgāja).", "clear: no inspectors there, or they left (чисто, tīrs, ok, ушли, aizgāja).",
		"Pick the row of the place where the inspectors are or boarded.", "Pick the row of the place where the inspectors are, boarded or got off.",
	).Replace(batchSystemPrompt)
}

func mustJSON(value any) string {
	body, err := json.Marshal(value)
	if err != nil {
		return "{}"
	}
	return string(body)
}

func formatModelInput(items []BatchItem, rows []SearchRow, correction string) string {
	var out strings.Builder
	for _, item := range items {
		label := "PRIMARY"
		if item.ContextOnly {
			label = "CONTEXT"
		}
		fmt.Fprintf(&out, "%s %s %s: %s\n", label, item.Speaker, item.Message.MessageDate.UTC().Format(time.RFC3339), strings.Join(strings.Fields(item.Message.Text), " "))
	}
	fmt.Fprintf(&out, "ROWS: %d offered:\n", len(rows))
	for _, row := range rows {
		fmt.Fprintf(&out, "%d | %s | %s | %s; %s\n", row.Number, row.Kind, row.Name, row.Quality, row.Note)
	}
	if correction != "" {
		fmt.Fprintf(&out, "CORRECTION: the previous answer was rejected (%s); reply with only the JSON object.\n", correction)
	}
	return out.String()
}
