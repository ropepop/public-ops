package operators

import (
	"context"
	"crypto/hmac"
	"crypto/rand"
	"crypto/sha256"
	"encoding/base64"
	"encoding/hex"
	"encoding/json"
	"flag"
	"fmt"
	"github.com/ropepop/ops/workloads/shared-go/telegramweb"
	"github.com/ropepop/ops/workloads/train-bot/internal/config"
	"github.com/ropepop/ops/workloads/train-bot/internal/domain"
	"github.com/ropepop/ops/workloads/train-bot/internal/schedule"
	"github.com/ropepop/ops/workloads/train-bot/internal/spacetime"
	"github.com/ropepop/ops/workloads/train-bot/internal/store"
	"io"
	"os"
	"path/filepath"
	"sort"
	"strconv"
	"strings"
	"time"
)

type options struct {
	host, database, issuer, audience, key, subject, roles, date, zone, dir, cache, limits string
	ttl, timeout, hour                                                                    int
	dry                                                                                   bool
}

func environment(fallback string, keys ...string) string {
	for _, key := range keys {
		if value := strings.TrimSpace(os.Getenv(key)); value != "" {
			return value
		}
	}
	return fallback
}
func envInteger(key string, fallback int) int {
	value, err := strconv.Atoi(strings.TrimSpace(os.Getenv(key)))
	if err == nil {
		return value
	}
	return fallback
}
func parseOptions(action string, args []string) options {
	var o options
	fs := flag.NewFlagSet("train-bot "+action, flag.ExitOnError)
	fs.StringVar(&o.host, "spacetime-host", environment("", "TRAIN_RUNTIME_SPACETIME_HOST"), "SpacetimeDB host")
	fs.StringVar(&o.database, "spacetime-database", environment("", "TRAIN_RUNTIME_SPACETIME_DATABASE"), "SpacetimeDB database identity or name")
	fs.StringVar(&o.issuer, "spacetime-issuer", environment("", "TRAIN_RUNTIME_SPACETIME_OIDC_ISSUER", "TRAIN_WEB_SPACETIME_OIDC_ISSUER"), "OIDC issuer used to sign runtime service tokens")
	fs.StringVar(&o.audience, "spacetime-audience", environment("", "TRAIN_RUNTIME_SPACETIME_OIDC_AUDIENCE", "TRAIN_WEB_SPACETIME_OIDC_AUDIENCE"), "OIDC audience for runtime service tokens")
	fs.StringVar(&o.key, "spacetime-key-file", environment("", "TRAIN_RUNTIME_SPACETIME_JWT_PRIVATE_KEY_FILE", "TRAIN_WEB_SPACETIME_JWT_PRIVATE_KEY_FILE"), "RSA private key used to sign runtime service tokens")
	fs.StringVar(&o.subject, "service-subject", environment("", "TRAIN_RUNTIME_SPACETIME_SERVICE_SUBJECT"), "service token subject")
	fs.StringVar(&o.roles, "service-roles", environment("", "TRAIN_RUNTIME_SPACETIME_SERVICE_ROLES"), "comma-separated service roles")
	fs.IntVar(&o.ttl, "token-ttl-sec", envInteger("TRAIN_RUNTIME_SPACETIME_TOKEN_TTL_SEC", 900), "service token lifetime in seconds")
	fs.IntVar(&o.timeout, "http-timeout-sec", envInteger("HTTP_TIMEOUT_SEC", 45), "HTTP timeout in seconds")
	fs.StringVar(&o.date, "service-date", "", "service date in YYYY-MM-DD (defaults to local today)")
	fs.StringVar(&o.zone, "timezone", environment("Europe/Riga", "TZ"), "timezone used to resolve service dates and the dashboard window")
	if action == "spacetime-sync" {
		fs.StringVar(&o.dir, "schedule-dir", environment("", "SCHEDULE_DIR"), "schedule snapshot directory")
		fs.StringVar(&o.cache, "cache-path", environment("", "TRAIN_RUNTIME_CACHE_PATH"), "writable SQLite schedule cache path")
		fs.IntVar(&o.hour, "scraper-daily-hour", envInteger("SCRAPER_DAILY_HOUR", 3), "cutoff hour used by the local schedule manager")
		fs.BoolVar(&o.dry, "dry-run", false, "print the sync plan without replacing the Spacetime schedule")
	} else {
		fs.StringVar(&o.limits, "limits", "1,5,10,20,60", "comma-separated dashboard limits to profile")
	}
	_ = fs.Parse(args)
	o.host = strings.TrimSpace(o.host)
	o.database = strings.TrimSpace(o.database)
	o.issuer = strings.TrimSpace(o.issuer)
	o.audience = strings.TrimSpace(o.audience)
	o.key = strings.TrimSpace(o.key)
	o.subject = strings.TrimSpace(o.subject)
	o.roles = strings.TrimSpace(o.roles)
	o.zone = strings.TrimSpace(o.zone)
	o.date = strings.TrimSpace(o.date)
	o.dir = strings.TrimSpace(o.dir)
	o.cache = strings.TrimSpace(o.cache)
	return o
}
func Run(ctx context.Context, stdout io.Writer, action string, args []string) error {
	if action == "test-login-link" {
		return loginLink(stdout)
	}
	o := parseOptions(action, args)
	if action == "spacetime-sync" && o.dir == "" {
		return fmt.Errorf("schedule directory is required")
	}
	for _, field := range []struct{ value, label string }{{o.host, "spacetime host"}, {o.database, "spacetime database"}, {o.key, "spacetime key file"}} {
		if field.value == "" {
			return fmt.Errorf("%s is required", field.label)
		}
	}
	loc, err := time.LoadLocation(o.zone)
	if err != nil {
		return fmt.Errorf("invalid timezone: %w", err)
	}
	if o.date == "" {
		o.date = time.Now().In(loc).Format("2006-01-02")
	}
	var limits []int
	if action == "spacetime-profile" {
		limits, err = parseLimits(o.limits)
		if err != nil {
			return fmt.Errorf("parse limits: %w", err)
		}
	}
	roles := []string{}
	for _, role := range strings.Split(o.roles, ",") {
		if role = strings.TrimSpace(role); role != "" {
			roles = append(roles, role)
		}
	}
	db, err := spacetime.NewSyncer(spacetime.SyncConfig{Host: o.host, Database: o.database, Issuer: o.issuer, Audience: o.audience, JWTPrivateKeyFile: o.key, ServiceSubject: o.subject, ServiceRoles: roles, TokenTTL: time.Duration(o.ttl) * time.Second, HTTPTimeout: time.Duration(o.timeout) * time.Second})
	if err != nil {
		return fmt.Errorf("configure spacetime syncer: %w", err)
	}
	if action == "spacetime-sync" {
		return syncSchedule(ctx, stdout, o, loc, db)
	}
	return profile(ctx, stdout, o, loc, db, limits)
}
func syncSchedule(ctx context.Context, stdout io.Writer, o options, loc *time.Location, db *spacetime.Syncer) error {
	path := o.cache
	if path == "" {
		path = filepath.Join(filepath.Dir(o.dir), "train-runtime-cache.db")
	}
	path = filepath.Clean(path)
	if path == "." {
		return fmt.Errorf("runtime cache path is required")
	}
	if err := os.MkdirAll(filepath.Dir(path), 0750); err != nil {
		return err
	}
	cache, err := store.NewSQLiteStore(path)
	if err != nil {
		return err
	}
	defer cache.Close()
	if err := cache.Migrate(ctx); err != nil {
		return err
	}
	manager := schedule.NewManager(cache, o.dir, loc, o.hour)
	if err := manager.LoadServiceDate(ctx, o.date); err != nil {
		return err
	}
	if _, err := db.CallReducer(ctx, "service_set_runtime_config", []any{o.hour}); err != nil {
		return err
	}
	parsed, err := time.Parse("2006-01-02", o.date)
	if err != nil {
		return fmt.Errorf("parse service date: %w", err)
	}
	if parsed.Format("2006-01-02") != o.date {
		return fmt.Errorf("parse service date: expected YYYY-MM-DD")
	}
	trains, err := cache.ListTrainInstancesByDate(ctx, o.date)
	if err != nil {
		return err
	}
	if len(trains) == 0 {
		return fmt.Errorf("local schedule snapshot for %s is empty", o.date)
	}
	stations, err := cache.ListStationsByDate(ctx, o.date)
	if err != nil {
		return err
	}
	stops := []domain.TrainStop{}
	versions := map[string]bool{}
	for _, train := range trains {
		rows, err := cache.ListTrainStops(ctx, train.ID)
		if err != nil {
			return err
		}
		stops = append(stops, rows...)
		if version := strings.TrimSpace(train.SourceVersion); version != "" {
			versions[version] = true
		}
	}
	list := []string{}
	for version := range versions {
		list = append(list, version)
	}
	sort.Strings(list)
	source := strings.Join(list, ",")
	if source == "" {
		source = "snapshot-unknown"
	}
	existing, _, err := db.ServiceGetSchedule(ctx, o.date)
	if err != nil {
		return err
	}
	before := 0
	if existing != nil {
		before = 1
	}
	status := "dry-run"
	if !o.dry {
		state := store.NewSpacetimeStore(db, loc)
		if _, _, _, err := state.ReplaceScheduleSnapshot(ctx, o.date, source, stations, trains, stops); err != nil {
			return err
		}
		status = "synced"
	}
	_, err = fmt.Fprintf(stdout, "status: %s\nservice date: %s\nsource version: %s\nlocal snapshot: stations=%d trains=%d stops=%d\nspacetime before: stations=0 trains=%d stops=0\n", status, o.date, source, len(stations), len(trains), len(stops), before)
	return err
}
func profile(ctx context.Context, stdout io.Writer, o options, loc *time.Location, db *spacetime.Syncer, limits []int) error {
	now := time.Now().In(loc)
	result := profileResult{GeneratedAtUTC: time.Now().UTC().Format(time.RFC3339), NowLocal: now.Format(time.RFC3339), Timezone: loc.String(), Host: o.host, Database: o.database}
	started := time.Now()
	day, trips, err := db.ServiceGetSchedule(ctx, o.date)
	if err != nil {
		return fmt.Errorf("service_get_schedule: %w", err)
	}
	window, err := dashboardWindowTrips(trips, now, loc)
	if err != nil {
		return fmt.Errorf("match dashboard window: %w", err)
	}
	result.Schedule = scheduleTiming{ServiceDate: o.date, DurationMs: durationMs(time.Since(started)), TripsReturned: len(trips), StationsReturned: stationCount(day), WindowTrips: len(window)}
	for _, limit := range limits {
		count := min(limit, len(window))
		if count == 0 {
			continue
		}
		started := time.Now()
		payload, err := db.CallProcedure(ctx, "get_public_dashboard", []any{count})
		if err != nil {
			return err
		}
		returned, size := dashboardPayloadStats(payload)
		result.DashboardProcedures = append(result.DashboardProcedures, dashboardProcedureTiming{Limit: limit, TrainCount: count, TrainsReturned: returned, PayloadBytes: size, DurationMs: durationMs(time.Since(started))})
		started = time.Now()
		activities := 0
		for _, trip := range window[:count] {
			for range 2 {
				row, err := db.ServiceGetTrip(ctx, strings.TrimSpace(trip.ID))
				if err != nil {
					return err
				}
				filter := spacetime.ListActivitiesFilter{ScopeType: "train", SubjectID: strings.TrimSpace(trip.ID)}
				if row != nil {
					filter.ServiceDate = strings.TrimSpace(row.ServiceDate)
				}
				rows, err := db.ServiceListActivities(ctx, filter)
				if err != nil {
					return err
				}
				activities += len(rows)
			}
		}
		duration := durationMs(time.Since(started))
		result.DashboardFanout = append(result.DashboardFanout, dashboardFanoutTiming{Limit: limit, TrainCount: count, TripCalls: count * 2, ActivityCalls: count * 2, TotalCalls: count * 4, ActivitiesReturned: activities, DurationMs: duration, AvgCallMs: duration / float64(count*4)})
	}
	encoder := json.NewEncoder(stdout)
	encoder.SetEscapeHTML(false)
	encoder.SetIndent("", "  ")
	return encoder.Encode(result)
}
func loginLink(stdout io.Writer) error {
	cfg, err := config.Load()
	if err != nil {
		return fmt.Errorf("load config: %w", err)
	}
	if !cfg.TrainWebEnabled {
		return fmt.Errorf("mint test login link: TRAIN_WEB_ENABLED must be true")
	}
	if !cfg.TrainWebTestLoginEnabled {
		return fmt.Errorf("mint test login link: TRAIN_WEB_TEST_LOGIN_ENABLED must be true")
	}
	secret, err := telegramweb.LoadSessionSecret(cfg.TrainWebTestTicketSecretFile, "train web test ticket secret")
	if err != nil {
		return err
	}
	nonce := make([]byte, 16)
	if _, err := rand.Read(nonce); err != nil {
		return err
	}
	now := time.Now().Unix()
	claims := struct {
		IssuedAt  int64  `json:"iat"`
		ExpiresAt int64  `json:"exp"`
		Nonce     string `json:"nonce"`
	}{now, now + int64(cfg.TrainWebTestTicketTTLSec), hex.EncodeToString(nonce)}
	payload, err := json.Marshal(claims)
	if err != nil {
		return err
	}
	mac := hmac.New(sha256.New, secret)
	_, _ = mac.Write(payload)
	token := base64.RawURLEncoding.EncodeToString(payload) + "." + base64.RawURLEncoding.EncodeToString(mac.Sum(nil))
	_, err = fmt.Fprintf(stdout, "%s/app?test_ticket=%s\n", strings.TrimRight(strings.TrimSpace(cfg.TrainWebPublicBaseURL), "/"), token)
	return err
}
