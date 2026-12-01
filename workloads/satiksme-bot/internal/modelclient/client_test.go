package modelclient_test

import (
	"context"
	"net/http"
	"net/http/httptest"
	"sync/atomic"
	"testing"

	"satiksmebot/internal/config"
	"satiksmebot/internal/modelclient"
)

func TestRedirectDoesNotRepeatPostOrForwardKey(t *testing.T) {
	var received atomic.Int32
	target := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) { received.Add(1) }))
	defer target.Close()
	origin := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		w.Header().Set("Location", target.URL)
		w.WriteHeader(307)
	}))
	defer origin.Close()
	original := &http.Client{CheckRedirect: func(*http.Request, []*http.Request) error { return nil }}
	c := modelclient.New(config.Config{SatiksmeChatAnalyzerModelProvider: "openai", SatiksmeChatAnalyzerModelName: "fixed", SatiksmeChatAnalyzerModelBaseURL: origin.URL, SatiksmeChatAnalyzerModelAPIKey: "synthetic-key"}, original, modelclient.NetworkOptions{})
	ctx, cancel, j := c.NewJob(context.Background(), modelclient.Run{})
	defer cancel()
	_, e := j.Post(ctx, "parse", "fixed", []byte(`{"model":"fixed"}`), 1024)
	if e == nil || e.Status != 307 || received.Load() != 0 || len(j.Trace.Calls) != 1 {
		t.Fatalf("redirect escaped one POST: error=%v target=%d trace=%+v", e, received.Load(), j.Trace)
	}
	if original.CheckRedirect(nil, nil) != nil {
		t.Fatal("caller client changed")
	}
}
