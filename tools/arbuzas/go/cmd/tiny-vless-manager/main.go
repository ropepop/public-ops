package main

import (
	"fmt"
	"os"
	"path/filepath"
	"strconv"
	"strings"
	"syscall"
)

type args struct {
	action, source string
	port           int64
	level          string
	deferRollback  bool
}

func usage() {
	fmt.Fprintln(os.Stderr, "usage: tiny-vless-manager {adopt,deploy,validate,rollback,abort,commit} [--source-dir PATH] [--clearnet-port PORT] [--level {fast,standard,full}] [--defer-rollback]")
	os.Exit(2)
}

const optionsHelp = "Options: --source-dir PATH, --clearnet-port PORT (default 18081), validate --level fast|standard|full, deploy --defer-rollback"

func parseArgs() args {
	words := os.Args[1:]
	if len(words) == 0 {
		usage()
	}
	action := words[0]
	if action == "--help" || action == "-h" {
		fmt.Println("Manage the Tiny VLESS component without exposing private configuration.\nActions: adopt deploy validate rollback abort commit\n" + optionsHelp)
		os.Exit(0)
	}
	if action != "adopt" && action != "deploy" && action != "validate" && action != "rollback" && action != "abort" && action != "commit" {
		usage()
	}
	source := "."
	if path, err := os.Executable(); err == nil {
		valid := true
		for i := 0; i < 3; i++ {
			if path == "/" || path == "." {
				valid = false
				break
			}
			path = filepath.Dir(path)
		}
		if valid {
			source = filepath.Join(path, "infra/example.invalid/tiny-vless")
		}
	}
	a := args{action: action, source: source, port: 18081, level: "standard"}
	for i := 1; i < len(words); i++ {
		word := words[i]
		if word == "--help" || word == "-h" {
			fmt.Println(optionsHelp)
			os.Exit(0)
		}
		key, value, inline := strings.Cut(word, "=")
		if key == "--defer-rollback" && a.action == "deploy" && !inline {
			a.deferRollback = true
			continue
		}
		if !inline {
			i++
			if i >= len(words) {
				usage()
			}
			value = words[i]
			if strings.HasPrefix(value, "-") {
				_, err := strconv.ParseInt(value, 10, 64)
				if key != "--clearnet-port" || err != nil {
					usage()
				}
			}
		}
		switch key {
		case "--source-dir":
			a.source = value
		case "--clearnet-port":
			port, err := strconv.ParseInt(value, 10, 64)
			if err != nil {
				usage()
			}
			a.port = port
		case "--level":
			if action != "validate" || (value != "fast" && value != "standard" && value != "full") {
				usage()
			}
			a.level = value
		default:
			usage()
		}
	}
	return a
}
func execute(a args) {
	require(a.port >= 1 && a.port <= 65535, "clearnet_port_invalid")
	source, err := canonical(a.source)
	checked(err)
	const lockPath = "/run/lock/arbuzas-tiny-vless.lock"
	checked(os.MkdirAll(filepath.Dir(lockPath), 0777))
	lock, err := os.OpenFile(lockPath, os.O_RDWR|os.O_CREATE, 0600)
	checked(err)
	defer lock.Close()
	mode(lockPath, 0600)
	checked(syscall.Flock(int(lock.Fd()), syscall.LOCK_EX))
	switch a.action {
	case "adopt":
		adopt(source)
	case "deploy":
		deploy(source, uint16(a.port), a.deferRollback)
	case "validate":
		validateAction(source, a.level, uint16(a.port))
	case "rollback":
		requireRoot()
		rollback()
		printLine("tiny_vless_rolled_back=true\npending_rollback_cleared=true")
	case "commit":
		requireRoot()
		loadPending()
		clearPending()
		printLine("tiny_vless_committed=true\npending_rollback_cleared=true")
	case "abort":
		requireRoot()
		applied := false
		if regular(pendingPath) {
			rollback()
			applied = true
		} else {
			require(!exists(pendingPath), "pending_rollback_invalid")
		}
		printLine("tiny_vless_aborted=true\nrollback_applied=%t", applied)
	default:
		panic(failure("action_invalid"))
	}
}
func main() {
	a := parseArgs()
	code := attempt(func() { execute(a) })
	if code != "" {
		fmt.Fprintf(os.Stderr, "tiny_vless_%s=false error=%s\n", a.action, code)
		os.Exit(1)
	}
}
