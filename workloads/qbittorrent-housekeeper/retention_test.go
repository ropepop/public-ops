package main

import (
	"context"
	"encoding/json"
	"net/http"
	"net/http/httptest"
	"testing"
	"time"
)

func TestRetentionDeletesOnlyEligiblePayload(t *testing.T) {
	now := time.Now()
	root := t.TempDir()
	cfg := config{downloadPath: root, softCap: 1 << 30, minRatio: 1, minAge: 24 * time.Hour}
	original := torrent{Size: 12, Completed: 12, Progress: 1, Ratio: 2, State: "uploading",
		SavePath: root, CompletionOn: now.Add(-48 * time.Hour).Unix()}
	var torrents []torrent
	for _, name := range []string{"eligible", "kept", "young", "low-ratio", "outside", "unfinished"} {
		item := original
		item.Hash = name
		switch name {
		case "kept":
			item.Tags = keepTag
		case "young":
			item.CompletionOn = now.Unix()
		case "low-ratio":
			item.Ratio = 0.5
		case "outside":
			item.DownloadPath = root + "-other"
		case "unfinished":
			item.AmountLeft = 1
		}
		torrents = append(torrents, item)
	}
	var deleted []string
	apiServer := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		switch r.URL.Path {
		case "/api/v2/torrents/info":
			json.NewEncoder(w).Encode(torrents)
		case "/api/v2/torrents/delete":
			if r.Method != http.MethodPost || r.FormValue("deleteFiles") != "true" {
				t.Error("Expected a payload deletion request")
			}
			deleted = append(deleted, r.FormValue("hashes"))
		default:
			http.NotFound(w, r)
		}
	}))
	defer apiServer.Close()
	client, err := newAPI(apiServer.URL, "", "", 2*time.Second)
	if err != nil {
		t.Fatal(err)
	}
	result, err := reconcile(context.Background(), client, cfg, now)
	if err != nil || result.DeletionsRequested != 1 || len(deleted) != 1 || deleted[0] != "eligible" {
		t.Fatalf("Retention requested %v, status count %d, error %v", deleted, result.DeletionsRequested, err)
	}
}
