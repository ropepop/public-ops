package bot

import (
	"context"
	"errors"
	"log"
	"strings"
	"sync"
	"time"

	"satiksmebot/internal/runtime"
	"satiksmebot/internal/store"
	"satiksmebot/internal/telegram"
)

type DumpDispatcher struct {
	client       MessageClient
	chatID       string
	interval     time.Duration
	loc          *time.Location
	store        store.Store
	runtimeState *runtime.State

	pendingMu     sync.Mutex
	pendingCached int
	pendingLoaded bool
	wakeCh        chan struct{}
}

func NewDumpDispatcher(client MessageClient, st store.Store, runtimeState *runtime.State, chatID string, interval time.Duration, loc *time.Location) *DumpDispatcher {
	return &DumpDispatcher{
		client:       client,
		chatID:       strings.TrimSpace(chatID),
		interval:     interval,
		loc:          loc,
		store:        st,
		runtimeState: runtimeState,
		wakeCh:       make(chan struct{}, 1),
	}
}

func (d *DumpDispatcher) Run(ctx context.Context) error {
	if d == nil {
		<-ctx.Done()
		return nil
	}
	interval := d.interval
	if interval <= 0 {
		interval = time.Second
	}
	timer := time.NewTimer(0)
	defer timer.Stop()
	d.refreshPending(ctx)
	wakeCh := d.wakeChannel()
	delay := time.Duration(0)
	var providerNotBefore time.Time
	for {
		if err := waitForDumpWake(ctx, timer, wakeCh, delay); err != nil {
			return nil
		}
		if wait := time.Until(providerNotBefore); wait > 0 {
			select {
			case <-ctx.Done():
				return nil
			case <-time.After(wait):
			}
		}
		if d.store == nil {
			delay = noDumpWakeDelay
			continue
		}
		now := time.Now().UTC()
		item, err := d.store.NextReportDump(ctx, now)
		if err != nil {
			log.Printf("report dump load failed: %v", err)
			if d.runtimeState != nil {
				d.runtimeState.RecordDumpError(now, err.Error(), 0)
			}
			delay = interval
			continue
		}
		if item == nil {
			pending := d.refreshPendingCount(ctx)
			if d.runtimeState != nil {
				d.runtimeState.RecordDumpSuccess(now, pending)
			}
			delay, err = d.nextWakeDelay(ctx)
			if err != nil {
				log.Printf("report dump peek failed: %v", err)
				if d.runtimeState != nil {
					d.runtimeState.RecordDumpError(now, err.Error(), pending)
				}
				delay = interval
			}
			continue
		}
		if d.runtimeState != nil {
			d.runtimeState.RecordDumpAttempt(now)
		}
		if d.client == nil || d.chatID == "" {
			if d.runtimeState != nil {
				d.runtimeState.SetDumpPending(d.pendingCount(ctx))
			}
			delay = noDumpWakeDelay
			continue
		}
		message, delivery := d.render(item)
		if delivery == nil {
			delivery = d.client.SendMessage(ctx, d.chatID, message, telegram.MessageOptions{})
			if delivery == nil && d.runtimeState != nil {
				d.runtimeState.RecordDumpDelivery(time.Now().UTC())
			}
		}
		permanentlyFailed := false
		if delivery != nil {
			log.Printf("report dump send failed: %v", delivery)
			var provider *telegram.APIError
			failedAt := time.Now().UTC()
			retryUntil := ""
			providerDelay := time.Duration(0)
			if errors.As(delivery, &provider) {
				permanentlyFailed = provider.Permanent
				if provider.RetryAfterSeconds > 0 {
					providerNotBefore = time.Unix(failedAt.Unix()+provider.RetryAfterSeconds, int64(failedAt.Nanosecond())).UTC()
					retryUntil = ceilDumpDeadline(providerNotBefore).Format(time.RFC3339)
					providerDelay = time.Until(providerNotBefore)
				}
			}
			if !permanentlyFailed {
				attempts := item.Attempts
				if attempts < int(^uint32(0)) {
					attempts++
				}
				attempts = min(attempts, int(^uint32(0)))
				next := ceilDumpDeadline(failedAt.Add(max(reportDumpBackoff(attempts), providerDelay)))
				for {
					err := d.store.UpdateReportDumpRetry(ctx, item.ID, attempts, next, failedAt, delivery.Error(), retryUntil)
					if err == nil {
						break
					}
					log.Printf("report dump failure update failed: %v", err)
					select {
					case <-ctx.Done():
						return nil
					case <-time.After(interval):
					}
				}
			}
			if d.runtimeState != nil {
				d.runtimeState.RecordDumpError(now, delivery.Error(), d.pendingCount(ctx))
			}
			if !permanentlyFailed {
				delay, err = d.nextWakeDelay(ctx)
				if err != nil {
					delay = interval
				}
				continue
			}
		}
		if err := d.store.DeleteReportDump(ctx, item.ID); err != nil {
			log.Printf("report dump delete failed: %v", err)
			if d.runtimeState != nil {
				d.runtimeState.RecordDumpError(now, err.Error(), d.pendingCount(ctx))
			}
			delay = interval
			continue
		}
		if d.runtimeState != nil {
			pending := d.adjustPending(-1)
			if permanentlyFailed {
				d.runtimeState.RecordDumpError(now, "report permanently rejected by Telegram", pending)
			} else {
				d.runtimeState.RecordDumpSuccess(now, pending)
			}
		}
		delay, err = d.nextWakeDelay(ctx)
		if err != nil {
			log.Printf("report dump peek failed after delete: %v", err)
			delay = interval
		}
	}
}

