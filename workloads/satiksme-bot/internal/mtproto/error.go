package mtproto

import (
	"context"
	"errors"
	"strings"
)

var ErrSessionUnauthorized = errors.New("Telegram account session is not authorized")

// ErrorCode preserves the helper's bounded wire codes, never remote details.
// Legacy model-named labels remain wire-compatible; this transport makes no model calls.
func ErrorCode(err error) string {
	if err == nil {
		return ""
	}
	if errors.Is(err, ErrSessionUnauthorized) {
		return "session_unauthorized"
	}
	if errors.Is(err, context.DeadlineExceeded) {
		return "timeout"
	}
	if errors.Is(err, context.Canceled) {
		return "canceled"
	}
	clean := strings.ToLower(strings.TrimSpace(err.Error()))
	switch {
	case strings.Contains(clean, "not authorized"):
		return "session_unauthorized"
	case strings.Contains(clean, "429"):
		return "model_rate_limited"
	case strings.Contains(clean, "model endpoint returned 5"):
		return "model_unavailable"
	case strings.Contains(clean, "invalid batch decision json") || strings.Contains(clean, "decode model response") || strings.Contains(clean, "model response had no choices"):
		return "model_output_invalid"
	case strings.Contains(clean, "deadline") || strings.Contains(clean, "timeout"):
		return "timeout"
	case strings.Contains(clean, "circuit"):
		return "model_circuit_open"
	case strings.Contains(clean, "model"):
		return "model_request_failed"
	default:
		return "processing_failed"
	}
}
