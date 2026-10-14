package main

import (
	"errors"
	"math"
	"regexp"
	"strconv"
	"strings"
	"time"
	"unicode/utf8"

	"lv.jolkins/pixel-tools/internal/jsonvalue"
)

func sqlParts(output string) ([]string, []map[string]string, bool) {
	output = strings.ReplaceAll(output, "│", "|")
	cells := [][]string{}
	for _, raw := range strings.Split(output, "\n") {
		line := strings.TrimSpace(strings.Trim(strings.TrimSpace(raw), "|"))
		if line == "" {
			continue
		}
		separator := true
		for _, c := range line {
			if !strings.ContainsRune("-+=: ─┼┬┴╭╮╰╯├┤┌┐└┘", c) {
				separator = false
				break
			}
		}
		if separator {
			continue
		}
		row := strings.Split(line, "|")
		nonempty := false
		for i, value := range row {
			value = strings.TrimSpace(value)
			if len(value) >= 2 && (value[0] == '"' && value[len(value)-1] == '"' || value[0] == '\'' && value[len(value)-1] == '\'') {
				value = value[1 : len(value)-1]
			}
			row[i] = value
			nonempty = nonempty || value != ""
		}
		if nonempty {
			cells = append(cells, row)
		}
	}
	if len(cells) == 0 {
		return nil, nil, true
	}
	header := cells[0]
	seen := map[string]bool{}
	malformed := false
	for _, key := range header {
		malformed = malformed || key == "" || seen[key]
		seen[key] = true
	}
	rows := []map[string]string{}
	for _, cell := range cells[1:] {
		if len(cell) != len(header) {
			malformed = true
			continue
		}
		row := map[string]string{}
		for i, key := range header {
			row[key] = cell[i]
		}
		rows = append(rows, row)
	}
	return header, rows, malformed
}
func strictBool(value string) (bool, error) {
	switch strings.ToLower(strings.TrimSpace(value)) {
	case "true":
		return true, nil
	case "false":
		return false, nil
	}
	return false, errors.New("spacetime_data_invalid")
}
func strictInt(value string, low, high int64) (int64, error) {
	value = strings.TrimSpace(value)
	if !digits(strings.TrimPrefix(value, "-")) {
		return 0, errors.New("spacetime_data_invalid")
	}
	number, err := strconv.ParseInt(value, 10, 64)
	if err != nil || number < low || number > high {
		return 0, errors.New("spacetime_data_invalid")
	}
	return number, nil
}
func strictEnum(value, allowed string) (string, error) {
	value = strings.ToLower(strings.TrimSpace(value))
	if !contains(allowed, value) {
		return "", errors.New("spacetime_data_invalid")
	}
	return value, nil
}

type statusField struct{ name, key, allowed string }

func strictStatus(value any, fields []statusField) (object, error) {
	result := object{}
	for _, field := range fields {
		raw := get(value, field.key)
		if raw == nil {
			result[field.name] = nil
			continue
		}
		if field.allowed == "" {
			if !isBool(raw) {
				return nil, errors.New("spacetime_data_invalid")
			}
			result[field.name] = raw
			continue
		}
		text, ok := raw.(string)
		if !ok {
			return nil, errors.New("spacetime_data_invalid")
		}
		text, err := strictEnum(text, field.allowed)
		if err != nil {
			return nil, err
		}
		result[field.name] = text
	}
	return result, nil
}

// The current owner accepts RFC3339 plus Spacetime's space/compact-offset
// forms and optional minutes/seconds. It rejects unzoned and leap-second times.
var timestampPattern = regexp.MustCompile(`^([0-9]{4})-([0-9]{1,2})-([0-9]{1,2})T([0-9]{1,2})(?::([0-9]{1,2}))?(?::([0-9]{1,2})(?:\.([0-9]+))?)?(Z|[+-][0-9]{2}(?::?[0-9]{2})?)$`)

