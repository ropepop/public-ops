package main

import (
	"context"
	"errors"
	"fmt"
	"log"
	"os"
	"os/signal"
	"path/filepath"
	"strings"
	"syscall"
	"time"
	_ "time/tzdata"

	trainapp "github.com/exampleowner/ops/workloads/train-bot/internal/app"
	"github.com/exampleowner/ops/workloads/train-bot/internal/bot"
	"github.com/exampleowner/ops/workloads/train-bot/internal/config"
	"github.com/exampleowner/ops/workloads/train-bot/internal/i18n"
	"github.com/exampleowner/ops/workloads/train-bot/internal/jobs"
	"github.com/exampleowner/ops/workloads/train-bot/internal/operators"
	"github.com/exampleowner/ops/workloads/train-bot/internal/recovery"
	"github.com/exampleowner/ops/workloads/train-bot/internal/reports"
	"github.com/exampleowner/ops/workloads/train-bot/internal/ride"
	"github.com/exampleowner/ops/workloads/train-bot/internal/schedule"
	"github.com/exampleowner/ops/workloads/train-bot/internal/scrape"
	"github.com/exampleowner/ops/workloads/train-bot/internal/spacetime"
	"github.com/exampleowner/ops/workloads/train-bot/internal/store"
	"github.com/exampleowner/ops/workloads/train-bot/internal/util"
	appversion "github.com/exampleowner/ops/workloads/train-bot/internal/version"
	"github.com/exampleowner/ops/workloads/train-bot/internal/web"
)

func main() {
	if len(os.Args) > 1 {
		switch os.Args[1] {
		case "spacetime-sync", "spacetime-profile":
			if err := operators.Run(context.Background(), os.Stdout, os.Args[1], os.Args[2:]); err != nil {
				fmt.Fprintln(os.Stderr, err)
				os.Exit(1)
			}
			return
		}
	}
	cfg, err := config.Load()
	if err != nil {
		log.Fatalf("config: %v", err)
	}

	lockPath := resolveSingleInstanceLockPath(cfg)
	lockFile, err := acquireSingleInstanceLock(lockPath)
	if err != nil {
		log.Fatalf("single instance lock: %v", err)
	}
	if lockFile != nil {
		defer releaseSingleInstanceLock(lockFile)
		log.Printf("single-instance lock acquired: %s", lockPath)
	}

	ctx, cancel := signal.NotifyContext(context.Background(), syscall.SIGINT, syscall.SIGTERM)
	defer cancel()

	loc := util.MustLoadLocation(cfg.Timezone)

	runtime, err := openRuntime(cfg, loc)
	if err != nil {
		log.Fatalf("runtime: %v", err)
	}
	st := runtime.store
	schedules := runtime.schedules
	defer func() {
		if err := st.Close(); err != nil {
			log.Printf("store close failed: %v", err)
		}
	}()

	if err := st.Migrate(ctx); err != nil {
		log.Fatalf("migrate: %v", err)
	}
	if runtime.stateStore != nil {
		if err := runtime.stateStore.PublishRuntimeConfig(ctx, cfg.ScraperDailyHour); err != nil {
			log.Printf("publish spacetime runtime config failed: %v", err)
		}
	}
	if loader, ok := schedules.(interface {
		LoadForAccess(context.Context, time.Time) error
	}); ok {
		if err := loader.LoadForAccess(ctx, time.Now().In(loc)); err != nil {
			log.Printf("initial schedule bootstrap deferred: %v", err)
		}
	}

	reportsSvc := reports.NewService(
		st,
		time.Duration(cfg.CooldownMin)*time.Minute,
		time.Duration(cfg.DedupeSec)*time.Second,
	)
	rides := ride.NewService(st)
	appSvc := trainapp.NewService(st, schedules, rides, reportsSvc, loc, cfg.FeatureStationCheckin)
	if runtime.stateStore != nil {
		result, healErr := recovery.MaybeSelfHeal(ctx, appSvc, runtime.stateStore, time.Now().In(loc))
		switch {
		case healErr == nil && result.Synced:
			log.Printf(
				"spacetime schedule self-heal restored serviceDate=%s stations=%d trains=%d stops=%d",
				result.ServiceDate,
				result.Stations,
				result.Trains,
				result.Stops,
			)
		case healErr != nil && !errors.Is(healErr, schedule.ErrUnavailable):
			log.Printf("spacetime schedule self-heal failed serviceDate=%s: %v", result.ServiceDate, healErr)
		}
	}
	catalog := i18n.NewCatalog()
	client := bot.NewClient(cfg.BotToken, time.Duration(cfg.HTTPTimeoutSec)*time.Second)
	webBaseURL := strings.TrimRight(strings.TrimSpace(cfg.TrainWebPublicBaseURL), "/")
	notifier := bot.NewNotifier(client, runtime.db, catalog, loc, webBaseURL, cfg.ReportDumpChatID)

	if err := notifier.Configure(ctx); err != nil {
		log.Fatalf("configure notifications: %v", err)
	}

	var scraperJob jobs.ScheduleImporter
	timeout := time.Duration(cfg.HTTPTimeoutSec) * time.Second
	if strings.TrimSpace(cfg.ScraperViviGTFSURL) == "" {
		log.Printf("vivi GTFS URL is empty; runtime scraper disabled")
	} else {
		scraperOutputDir := strings.TrimSpace(cfg.ScraperOutputDir)
		if scraperOutputDir == "" {
			scraperOutputDir = cfg.ScheduleDir
		}
		scraperJob = scrape.NewOrchestrator(cfg.ScraperExecutable, cfg.ScraperViviGTFSURL, cfg.ScraperUserAgent, timeout, scraperOutputDir, cfg.ScraperMinTrains)
	}

	var bundleSync interface {
		PublishActiveBundle(ctx context.Context, version string, serviceDate string, generatedAt time.Time, sourceVersion string) error
	}
	bundleSync = st
	bundlePublisher := web.NewStaticBundlePublisher(cfg.TrainWebBundleDir, appSvc, loc, bundleSync)

	jobRunner := jobs.NewRunner(
		st,
		schedules,
		bundlePublisher,
		time.Duration(cfg.DataRetentionHrs)*time.Hour,
		loc,
		scraperJob,
		cfg.ScraperDailyHour,
		cfg.RuntimeSnapshotGCEnabled,
	)

	service := bot.NewService(
		client,
		notifier,
		st,
		schedules,
		rides,
		reportsSvc,
		catalog,
		loc,
		cfg.LongPollTimeout,
		cfg.FeatureStationCheckin,
		webBaseURL,
	)

	var webServer *web.Server
	if cfg.TrainWebEnabled {
		webServer, err = web.NewServer(cfg, appSvc, catalog, loc)
		if err != nil {
			log.Fatalf("train web server: %v", err)
		}
		webServer.SetNotifier(notifier)
		log.Printf("train web enabled: %s", webServer.AppURL())
	}

	runCtx, runCancel := context.WithCancel(ctx)
	defer runCancel()

	type componentResult struct {
		name string
		err  error
	}

	results := make(chan componentResult, 4)
	components := 0
	startComponent := func(name string, fn func(context.Context) error) {
		components++
		go func() {
			results <- componentResult{name: name, err: fn(runCtx)}
		}()
	}

	startComponent("jobs", jobRunner.Run)
	startComponent("bot", service.Start)
	startComponent("notifier", notifier.Run)
	if webServer != nil {
		startComponent("train web", webServer.Run)
	}

	log.Printf("train bot started (%s)", appversion.Display())

	var firstErr error
	for components > 0 {
		result := <-results
		components--
		if runCtx.Err() != nil && errors.Is(result.err, context.Canceled) {
			result.err = nil
		}
		if result.err != nil && firstErr == nil {
			firstErr = fmt.Errorf("%s: %w", result.name, result.err)
			runCancel()
		}
	}
	if firstErr != nil {
		log.Fatalf("train bot stopped with error: %v", firstErr)
	}
}

