package main

import (
	"context"
	"errors"
	"fmt"
	"log"
	"net"
	"net/http"
	"os"
	"os/signal"
	"path/filepath"
	"strings"
	"syscall"
	"time"

	"satiksmebot/internal/bot"
	"satiksmebot/internal/catalog"
	"satiksmebot/internal/config"
	"satiksmebot/internal/live"
	"satiksmebot/internal/reports"
	"satiksmebot/internal/runtime"
	"satiksmebot/internal/spacetime"
	"satiksmebot/internal/store"
	"satiksmebot/internal/telegram"
	"satiksmebot/internal/version"
	"satiksmebot/internal/web"
)

func main() {
	if err := run(); err != nil {
		fmt.Fprintf(os.Stderr, "satiksme bot stopped with error: %v\n", err)
		os.Exit(1)
	}
}
func run() error {
	if len(os.Args) > 1 {
		if os.Args[1] == "--help" || os.Args[1] == "-h" {
			fmt.Println("Native public Satiksme runtime. The private analyzer uses the separate satiksme-analyzer command.")
			return nil
		}
		return fmt.Errorf("unsupported native argument: %s", os.Args[1])
	}
	cfg, err := config.Load()
	if err != nil {
		return err
	}
	if !cfg.SatiksmeRuntimeSpacetimeEnabled {
		return errors.New("native public runtime requires the canonical Spacetime database")
	}
	if cfg.SatiksmeChatAnalyzerEnabled {
		return errors.New("the private analyzer requires its separate satiksme-analyzer entrypoint")
	}
	lock, err := acquireSingleInstanceLock(resolveSingleInstanceLockPath(cfg))
	if err != nil {
		return err
	}
	defer releaseSingleInstanceLock(lock)
	ctx, cancel := signal.NotifyContext(context.Background(), syscall.SIGINT, syscall.SIGTERM)
	defer cancel()
	loc, err := time.LoadLocation(cfg.Timezone)
	if err != nil {
		return err
	}
	state := runtime.New(time.Now().UTC(), cfg.SatiksmeWebEnabled, net.JoinHostPort(cfg.SatiksmeWebBindAddr, fmt.Sprint(cfg.SatiksmeWebPort)))
	state.ConfigureChatAnalyzer(false, cfg.SatiksmeChatAnalyzerDryRun)
	httpClient := &http.Client{Timeout: time.Duration(cfg.HTTPTimeoutSec) * time.Second}
	db, err := spacetime.NewSyncer(spacetime.SyncConfig{Host: cfg.SatiksmeRuntimeSpacetimeHost, Database: cfg.SatiksmeRuntimeSpacetimeDatabase, Issuer: cfg.SatiksmeRuntimeSpacetimeOIDCIssuer, Audience: cfg.SatiksmeRuntimeSpacetimeOIDCAudience, JWTPrivateKeyFile: cfg.SatiksmeRuntimeSpacetimeJWTPrivateKeyFile, ServiceSubject: cfg.SatiksmeRuntimeSpacetimeServiceSubject, ServiceRoles: cfg.SatiksmeRuntimeSpacetimeServiceRoles, TokenTTL: time.Duration(cfg.SatiksmeRuntimeSpacetimeTokenTTLSec) * time.Second, HTTPTimeout: time.Duration(cfg.HTTPTimeoutSec) * time.Second})
	if err != nil {
		return err
	}
	if err := spacetime.VerifyExpectedSchema(ctx, httpClient, spacetime.SchemaTarget{Host: cfg.SatiksmeRuntimeSpacetimeHost, Database: cfg.SatiksmeRuntimeSpacetimeDatabase}); err != nil {
		log.Printf("spacetime schema preflight warning: %v", err)
	}
	st := store.NewSpacetimeStore(db)
	manager := catalog.NewManager(catalog.Settings{StopsURL: cfg.SourceStopsURL, RoutesURL: cfg.SourceRoutesURL, GTFSURL: cfg.SourceGTFSURL, MirrorDir: cfg.CatalogMirrorDir, OutputPath: cfg.CatalogOutputPath, RefreshAfter: time.Duration(cfg.CatalogRefreshHours) * time.Hour, HTTPClient: httpClient, RuntimeState: state})
	if _, err := manager.LoadOrRefresh(ctx, false); err != nil {
		return fmt.Errorf("catalog load: %w", err)
	}
	state.UpdateCatalog(manager.Status())
	publisher := web.NewStaticBundlePublisher(cfg.SatiksmeWebBundleDir, db)
	retryBundle := false
	if _, err := publisher.PublishCatalog(ctx, manager.Current(), time.Now().UTC()); err != nil {
		retryBundle = true
		log.Printf("initial bundle publish failed: %v", err)
	}
	reportService := reports.NewService(st, time.Duration(cfg.ReportCooldownMinutes)*time.Minute, time.Duration(cfg.ReportDedupeSeconds)*time.Second, time.Duration(cfg.ReportVisibilityMinutes)*time.Minute)
	if _, err := reportService.RepairLegacyVehiclePrivacy(ctx, time.Unix(0, 0).UTC()); err != nil {
		return fmt.Errorf("repair legacy vehicle privacy: %w", err)
	}
	if _, err := reportService.RepairLegacyAreaPrivacy(ctx, time.Unix(0, 0).UTC()); err != nil {
		return fmt.Errorf("repair legacy area privacy: %w", err)
	}
	client := telegram.NewClient(cfg.BotToken, time.Duration(cfg.HTTPTimeoutSec)*time.Second)
	dump := bot.NewDumpDispatcher(client, st, state, cfg.ReportDumpChat, time.Second, loc)
	var server *web.Server
	appURL := ""
	if cfg.SatiksmeWebEnabled {
		server, err = web.NewServer(cfg, manager, reportService, dump, st, state, loc)
		if err != nil {
			return err
		}
		defer server.Close()
		appURL = server.AppURL()
	}
	poller := bot.NewService(client, cfg.LongPollTimeout, appURL, state)
	runCtx, stop := context.WithCancel(ctx)
	defer stop()
	results := make(chan error, 7)
	running := 0
	start := func(task func(context.Context) error) { running++; go func() { results <- task(runCtx) }() }
	start(func(ctx context.Context) error {
		return catalogRefreshLoop(ctx, manager, publisher, state, time.Duration(cfg.CatalogRefreshHours)*time.Hour, retryBundle)
	})
	start(func(ctx context.Context) error {
		return cleanupLoop(ctx, st, time.Duration(cfg.DataRetentionHours)*time.Hour, time.Duration(cfg.CleanupIntervalMinutes)*time.Minute)
	})
	start(poller.Start)
	start(dump.Run)
	if server != nil {
		start(server.Run)
	}
	snapshot := live.NewSnapshotPublisher(cfg.SatiksmeWebLiveSnapshotDir, 2)
	if snapshot.Enabled() {
		settings := live.TransportRuntimeSettings{SourceURL: cfg.LiveVehiclesSourceURL, HTTPClient: httpClient, Catalog: manager, StateStore: db, Publisher: snapshot, ViewerWindow: time.Duration(cfg.SatiksmeLiveViewerWindowSec) * time.Second, ViewerGracePeriod: time.Duration(cfg.SatiksmeLiveViewerGraceSec) * time.Second, PollInterval: time.Duration(cfg.SatiksmeLiveTransportPollBaseSec) * time.Second, MaxPollInterval: time.Duration(cfg.SatiksmeLiveTransportPollMaxUnchangedSec) * time.Second, IdleCheckInterval: time.Duration(cfg.SatiksmeLiveTransportPollBaseSec) * time.Second, CleanupInterval: 5 * time.Minute, CleanupRetention: time.Hour, FailureBackoffStep: 10 * time.Second, FailureBackoffMax: 20 * time.Second}
		start(func(ctx context.Context) error { return live.RunTransportSnapshotLoop(ctx, settings) })
		start(func(ctx context.Context) error { return live.RunLiveViewerCleanupLoop(ctx, settings) })
	}
	log.Printf("satiksme bot started (%s)", version.Display())
	var failure error
	for running > 0 {
		err := <-results
		running--
		if err != nil && failure == nil {
			failure = err
			state.SetFatalError(err.Error())
			stop()
		}
	}
	return failure
}