func timestamp(value string) (time.Time, error) {
	invalid := errors.New("spacetime_timestamp_invalid")
	if len(value) > 80 {
		return time.Time{}, invalid
	}
	if len(value) > 10 && utf8.RuneStart(value[10]) {
		_, size := utf8.DecodeRuneInString(value[10:])
		value = value[:10] + "T" + value[10+size:]
	}
	parts := timestampPattern.FindStringSubmatch(value)
	if parts == nil {
		return time.Time{}, invalid
	}
	numbers := [6]int{}
	for i := range numbers {
		if parts[i+1] != "" {
			numbers[i], _ = strconv.Atoi(parts[i+1])
		}
	}
	year, month, day, hour, minute, second := numbers[0], numbers[1], numbers[2], numbers[3], numbers[4], numbers[5]
	if month < 1 || month > 12 || day < 1 || day > 31 || hour > 23 || minute > 59 || second > 59 {
		return time.Time{}, invalid
	}
	fraction := parts[7]
	if len(fraction) > 9 {
		fraction = fraction[:9]
	}
	nano := 0
	if fraction != "" {
		nano, _ = strconv.Atoi(fraction + strings.Repeat("0", 9-len(fraction)))
	}
	zone := parts[8]
	offset := 0
	if zone != "Z" {
		digits := strings.ReplaceAll(zone[1:], ":", "")
		hours, _ := strconv.Atoi(digits[:2])
		minutes := 0
		if len(digits) == 4 {
			minutes, _ = strconv.Atoi(digits[2:])
		}
		if hours > 23 || minutes > 59 {
			return time.Time{}, invalid
		}
		offset = hours*3600 + minutes*60
		if zone[0] == '-' {
			offset = -offset
		}
	}
	t := time.Date(year, time.Month(month), day, hour, minute, second, nano, time.FixedZone("", offset))
	if t.Year() != year || int(t.Month()) != month || t.Day() != day {
		return time.Time{}, invalid
	}
	return t.UTC().Truncate(time.Microsecond), nil
}
func microsBetween(later, earlier time.Time) (int64, bool) {
	// Unix microseconds avoid Duration's much shorter 292-year range.
	a, b := later.UnixMicro(), earlier.UnixMicro()
	if b > 0 && a < math.MinInt64+b || b < 0 && a > math.MaxInt64+b {
		return 0, false
	}
	return a - b, true
}
func ageMillis(value string, observed time.Time) (int64, error) {
	t, err := timestamp(value)
	if err != nil {
		return 0, err
	}
	micros, ok := microsBetween(observed, t)
	if !ok {
		return 0, errors.New("spacetime_timestamp_invalid")
	}
	age := micros / 1000
	if micros > 0 && micros%1000 != 0 {
		age++
	}
	if age < -250 {
		return 0, errors.New("spacetime_clock_unbounded")
	}
	return max(age, 0), nil
}
func optionalFrameAge(value string, observed time.Time) (any, error) {
	if value == "" || value == "null" || value == "NULL" || value == "(none = ())" {
		return nil, nil
	}
	if strings.HasPrefix(value, "(some = ") && strings.HasSuffix(value, ")") {
		decoded, err := jsonvalue.Decode([]byte(value[len("(some = "):len(value)-1]), false)
		if err != nil {
			return nil, errors.New("spacetime_timestamp_invalid")
		}
		text, ok := decoded.(string)
		if !ok {
			return nil, errors.New("spacetime_timestamp_invalid")
		}
		if text == "" {
			return nil, nil
		}
		value = text
	}
	return ageMillis(value, observed)
}
func floorMillis(micros int64) int64 {
	result := micros / 1000
	if micros < 0 && micros%1000 != 0 {
		result--
	}
	return result
}
func pageWarm(status any, reportAt string, observed time.Time) (any, error) {
	raw := get(status, "pageOpenWarm")
	if raw == nil {
		return nil, nil
	}
	invalid := errors.New("spacetime_warm_state_invalid")
	if exact(raw, "pageOpenWarm", "retainedSessions expiresAt") != nil {
		return nil, invalid
	}
	count, ok := integer(get(raw, "retainedSessions"), 0, 1000000)
	if !ok {
		return nil, invalid
	}
	if count == 0 {
		if get(raw, "expiresAt") != "" {
			return nil, invalid
		}
		return object{"retained_sessions": int64(0), "remaining_millis": int64(0)}, nil
	}
	text, ok := get(raw, "expiresAt").(string)
	if !ok {
		return nil, errors.New("spacetime_timestamp_invalid")
	}
	deadline, err := timestamp(text)
	if err != nil {
		return nil, err
	}
	report, err := timestamp(reportAt)
	if err != nil {
		return nil, err
	}
	span, ok := microsBetween(deadline, report)
	if !ok || span <= 0 || span > warmMax*1000 {
		return nil, invalid
	}
	remaining, ok := microsBetween(deadline, observed)
	if !ok {
		return nil, invalid
	}
	return object{"retained_sessions": count, "remaining_millis": floorMillis(remaining)}, nil
}
func spacetimeSQL(c any, sql string, columns []string) ([]map[string]string, error) {
	result := run([]string{str(get(c, "binary")), "sql", "--yes", "-s", str(get(c, "server")), str(get(c, "database")), sql}, timeout(c, "timeout_seconds"))
	if result.code != 0 {
		return nil, errors.New("spacetime_query_failed")
	}
	header, rows, malformed := sqlParts(result.out)
	if len(header) != len(columns) {
		malformed = true
	} else {
		for i, key := range header {
			if key != columns[i] {
				malformed = true
			}
		}
	}
	if malformed {
		return nil, errors.New("spacetime_query_schema_invalid")
	}
	return rows, nil
}
func collectSpacetime(c any) object {
	login := run([]string{str(get(c, "binary")), "login", "show"}, timeout(c, "timeout_seconds"))
	identity, found := strings.CutPrefix(strings.TrimSpace(login.out), "You are logged in as ")
	if login.code != 0 || !found || !validIdentity(identity) {
		return object{"ok": false, "error": "spacetime_operator_identity_unavailable", "operator_identity_verified": false}
	}
	if identity != str(get(c, "expected_operator_identity")) {
		return object{"ok": false, "error": "spacetime_operator_identity_mismatch", "operator_identity_verified": false}
	}
	result, err := collectSpacetimeRows(c)
	if err != nil {
		return object{"ok": false, "error": err.Error(), "operator_identity_verified": true}
	}
	return result
}
func collectSpacetimeRows(c any) (object, error) {
	queries := []struct {
		table, fields string
		columns       []string
	}{
		{"ticketremote_stream_desired_state", "desiredActive, viewerCount, reason", []string{"desiredActive", "viewerCount", "reason"}},
		{"ticketremote_phone_current_report", "streamState, desiredActive, statusJson, updatedAt", []string{"streamState", "desiredActive", "statusJson", "updatedAt"}},
		{"ticketremote_relay_current_report", "videoClients, streamVerdict, lastFrameAt, statusJson, updatedAt", []string{"videoClients", "streamVerdict", "lastFrameAt", "statusJson", "updatedAt"}},
		{"ticketremote_stream_command", "status", []string{"status"}},
	}
	rows := make([][]map[string]string, 4)
	observed := make([]time.Time, 4)
	for i, query := range queries {
		var err error
		rows[i], err = spacetimeSQL(c, "SELECT "+query.fields+" FROM "+query.table+" WHERE ticketId = '"+strings.ReplaceAll(str(get(c, "ticket_id")), "'", "''")+"';", query.columns)
		if err != nil {
			return nil, err
		}
		observed[i] = observedNow()
	}
	for _, row := range rows[:3] {
		if len(row) != 1 {
			return nil, errors.New("spacetime_current_state_missing")
		}
	}
	desired, phone, relay := rows[0][0], rows[1][0], rows[2][0]
	phoneJSON, relayJSON := safeJSON(phone["statusJson"]), safeJSON(relay["statusJson"])
	if phoneJSON == nil || relayJSON == nil {
		return nil, errors.New("spacetime_data_invalid")
	}
	pending := 0
	for _, row := range rows[3] {
		status, err := strictEnum(row["status"], commandStates)
		if err != nil {
			return nil, err
		}
		if !contains(terminal, status) {
			pending++
		}
	}
	active, err := strictBool(desired["desiredActive"])
	if err != nil {
		return nil, err
	}
	viewers, err := strictInt(desired["viewerCount"], 0, 1000000)
	if err != nil {
		return nil, err
	}
	phoneState, err := strictEnum(phone["streamState"], phoneStates)
	if err != nil {
		return nil, err
	}
	phoneActive, err := strictBool(phone["desiredActive"])
	if err != nil {
		return nil, err
	}
	phoneStatus, err := strictStatus(phoneJSON, []statusField{{"stream_active", "streamActive", ""}, {"stream_verdict", "streamVerdict", streamVerdicts}, {"session_state", "sessionState", sessionStates}})
	if err != nil {
		return nil, err
	}
	phoneAge, err := ageMillis(phone["updatedAt"], observed[1])
	if err != nil {
		return nil, err
	}
	clients, err := strictInt(relay["videoClients"], 0, 1000000)
	if err != nil {
		return nil, err
	}
	verdict, err := strictEnum(relay["streamVerdict"], relayVerdicts)
	if err != nil {
		return nil, err
	}
	frameAge, err := optionalFrameAge(relay["lastFrameAt"], observed[2])
	if err != nil {
		return nil, err
	}
	relayAge, err := ageMillis(relay["updatedAt"], observed[2])
	if err != nil {
		return nil, err
	}
	warmth, err := pageWarm(relayJSON, relay["updatedAt"], observed[2])
	if err != nil {
		return nil, err
	}
	relayStatus, err := strictStatus(relayJSON, []statusField{{"phone_connected", "phoneConnected", ""}, {"phone_desired", "phoneDesired", ""}, {"phone_stream_state", "phoneStreamState", phoneStates}, {"live", "live", ""}})
	if err != nil {
		return nil, err
	}
	return object{"ok": true, "operator_identity_verified": true, "desired_active": active, "viewer_count": viewers, "desired_reason": enumValue(desired["reason"], "admin_force admin_stop no_viewers relay_viewer_added relay_viewer_removed relay_viewer_updated viewer_heartbeat viewer_timeout", "other", true), "phone_stream_state": phoneState, "phone_desired_active": phoneActive, "phone_status": phoneStatus, "phone_report_age_millis": phoneAge, "phone_observed_at": observedText(observed[1]), "relay_video_clients": clients, "relay_stream_verdict": verdict, "relay_last_frame_ago_millis": frameAge, "relay_report_age_millis": relayAge, "relay_observed_at": observedText(observed[2]), "page_open_warm": warmth, "relay_status": relayStatus, "pending_stream_commands": pending}, nil
}