func resolveSingleInstanceLockPath(cfg config.Config) string {
	return strings.TrimSpace(cfg.SingleInstanceLockPath)
}

type runtimeComponents struct {
	db         *spacetime.Syncer
	store      *store.RoutedStore
	stateStore *store.SpacetimeStore
	schedules  schedule.ReadModel
}

func openRuntime(cfg config.Config, loc *time.Location) (runtimeComponents, error) {
	client, err := spacetime.NewSyncer(spacetime.SyncConfig{
		Host:              cfg.TrainRuntimeSpacetimeHost,
		Database:          cfg.TrainRuntimeSpacetimeDatabase,
		Issuer:            cfg.TrainRuntimeSpacetimeOIDCIssuer,
		Audience:          cfg.TrainRuntimeSpacetimeOIDCAudience,
		JWTPrivateKeyFile: cfg.TrainRuntimeSpacetimeJWTPrivateKeyFile,
		ServiceSubject:    cfg.TrainRuntimeSpacetimeServiceSubject,
		ServiceRoles:      cfg.TrainRuntimeSpacetimeServiceRoles,
		TokenTTL:          time.Duration(cfg.TrainRuntimeSpacetimeTokenTTLSec) * time.Second,
		HTTPTimeout:       time.Duration(cfg.HTTPTimeoutSec) * time.Second,
	})
	if err != nil {
		return runtimeComponents{}, err
	}
	stateStore := store.NewSpacetimeStore(client, loc)
	scheduleCachePath, err := prepareRuntimeCachePath(cfg.TrainRuntimeCachePath)
	if err != nil {
		return runtimeComponents{}, err
	}
	scheduleStore, err := store.NewSQLiteStore(scheduleCachePath)
	if err != nil {
		return runtimeComponents{}, fmt.Errorf("schedule cache sqlite: %w", err)
	}
	routedStore := store.NewRoutedStore(scheduleStore, stateStore)
	readModel := schedule.NewManager(routedStore, cfg.ScheduleDir, loc, cfg.ScraperDailyHour)
	return runtimeComponents{
		db:         client,
		store:      routedStore,
		stateStore: stateStore,
		schedules:  readModel,
	}, nil
}

func prepareRuntimeCachePath(cachePath string) (string, error) {
	clean := filepath.Clean(strings.TrimSpace(cachePath))
	if clean == "." || clean == "" {
		return "", fmt.Errorf("TRAIN_RUNTIME_CACHE_PATH is required")
	}
	dir := filepath.Dir(clean)
	if dir != "." && dir != "" {
		if err := os.MkdirAll(dir, 0o750); err != nil {
			return "", fmt.Errorf("create runtime cache directory: %w", err)
		}
	}
	return clean, nil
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
			return nil, fmt.Errorf("another train-bot instance is already running")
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