func catalogRefreshLoop(ctx context.Context, manager *catalog.Manager, bundlePublisher *web.StaticBundlePublisher, runtimeState *runtime.State, interval time.Duration, retryBundlePublish bool) error {
	if interval <= 0 {
		interval = 24 * time.Hour
	}
	retryInterval := 15 * time.Second
	nextDelay := interval
	if retryBundlePublish {
		nextDelay = retryInterval
	}
	timer := time.NewTimer(nextDelay)
	defer timer.Stop()
	resetTimer := func(delay time.Duration) {
		if !timer.Stop() {
			select {
			case <-timer.C:
			default:
			}
		}
		timer.Reset(delay)
	}

	for {
		select {
		case <-ctx.Done():
			return nil
		case <-timer.C:
			if retryBundlePublish {
				if bundlePublisher != nil {
					if _, err := bundlePublisher.PublishCatalog(ctx, manager.Current(), time.Now().UTC()); err != nil {
						log.Printf("bundle publish failed: %v", err)
						runtimeState.UpdateCatalog(manager.Status())
						resetTimer(retryInterval)
						continue
					}
				}
				retryBundlePublish = false
				runtimeState.UpdateCatalog(manager.Status())
				resetTimer(interval)
				continue
			}
			result, err := manager.Refresh(ctx, false)
			if err != nil {
				log.Printf("catalog refresh failed: %v", err)
			} else if bundlePublisher != nil {
				if _, bundleErr := bundlePublisher.PublishCatalog(ctx, result, time.Now().UTC()); bundleErr != nil {
					log.Printf("bundle publish failed: %v", bundleErr)
					retryBundlePublish = true
					runtimeState.UpdateCatalog(manager.Status())
					resetTimer(retryInterval)
					continue
				}
			}
			runtimeState.UpdateCatalog(manager.Status())
			resetTimer(interval)
		}
	}
}

