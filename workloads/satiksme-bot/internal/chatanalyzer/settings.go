package chatanalyzer

import (
	"math"
	"time"

	"satiksmebot/internal/config"
	"satiksmebot/internal/store"
)

type Settings struct {
	Options config.Config
	Zone    *time.Location
}

func (s Settings) RetryDelay(attempt int64) time.Duration {
	if attempt <= 0 {
		return 0
	}
	delay := s.Options.SatiksmeChatAnalyzerRetryBaseDelay
	maximum := s.Options.SatiksmeChatAnalyzerRetryMaxDelay
	for i := int64(1); i < attempt; i++ {
		if delay > time.Duration(math.MaxInt64)/2 {
			delay = time.Duration(math.MaxInt64)
		} else {
			delay *= 2
		}
		if delay >= maximum {
			return maximum
		}
	}
	if delay > maximum {
		return maximum
	}
	return delay
}

func (s Settings) Ready(item store.ChatAnalyzerMessage, now time.Time) bool {
	attempts := messageProcessingAttempts(item)
	return attempts <= 0 || item.ProcessedAt.IsZero() || !now.Before(item.ProcessedAt.Add(s.RetryDelay(attempts)))
}

func (s Settings) Throttled(candidate, last time.Time) time.Time {
	if candidate.IsZero() {
		return candidate
	}
	next := candidate.UTC()
	if !last.IsZero() {
		minimum := last.UTC().Add(s.Options.SatiksmeChatAnalyzerProcessInterval)
		if next.Before(minimum) {
			next = minimum
		}
	}
	if open := s.WindowOpen(next); next.Before(open) {
		next = open
	}
	return next
}

func (s Settings) clockOnDay(now time.Time, minute int) time.Time {
	y, m, d := now.In(s.Zone).Date()
	return time.Date(y, m, d, minute/60, minute%60, 0, 0, s.Zone)
}

func scheduledProcessCandidate(local, start, end time.Time, interval time.Duration) (time.Time, bool) {
	if local.Before(start) || local.After(end) {
		return time.Time{}, false
	}
	next := start.Add((local.Sub(start) / interval) * interval)
	if next.Before(local) {
		next = next.Add(interval)
	}
	return next, !next.After(end)
}

func (s Settings) Scheduled(now time.Time) time.Time {
	local := now.In(s.Zone)
	start := s.clockOnDay(now, s.Options.SatiksmeChatAnalyzerProcessStartMinute)
	end := s.clockOnDay(now, s.Options.SatiksmeChatAnalyzerProcessEndMinute)
	if s.Options.SatiksmeChatAnalyzerProcessEndMinute > s.Options.SatiksmeChatAnalyzerProcessStartMinute {
		if local.Before(start) {
			return start.UTC()
		}
		if next, ok := scheduledProcessCandidate(local, start, end, s.Options.SatiksmeChatAnalyzerProcessInterval); ok {
			return next.UTC()
		}
		return start.AddDate(0, 0, 1).UTC()
	}
	if !local.After(end) {
		if next, ok := scheduledProcessCandidate(local, start.AddDate(0, 0, -1), end, s.Options.SatiksmeChatAnalyzerProcessInterval); ok {
			return next.UTC()
		}
	}
	if local.Before(start) {
		return start.UTC()
	}
	if next, ok := scheduledProcessCandidate(local, start, end.AddDate(0, 0, 1), s.Options.SatiksmeChatAnalyzerProcessInterval); ok {
		return next.UTC()
	}
	return start.AddDate(0, 0, 1).UTC()
}

func (s Settings) WindowOpen(now time.Time) time.Time {
	local := now.In(s.Zone)
	start := s.clockOnDay(now, s.Options.SatiksmeChatAnalyzerProcessStartMinute)
	end := s.clockOnDay(now, s.Options.SatiksmeChatAnalyzerProcessEndMinute)
	if s.Options.SatiksmeChatAnalyzerProcessEndMinute > s.Options.SatiksmeChatAnalyzerProcessStartMinute {
		if local.Before(start) {
			return start.UTC()
		}
		if !local.After(end) {
			return now.UTC()
		}
		return start.AddDate(0, 0, 1).UTC()
	}
	if !local.After(end) || !local.Before(start) {
		return now.UTC()
	}
	return start.UTC()
}

func (s Settings) Delay(now, collect, process, retry time.Time) time.Duration {
	var next time.Time
	for _, at := range []time.Time{collect, process, retry} {
		if !at.IsZero() && (next.IsZero() || at.Before(next)) {
			next = at
		}
	}
	if next.IsZero() {
		next = now
	}
	delay := next.Sub(now)
	if delay <= 0 {
		return time.Second
	}
	if delay > s.Options.SatiksmeChatAnalyzerPollInterval {
		return s.Options.SatiksmeChatAnalyzerPollInterval
	}
	return delay
}
