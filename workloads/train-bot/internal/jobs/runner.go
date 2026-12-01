package jobs

import (
	"context"
	"errors"
	"log"
	"strings"
	"time"

	"github.com/exampleowner/ops/workloads/train-bot/internal/schedule"
	"github.com/exampleowner/ops/workloads/train-bot/internal/scrape"
	"github.com/exampleowner/ops/workloads/train-bot/internal/spacetime"
	"github.com/exampleowner/ops/workloads/train-bot/internal/store"
)

const (
	dailyRetryInitialBackoff = 15 * time.Minute
	dailyRetryMaxBackoff     = 60 * time.Minute
	cleanupInterval          = time.Hour
)

type Runner struct {
	store                      store.ScheduleStore
	readModel                  schedule.ReadModel
	bundlePublisher            BundlePublisher
	retention                  time.Duration
	loc                        *time.Location
	scraper                    ScheduleImporter
	scraperDailyHour           int
	runtimeSnapshotGCEnabled   bool
	lastDailyScrapeAttemptDate string
	nextDailyRetryAt           time.Time
	dailyRetryBackoff          time.Duration
	lastFreshnessWarn          string
	lastCleanupAt              time.Time
}

type BundlePublisher interface {
	Publish(ctx context.Context, now time.Time) error
}

type ScheduleImporter interface {
	Run(context.Context, time.Time) (scrape.RunResult, error)
}

type readModelBootstrapper interface {
	LoadForAccess(ctx context.Context, now time.Time) error
}

func NewRunner(
	st store.ScheduleStore,
	readModel schedule.ReadModel,
	bundlePublisher BundlePublisher,
	retention time.Duration,
	loc *time.Location,
	scraperJob ScheduleImporter,
	scraperDailyHour int,
	runtimeSnapshotGCEnabled bool,
) *Runner {
	if scraperDailyHour < 0 || scraperDailyHour > 23 {
		scraperDailyHour = 3
	}
	return &Runner{
		store:                    st,
		readModel:                readModel,
		bundlePublisher:          bundlePublisher,
		retention:                retention,
		loc:                      loc,
		scraper:                  scraperJob,
		scraperDailyHour:         scraperDailyHour,
		runtimeSnapshotGCEnabled: runtimeSnapshotGCEnabled,
	}
}

func (r *Runner) Run(ctx context.Context) error {
	now := time.Now()
	r.refreshReadModel(ctx, now)
	loaded, err := r.runScrape(ctx, now, "scrape_startup")
	if err != nil {
		return err
	}
	if ctx.Err() == nil && !loaded && r.readModel != nil {
		available, err := r.readModel.Availability()
		if err == nil && available {
			if err := r.publishBundle(ctx, now); err != nil {
				return err
			}
		}
	}
	return r.loop(ctx)
}

func (r *Runner) loop(ctx context.Context) error {
	ticker := time.NewTicker(1 * time.Minute)
	defer ticker.Stop()

	for {
		select {
		case <-ctx.Done():
			return nil
		case now := <-ticker.C:
			if err := r.tick(ctx, now); err != nil {
				return err
			}
		}
	}
}

func (r *Runner) tick(ctx context.Context, now time.Time) error {
	if ctx.Err() != nil {
		return nil
	}
	if r.lastCleanupAt.IsZero() || now.Sub(r.lastCleanupAt) >= cleanupInterval {
		r.lastCleanupAt = now
		_, err := r.store.CleanupExpired(ctx, now, r.retention, r.loc)
		if err != nil {
			if isFatalRuntimeSchemaError(err) {
				return err
			}
			log.Printf("cleanup failed: %v", err)
		}
	}
	if ctx.Err() != nil {
		return nil
	}
	return r.ensureDailyScheduleFreshness(ctx, now)
}

func (r *Runner) ensureDailyScheduleFreshness(ctx context.Context, now time.Time) error {
	if r.scraper == nil {
		return nil
	}
	if r.readModel != nil && r.readModel.IsFreshFor(now) {
		r.resetDailyRetryState()
		return nil
	}

	localNow := now.In(r.loc)
	serviceDate := localNow.Format("2006-01-02")
	dailyCutoff := time.Date(localNow.Year(), localNow.Month(), localNow.Day(), r.scraperDailyHour, 0, 0, 0, r.loc)
	if localNow.Before(dailyCutoff) {
		return nil
	}

	if serviceDate != r.lastDailyScrapeAttemptDate {
		r.lastDailyScrapeAttemptDate = serviceDate
		ok, err := r.runScrape(ctx, now, "scrape_daily_catchup")
		if err != nil {
			return err
		}
		if ok {
			r.resetDailyRetryState()
		} else {
			r.scheduleNextDailyRetry(now)
		}
		return nil
	}

	if r.nextDailyRetryAt.IsZero() || now.Before(r.nextDailyRetryAt) {
		return nil
	}

	ok, err := r.runScrape(ctx, now, "scrape_daily_catchup")
	if err != nil {
		return err
	}
	if ok {
		r.resetDailyRetryState()
		return nil
	}
	r.scheduleNextDailyRetry(now)
	return nil
}

