package main

import (
	"os"
	"path/filepath"
	"strings"
	"testing"
)

func TestRejectUnsafeImagesWithoutChangingData(t *testing.T) {
	root := t.TempDir()
	original := filepath.Join(root, "existing.img")
	content := "existing data must survive rejection"
	if err := os.WriteFile(original, []byte(content), 0600); err != nil {
		t.Fatal(err)
	}
	link := filepath.Join(root, "linked.img")
	if err := os.Symlink(original, link); err != nil {
		t.Fatal(err)
	}
	sparse := filepath.Join(root, "sparse.img")
	if err := os.WriteFile(sparse, nil, 0600); err != nil {
		t.Fatal(err)
	}
	if err := os.Truncate(sparse, int64(size)); err != nil {
		t.Fatal(err)
	}

	// Isolate filesystem probing. The production check still measures the real
	// allocation on the sparse file and must reject it before opening it for use.
	probe := `#!/bin/sh
case "$3" in
  TYPE) echo ext4 ;;
  LABEL) echo ARBUZAS_QBT ;;
  *) exit 1 ;;
esac
`
	if err := os.WriteFile(filepath.Join(root, "blkid"), []byte(probe), 0700); err != nil {
		t.Fatal(err)
	}
	t.Setenv("PATH", root)
	for _, tc := range []struct{ path, reason string }{
		{filepath.Join(root, "missing"), "missing image"},
		{root, "not a regular non-symlink file"},
		{link, "not a regular non-symlink file"},
		{original, "refusing to resize or reformat"},
		{sparse, "refusing an uncapped backing file"},
	} {
		if err := image(tc.path); err == nil || !strings.Contains(err.Error(), tc.reason) {
			t.Errorf("image(%q) returned %v, want %q", tc.path, err, tc.reason)
		}
	}
	if data, err := os.ReadFile(original); err != nil || string(data) != content {
		t.Fatalf("existing image changed: %v", err)
	}
	if target, err := os.Readlink(link); err != nil || target != original {
		t.Fatalf("image symlink changed: %q, %v", target, err)
	}
	if info, err := os.Stat(sparse); err != nil || info.Size() != int64(size) {
		t.Fatalf("sparse image changed: %v", err)
	}
}
