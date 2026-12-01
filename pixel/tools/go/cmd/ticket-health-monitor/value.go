// Read-only Ticket monitor. This command has no recovery or phone-input owner.
package main

import (
	"encoding/json"
	"fmt"
	"math"
	"os"
	"strconv"
	"strings"
	"time"

	"lv.jolkins/pixel-tools/internal/jsonvalue"
)

type object = map[string]any

const (
	version                = "6"
	captureLimit           = 262144
	warmMax          int64 = 1800000
	terminal               = "succeeded failed expired canceled cancelled completed"
	commandStates          = "succeeded failed expired canceled cancelled completed pending running warming closed"
	phoneStates            = "idle starting streaming live stopped control_active control_transition control_exit recovering unavailable capture_blocked waiting_keyframe stale_recovering preparing_phone browser_decode_recovering timing_uncertain unknown client_disconnected"
	relayVerdicts          = "idle live preparing_phone waiting_keyframe stale_recovering browser_decode_recovering timing_uncertain unavailable unknown"
	sessionStates          = "idle starting live stopped control_active control_transition control_exit soft_recovery recovering needs_attention unavailable client_disconnected"
	streamVerdicts         = "idle live starting waiting_keyframe stale_recovering recovering capture_blocked unavailable unknown"
	visibility             = "visible idle unknown not_checked not_run unavailable blocked hidden black error"
	ticketStates           = "idle starting live stopped control_active control_transition control_exit soft_recovery needs_attention unavailable client_disconnected"
	recoveryStages         = "idle demand_idle running healthy recovering blocked failed stopped none"
	recoveryResults        = "none pending succeeded failed recovered skipped not_needed"
	recoveryFailures       = "timeout phone_not_ready capture_unavailable capture_blocked stream_start_failed ticket_not_ready vivi_attention_required foreground_mismatch unknown"
	lifecycleCommand       = `ps -A -o PID,PPID,ELAPSED,STAT,NAME,ARGS | awk 'NR == 1 || ($5 == "sh" && $6 == "sh" && ($7 == "/data/local/pixel-stack/bin/pixel-ticket-start.sh" || $7 == "/data/local/pixel-stack/bin/pixel-ticket-stop.sh")) || ($6 == "/data/local/pixel-stack/bin/pixel-runtime-cleanup" && ($7 == "pixel-ticket-start.sh" || $7 == "pixel-ticket-stop.sh")) || ($5 == "tr" && $6 == "tr" && ($7 == "\\000" || $7 == "\\0" || $7 == "\\x00"))'`
)

// TicketViviStateMemory publishes enum names. Keep the older report names on the last line.
const viviStates = "BLANK OUTSIDE_VIVI TICKET_DETAIL CONTROL_CODE_POPUP CONTROL_CODE_RESULT DISMISSIBLE_BLOCKER " +
	"CART_OR_CHECKOUT LOGIN_REQUIRED AUTH_ATTENTION_REQUIRED TICKET_LIST_WITH_CARD TICKET_LIST_EMPTY " +
	"OTHER_VIVI_TAB SETTINGS_OR_PROFILE UNKNOWN_VIVI " +
	"TICKET_LIST GENERATED_CONTROL_CODE LOGIN NO_TICKETS ROUTE_HOME CART OTHER_VIVI"