func cleanupLoop(ctx context.Context, st store.Store, retention, interval time.Duration) error {
	if interval <= 0 {
		interval = 10 * time.Minute
	}
	if retention <= 0 {
		retention = 24 * time.Hour
	}
	ticker := time.NewTicker(interval)
	defer ticker.Stop()
	for {
		select {
		case <-ctx.Done():
			return nil
		case <-ticker.C:
			_, _ = st.CleanupExpired(ctx, time.Now().UTC().Add(-retention))
		}
	}
}

func resolveSingleInstanceLockPath(cfg config.Config) string {
	if strings.TrimSpace(cfg.SingleInstanceLockPath) != "" {
		return cfg.SingleInstanceLockPath
	}
	if cfg.SatiksmeRuntimeSpacetimeEnabled {
		return "./satiksme_bot.runtime.lock"
	}
	return cfg.DBPath + ".lock"
}

func acquireSingleInstanceLock(lockPath string) (*os.File, error) {
	if strings.TrimSpace(lockPath) == "" {
		return nil, nil
	}
	dir := filepath.Dir(lockPath)
	if dir != "." && dir != "" {
		if err := os.MkdirAll(dir, 0o755); err != nil {
			return nil, fmt.Errorf("create lock dir: %w", err)
		}
	}
	f, err := os.OpenFile(lockPath, os.O_CREATE|os.O_RDWR, 0o644)
	if err != nil {
		return nil, fmt.Errorf("open lock file: %w", err)
	}
	if err := syscall.Flock(int(f.Fd()), syscall.LOCK_EX|syscall.LOCK_NB); err != nil {
		_ = f.Close()
		if errors.Is(err, syscall.EWOULDBLOCK) || errors.Is(err, syscall.EAGAIN) {
			return nil, fmt.Errorf("another satiksme-bot instance is already running")
		}
		return nil, fmt.Errorf("acquire lock: %w", err)
	}
	_ = f.Truncate(0)
	_, _ = f.WriteString(fmt.Sprintf("%d\n", os.Getpid()))
	return f, nil
}

func releaseSingleInstanceLock(f *os.File) {
	if f == nil {
		return
	}
	_ = syscall.Flock(int(f.Fd()), syscall.LOCK_UN)
	_ = f.Close()
}
