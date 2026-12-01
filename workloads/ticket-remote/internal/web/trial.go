package web

import (
	"context"
	"sync"
	"time"

	"github.com/exampleowner/ops/workloads/ticket-remote/internal/auth"
)

type TrialMeter struct {
	invitationID, sessionID, ticket string
	store                           *Store
	ctx                             context.Context
	mu                              sync.Mutex
	sequence                        uint64
	resultOnly                      bool
	untilMS                         int64
	generation                      uint64
	closed                          bool
	timer                           *time.Timer
	writeCancel                     context.CancelFunc
}

func newTrialMeter(a *App, guest auth.GuestSession, invite map[string]any) *TrialMeter {
	sequence, _ := uintValue(invite["leaseSequence"])
	return &TrialMeter{invitationID: guest.InvitationID, sessionID: guest.SessionID, ticket: a.cfg.TicketID, store: a.store, ctx: a.ctx, sequence: sequence}
}
func (t *TrialMeter) input() map[string]any {
	return map[string]any{"ticketId": t.ticket, "invitationId": t.invitationID, "sessionId": t.sessionID, "sequence": t.sequence, "resultOnly": t.resultOnly}
}
func (t *TrialMeter) admit() error {
	t.mu.Lock()
	defer t.mu.Unlock()
	if t.closed {
		return localError("trial socket closed")
	}
	if time.Now().UnixMilli() < t.untilMS {
		return nil
	}
	if t.timer != nil {
		t.timer.Stop()
		t.timer = nil
	}
	t.generation++
	t.sequence++
	t.resultOnly = false
	ctx, cancel := context.WithTimeout(t.ctx, 1200*time.Millisecond)
	defer cancel()
	row, err := t.store.Post(ctx, "/internal/v1/invitations/reserve-stream", t.input())
	if err != nil {
		t.resultOnly = true
		row, err = t.store.Post(ctx, "/internal/v1/invitations/reserve-stream", t.input())
	}
	if err != nil {
		return err
	}
	t.untilMS, _ = intValue(object(row)["leaseUntilMs"])
	if time.Now().UnixMilli() >= t.untilMS {
		return localError("trial viewing allowance ended")
	}
	return nil
}
func (t *TrialMeter) writeContext(ctx context.Context, deadline time.Time) (context.Context, context.CancelFunc) {
	t.mu.Lock()
	defer t.mu.Unlock()
	if t.timer != nil {
		t.timer.Stop()
		t.timer = nil
	}
	t.generation++
	until := time.Now().Add(time.Duration(max(0, t.untilMS-time.Now().UnixMilli())) * time.Millisecond)
	if until.Before(deadline) {
		deadline = until
	}
	ctx, cancel := context.WithDeadline(ctx, deadline)
	if t.closed {
		cancel()
	}
	if t.writeCancel != nil {
		t.writeCancel()
	}
	t.writeCancel = cancel
	return ctx, cancel
}
func (t *TrialMeter) written(frame *QueuedFrame) {
	t.mu.Lock()
	defer t.mu.Unlock()
	if t.closed {
		return
	}
	if t.timer != nil {
		t.timer.Stop()
	}
	t.generation++
	generation := t.generation
	until := time.Now().Add(time.Duration(max(0, t.untilMS-time.Now().UnixMilli())) * time.Millisecond)
	deadline := frame.expiresAt()
	if until.Before(deadline) {
		deadline = until
	}
	t.timer = time.AfterFunc(max(0, time.Until(deadline)), func() {
		t.mu.Lock()
		defer t.mu.Unlock()
		if t.generation == generation {
			t.releaseLocked()
		}
	})
}
func (t *TrialMeter) releaseLocked() {
	if t.writeCancel != nil {
		t.writeCancel()
		t.writeCancel = nil
	}
	if t.untilMS == 0 {
		return
	}
	ctx, cancel := context.WithTimeout(t.ctx, 1200*time.Millisecond)
	_, _ = t.store.Post(ctx, "/internal/v1/invitations/release-stream", t.input())
	cancel()
	t.untilMS = 0
}
func (t *TrialMeter) pause(closed bool) {
	t.mu.Lock()
	defer t.mu.Unlock()
	if t.timer != nil {
		t.timer.Stop()
		t.timer = nil
	}
	t.generation++
	t.closed = t.closed || closed
	t.releaseLocked()
}
