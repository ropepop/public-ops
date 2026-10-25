package main

import (
	"os"
	"path/filepath"
	"testing"
)

func TestInvalidFileSnapshotPreservesPublishedPolicy(t *testing.T) {
	path := filepath.Join(t.TempDir(), "policy")
	previous := []byte("previous executable policy\n")
	if err := os.WriteFile(path, previous, 0755); err != nil {
		t.Fatal(err)
	}
	payload := "invalid base64!"
	permissions := uint32(0755)
	code := attempt(func() { restore(path, snapshot{Kind: "file", Payload: &payload, Mode: &permissions}) })
	if code != "rollback_snapshot_invalid" {
		t.Fatalf("restore returned %q", code)
	}
	actual, err := os.ReadFile(path)
	if err != nil || string(actual) != string(previous) {
		t.Fatalf("failed restore changed published policy: %q %v", actual, err)
	}
	info, err := os.Stat(path)
	if err != nil || info.Mode().Perm() != 0755 {
		t.Fatalf("failed restore changed policy mode: %v %v", info, err)
	}
}
