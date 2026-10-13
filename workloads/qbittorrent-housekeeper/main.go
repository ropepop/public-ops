package main

import (
	"context"
	"encoding/json"
	"errors"
	"log/slog"
	"net"
	"net/http"
	"os"
	"os/signal"
	"sync"
	"syscall"
	"time"
)

func main() {
	if err := run(); err != nil {
		slog.New(slog.NewJSONHandler(os.Stderr, nil)).Error("housekeeper stopped", "error", err)
		os.Exit(1)
	}
}

func run() error {
	cfg, err := loadConfig()
	if err != nil {
		return err
	}
	a, err := newAPI(cfg.url, cfg.username, cfg.password, cfg.requestTimeout)
	if err != nil {
		return err
	}
	status := snapshot{Message: "waiting for first reconciliation"}
	var mu sync.RWMutex
	mux := http.NewServeMux()
	mux.HandleFunc("GET /status", func(w http.ResponseWriter, r *http.Request) {
		mu.RLock()
		current := status
		mu.RUnlock()
		w.Header().Set("Content-Type", "application/json")
		_ = json.NewEncoder(w).Encode(current)
	})
	mux.HandleFunc("GET /healthz", func(w http.ResponseWriter, r *http.Request) {
		mu.RLock()
		current := status
		mu.RUnlock()
		healthy := current.Healthy && time.Since(current.LastSuccess) <= cfg.healthMaxAge
		w.Header().Set("Content-Type", "application/json")
		if !healthy {
			w.WriteHeader(http.StatusServiceUnavailable)
		}
		_ = json.NewEncoder(w).Encode(map[string]any{"healthy": healthy, "last_success": current.LastSuccess, "message": current.Message})
	})
	address := cfg.healthAddr
	if len(address) > 0 && address[0] == ':' {
		address = "0.0.0.0" + address
	}
	listener, err := net.Listen("tcp", address)
	if err != nil {
		return err
	}
	server := &http.Server{Handler: mux, ReadHeaderTimeout: 5 * time.Second, ReadTimeout: 10 * time.Second,
		WriteTimeout: 10 * time.Second, IdleTimeout: 5 * time.Second, MaxHeaderBytes: 1 << 20}
	defer server.Close()
	logger := slog.New(slog.NewJSONHandler(os.Stdout, nil))
	errlog := slog.New(slog.NewJSONHandler(os.Stderr, nil))
	logger.Info("health listener started", "address", cfg.healthAddr)
	serverErrors := make(chan error, 1)
	go func() { serverErrors <- server.Serve(listener) }()
	ctx, stop := signal.NotifyContext(context.Background(), os.Interrupt, syscall.SIGTERM)
	defer stop()
	poll := func() {
		now := time.Now().UTC()
		pollCtx, cancel := context.WithTimeout(ctx, cfg.requestTimeout*8)
		defer cancel()
		current, err := reconcile(pollCtx, a, cfg, now)
		if err != nil {
			errlog.Error("reconciliation failed closed", "error", err)
			mu.Lock()
			status.Healthy = false
			status.LastAttempt = now
			status.LastError = err.Error()
			status.Message = "reconciliation failed closed"
			mu.Unlock()
			return
		}
		logger.Info("reconciliation complete", "torrents", current.TorrentCount, "admitted", current.Admitted,
			"waiting", current.Waiting, "rejected", current.Rejected, "deletions_requested", current.DeletionsRequested,
			"used_bytes", current.UsedBytes, "reserved_bytes", current.ReservedBytes, "committed_bytes", current.CommittedBytes)
		mu.Lock()
		status = current
		mu.Unlock()
	}
	go func() {
		poll()
		ticker := time.NewTicker(cfg.pollInterval)
		defer ticker.Stop()
		for {
			select {
			case <-ctx.Done():
				return
			case <-ticker.C:
				poll()
			}
		}
	}()
	select {
	case <-ctx.Done():
		return nil
	case err := <-serverErrors:
		if errors.Is(err, http.ErrServerClosed) {
			return nil
		}
		return err
	}
}
