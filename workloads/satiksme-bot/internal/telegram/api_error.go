package telegram

import (
	"encoding/json"
	"satiksmebot/internal/jsoncompat"
	"time"
)

type APIError struct {
	Message           string
	RetryAfterSeconds int64
	Permanent         bool
}

func (e *APIError) Error() string { return e.Message }
func apiFailure(message string, status int, raw []byte) error {
	e := &APIError{Message: message}
	var value map[string]any
	if jsoncompat.DecodeGo(raw, &value) != nil {
		return e
	}
	code, ok := value["error_code"].(json.Number)
	if !ok {
		return e
	}
	n, err := code.Int64()
	if err != nil || n < 0 || n > 65535 || value["ok"] != false || status != 0 && n != int64(status) {
		return e
	}
	if n == 429 {
		if p, ok := value["parameters"].(map[string]any); ok {
			if delay, ok := p["retry_after"].(json.Number); ok {
				if seconds, err := delay.Int64(); err == nil && seconds > 0 && seconds <= time.Date(262142, 12, 31, 23, 59, 59, 0, time.UTC).Unix()-time.Now().Unix() {
					e.RetryAfterSeconds = seconds
				}
			}
		}
	}
	if n == 400 || n == 403 {
		switch value["description"] {
		case "Bad Request: chat not found", "Forbidden: bot was blocked by the user", "Forbidden: user is deactivated", "Forbidden: bot was kicked from the group chat", "Forbidden: bot was kicked from the supergroup chat", "Forbidden: bot was kicked from the channel chat":
			e.Permanent = true
		}
	}
	return e
}