func (r *Runner) resetDailyRetryState() {
	r.lastDailyScrapeAttemptDate = ""
	r.nextDailyRetryAt = time.Time{}
	r.dailyRetryBackoff = 0
}

func (r *Runner) scheduleNextDailyRetry(now time.Time) {
	if r.dailyRetryBackoff <= 0 {
		r.dailyRetryBackoff = dailyRetryInitialBackoff
	} else {
		r.dailyRetryBackoff *= 2
		if r.dailyRetryBackoff > dailyRetryMaxBackoff {
			r.dailyRetryBackoff = dailyRetryMaxBackoff
		}
	}
	r.nextDailyRetryAt = now.Add(r.dailyRetryBackoff)
}

func (r *Runner) runScrape(ctx context.Context, now time.Time, metricPrefix string) (bool, error) {
	if r.scraper == nil || ctx.Err() != nil {
		return false, nil
	}
	localNow := now.In(r.loc)
	date := localNow.Format("2006-01-02")
	serviceDate := time.Date(localNow.Year(), localNow.Month(), localNow.Day(), 0, 0, 0, 0, r.loc)

	result, err := r.scraper.Run(ctx, serviceDate)
	if err != nil {
		log.Printf("%s scrape failed: %v", metricPrefix, err)
		return false, nil
	}
	trains, stopsByTrain, err := scrape.SnapshotToDomain(result.Snapshot)
	if err != nil {
		log.Printf("%s snapshot conversion failed: %v", metricPrefix, err)
		return false, nil
	}
	if err := store.ImportTrainData(ctx, r.store, date, result.Snapshot.SourceVersion, trains, stopsByTrain); err != nil {
		log.Printf("%s import failed: %v", metricPrefix, err)
		return false, nil
	}
	r.refreshReadModel(ctx, now)

	if strings.TrimSpace(result.OutputPath) != "" {
		log.Printf("%s scrape succeeded (debug snapshot: %s)", metricPrefix, result.OutputPath)
	} else {
		log.Printf("%s scrape succeeded (imported directly into runtime projections)", metricPrefix)
	}
	if err := r.publishBundle(ctx, now); err != nil {
		if isFatalRuntimeSchemaError(err) {
			return false, err
		}
		log.Printf("static bundle publish failed: %v", err)
	}
	if err := r.cleanupPreviousServiceDate(ctx, localNow); err != nil {
		if isFatalRuntimeSchemaError(err) {
			return false, err
		}
		log.Printf("%s cleanup previous service date failed: %v", metricPrefix, err)
	}
	return true, nil
}

func (r *Runner) refreshReadModel(ctx context.Context, now time.Time) {
	loader, ok := r.readModel.(readModelBootstrapper)
	if !ok || loader == nil {
		return
	}
	if err := loader.LoadForAccess(ctx, now); err != nil {
		log.Printf("schedule read model refresh failed: %v", err)
	}
}

func (r *Runner) publishBundle(ctx context.Context, now time.Time) error {
	if r.bundlePublisher == nil {
		return nil
	}
	return r.bundlePublisher.Publish(ctx, now)
}

func (r *Runner) cleanupPreviousServiceDate(ctx context.Context, localNow time.Time) error {
	dailyCutoff := time.Date(localNow.Year(), localNow.Month(), localNow.Day(), r.scraperDailyHour, 0, 0, 0, r.loc)
	if localNow.Before(dailyCutoff) {
		return nil
	}
	serviceDate := localNow.AddDate(0, 0, -1).Format("2006-01-02")
	if serviceDate == "" {
		return nil
	}
	if _, err := r.store.DeleteTrainDataByServiceDate(ctx, serviceDate); err != nil {
		return err
	}
	return nil
}

func isFatalRuntimeSchemaError(err error) bool {
	return errors.Is(err, spacetime.ErrLiveSchemaOutdated)
}