func dumpValue(value string) string {
	value = strings.TrimSpace(value)
	if value == "" {
		return "nav zināms"
	}
	return value
}

func localizedModeLabel(mode string) string {
	switch strings.ToLower(strings.TrimSpace(mode)) {
	case "bus":
		return "autobuss"
	case "tram":
		return "tramvajs"
	case "trol":
		return "trolejbuss"
	case "minibus":
		return "mikroautobuss"
	case "seasonalbus":
		return "sezonas autobuss"
	case "suburbanbus":
		return "piepilsētas autobuss"
	default:
		return dumpValue(mode)
	}
}

func (d *DumpDispatcher) pendingCount(ctx context.Context) int {
	if d == nil || d.store == nil {
		return 0
	}
	d.pendingMu.Lock()
	if d.pendingLoaded {
		pending := d.pendingCached
		d.pendingMu.Unlock()
		return pending
	}
	d.pendingMu.Unlock()
	count, err := d.store.PendingReportDumpCount(ctx)
	if err != nil {
		return 0
	}
	d.pendingMu.Lock()
	d.pendingCached = count
	d.pendingLoaded = true
	d.pendingMu.Unlock()
	return count
}

func (d *DumpDispatcher) refreshPendingCount(ctx context.Context) int {
	if d == nil || d.store == nil {
		return 0
	}
	count, err := d.store.PendingReportDumpCount(ctx)
	if err != nil {
		d.pendingMu.Lock()
		defer d.pendingMu.Unlock()
		if d.pendingLoaded {
			return d.pendingCached
		}
		return 0
	}
	d.pendingMu.Lock()
	d.pendingCached = count
	d.pendingLoaded = true
	d.pendingMu.Unlock()
	return count
}

func (d *DumpDispatcher) refreshPending(ctx context.Context) {
	if d.runtimeState != nil {
		d.runtimeState.SetDumpPending(d.refreshPendingCount(ctx))
	}
}

func (d *DumpDispatcher) adjustPending(delta int) int {
	if d == nil {
		return 0
	}
	d.pendingMu.Lock()
	defer d.pendingMu.Unlock()
	if !d.pendingLoaded {
		d.pendingLoaded = true
	}
	d.pendingCached += delta
	if d.pendingCached < 0 {
		d.pendingCached = 0
	}
	return d.pendingCached
}

func (d *DumpDispatcher) wakeChannel() chan struct{} {
	if d == nil {
		return nil
	}
	d.pendingMu.Lock()
	defer d.pendingMu.Unlock()
	if d.wakeCh == nil {
		d.wakeCh = make(chan struct{}, 1)
	}
	return d.wakeCh
}

func (d *DumpDispatcher) Wake() {
	if d == nil {
		return
	}
	wakeCh := d.wakeChannel()
	if wakeCh == nil {
		return
	}
	select {
	case wakeCh <- struct{}{}:
	default:
	}
}

func (d *DumpDispatcher) nextWakeDelay(ctx context.Context) (time.Duration, error) {
	if d == nil || d.store == nil {
		return noDumpWakeDelay, nil
	}
	item, err := d.store.PeekNextReportDump(ctx)
	if err != nil {
		return 0, err
	}
	if item == nil {
		return 30 * time.Second, nil
	}
	delay := time.Until(item.NextAttemptAt)
	if delay < 0 {
		return 0, nil
	}
	return min(delay, 30*time.Second), nil
}

func reportDumpBackoff(attempts int) time.Duration {
	if attempts <= 1 {
		return time.Second
	}
	backoff := time.Second << min(attempts-1, 8)
	if backoff > 5*time.Minute {
		return 5 * time.Minute
	}
	return backoff
}

const noDumpWakeDelay time.Duration = -1

func resetDumpTimer(timer *time.Timer, delay time.Duration) {
	if timer == nil {
		return
	}
	if delay <= 0 {
		delay = time.Second
	}
	if !timer.Stop() {
		select {
		case <-timer.C:
		default:
		}
	}
	timer.Reset(delay)
}

func stopDumpTimer(timer *time.Timer) {
	if timer == nil {
		return
	}
	if !timer.Stop() {
		select {
		case <-timer.C:
		default:
		}
	}
}

func waitForDumpWake(ctx context.Context, timer *time.Timer, wakeCh <-chan struct{}, delay time.Duration) error {
	switch {
	case delay == 0:
		return nil
	case delay < 0:
		stopDumpTimer(timer)
		select {
		case <-ctx.Done():
			return ctx.Err()
		case <-wakeCh:
			return nil
		}
	default:
		resetDumpTimer(timer, delay)
		select {
		case <-ctx.Done():
			stopDumpTimer(timer)
			return ctx.Err()
		case <-timer.C:
			return nil
		case <-wakeCh:
			stopDumpTimer(timer)
			return nil
		}
	}
}

func ceilDumpDeadline(at time.Time) time.Time {
	if at.Nanosecond() == 0 {
		return at
	}
	return at.Truncate(time.Second).Add(time.Second)
}
