package main

import (
	"errors"
	"fmt"
	"os"
	"os/signal"
	"runtime"
	"strings"
	"syscall"
	"unicode/utf8"

	"github.com/exampleowner/ops/tools/example.invalid/internal/configutil"
)

var managed = []string{"ARBUZAS_QBITTORRENT_PUID", "ARBUZAS_QBITTORRENT_PGID", "ARBUZAS_JELLYFIN_PUID", "ARBUZAS_JELLYFIN_PGID"}

func run(args []string) error {
	if len(args) != 3 {
		return errors.New("usage: arbuzas-release-env PATH UID GID")
	}
	path := args[0]
	info, err := os.Lstat(path)
	if err != nil {
		return err
	}
	if !info.Mode().IsRegular() {
		return fmt.Errorf("refusing non-regular release env: %s", path)
	}
	if !utf8.ValidString(args[1]) {
		return errors.New("invalid UID text")
	}
	if !utf8.ValidString(args[2]) {
		return errors.New("invalid GID text")
	}
	text, err := configutil.ReadText(path)
	if err != nil {
		return err
	}
	text = strings.ReplaceAll(text, "\r\n", "\n")
	var output strings.Builder
	start := 0
	line := func(s string) {
		key, _, _ := strings.Cut(s, "=")
		for _, managedKey := range managed {
			if key == managedKey {
				return
			}
		}
		output.WriteString(s)
		output.WriteByte('\n')
	}
	for i, c := range text {
		if strings.ContainsRune("\n\r\v\f\x1c\x1d\x1e\u0085\u2028\u2029", c) {
			line(text[start:i])
			start = i + utf8.RuneLen(c)
		}
	}
	if start < len(text) {
		line(text[start:])
	}
	for i, key := range managed {
		fmt.Fprintf(&output, "%s=%s\n", key, args[1+i%2])
	}
	mode := info.Mode() &^ os.ModeSetuid
	if runtime.GOOS != "linux" || mode&0o010 != 0 {
		mode &^= os.ModeSetgid
	}
	metadata := info.Sys().(*syscall.Stat_t)
	owner := [2]int{int(metadata.Uid), int(metadata.Gid)}
	return configutil.AtomicWrite(path, []byte(output.String()), &mode, &owner)
}

func main() {
	args := os.Args[1:]
	if len(args) > 0 && (args[0] == "--help" || args[0] == "-h") {
		fmt.Println("Usage: arbuzas-release-env PATH UID GID")
		return
	}
	signal.Ignore(syscall.SIGXFSZ)
	if err := run(args); err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
}
