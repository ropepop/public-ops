package phone

import (
	"context"
	"net/http"
	"net/http/httptest"
	"sync/atomic"
	"testing"
	"time"

	"github.com/coder/websocket"
)

func TestRelayRedialsEstablishedSocketBeforeBackingOffFailedDial(t *testing.T) {
	ctx, cancel := context.WithTimeout(context.Background(), 15*time.Second)
	defer cancel()
	established, disconnect := context.WithCancel(ctx)
	defer disconnect()
	dials := make(chan time.Time, 4)
	var attempts atomic.Int32
	server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, req *http.Request) {
		select {
		case dials <- time.Now():
		case <-ctx.Done():
			return
		}
		if attempts.Add(1) != 1 {
			http.Error(w, "test backend unavailable", http.StatusServiceUnavailable)
			return
		}
		socket, err := websocket.Accept(w, req, nil)
		if err != nil {
			return
		}
		defer socket.CloseNow()
		for {
			if _, _, err := socket.Read(established); err != nil {
				return
			}
		}
	}))
	defer server.Close()
	relay := NewRelay(RelayConfig{
		BaseURL: server.URL, RequestTimeout: time.Second,
		ReconnectMinDelay: time.Second, ReconnectMaxDelay: 2 * time.Second,
	})
	defer func() {
		relay.Close()
		relay.Wait(ctx)
	}()
	relay.AddViewer()
	nextDial := func() time.Time {
		t.Helper()
		select {
		case at := <-dials:
			return at
		case <-ctx.Done():
			t.Fatal("expected private socket dial")
			return time.Time{}
		}
	}
	nextDial()
	// Let the real transport cross the established-connection threshold.
	select {
	case <-time.After(10100 * time.Millisecond):
	case <-ctx.Done():
		t.Fatal("private socket test expired before disconnect")
	}
	dropped := time.Now()
	disconnect()
	second := nextDial()
	redial := second.Sub(dropped)
	if redial >= 450*time.Millisecond {
		t.Fatalf("redial of established private socket waited %v", redial)
	}
	t.Logf("established private socket redial: %v", redial)
	third := nextDial()
	if delay := third.Sub(second); delay < 500*time.Millisecond {
		t.Fatalf("failed private dial retried without backoff in %v", delay)
	}
}
