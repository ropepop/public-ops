package main

import (
	"testing"
	"time"
)

func TestGTFSServiceClock(t *testing.T) {
	zone, err := time.LoadLocation("Europe/Riga")
	if err != nil {
		t.Fatal(err)
	}
	for _, test := range []struct{ date, clock, want string }{
		{"2026-10-10", "10:00:00", "2026-10-10T10:00:00+03:00"},
		{"2026-03-29", "10:00:00", "2026-03-29T10:00:00+03:00"},
		{"2026-10-25", "10:00:00", "2026-10-25T10:00:00+02:00"},
		{"2026-03-28", "28:00:00", "2026-03-29T05:00:00+03:00"},
		{"2026-10-24", "28:00:00", "2026-10-25T03:00:00+02:00"},
		{"2026-03-29", "25:00:00", "2026-03-30T01:00:00+03:00"},
		{"2026-10-25", "25:00:00", "2026-10-26T01:00:00+02:00"},
	} {
		date, err := time.Parse("2006-01-02", test.date)
		if err != nil {
			t.Fatal(err)
		}
		at, ok := gtfsTime(test.clock, date, zone)
		if !ok || at.Format(time.RFC3339) != test.want {
			t.Errorf("service %s at %s = %s, want %s", test.date, test.clock, at.Format(time.RFC3339), test.want)
		}
	}
}
