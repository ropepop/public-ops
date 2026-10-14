package web

import (
	"bytes"
	"context"
	"fmt"
	"os"
	"os/exec"
	osSignal "os/signal"
	"slices"
	"strconv"
	"strings"
	"syscall"
	"time"
)

func reportSetting(names []string, fallback string) string {
	for _, name := range names {
		if value := os.Getenv(name); value != "" {
			return value
		}
	}
	return fallback
}
func reportQuote(value string) string { return strings.ReplaceAll(value, "'", "''") }
func reportSince(name string, age time.Duration) string {
	return reportSetting([]string{name}, time.Now().UTC().Add(-age).Format(time.RFC3339))
}
func reportSQL(server, database, query string) (int, []byte, bool) {
	ctx, cancel := context.WithCancel(context.Background())
	defer cancel()
	signals := make(chan os.Signal, 1)
	osSignal.Notify(signals, os.Interrupt, syscall.SIGTERM)
	defer osSignal.Stop(signals)
	command := exec.CommandContext(ctx, "spacetime", "sql", "-s", server, database, query)
	command.SysProcAttr = &syscall.SysProcAttr{Setpgid: true}
	command.Cancel = func() error {
		if command.Process == nil {
			return nil
		}
		return syscall.Kill(-command.Process.Pid, syscall.SIGKILL)
	}
	command.WaitDelay = time.Second
	var stdout bytes.Buffer
	command.Stdout, command.Stderr = &stdout, os.Stderr
	if err := command.Start(); err != nil {
		fmt.Fprintln(os.Stderr, "ticket report: spacetime:", err)
		code := 1
		if os.IsNotExist(err) {
			code = 127
		} else if os.IsPermission(err) {
			code = 126
		}
		return code, nil, false
	}
	done := make(chan error, 1)
	go func() { done <- command.Wait() }()
	interrupted, code := false, 0
	select {
	case err := <-done:
		if err != nil {
			code = 1
			if command.ProcessState != nil {
				code = command.ProcessState.ExitCode()
				if code < 0 {
					if status, ok := command.ProcessState.Sys().(syscall.WaitStatus); ok {
						code = 128 + int(status.Signal())
					}
				}
			}
		}
	case sig := <-signals:
		interrupted = true
		code = 143
		if sig == os.Interrupt {
			code = 130
		}
		cancel()
		<-done
	}
	return code, stdout.Bytes(), interrupted
}
func RunReport(action string, args []string) int {
	if action == "activation-report" && len(args) > 0 && (args[0] == "--help" || args[0] == "-h") {
		program := reportSetting([]string{"TICKET_REPORT_PROGRAM"}, "report-activation-ledger.sh")
		fmt.Printf("Usage: %s\nReports trailing 30-day activation aggregates for one logical Ticket lane.\nSet TICKET_REMOTE_SPACETIME_HOST, TICKET_REMOTE_SPACETIME_DATABASE, TICKET_REMOTE_TICKET_ID, or ACTIVATION_REPORT_SINCE to override defaults.\n", program)
		return 0
	}
	server := reportSetting([]string{"TICKET_REMOTE_SPACETIME_HOST", "SPACETIME_HOST"}, "https://maincloud.spacetimedb.com")
	database := reportSetting([]string{"TICKET_REMOTE_SPACETIME_DATABASE", "SPACETIME_DATABASE"}, "ticket-remote-prod-v3")
	ticket := reportSetting([]string{"TICKET_REMOTE_TICKET_ID"}, "vivi-default")
	ticketSQL := reportQuote(ticket)
	if action == "activation-report" {
		since := reportQuote(reportSince("ACTIVATION_REPORT_SINCE", 30*24*time.Hour))
		query := fmt.Sprintf("SELECT occurrenceDay, flow, admission, outcome, reason, occurrenceCount FROM ticketremote_activation_history WHERE ticketId = '%s' AND backendId = 'pixel' AND occurredAt >= '%s';", ticketSQL, since)
		code, raw, _ := reportSQL(server, database, query)
		if code != 0 {
			return code
		}
		totals := map[string]float64{}
		lines := strings.Split(strings.ToValidUTF8(string(raw), "�"), "\n")
		for _, line := range lines[min(2, len(lines)):] {
			fields := strings.Split(line, "|")
			for i := range fields {
				fields[i] = strings.TrimSuffix(strings.TrimPrefix(strings.TrimSpace(fields[i]), "\""), "\"")
			}
			if strings.HasPrefix(line, "---") || len(fields) < 6 {
				continue
			}
			empty := false
			for _, field := range fields[:5] {
				empty = empty || field == ""
			}
			if empty {
				continue
			}
			key := strings.Join(fields[:5], "\x00")
			value, _ := strconv.ParseFloat(fields[5], 64)
			totals[key] += value
		}
		fmt.Println("occurrenceDay | flow | admission | outcome | reason | count")
		keys := make([]string, 0, len(totals))
		for k := range totals {
			keys = append(keys, k)
		}
		slices.Sort(keys)
		for _, key := range keys {
			fmt.Printf("%s | %s\n", strings.ReplaceAll(key, "\x00", " | "), strconv.FormatFloat(totals[key], 'f', -1, 64))
		}
		return 0
	}
	loggingServer := reportSetting([]string{"TICKET_REMOTE_OPERATIONAL_LOGGING_HOST", "OPERATIONAL_LOGGING_HOST"}, "https://maincloud.spacetimedb.com")
	loggingDatabase := reportSetting([]string{"TICKET_REMOTE_OPERATIONAL_LOGGING_DATABASE", "OPERATIONAL_LOGGING_DATABASE"}, "operational-logging-prod")
	since := reportSince("TRACE_SINCE", 30*time.Minute)
	sinceSQL := reportQuote(since)
	limit := strings.Map(func(r rune) rune {
		if r >= '0' && r <= '9' {
			return r
		}
		return -1
	}, reportSetting([]string{"TRACE_LIMIT"}, "80"))
	if limit == "" {
		limit = "80"
	}
	fmt.Printf("server=%s\ndatabase=%s\nlogging_server=%s\nlogging_database=%s\nticket=%s\nsince=%s\n", server, database, loggingServer, loggingDatabase, ticket, since)
	queries := [][2]string{{"desired state", fmt.Sprintf("SELECT ticketId, backendId, desiredActive, viewerCount, reason, revision, updatedBy, updatedAt FROM ticketremote_stream_desired_state WHERE ticketId = '%s';", ticketSQL)}, {"relay report", fmt.Sprintf("SELECT ticketId, backendId, videoClients, streamVerdict, lastFrameAgoMillis, framesForwarded, updatedAt FROM ticketremote_relay_current_report WHERE ticketId = '%s';", ticketSQL)}, {"phone report", fmt.Sprintf("SELECT ticketId, backendId, streamState, desiredActive, lastCommandId, lastCommandRevision, updatedAt FROM ticketremote_phone_current_report WHERE ticketId = '%s';", ticketSQL)}, {"pending commands", fmt.Sprintf("SELECT id, backendId, commandType, status, reason, revision, createdAt, updatedAt, expiresAt FROM ticketremote_stream_command WHERE ticketId = '%s' LIMIT %s;", ticketSQL, limit)}}
	for _, row := range queries {
		fmt.Printf("\n## %s\n", row[0])
		code, raw, _ := reportSQL(server, database, row[1])
		if _, err := os.Stdout.Write(raw); err != nil {
			return 1
		}
		if code != 0 {
			return code
		}
	}
	fmt.Println("\n## recent trace rows")
	query := fmt.Sprintf("SELECT occurredAt, recordedAt, source, level, event, correlationId, detailJson FROM operationallog_event WHERE domain = 'ticket' AND scopeId = '%s' AND occurredAt >= '%s';", ticketSQL, sinceSQL)
	code, raw, interrupted := reportSQL(loggingServer, loggingDatabase, query)
	if code != 0 {
		if interrupted {
			return code
		}
		return 1
	}
	lines := strings.Split(strings.TrimRight(strings.ToValidUTF8(string(raw), "�"), "\n"), "\n")
	for _, line := range lines[:min(2, len(lines))] {
		fmt.Println(line)
	}
	rows := lines[min(2, len(lines)):]
	slices.SortFunc(rows, func(a, b string) int { return strings.Compare(b, a) })
	count, err := strconv.ParseUint(limit, 10, 64)
	if err != nil {
		count = ^uint64(0)
	}
	for _, row := range rows[:min(uint64(len(rows)), count)] {
		fmt.Println(row)
	}
	return 0
}
