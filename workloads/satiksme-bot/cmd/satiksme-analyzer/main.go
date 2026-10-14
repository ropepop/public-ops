package main

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"net"
	"net/http"
	"os"
	"os/signal"
	"path/filepath"
	"strings"
	"syscall"
	"time"

	"satiksmebot/internal/catalog"
	"satiksmebot/internal/chatanalyzer"
	"satiksmebot/internal/config"
	"satiksmebot/internal/reports"
	"satiksmebot/internal/spacetime"
	"satiksmebot/internal/store"
)

func main() {
	if len(os.Args) > 1 && os.Args[1] == "session" {
		os.Exit(chatanalyzer.RunSession(os.Args[2:]))
	}
	if err := run(os.Args[1:]); err != nil {
		fmt.Fprintln(os.Stderr, "private analyzer stopped:", chatanalyzer.ErrorCode(err.Error()))
		os.Exit(1)
	}
}

func run(args []string) error {
	for _, arg := range args {
		if arg == "-h" || arg == "--help" {
			fmt.Println("Private native analyzer. Uses the existing saved Telegram session and canonical database, with satiksme-mtproto on PATH (optionally override SATIKSME_MTPROTO_EXECUTABLE).")
			return nil
		}
	}
	if len(args) > 0 {
		return fmt.Errorf("unsupported private analyzer argument")
	}
	cfg, err := config.LoadAnalyzerOnly()
	if err != nil {
		return err
	}
	path := cfg.SingleInstanceLockPath
	if strings.TrimSpace(path) == "" {
		path = "./satiksme_bot.runtime.lock"
	}
	lock, err := acquireLock(path)
	if err != nil {
		return err
	}
	defer lock.Close()
	ctx, cancel := signal.NotifyContext(context.Background(), syscall.SIGINT, syscall.SIGTERM)
	defer cancel()
	zone, err := time.LoadLocation(cfg.Timezone)
	if err != nil {
		return err
	}
	database, err := spacetime.NewSyncer(spacetime.SyncConfig{Host: cfg.SatiksmeRuntimeSpacetimeHost, Database: cfg.SatiksmeRuntimeSpacetimeDatabase, Issuer: cfg.SatiksmeRuntimeSpacetimeOIDCIssuer, Audience: cfg.SatiksmeRuntimeSpacetimeOIDCAudience, JWTPrivateKeyFile: cfg.SatiksmeRuntimeSpacetimeJWTPrivateKeyFile, ServiceSubject: cfg.SatiksmeRuntimeSpacetimeServiceSubject, ServiceRoles: cfg.SatiksmeRuntimeSpacetimeServiceRoles, TokenTTL: time.Duration(cfg.SatiksmeRuntimeSpacetimeTokenTTLSec) * time.Second, HTTPTimeout: time.Duration(cfg.HTTPTimeoutSec) * time.Second})
	if err != nil {
		return err
	}
	client := &http.Client{Timeout: time.Duration(max(cfg.HTTPTimeoutSec, 1)) * time.Second}
	if spacetime.VerifyExpectedSchema(ctx, client, spacetime.SchemaTarget{Host: cfg.SatiksmeRuntimeSpacetimeHost, Database: cfg.SatiksmeRuntimeSpacetimeDatabase}) != nil {
		fmt.Fprintln(os.Stderr, "private analyzer schema preflight failed")
	}
	catalog, err := catalog.LoadCatalog(cfg.CatalogOutputPath)
	if err != nil {
		return err
	}
	st := store.NewSpacetimeStore(database)
	reportService := reports.NewService(st, time.Duration(cfg.ReportCooldownMinutes)*time.Minute, time.Duration(cfg.ReportDedupeSeconds)*time.Second, time.Duration(cfg.ReportVisibilityMinutes)*time.Minute)
	effects := &chatanalyzer.Effects{Database: st, Reports: reportService, Options: cfg, Now: time.Now}
	executable, present := os.LookupEnv("SATIKSME_MTPROTO_EXECUTABLE")
	if !present {
		executable = "satiksme-mtproto"
	}
	collector := &chatanalyzer.Collector{Options: cfg, Executable: executable}
	analyzer := chatanalyzer.NewModel(cfg, client, chatanalyzer.NetworkOptions{})
	worker := chatanalyzer.NewWorker(chatanalyzer.Settings{Options: cfg, Zone: zone}, st, collector, analyzer, effects, cfg.CatalogOutputPath, catalog, cfg.LiveVehiclesSourceURL, client)
	listener, err := net.Listen("tcp", "127.0.0.1:9319")
	if err != nil {
		return err
	}
	mux := http.NewServeMux()
	mux.HandleFunc("/health", func(w http.ResponseWriter, r *http.Request) {
		if r.URL.Path != "/health" {
			http.NotFound(w, r)
			return
		}
		health := worker.Health.ChatAnalyzerStatus()
		status := http.StatusServiceUnavailable
		if health.SessionState == "authorized" && health.ConsecutiveCollectErrors == 0 && health.ConsecutiveProcessErrors == 0 && health.ConsecutiveMaintenanceErrors == 0 {
			status = http.StatusOK
		}
		w.Header().Set("Cache-Control", "no-store")
		w.Header().Set("Content-Type", "application/json")
		w.WriteHeader(status)
		json.NewEncoder(w).Encode(health)
	})
	server := &http.Server{Handler: mux, BaseContext: func(net.Listener) context.Context { return ctx }}
	serverDone := make(chan error, 1)
	workerDone := make(chan error, 1)
	go func() {
		err := server.Serve(listener)
		if errors.Is(err, http.ErrServerClosed) {
			err = nil
		}
		serverDone <- err
	}()
	go func() { workerDone <- worker.Run(ctx) }()
	var first error
	serverFinished, workerFinished := false, false
	select {
	case first = <-serverDone:
		serverFinished = true
	case first = <-workerDone:
		workerFinished = true
	case <-ctx.Done():
	}
	cancel()
	if !workerFinished {
		if err := <-workerDone; first == nil {
			first = err
		}
	}
	drain, stop := context.WithTimeout(context.Background(), 5*time.Second)
	if server.Shutdown(drain) != nil {
		server.Close()
	}
	stop()
	if !serverFinished {
		if err := <-serverDone; first == nil {
			first = err
		}
	}
	return first
}

// Keep the existing lock inode so the old and new owners exclude each other.
func acquireLock(path string) (*os.File, error) {
	if err := os.MkdirAll(filepath.Dir(path), 0755); err != nil {
		return nil, fmt.Errorf("create lock dir: %w", err)
	}
	file, err := os.OpenFile(path, os.O_CREATE|os.O_RDWR, 0644)
	if err != nil {
		return nil, fmt.Errorf("open lock file: %w", err)
	}
	if err = syscall.Flock(int(file.Fd()), syscall.LOCK_EX|syscall.LOCK_NB); err != nil {
		file.Close()
		if errors.Is(err, syscall.EWOULDBLOCK) || errors.Is(err, syscall.EAGAIN) {
			return nil, fmt.Errorf("another satiksme-bot instance is already running")
		}
		return nil, fmt.Errorf("acquire lock: %w", err)
	}
	_ = file.Truncate(0)
	_, _ = fmt.Fprintln(file, os.Getpid())
	return file, nil
}
