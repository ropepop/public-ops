package web

import (
	"context"
	"net/http"
	"strings"
	"time"
)

const schedulePurpose = "ticket_action_v3_redetect_latest"

func (a *App) cancelSchedule(req *requestContext, m *Member) *Response {
	if req.r.Method != http.MethodPost {
		return empty(405)
	}
	value, err := input(req, 4096, []string{"action", "date", "time", "scheduleId", "backendId"})
	if err != nil {
		return apiError(400, "bad_request", "read schedule request: "+err.Error())
	}
	if !asciiEqual(strings.TrimSpace(text(value, "action")), "cancel") {
		return retired()
	}
	id := strings.TrimSpace(text(value, "scheduleId"))
	if id == "" || len(id) > 120 {
		return apiError(400, "bad_schedule_id", "A valid schedule ID is required.")
	}
	backend, ticket := strings.TrimSpace(text(value, "backendId")), a.cfg.TicketID
	for _, v := range array(m.snapshot["latestTicketReselectSchedules"]) {
		row := object(v)
		if strings.TrimSpace(text(row, "id")) != id {
			continue
		}
		if strings.TrimSpace(text(row, "purpose")) != schedulePurpose {
			return apiError(409, "cancel_failed", "Only a manual scheduled redetection can be cancelled.")
		}
		if b := strings.TrimSpace(text(row, "backendId")); b != "" {
			backend = b
		}
		if t := strings.TrimSpace(text(row, "ticketId")); t != "" {
			ticket = t
		}
		break
	}
	if backend == "" {
		backend = strings.TrimSpace(a.activeBackend().ID)
	}
	if backend == "" {
		return apiError(503, "phone_backend_unavailable", "The schedule has no phone backend.")
	}
	ctx, cancel := context.WithTimeout(req.r.Context(), 2*time.Second)
	defer cancel()
	_, err = a.store.Reducer(ctx, "cancel-latest-ticket-reselect", map[string]any{"scheduleId": id, "ticketId": ticket, "backendId": backend, "nowArg": time.Now().UTC()})
	if err != nil {
		a.logError("latest_ticket_reselect_cancel_failed", id, "cancel failed", map[string]any{"backendId": backend})
		return apiError(409, "cancel_failed", "The latest-ticket schedule could not be cancelled.")
	}
	a.audit(m.identity.Email, "latest_ticket_reselect_cancelled", map[string]any{"scheduleId": id, "backendId": backend})
	if out := formRedirect(req); out != nil {
		return out
	}
	return response(200, map[string]any{"ok": true, "scheduleId": id, "backendId": backend, "status": "canceled"})
}
func (a *App) schedulePageData(s Snapshot) map[string]any {
	zoneName := strings.TrimSpace(a.cfg.Phone.TimeZone)
	zone, err := time.LoadLocation(zoneName)
	if err != nil {
		zoneName = "Europe/Riga"
		zone, _ = time.LoadLocation(zoneName)
	}
	now := time.Now()
	defaults := time.Unix(((now.Unix()+900)/300)*300, 0)
	backend := a.activeBackend().ID
	var pending, latest map[string]any
	for _, v := range array(s["latestTicketReselectSchedules"]) {
		row := object(v)
		if strings.TrimSpace(text(row, "purpose")) != schedulePurpose || (strings.TrimSpace(backend) != "" && strings.TrimSpace(text(row, "backendId")) != strings.TrimSpace(backend)) {
			continue
		}
		at := date(strings.TrimSpace(text(row, "scheduledAt")))
		if asciiEqual(strings.TrimSpace(text(row, "status")), "pending") && at.After(now) && (pending == nil || at.Before(date(strings.TrimSpace(text(pending, "scheduledAt"))))) {
			pending = row
		}
		if latest == nil || sortTime(row).After(sortTime(latest)) || sortTime(row).Equal(sortTime(latest)) && strings.TrimSpace(text(row, "id")) > strings.TrimSpace(text(latest, "id")) {
			latest = row
		}
	}
	selected := latest
	if pending != nil {
		selected = pending
	}
	var view any
	if selected != nil {
		v := templateFields(selected)
		v["BackendID"] = text(selected, "backendId")
		v["CommandID"] = text(selected, "commandId")
		scheduled := strings.TrimSpace(text(selected, "scheduledAt"))
		if t := date(scheduled); !t.IsZero() {
			scheduled = t.UTC().Format(time.RFC3339)
		}
		v["ScheduledAt"] = scheduled
		v["PhoneLocalTime"] = strings.Replace(strings.TrimSpace(text(selected, "phoneLocalTime")), "T", " ", 1)
		v["Cancelable"] = pending != nil
		view = v
	}
	status := strings.ToLower(strings.TrimSpace(text(selected, "status")))
	return map[string]any{"PhoneTimeZone": zoneName, "PhoneLocalNow": now.In(zone).Format("Mon, 2 Jan 2006 15:04:05 MST"), "PhoneLocalDate": now.In(zone).Format("2006-01-02"), "PhoneLocalMaxDate": now.Add(90 * 24 * time.Hour).In(zone).Format("2006-01-02"), "ScheduleDefaultDate": defaults.In(zone).Format("2006-01-02"), "ScheduleDefaultTime": defaults.In(zone).Format("15:04"), "LatestTicketSchedule": view, "CanScheduleLatestTicketReselect": selected == nil || status != "queued" && status != "running"}
}
func sortTime(value map[string]any) time.Time {
	for _, key := range []string{"updatedAt", "completedAt", "triggeredAt", "createdAt", "scheduledAt"} {
		if t := date(strings.TrimSpace(text(value, key))); !t.IsZero() {
			return t
		}
	}
	return time.Time{}
}
