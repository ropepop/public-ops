package chatanalyzer

import (
	"testing"
	"time"

	"satiksmebot/internal/config"
)

func TestProcessingWindowOpensAtConfiguredRigaClockTime(t *testing.T) {
	zone, err := time.LoadLocation("Europe/Riga")
	if err != nil {
		t.Fatal(err)
	}
	settings := Settings{Zone: zone, Options: config.Config{
		SatiksmeChatAnalyzerProcessStartMinute: 330,
		SatiksmeChatAnalyzerProcessEndMinute:   60,
		SatiksmeChatAnalyzerProcessInterval:    5 * time.Minute,
	}}
	for _, row := range [][2]string{
		{"2026-10-24T00:00:00Z", "2026-10-24T02:30:00Z"},
		{"2026-10-25T00:00:00Z", "2026-10-25T03:30:00Z"},
		{"2026-03-29T00:00:00Z", "2026-03-29T02:30:00Z"},
	} {
		now, err := time.Parse(time.RFC3339, row[0])
		if err != nil {
			t.Fatal(err)
		}
		opening, err := time.Parse(time.RFC3339, row[1])
		if err != nil {
			t.Fatal(err)
		}
		for _, got := range []time.Time{settings.Scheduled(now), settings.WindowOpen(now), settings.WindowOpen(opening)} {
			if !got.Equal(opening) {
				t.Fatalf("%s: opening = %s, want %s", row[0], got, opening)
			}
		}
	}
}
