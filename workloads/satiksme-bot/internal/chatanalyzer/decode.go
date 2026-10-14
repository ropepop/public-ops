package chatanalyzer

import (
	"bytes"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"strings"
)

// Model fields retain Go's typed/null/duplicate semantics, including ignored fields.
func decodeModelJSON(raw []byte, target any) error {
	d := json.NewDecoder(bytes.NewReader(raw))
	if err := d.Decode(target); err != nil {
		return err
	}
	if d.Decode(new(any)) != io.EOF {
		return errors.New("invalid trailing JSON")
	}
	return nil
}

func decodeBatchDecision(raw string) (BatchDecision, error) {
	clean := strings.TrimSpace(raw)
	if strings.HasPrefix(clean, "```") {
		clean = strings.TrimPrefix(clean, "```json")
		clean = strings.TrimPrefix(clean, "```")
		clean = strings.TrimSpace(strings.TrimSuffix(clean, "```"))
	}
	a, b := strings.IndexByte(clean, '{'), strings.LastIndexByte(clean, '}')
	content := strings.TrimSpace(raw)
	if a >= 0 && b >= a {
		content = clean[a : b+1]
	}
	var decision BatchDecision
	if err := decodeModelJSON([]byte(content), &decision); err != nil {
		return decision, errors.New("invalid batch decision JSON: invalid JSON or field type")
	}
	if decision.Reports == nil {
		decision.Reports = []BatchReportDecision{}
	}
	if decision.Votes == nil {
		decision.Votes = []BatchVoteDecision{}
	}
	if decision.Ignored == nil {
		decision.Ignored = []BatchIgnoredDecision{}
	}
	return decision, nil
}

type CompletionResult struct {
	Decision BatchDecision `json:"decision"`
	Content  string        `json:"content"`
	Selected string        `json:"selected"`
	Error    *string       `json:"error,omitempty"`
}

func decodeCompletion(raw []byte, requested string) CompletionResult {
	result := CompletionResult{Selected: requested}
	var response struct {
		Model string `json:"model"`
		Usage struct {
			CompletionTokens int64 `json:"completion_tokens"`
		} `json:"usage"`
		Choices []struct {
			Message struct {
				Role    string `json:"role"`
				Content string `json:"content"`
			} `json:"message"`
			FinishReason string `json:"finish_reason"`
		} `json:"choices"`
	}
	if decodeModelJSON(raw, &response) != nil {
		message := "decode model response: invalid JSON or field type"
		result.Error = &message
		return result
	}
	if model := strings.TrimSpace(response.Model); model != "" {
		result.Selected = model
	}
	if len(response.Choices) == 0 {
		message := "model response had no choices"
		result.Error = &message
		return result
	}
	choice := response.Choices[0]
	result.Content = strings.TrimSpace(choice.Message.Content)
	decision, err := decodeBatchDecision(result.Content)
	if err == nil {
		decision.ModelMeta.SelectedModel = result.Selected
		result.Decision = decision
		return result
	}
	reason := strings.ToLower(strings.TrimSpace(choice.FinishReason))
	switch reason {
	case "", "stop", "length", "max_tokens", "content_filter", "tool_calls", "function_call":
	default:
		reason = "other"
	}
	message := fmt.Sprintf("%s (finish_reason=%q content_bytes=%d completion_tokens=%d)", err, reason, len(result.Content), response.Usage.CompletionTokens)
	if reason == "length" || reason == "max_tokens" {
		message += " (model output was truncated)"
	}
	result.Error = &message
	return result
}

func decodeGoogleModels(raw []byte) ([]GoogleModel, string, error) {
	var response struct {
		Models        []GoogleModel `json:"models"`
		NextPageToken string        `json:"nextPageToken"`
	}
	if decodeModelJSON(raw, &response) != nil {
		return nil, "", errors.New("decode Google models response: invalid JSON or field type")
	}
	if response.Models == nil {
		response.Models = []GoogleModel{}
	}
	return response.Models, response.NextPageToken, nil
}
