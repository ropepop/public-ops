package main

import (
	"os"
	"path/filepath"
	"strings"
	"testing"
)

func need(t *testing.T, err error) {
	t.Helper()
	if err != nil {
		t.Fatal(err)
	}
}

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
	need(t, os.MkdirAll(filepath.Dir(actual), 0755))
	need(t, os.WriteFile(actual, []byte("retained"), 0644))
	processRoot := filepath.Join(base, "process")
	need(t, os.MkdirAll(filepath.Join(processRoot, "app"), 0755))
	need(t, os.Link(actual, filepath.Join(processRoot, "app/config")))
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
	need(t, os.Rename(actual, actual+".unlinked"))
	need(t, os.WriteFile(actual, []byte("replacement"), 0644))
	deniedMount(t, container, host, destination, suffix, releases, processRoot)
	need(t, os.Remove(actual))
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
	}{
		{"", host, suffix},
		{valid + valid, host, suffix},
		{valid, mountLine("8:2", "/", "/"), suffix},
		{valid, host, []string{"wrong"}},
		{mountLine("8:1", "/outside/config", destination), host, suffix},
		{valid, "malformed\n", suffix},
	} {
		deniedMount(t, c.container, c.host, destination, c.suffix, releases, processRoot)
	}
}
func TestSelectedReleaseRemovalPreservesOutsideTargetsAndReplacement(t *testing.T) {
	base := t.TempDir()
	selected := filepath.Join(base, "selected")
	outside := filepath.Join(base, "outside")
	need(t, os.Mkdir(outside, 0755))
	sentinel := filepath.Join(outside, "sentinel")
	need(t, os.WriteFile(sentinel, []byte("preserved"), 0644))
	need(t, os.Mkdir(selected, 0755))
	need(t, os.Symlink(outside, filepath.Join(selected, "inside")))
	need(t, removeDirectory(selected))
	need(t, os.Symlink(outside, selected))
	need(t, removeDirectory(selected))
	if data, err := os.ReadFile(sentinel); err != nil || string(data) != "preserved" {
		t.Fatal("cleanup followed a symlink outside the selected release", err)
	}

	need(t, os.Mkdir(selected, 0755))
	parent, err := os.Open(base)
	need(t, err)
	defer parent.Close()
	need(t, os.Rename(selected, selected+"-moved"))
	need(t, os.WriteFile(selected, []byte("late replacement"), 0644))
	if removeDirectory(selected) == nil || unlinkDirectory(int(parent.Fd()), "selected") == nil {
		t.Fatal("cleanup accepted a replacement regular file")
	}
	if data, err := os.ReadFile(selected); err != nil || string(data) != "late replacement" {
		t.Fatal("cleanup removed the replacement file", err)
	}
}
