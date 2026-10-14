package main

import (
	"os"
	"path/filepath"
	"strings"
	"testing"
)

func escapedMount(path string) string {
	return strings.NewReplacer("\\", "\\134", " ", "\\040", "\t", "\\011", "\n", "\\012").Replace(path)
}
func mountLine(device, root, destination string) string {
	return "1 0 " + device + " " + escapedMount(root) + " " + escapedMount(destination) + " rw - ext4 /dev/fixture rw\n"
}
func mountFixture(t *testing.T) (string, string, string, []string) {
	t.Helper()
	base := t.TempDir()
	releases := filepath.Join(base, "host space/releases")
	suffix := []string{"config\twith\\escape\n"}
	actual := filepath.Join(releases, "old", suffix[0])
	if err := os.MkdirAll(filepath.Dir(actual), 0755); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(actual, []byte("retained"), 0644); err != nil {
		t.Fatal(err)
	}
	processRoot := filepath.Join(base, "process")
	if err := os.MkdirAll(filepath.Join(processRoot, "app"), 0755); err != nil {
		t.Fatal(err)
	}
	if err := os.Link(actual, filepath.Join(processRoot, "app/config")); err != nil {
		t.Fatal(err)
	}
	return releases, actual, processRoot, suffix
}
func deniedMount(t *testing.T, container, host, destination string, suffix []string, releases, processRoot string) {
	t.Helper()
	defer func() {
		if r := recover(); r == nil {
			t.Error("unproved bind was accepted")
		} else if _, ok := r.(runError); !ok {
			panic(r)
		}
	}()
	mountedRelease(container, host, destination, suffix, releases, processRoot)
}
func TestRetainedMountIdentityAcrossHostFilesystemsAndReplacement(t *testing.T) {
	releases, actual, processRoot, suffix := mountFixture(t)
	destination := "/app/config"
	container := mountLine("8:2", "/releases/old/"+suffix[0], destination)
	host := mountLine("8:2", "/", filepath.Dir(releases))
	if got := mountedRelease(container, host, destination, suffix, releases, processRoot); got != "old" {
		t.Fatal(got)
	}
	if got := mountedRelease(mountLine("8:1", actual, destination), mountLine("8:1", "/", "/"), destination, suffix, releases, processRoot); got != "old" {
		t.Fatal(got)
	}
	if got := mountedRelease(mountLine("8:1", actual, "//app/config"), mountLine("8:1", "/", "/"), "//app/config", suffix, releases, processRoot); got != "old" {
		t.Fatal(got)
	}
	if err := os.Rename(actual, actual+".unlinked"); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(actual, []byte("replacement"), 0644); err != nil {
		t.Fatal(err)
	}
	deniedMount(t, container, host, destination, suffix, releases, processRoot)
	if err := os.Remove(actual); err != nil {
		t.Fatal(err)
	}
	deniedMount(t, container, host, destination, suffix, releases, processRoot)
}
func TestUnprovedMountInformationNeverSelectsARelease(t *testing.T) {
	releases, actual, processRoot, suffix := mountFixture(t)
	destination := "/app/config"
	valid := mountLine("8:1", actual, destination)
	host := mountLine("8:1", "/", "/")
	for _, c := range []struct {
		container, host string
		suffix          []string
	}{{"", host, suffix}, {valid + valid, host, suffix}, {valid, mountLine("8:2", "/", "/"), suffix}, {valid, host, []string{"wrong"}}, {mountLine("8:1", "/outside/config", destination), host, suffix}, {valid, "malformed\n", suffix}, {strings.ReplaceAll(valid, destination, destination+"\\099"), host, suffix}, {valid, mountLine("8:1", filepath.Join(releases, "old-other"), t.TempDir()), suffix}, {valid, host + mountLine("8:1", actual, filepath.Join(releases, "other/config")), suffix}} {
		deniedMount(t, c.container, c.host, destination, c.suffix, releases, processRoot)
	}
}
func TestSelectedReleaseRemovalRequiresDirectoryRoot(t *testing.T) {
	base := t.TempDir()
	selected := filepath.Join(base, "selected")
	if err := os.WriteFile(selected, []byte("replacement file"), 0644); err != nil {
		t.Fatal(err)
	}
	if err := removeDirectory(selected); err == nil {
		t.Fatal("regular replacement accepted")
	}
	if b, err := os.ReadFile(selected); err != nil || string(b) != "replacement file" {
		t.Fatal("regular replacement was removed", err)
	}
	if err := os.Remove(selected); err != nil {
		t.Fatal(err)
	}
	if err := os.Mkdir(selected, 0755); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(filepath.Join(selected, "inside"), []byte("owned"), 0644); err != nil {
		t.Fatal(err)
	}
	outside := filepath.Join(base, "outside")
	if err := os.Mkdir(outside, 0755); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(filepath.Join(outside, "sentinel"), []byte("preserved"), 0644); err != nil {
		t.Fatal(err)
	}
	if err := os.Symlink(outside, filepath.Join(selected, "link")); err != nil {
		t.Fatal(err)
	}
	if err := removeDirectory(selected); err != nil {
		t.Fatal(err)
	}
	if _, err := os.Lstat(selected); !os.IsNotExist(err) {
		t.Fatal("selected root remains", err)
	}
	if b, err := os.ReadFile(filepath.Join(outside, "sentinel")); err != nil || string(b) != "preserved" {
		t.Fatal("outside target changed", err)
	}
	if err := os.Symlink(outside, selected); err != nil {
		t.Fatal(err)
	}
	if err := removeDirectory(selected); err != nil {
		t.Fatal(err)
	}
	if b, err := os.ReadFile(filepath.Join(outside, "sentinel")); err != nil || string(b) != "preserved" {
		t.Fatal("root symlink target changed", err)
	}
	// Replace a previously checked directory immediately before the final kernel mutation.
	if err := os.Mkdir(selected, 0755); err != nil {
		t.Fatal(err)
	}
	parent, err := os.Open(base)
	if err != nil {
		t.Fatal(err)
	}
	defer parent.Close()
	if err := os.Rename(selected, selected+"-moved"); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(selected, []byte("late replacement"), 0644); err != nil {
		t.Fatal(err)
	}
	if err := unlinkDirectory(int(parent.Fd()), "selected"); err == nil {
		t.Fatal("final mutation accepted a regular replacement")
	}
	if b, err := os.ReadFile(selected); err != nil || string(b) != "late replacement" {
		t.Fatal("late replacement removed", err)
	}
}
