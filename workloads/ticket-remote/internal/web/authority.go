package web

import (
	"encoding/json"
	"slices"
	"time"
)

type Delivery struct {
	RequestID string `json:"requestId"`
	TicketID  string `json:"ticketId"`
	ActorID   string `json:"actorId"`
	SessionID string `json:"sessionId"`
	Status    string `json:"status"`
	ExpiresAt string `json:"expiresAt"`
}
type Authority struct {
	available  bool
	generation uint64
	members    map[string]bool
	deliveries map[string]Delivery
}

func (authority *Authority) permits(client *Client, request string, nowMS int64) bool {
	if !authority.available || (client.trial == nil && !authority.members[normalizeEmail(client.email)]) {
		return false
	}
	row, ok := authority.deliveries[request]
	if !ok || row.ActorID != normalizeEmail(client.email) || row.SessionID != client.sessionID {
		return false
	}
	if row.Status != "queued" && row.Status != "running" && row.Status != "generated" && row.Status != "succeeded" {
		return false
	}
	expiry, err := time.Parse(time.RFC3339Nano, row.ExpiresAt)
	return err == nil && expiry.UnixMilli() > nowMS
}
func (a *App) applyAuthority(value map[string]any) error {
	items, ok := value["activeMemberEmails"].([]any)
	if !ok {
		return localError("invalid member authority")
	}
	members := map[string]bool{}
	for _, item := range items {
		email, ok := item.(string)
		if !ok || len(email) == 0 || len(email) > 320 {
			return localError("invalid member authority")
		}
		members[normalizeEmail(email)] = true
	}
	rows, ok := value["controlCodeDeliveries"].([]any)
	if !ok {
		return localError("invalid result authority")
	}
	deliveries := map[string]Delivery{}
	for _, item := range rows {
		raw, err := json.Marshal(item)
		if err != nil {
			return err
		}
		fields, err := strictFields(raw, []string{"requestId", "ticketId", "actorId", "sessionId", "status", "expiresAt"}, []string{"requestId", "ticketId", "actorId", "sessionId", "status", "expiresAt"})
		if err != nil {
			return err
		}
		var row Delivery
		raw, _ = json.Marshal(fields)
		if json.Unmarshal(raw, &row) != nil || row.TicketID != a.cfg.TicketID || row.RequestID == "" || len(row.RequestID) > 160 || row.ActorID == "" || row.SessionID == "" {
			return localError("invalid result authority")
		}
		if _, err := time.Parse(time.RFC3339Nano, row.ExpiresAt); err != nil {
			return err
		}
		row.ActorID = normalizeEmail(row.ActorID)
		deliveries[row.RequestID] = row
	}
	a.authorityMu.Lock()
	defer a.authorityMu.Unlock()
	previous, next := []string{}, []string{}
	for k := range a.authority.members {
		previous = append(previous, k)
	}
	for k := range members {
		next = append(next, k)
	}
	slices.Sort(previous)
	slices.Sort(next)
	if !a.authority.available || !slices.Equal(previous, next) {
		a.authority.generation++
	}
	a.authority.members, a.authority.deliveries, a.authority.available = members, deliveries, true
	a.clientsMu.Lock()
	defer a.clientsMu.Unlock()
	for _, client := range a.clients {
		if client.trial == nil && !members[normalizeEmail(client.email)] {
			client.close("access_removed")
			continue
		}
		client.videoMu.Lock()
		request := client.video.authorizedRequest()
		revoked := request != "" && !a.authority.permits(client, request, time.Now().UnixMilli())
		writing := client.video.handoffInflight()
		if revoked {
			client.video.disarm()
		}
		client.videoMu.Unlock()
		if revoked && writing {
			client.close("result_authority_removed")
		}
	}
	return nil
}
func (a *App) invalidateAuthority() {
	a.authorityMu.Lock()
	defer a.authorityMu.Unlock()
	a.authority.generation++
	a.authority.available = false
	a.authority.members = nil
	a.authority.deliveries = nil
	a.clientsMu.Lock()
	defer a.clientsMu.Unlock()
	for _, c := range a.clients {
		c.videoMu.Lock()
		writing := c.video.handoffInflight()
		if c.trial != nil && !writing {
			c.video.disarm()
		}
		c.videoMu.Unlock()
		if c.trial == nil || writing {
			c.close("membership_unavailable")
		}
	}
}
func (a *App) revokeMemberStreams(email string) {
	email = normalizeEmail(email)
	a.authorityMu.Lock()
	defer a.authorityMu.Unlock()
	a.authority.generation++
	delete(a.authority.members, email)
	for k, row := range a.authority.deliveries {
		if row.ActorID == email {
			delete(a.authority.deliveries, k)
		}
	}
	a.clientsMu.Lock()
	defer a.clientsMu.Unlock()
	for _, c := range a.clients {
		if c.trial == nil && normalizeEmail(c.email) == email {
			c.close("access_removed")
		}
	}
}