func get(value any, keys ...string) any {
	for _, key := range keys {
		value = asObject(value)[key]
	}
	return value
}
func asObject(value any) object    { result, _ := value.(map[string]any); return result }
func isObject(value any) bool      { _, ok := value.(map[string]any); return ok }
func str(value any) string         { text, _ := value.(string); return text }
func lowerString(value any) string { return strings.ToLower(str(value)) }
func yes(value any) bool           { result, _ := value.(bool); return result }
func isBool(value any) bool        { _, ok := value.(bool); return ok }
func boolValue(value any) any {
	if isBool(value) {
		return value
	}
	return nil
}
func contains(words, value string) bool {
	for _, word := range strings.Fields(words) {
		if word == value {
			return true
		}
	}
	return false
}
func numeric(value any) (float64, bool) {
	var number float64
	switch value := value.(type) {
	case json.Number:
		var err error
		number, err = value.Float64()
		if err != nil {
			return 0, false
		}
	case int:
		number = float64(value)
	case int64:
		number = float64(value)
	case uint64:
		number = float64(value)
	case float64:
		number = value
	default:
		return 0, false
	}
	return number, !math.IsNaN(number) && !math.IsInf(number, 0)
}
func integer(value any, low, high int64) (int64, bool) {
	var number int64
	switch value := value.(type) {
	case json.Number:
		var err error
		number, err = strconv.ParseInt(string(value), 10, 64)
		if err != nil {
			return 0, false
		}
	case int:
		number = int64(value)
	case int64:
		number = value
	case uint64:
		if value > math.MaxInt64 {
			return 0, false
		}
		number = int64(value)
	default:
		return 0, false
	}
	return number, number >= low && number <= high
}
func optionalInt(value any, low, high int64) any {
	if number, ok := integer(value, low, high); ok {
		return number
	}
	return nil
}
func asInt(value any, fallback int64) int64 {
	if number, ok := integer(value, math.MinInt64, math.MaxInt64); ok {
		return number
	}
	if text, ok := value.(string); ok {
		if number, err := strconv.ParseInt(strings.TrimSpace(text), 10, 64); err == nil {
			return number
		}
	}
	return fallback
}
func truth(value any) bool {
	switch value := value.(type) {
	case nil:
		return false
	case bool:
		return value
	case string:
		return value != ""
	case []any:
		return len(value) != 0
	case map[string]any:
		return len(value) != 0
	default:
		number, ok := numeric(value)
		return ok && number != 0
	}
}
func enumValue(value any, allowed, fallback string, lower bool) any {
	if value == nil {
		return nil
	}
	text, ok := value.(string)
	if !ok {
		return fallback
	}
	text = strings.TrimSpace(text)
	if text == "" {
		return nil
	}
	if lower {
		text = strings.ToLower(text)
	}
	if contains(allowed, text) {
		return text
	}
	return fallback
}
func rawEnum(value any, allowed string, lower bool) bool {
	text, ok := value.(string)
	if !ok {
		return false
	}
	text = strings.TrimSpace(text)
	if lower {
		text = strings.ToLower(text)
	}
	return contains(allowed, text)
}
func observedNow() time.Time { return time.Now().UTC().Truncate(time.Microsecond) }
func observedText(value time.Time) string {
	return value.UTC().Format("2006-01-02T15:04:05.000000+00:00")
}
func safeJSON(text string) object {
	value, err := jsonvalue.Decode([]byte(text), false)
	if err != nil {
		return nil
	}
	return asObject(value)
}
func loadJSON(path string) (object, error) {
	raw, err := os.ReadFile(path)
	if err != nil {
		return nil, err
	}
	value, err := jsonvalue.Decode(raw, true)
	if err != nil {
		return nil, err
	}
	result := asObject(value)
	if result == nil {
		return nil, fmt.Errorf("must contain a JSON object")
	}
	return result, nil
}
func rounded(value float64, digits int) float64 {
	// Format the original binary value before parsing; do not scale away its rounding boundary.
	result, _ := strconv.ParseFloat(strconv.FormatFloat(value, 'f', digits, 64), 64)
	return result
}
func lines(text string, maximum int) []string {
	rows := strings.Split(text, "\n")
	if len(rows) > maximum {
		rows = rows[:maximum]
	}
	return rows
}
func digits(text string) bool {
	if text == "" {
		return false
	}
	for _, c := range text {
		if c < '0' || c > '9' {
			return false
		}
	}
	return true
}
func asciiAllowed(text, extra string) bool {
	for _, c := range text {
		if !(c >= 'a' && c <= 'z' || c >= 'A' && c <= 'Z' || c >= '0' && c <= '9' || strings.ContainsRune(extra, c)) {
			return false
		}
	}
	return true
}
