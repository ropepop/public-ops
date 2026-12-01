package main

import (
	"errors"
	"fmt"
	"os"
	"os/user"
	"path/filepath"
	"regexp"
	"strings"
	"syscall"

	"github.com/exampleowner/ops/tools/example.invalid/internal/configutil"
)

func resolve(path string, links int) (string, error) {
	if links > 40 {
		return "", errors.New("symlink loop in config path")
	}
	if !filepath.IsAbs(path) {
		cwd, err := os.Getwd()
		if err != nil {
			return "", err
		}
		path = cwd + "/" + path
	}
	resolved := "/"
	for _, part := range strings.Split(path, "/") {
		if part == "" || part == "." {
			continue
		}
		if part == ".." {
			resolved = filepath.Dir(resolved)
			continue
		}
		resolved = filepath.Join(resolved, part)
		if info, err := os.Lstat(resolved); err == nil && info.Mode()&os.ModeSymlink != 0 {
			target, err := os.Readlink(resolved)
			if err != nil {
				return "", err
			}
			if !filepath.IsAbs(target) {
				target = filepath.Dir(resolved) + "/" + target
			}
			resolved, err = resolve(target, links+1)
			if err != nil {
				return "", err
			}
		}
	}
	return resolved, nil
}

func expand(path string) (string, error) {
	if strings.HasPrefix(path, "~") {
		name, suffix, _ := strings.Cut(path[1:], "/")
		home := ""
		if name == "" {
			var ok bool
			home, ok = os.LookupEnv("HOME")
			if !ok {
				return "", errors.New("cannot determine home directory")
			}
		} else {
			entry, err := user.Lookup(name)
			if err != nil {
				return "", errors.New("cannot determine home directory")
			}
			home = entry.HomeDir
		}
		path = home
		if suffix != "" {
			path += "/" + suffix
		}
	}
	return resolve(path, 0)
}

func usageError(message string) { fmt.Fprintln(os.Stderr, message); os.Exit(2) }

func run(args []string) error {
	options := map[string]string{}
	negative := regexp.MustCompile(`^-\p{Nd}+$|^-\p{Nd}*\.\p{Nd}+$`)
	for i := 0; i < len(args); i++ {
		arg := args[i]
		if arg == "-h" || arg == "--help" {
			fmt.Println("Render an example.invalid Cloudflare tunnel config.\n--credentials-file PATH --hostname HOST --upstream URL --out PATH")
			return nil
		}
		flag, value, inline := strings.Cut(arg, "=")
		if flag != "--credentials-file" && flag != "--hostname" && flag != "--upstream" && flag != "--out" {
			usageError("unrecognized argument: " + arg)
		}
		if !inline {
			i++
			if i == len(args) {
				usageError(flag + " requires a value")
			}
			value = args[i]
			if value != "-" && strings.HasPrefix(value, "-") && !negative.MatchString(value) {
				usageError(flag + " requires a value")
			}
		}
		options[flag] = value
	}
	for _, flag := range []string{"--credentials-file", "--hostname", "--upstream", "--out"} {
		if _, ok := options[flag]; !ok {
			usageError(flag + " is required")
		}
	}
	credentials, err := expand(options["--credentials-file"])
	if err != nil {
		return err
	}
	out, err := expand(options["--out"])
	if err != nil {
		return err
	}
	text, err := configutil.ReadText(credentials)
	if err != nil {
		return err
	}
	payload, err := configutil.DecodeJSON([]byte(text))
	if err != nil {
		return errors.New("invalid tunnel credentials JSON")
	}
	object, ok := payload.(map[string]any)
	if !ok {
		return errors.New("tunnel credentials must contain a JSON object")
	}
	id := object["TunnelID"]
	if !configutil.Truth(id) {
		id = object["tunnelID"]
	}
	idText := ""
	if configutil.Truth(id) {
		idText = configutil.Trim(configutil.PythonString(id, false))
	}
	if idText == "" {
		return fmt.Errorf("missing TunnelID in %s", credentials)
	}
	text = "tunnel: " + idText + "\ncredentials-file: /run/example.invalid/cloudflared/credentials.json\ningress:\n  - hostname: " + configutil.Trim(options["--hostname"]) + "\n    service: " + configutil.Trim(options["--upstream"]) + "\n  - service: http_status:404\n"
	if err := os.MkdirAll(filepath.Dir(out), 0o777); err != nil {
		return err
	}
	var mode *os.FileMode
	var owner *[2]int
	if info, err := os.Stat(out); err == nil {
		file, err := os.OpenFile(out, os.O_WRONLY, 0)
		if err != nil {
			return err
		}
		file.Close()
		m := info.Mode()
		mode = &m
		metadata := info.Sys().(*syscall.Stat_t)
		o := [2]int{int(metadata.Uid), int(metadata.Gid)}
		owner = &o
	} else if !os.IsNotExist(err) {
		return err
	}
	return configutil.AtomicWrite(out, []byte(text), mode, owner)
}

func main() {
	if err := run(os.Args[1:]); err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
}
