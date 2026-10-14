package main

import (
	"encoding/json"
	"fmt"
	"os"
	"os/signal"
	"strings"
	"syscall"
	"time"
)

func main() {
	signals := make(chan os.Signal, 1)
	signal.Notify(signals, os.Interrupt, syscall.SIGTERM)
	go func() {
		for range signals {
			interrupted.Store(true)
		}
	}()
	os.Exit(execute(os.Args[1:]))
}
func execute(argv []string) int {
	configPath, output, evidence, snapshot := "", "state/ticket-health-monitor/latest.json", "ops/evidence/ticket-health-monitor", ""
	check := false
	hasConfig, hasSnapshot := false, false
	arguments := []string{}
	for _, argument := range argv {
		key, value, found := strings.Cut(argument, "=")
		if found && strings.HasPrefix(key, "--") {
			arguments = append(arguments, key, value)
		} else {
			arguments = append(arguments, argument)
		}
	}
	for i := 0; i < len(arguments); i++ {
		flag := arguments[i]
		switch flag {
		case "--check-config":
			check = true
		case "--help", "-h":
			fmt.Println("Read-only, privacy-bounded Ticket health collector and evaluator.\n--config PATH [--output PATH] [--evidence-root PATH] [--check-config] [--evaluate-snapshot PATH]")
			return 0
		case "--config", "--output", "--evidence-root", "--evaluate-snapshot":
			if i+1 == len(arguments) {
				fmt.Fprintln(os.Stderr, "missing value for "+flag)
				return 2
			}
			i++
			path := arguments[i]
			switch flag {
			case "--config":
				configPath = path
				hasConfig = true
			case "--output":
				output = path
			case "--evidence-root":
				evidence = path
			default:
				snapshot = path
				hasSnapshot = true
			}
		default:
			fmt.Fprintln(os.Stderr, "unknown argument: "+flag)
			return 2
		}
	}
	if !hasConfig {
		fmt.Fprintln(os.Stderr, "ticket health monitor config error: --config is required")
		return 2
	}
	config, err := loadJSON(configPath)
	if err == nil {
		err = validateConfig(config)
	}
	if err != nil {
		fmt.Fprintln(os.Stderr, "ticket health monitor config error:", err)
		return 2
	}
	if check {
		if yes(config["enabled"]) {
			fmt.Println("Ticket health monitor configuration is valid and enabled.")
		} else {
			fmt.Println("Ticket health monitor configuration is valid and remains paused.")
		}
		return 0
	}
	if hasSnapshot {
		value, err := loadJSON(snapshot)
		if err != nil {
			fmt.Fprintln(os.Stderr, "ticket health monitor snapshot error:", err)
			return 1
		}
		verdict := evaluateSnapshot(value, config["thresholds"], config["standby_devices"])
		encoder := json.NewEncoder(os.Stdout)
		encoder.SetEscapeHTML(false)
		encoder.SetIndent("", "  ")
		if err := encoder.Encode(verdict); err != nil {
			return 1
		}
		if strings.HasPrefix(str(verdict["status"]), "healthy") {
			return 0
		}
		return 1
	}
	if !yes(config["enabled"]) {
		fmt.Println("Ticket health monitor is paused in product configuration; no probes or repairs were run.")
		return 3
	}
	started := time.Now()
	// Keep the same observation order and one owner per child process group.
	public := collectPublic(config["public"])
	host := collectHost(config)
	spacetime := collectSpacetime(config["spacetime"])
	pixel := collectPixel(config["pixel"])
	if interrupted.Load() {
		return 130
	}
	surfaces := object{"public": public, "host": host, "spacetime": spacetime, "pixel": pixel}
	report := evaluateSnapshot(surfaces, config["thresholds"], config["standby_devices"])
	report["timestamp"] = time.Now().UTC().Format("2006-01-02T15:04:05Z")
	report["monitor_version"] = version
	report["actions"] = []any{}
	report["checked_surfaces"] = surfaces
	report["repair_attempted"] = false
	report["repair_result"] = "disabled"
	report["no_browser_profile_changes"] = true
	report["duration_millis"] = time.Since(started).Milliseconds()
	if err := writeReport(report, output, evidence, int(asInt(get(config, "reporting", "max_degraded_evidence_reports"), 0))); err != nil {
		fmt.Fprintln(os.Stderr, "ticket health monitor report error:", err)
		return 1
	}
	fmt.Printf("Ticket health: %s (%s)\n", str(report["status"]), str(report["viewer_mode"]))
	if strings.HasPrefix(str(report["status"]), "healthy") {
		return 0
	}
	return 1
}
