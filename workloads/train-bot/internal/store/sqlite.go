package store

import (
	"context"
	"database/sql"
	"embed"
	"errors"
	"fmt"
	"path"
	"sort"
	"strings"
	"time"

	"github.com/exampleowner/ops/workloads/train-bot/internal/domain"

	_ "modernc.org/sqlite"
)

//go:embed migrations/*.sql
var migrationFS embed.FS

type SQLiteStore struct {
	db *sql.DB
}

func NewSQLiteStore(path string) (*SQLiteStore, error) {
	db, err := sql.Open("sqlite", path)
	if err != nil {
		return nil, fmt.Errorf("open sqlite: %w", err)
	}
	db.SetMaxOpenConns(1)
	return &SQLiteStore{db: db}, nil
}

func (s *SQLiteStore) Close() error {
	return s.db.Close()
}

func (s *SQLiteStore) Migrate(ctx context.Context) error {
	if _, err := s.db.ExecContext(ctx, `
		CREATE TABLE IF NOT EXISTS schema_migrations (
			version TEXT PRIMARY KEY,
			applied_at TEXT NOT NULL
		)
	`); err != nil {
		return fmt.Errorf("create schema_migrations: %w", err)
	}

	entries, err := migrationFS.ReadDir("migrations")
	if err != nil {
		return fmt.Errorf("list migrations: %w", err)
	}
	versions := make([]string, 0, len(entries))
	for _, e := range entries {
		if e.IsDir() {
			continue
		}
		name := e.Name()
		if !strings.HasSuffix(name, ".sql") {
			continue
		}
		versions = append(versions, name)
	}
	sort.Strings(versions)

	for _, version := range versions {
		var exists int
		if err := s.db.QueryRowContext(ctx, `SELECT COUNT(*) FROM schema_migrations WHERE version = ?`, version).Scan(&exists); err != nil {
			return fmt.Errorf("check migration %s: %w", version, err)
		}
		if exists > 0 {
			continue
		}

		sqlBytes, err := migrationFS.ReadFile(path.Join("migrations", version))
		if err != nil {
			return fmt.Errorf("read migration %s: %w", version, err)
		}

		tx, err := s.db.BeginTx(ctx, nil)
		if err != nil {
			return fmt.Errorf("begin migration tx %s: %w", version, err)
		}
		if _, err := tx.ExecContext(ctx, string(sqlBytes)); err != nil {
			_ = tx.Rollback()
			return fmt.Errorf("exec migration %s: %w", version, err)
		}
		if _, err := tx.ExecContext(
			ctx,
			`INSERT INTO schema_migrations(version, applied_at) VALUES (?, ?)`,
			version,
			time.Now().UTC().Format(time.RFC3339),
		); err != nil {
			_ = tx.Rollback()
			return fmt.Errorf("mark migration %s: %w", version, err)
		}
		if err := tx.Commit(); err != nil {
			return fmt.Errorf("commit migration %s: %w", version, err)
		}
	}
	return nil
}

func (s *SQLiteStore) UpsertTrainInstances(ctx context.Context, serviceDate string, sourceVersion string, trains []domain.TrainInstance) error {
	tx, err := s.db.BeginTx(ctx, nil)
	if err != nil {
		return err
	}
	defer tx.Rollback()

	if _, err := tx.ExecContext(ctx, `DELETE FROM train_instances WHERE service_date = ?`, serviceDate); err != nil {
		return err
	}

	stmt, err := tx.PrepareContext(ctx, `
		INSERT INTO train_instances (
			id, service_date, from_station, to_station, departure_at, arrival_at, source_version
		) VALUES (?, ?, ?, ?, ?, ?, ?)
	`)
	if err != nil {
		return err
	}
	defer stmt.Close()

	for _, t := range trains {
		if _, err := stmt.ExecContext(
			ctx,
			t.ID,
			serviceDate,
			t.FromStation,
			t.ToStation,
			t.DepartureAt.UTC().Format(time.RFC3339),
			t.ArrivalAt.UTC().Format(time.RFC3339),
			sourceVersion,
		); err != nil {
			return err
		}
	}

	return tx.Commit()
}

// Only the separate routed schedule cache calls this on startup. Its persisted
// index used to derive IDs differently from the canonical Spacetime database.
// Repair the index atomically without reimporting schedules or touching state.
func (s *SQLiteStore) canonicalizeScheduleStations(ctx context.Context) error {
	tx, err := s.db.BeginTx(ctx, nil)
	if err != nil {
		return err
	}
	defer tx.Rollback()
	rows, err := tx.QueryContext(ctx, `SELECT id, name, normalized_key, latitude, longitude FROM stations ORDER BY id`)
	if err != nil {
		return err
	}
	var changed []domain.Station
	for rows.Next() {
		station, err := scanStationRow(rows)
		if err != nil {
			rows.Close()
			return err
		}
		if station.ID != spacetimeNormalizeStationID(station.Name) || station.NormalizedKey != spacetimeNormalizeStationKey(station.Name) {
			changed = append(changed, station)
		}
	}
	readErr := rows.Err()
	rows.Close()
	if readErr != nil {
		return readErr
	}
	if len(changed) == 0 {
		return nil
	}
	if _, err := tx.ExecContext(ctx, `PRAGMA defer_foreign_keys = ON`); err != nil {
		return err
	}
	// Remove obsolete keys first, including rows that collapse into one canonical
	// station. Existing canonical rows and coordinates take precedence.
	for _, station := range changed {
		if _, err := tx.ExecContext(ctx, `DELETE FROM stations WHERE id = ?`, station.ID); err != nil {
			return err
		}
	}
	for _, station := range changed {
		id := spacetimeNormalizeStationID(station.Name)
		if _, err := tx.ExecContext(ctx, `
			INSERT INTO stations(id, name, normalized_key, latitude, longitude) VALUES (?, ?, ?, ?, ?)
			ON CONFLICT(id) DO UPDATE SET
				latitude = COALESCE(stations.latitude, excluded.latitude),
				longitude = COALESCE(stations.longitude, excluded.longitude)
		`, id, station.Name, spacetimeNormalizeStationKey(station.Name), station.Latitude, station.Longitude); err != nil {
			return err
		}
		if _, err := tx.ExecContext(ctx, `UPDATE train_stops SET station_id = ? WHERE station_id = ?`, id, station.ID); err != nil {
			return err
		}
	}
	return tx.Commit()
}

func (s *SQLiteStore) UpsertTrainStops(ctx context.Context, serviceDate string, stopsByTrain map[string][]domain.TrainStop) error {
	tx, err := s.db.BeginTx(ctx, nil)
	if err != nil {
		return err
	}
	defer tx.Rollback()

	if _, err := tx.ExecContext(ctx, `
		DELETE FROM train_stops
		WHERE train_instance_id IN (
			SELECT id FROM train_instances WHERE service_date = ?
		)
	`, serviceDate); err != nil {
		return err
	}

	for trainID, stops := range stopsByTrain {
		for _, stop := range stops {
			name := strings.TrimSpace(stop.StationName)
			if name == "" {
				continue
			}
			stationID := spacetimeNormalizeStationID(name)
			normalized := spacetimeNormalizeStationKey(name)
			var latitude any
			var longitude any
			if stop.Latitude != nil {
				latitude = *stop.Latitude
			}
			if stop.Longitude != nil {
				longitude = *stop.Longitude
			}
			if _, err := tx.ExecContext(ctx, `
				INSERT INTO stations(id, name, normalized_key, latitude, longitude)
				VALUES (?, ?, ?, ?, ?)
				ON CONFLICT(normalized_key) DO UPDATE SET
					name = excluded.name,
					latitude = COALESCE(excluded.latitude, stations.latitude),
					longitude = COALESCE(excluded.longitude, stations.longitude)
			`, stationID, name, normalized, latitude, longitude); err != nil {
				return err
			}

			var arrival any
			var departure any
			if stop.ArrivalAt != nil {
				arrival = stop.ArrivalAt.UTC().Format(time.RFC3339)
			}
			if stop.DepartureAt != nil {
				departure = stop.DepartureAt.UTC().Format(time.RFC3339)
			}

			if _, err := tx.ExecContext(ctx, `
					INSERT INTO train_stops(train_instance_id, station_id, seq, arrival_at, departure_at)
					VALUES (?, ?, ?, ?, ?)
					ON CONFLICT(train_instance_id, seq) DO UPDATE SET
						station_id = excluded.station_id,
						seq = excluded.seq,
						arrival_at = excluded.arrival_at,
						departure_at = excluded.departure_at
				`, trainID, stationID, stop.Seq, arrival, departure); err != nil {
				return err
			}
		}
	}

	return tx.Commit()
}

func (s *SQLiteStore) ListTrainInstancesByDate(ctx context.Context, serviceDate string) ([]domain.TrainInstance, error) {
	rows, err := s.db.QueryContext(ctx, `
		SELECT id, service_date, from_station, to_station, departure_at, arrival_at, source_version
		FROM train_instances
		WHERE service_date = ?
		ORDER BY departure_at ASC
	`, serviceDate)
	if err != nil {
		return nil, err
	}
	defer rows.Close()
	return scanTrainRows(rows)
}

func (s *SQLiteStore) ListTrainInstancesByWindow(ctx context.Context, serviceDate string, start, end time.Time) ([]domain.TrainInstance, error) {
	rows, err := s.db.QueryContext(ctx, `
		SELECT id, service_date, from_station, to_station, departure_at, arrival_at, source_version
		FROM train_instances
		WHERE service_date = ?
		AND departure_at >= ? AND departure_at <= ?
		ORDER BY departure_at ASC
	`, serviceDate, start.UTC().Format(time.RFC3339), end.UTC().Format(time.RFC3339))
	if err != nil {
		return nil, err
	}
	defer rows.Close()
	return scanTrainRows(rows)
}

func (s *SQLiteStore) ListStationWindowTrains(ctx context.Context, serviceDate string, stationID string, start, end time.Time) ([]domain.StationWindowTrain, error) {
	rows, err := s.db.QueryContext(ctx, `
		SELECT t.id, t.service_date, t.from_station, t.to_station, t.departure_at, t.arrival_at, t.source_version,
		       ts.station_id, s.name,
		       COALESCE(ts.departure_at, ts.arrival_at, t.departure_at) AS pass_at
		FROM train_instances t
		INNER JOIN train_stops ts ON ts.train_instance_id = t.id
		INNER JOIN stations s ON s.id = ts.station_id
		WHERE t.service_date = ?
		  AND ts.station_id = ?
		  AND COALESCE(ts.departure_at, ts.arrival_at, t.departure_at) >= ?
		  AND COALESCE(ts.departure_at, ts.arrival_at, t.departure_at) <= ?
		ORDER BY pass_at ASC, t.departure_at ASC
	`, serviceDate, stationID, start.UTC().Format(time.RFC3339), end.UTC().Format(time.RFC3339))
	if err != nil {
		return nil, err
	}
	defer rows.Close()

	out := make([]domain.StationWindowTrain, 0)
	for rows.Next() {
		var (
			item            domain.StationWindowTrain
			departureAtText string
			arrivalAtText   string
			passAtText      string
		)
		if err := rows.Scan(
			&item.Train.ID,
			&item.Train.ServiceDate,
			&item.Train.FromStation,
			&item.Train.ToStation,
			&departureAtText,
			&arrivalAtText,
			&item.Train.SourceVersion,
			&item.StationID,
			&item.StationName,
			&passAtText,
		); err != nil {
			return nil, err
		}
		departureAt, err := time.Parse(time.RFC3339, departureAtText)
		if err != nil {
			return nil, err
		}
		arrivalAt, err := time.Parse(time.RFC3339, arrivalAtText)
		if err != nil {
			return nil, err
		}
		passAt, err := time.Parse(time.RFC3339, passAtText)
		if err != nil {
			return nil, err
		}
		item.Train.DepartureAt = departureAt
		item.Train.ArrivalAt = arrivalAt
		item.PassAt = passAt
		out = append(out, item)
	}
	return out, rows.Err()
}

func (s *SQLiteStore) ListRouteWindowTrains(ctx context.Context, serviceDate string, fromStationID string, toStationID string, start, end time.Time) ([]domain.RouteWindowTrain, error) {
	rows, err := s.db.QueryContext(ctx, `
		SELECT t.id, t.service_date, t.from_station, t.to_station, t.departure_at, t.arrival_at, t.source_version,
		       s_from.id, s_from.name,
		       s_to.id, s_to.name,
		       COALESCE(ts_from.departure_at, ts_from.arrival_at, t.departure_at) AS from_pass_at,
		       COALESCE(ts_to.arrival_at, ts_to.departure_at, t.arrival_at) AS to_pass_at
		FROM train_instances t
		INNER JOIN train_stops ts_from ON ts_from.train_instance_id = t.id
		INNER JOIN train_stops ts_to ON ts_to.train_instance_id = t.id
		INNER JOIN stations s_from ON s_from.id = ts_from.station_id
		INNER JOIN stations s_to ON s_to.id = ts_to.station_id
		WHERE t.service_date = ?
		  AND ts_from.station_id = ?
		  AND ts_to.station_id = ?
		  AND ts_from.seq < ts_to.seq
		  AND COALESCE(ts_from.departure_at, ts_from.arrival_at, t.departure_at) >= ?
		  AND COALESCE(ts_from.departure_at, ts_from.arrival_at, t.departure_at) <= ?
		ORDER BY from_pass_at ASC, t.departure_at ASC
	`, serviceDate, fromStationID, toStationID, start.UTC().Format(time.RFC3339), end.UTC().Format(time.RFC3339))
	if err != nil {
		return nil, err
	}
	defer rows.Close()

	out := make([]domain.RouteWindowTrain, 0)
	for rows.Next() {
		var (
			item            domain.RouteWindowTrain
			departureAtText string
			arrivalAtText   string
			fromPassAtText  string
			toPassAtText    string
		)
		if err := rows.Scan(
			&item.Train.ID,
			&item.Train.ServiceDate,
			&item.Train.FromStation,
			&item.Train.ToStation,
			&departureAtText,
			&arrivalAtText,
			&item.Train.SourceVersion,
			&item.FromStationID,
			&item.FromStationName,
			&item.ToStationID,
			&item.ToStationName,
			&fromPassAtText,
			&toPassAtText,
		); err != nil {
			return nil, err
		}
		departureAt, err := time.Parse(time.RFC3339, departureAtText)
		if err != nil {
			return nil, err
		}
		arrivalAt, err := time.Parse(time.RFC3339, arrivalAtText)
		if err != nil {
			return nil, err
		}
		fromPassAt, err := time.Parse(time.RFC3339, fromPassAtText)
		if err != nil {
			return nil, err
		}
		toPassAt, err := time.Parse(time.RFC3339, toPassAtText)
		if err != nil {
			return nil, err
		}
		item.Train.DepartureAt = departureAt
		item.Train.ArrivalAt = arrivalAt
		item.FromPassAt = fromPassAt
		item.ToPassAt = toPassAt
		out = append(out, item)
	}
	return out, rows.Err()
}

func (s *SQLiteStore) ListStationsByDate(ctx context.Context, serviceDate string) ([]domain.Station, error) {
	rows, err := s.db.QueryContext(ctx, `
		SELECT DISTINCT s.id, s.name, s.normalized_key, s.latitude, s.longitude
		FROM stations s
		INNER JOIN train_stops ts ON ts.station_id = s.id
		INNER JOIN train_instances t ON t.id = ts.train_instance_id
		WHERE t.service_date = ?
		ORDER BY s.name ASC
	`, serviceDate)
	if err != nil {
		return nil, err
	}
	defer rows.Close()
	out := make([]domain.Station, 0)
	for rows.Next() {
		st, err := scanStationRow(rows)
		if err != nil {
			return nil, err
		}
		out = append(out, st)
	}
	return out, rows.Err()
}

func (s *SQLiteStore) ListReachableDestinations(ctx context.Context, serviceDate string, fromStationID string) ([]domain.Station, error) {
	rows, err := s.db.QueryContext(ctx, `
		SELECT DISTINCT s.id, s.name, s.normalized_key, s.latitude, s.longitude
		FROM train_instances t
		INNER JOIN train_stops ts_from ON ts_from.train_instance_id = t.id
		INNER JOIN train_stops ts_to ON ts_to.train_instance_id = t.id
		INNER JOIN stations s ON s.id = ts_to.station_id
		WHERE t.service_date = ?
		  AND ts_from.station_id = ?
		  AND ts_to.seq > ts_from.seq
		ORDER BY s.name ASC
	`, serviceDate, fromStationID)
	if err != nil {
		return nil, err
	}
	defer rows.Close()
	out := make([]domain.Station, 0)
	for rows.Next() {
		st, err := scanStationRow(rows)
		if err != nil {
			return nil, err
		}
		out = append(out, st)
	}
	return out, rows.Err()
}

func (s *SQLiteStore) ListTerminalDestinations(ctx context.Context, serviceDate string, fromStationID string) ([]domain.Station, error) {
	rows, err := s.db.QueryContext(ctx, `
		SELECT DISTINCT s.id, s.name, s.normalized_key, s.latitude, s.longitude
		FROM train_instances t
		INNER JOIN train_stops ts_from ON ts_from.train_instance_id = t.id
		INNER JOIN train_stops ts_last ON ts_last.train_instance_id = t.id
		INNER JOIN stations s ON s.id = ts_last.station_id
		WHERE t.service_date = ?
		  AND ts_from.station_id = ?
		  AND ts_last.seq = (
		    SELECT MAX(ts2.seq)
		    FROM train_stops ts2
		    WHERE ts2.train_instance_id = t.id
		      AND ts2.seq > ts_from.seq
		  )
		ORDER BY s.name ASC
	`, serviceDate, fromStationID)
	if err != nil {
		return nil, err
	}
	defer rows.Close()
	out := make([]domain.Station, 0)
	for rows.Next() {
		st, err := scanStationRow(rows)
		if err != nil {
			return nil, err
		}
		out = append(out, st)
	}
	return out, rows.Err()
}

func (s *SQLiteStore) GetStationByID(ctx context.Context, stationID string) (*domain.Station, error) {
	row := s.db.QueryRowContext(ctx, `
		SELECT id, name, normalized_key, latitude, longitude
		FROM stations
		WHERE id = ?
		LIMIT 1
	`, stationID)
	st, err := scanStationRow(row)
	if err != nil {
		if errors.Is(err, sql.ErrNoRows) {
			return nil, nil
		}
		return nil, err
	}
	return &st, nil
}

func (s *SQLiteStore) ListTrainStops(ctx context.Context, trainID string) ([]domain.TrainStop, error) {
	rows, err := s.db.QueryContext(ctx, `
		SELECT ts.train_instance_id, ts.station_id, s.name, ts.seq, ts.arrival_at, ts.departure_at, s.latitude, s.longitude
		FROM train_stops ts
		INNER JOIN stations s ON s.id = ts.station_id
		WHERE ts.train_instance_id = ?
		ORDER BY ts.seq ASC
	`, trainID)
	if err != nil {
		return nil, err
	}
	defer rows.Close()

	out := make([]domain.TrainStop, 0)
	for rows.Next() {
		var item domain.TrainStop
		var arrivalText sql.NullString
		var departureText sql.NullString
		var latitude sql.NullFloat64
		var longitude sql.NullFloat64
		if err := rows.Scan(
			&item.TrainInstanceID,
			&item.StationID,
			&item.StationName,
			&item.Seq,
			&arrivalText,
			&departureText,
			&latitude,
			&longitude,
		); err != nil {
			return nil, err
		}
		if arrivalText.Valid {
			arrivalAt, err := time.Parse(time.RFC3339, arrivalText.String)
			if err != nil {
				return nil, err
			}
			item.ArrivalAt = &arrivalAt
		}
		if departureText.Valid {
			departureAt, err := time.Parse(time.RFC3339, departureText.String)
			if err != nil {
				return nil, err
			}
			item.DepartureAt = &departureAt
		}
		if latitude.Valid {
			item.Latitude = &latitude.Float64
		}
		if longitude.Valid {
			item.Longitude = &longitude.Float64
		}
		out = append(out, item)
	}
	return out, rows.Err()
}

func (s *SQLiteStore) TrainHasStops(ctx context.Context, trainID string) (bool, error) {
	row := s.db.QueryRowContext(ctx, `
		SELECT COUNT(*) FROM train_stops WHERE train_instance_id = ?
	`, trainID)
	var c int
	if err := row.Scan(&c); err != nil {
		return false, err
	}
	return c > 0, nil
}

func (s *SQLiteStore) GetTrainInstanceByID(ctx context.Context, id string) (*domain.TrainInstance, error) {
	row := s.db.QueryRowContext(ctx, `
		SELECT id, service_date, from_station, to_station, departure_at, arrival_at, source_version
		FROM train_instances WHERE id = ? LIMIT 1
	`, id)
	t, err := scanTrainRow(row)
	if err != nil {
		if errors.Is(err, sql.ErrNoRows) {
			return nil, nil
		}
		return nil, err
	}
	return &t, nil
}

func (s *SQLiteStore) CleanupExpired(ctx context.Context, now time.Time, retention time.Duration, loc *time.Location) (CleanupResult, error) {
	if loc == nil {
		loc = time.UTC
	}
	cutoff := now.Add(-retention)
	oldestKeptServiceDate := now.In(loc).AddDate(0, 0, -1).Format("2006-01-02")
	_, _ = s.db.ExecContext(ctx, `UPDATE checkins SET is_active = 0 WHERE is_active = 1 AND auto_checkout_at < ?`, now.UTC().Format(time.RFC3339))
	_, _ = s.db.ExecContext(ctx, `UPDATE route_checkins SET is_active = 0 WHERE is_active = 1 AND expires_at < ?`, now.UTC().Format(time.RFC3339))
	_, _ = s.db.ExecContext(ctx, `UPDATE subscriptions SET is_active = 0 WHERE is_active = 1 AND expires_at < ?`, now.UTC().Format(time.RFC3339))
	_, _ = s.db.ExecContext(ctx, `DELETE FROM train_mutes WHERE muted_until < ?`, now.UTC().Format(time.RFC3339))
	_, _ = s.db.ExecContext(ctx, `DELETE FROM test_login_tickets WHERE expires_at <= ?`, now.UTC().Format(time.RFC3339))

	resCheckins, err := s.db.ExecContext(ctx, `DELETE FROM checkins WHERE auto_checkout_at < ?`, cutoff.UTC().Format(time.RFC3339))
	if err != nil {
		return CleanupResult{}, err
	}
	resRouteCheckins, err := s.db.ExecContext(ctx, `DELETE FROM route_checkins WHERE expires_at < ?`, cutoff.UTC().Format(time.RFC3339))
	if err != nil {
		return CleanupResult{}, err
	}
	resSubs, err := s.db.ExecContext(ctx, `DELETE FROM subscriptions WHERE expires_at < ?`, cutoff.UTC().Format(time.RFC3339))
	if err != nil {
		return CleanupResult{}, err
	}
	resReports, err := s.db.ExecContext(ctx, `DELETE FROM report_events WHERE created_at < ?`, cutoff.UTC().Format(time.RFC3339))
	if err != nil {
		return CleanupResult{}, err
	}
	resStationSightings, err := s.db.ExecContext(ctx, `DELETE FROM station_sighting_events WHERE created_at < ?`, cutoff.UTC().Format(time.RFC3339))
	if err != nil {
		return CleanupResult{}, err
	}
	resLocationReports, err := s.db.ExecContext(ctx, `DELETE FROM location_report_events WHERE created_at < ?`, cutoff.UTC().Format(time.RFC3339))
	if err != nil {
		return CleanupResult{}, err
	}
	resTrains, err := s.db.ExecContext(ctx, `DELETE FROM train_instances WHERE service_date < ?`, oldestKeptServiceDate)
	if err != nil {
		return CleanupResult{}, err
	}
	resTrainStops, err := s.db.ExecContext(ctx, `
		DELETE FROM train_stops
		WHERE NOT EXISTS (
			SELECT 1 FROM train_instances t
			WHERE t.id = train_stops.train_instance_id
		)
	`)
	if err != nil {
		return CleanupResult{}, err
	}
	checkinsDeleted, _ := resCheckins.RowsAffected()
	routeCheckinsDeleted, _ := resRouteCheckins.RowsAffected()
	subDeleted, _ := resSubs.RowsAffected()
	reportsDeleted, _ := resReports.RowsAffected()
	stationSightingsDeleted, _ := resStationSightings.RowsAffected()
	locationReportsDeleted, _ := resLocationReports.RowsAffected()
	trainStopsDeleted, _ := resTrainStops.RowsAffected()
	trainsDeleted, _ := resTrains.RowsAffected()

	return CleanupResult{
		CheckinsDeleted:         checkinsDeleted,
		RouteCheckinsDeleted:    routeCheckinsDeleted,
		SubscriptionsDeleted:    subDeleted,
		ReportsDeleted:          reportsDeleted + locationReportsDeleted,
		StationSightingsDeleted: stationSightingsDeleted,
		TrainStopsDeleted:       trainStopsDeleted,
		TrainsDeleted:           trainsDeleted,
	}, nil
}

func (s *SQLiteStore) DeleteTrainDataByServiceDate(ctx context.Context, serviceDate string) (CleanupResult, error) {
	serviceDate = strings.TrimSpace(serviceDate)
	if serviceDate == "" {
		return CleanupResult{}, nil
	}
	resTrains, err := s.db.ExecContext(ctx, `DELETE FROM train_instances WHERE service_date = ?`, serviceDate)
	if err != nil {
		return CleanupResult{}, err
	}
	resTrainStops, err := s.db.ExecContext(ctx, `
		DELETE FROM train_stops
		WHERE NOT EXISTS (
			SELECT 1 FROM train_instances t
			WHERE t.id = train_stops.train_instance_id
		)
	`)
	if err != nil {
		return CleanupResult{}, err
	}
	trainsDeleted, _ := resTrains.RowsAffected()
	trainStopsDeleted, _ := resTrainStops.RowsAffected()
	return CleanupResult{
		TrainStopsDeleted: trainStopsDeleted,
		TrainsDeleted:     trainsDeleted,
	}, nil
}

func scanTrainRows(rows *sql.Rows) ([]domain.TrainInstance, error) {
	out := make([]domain.TrainInstance, 0)
	for rows.Next() {
		var (
			t               domain.TrainInstance
			departureAtText string
			arrivalAtText   string
		)
		if err := rows.Scan(
			&t.ID,
			&t.ServiceDate,
			&t.FromStation,
			&t.ToStation,
			&departureAtText,
			&arrivalAtText,
			&t.SourceVersion,
		); err != nil {
			return nil, err
		}
		departureAt, err := time.Parse(time.RFC3339, departureAtText)
		if err != nil {
			return nil, err
		}
		arrivalAt, err := time.Parse(time.RFC3339, arrivalAtText)
		if err != nil {
			return nil, err
		}
		t.DepartureAt = departureAt
		t.ArrivalAt = arrivalAt
		out = append(out, t)
	}
	return out, rows.Err()
}

type trainRowScanner interface {
	Scan(dest ...any) error
}

func scanTrainRow(row trainRowScanner) (domain.TrainInstance, error) {
	var (
		t               domain.TrainInstance
		departureAtText string
		arrivalAtText   string
	)
	if err := row.Scan(
		&t.ID,
		&t.ServiceDate,
		&t.FromStation,
		&t.ToStation,
		&departureAtText,
		&arrivalAtText,
		&t.SourceVersion,
	); err != nil {
		return domain.TrainInstance{}, err
	}
	departureAt, err := time.Parse(time.RFC3339, departureAtText)
	if err != nil {
		return domain.TrainInstance{}, err
	}
	arrivalAt, err := time.Parse(time.RFC3339, arrivalAtText)
	if err != nil {
		return domain.TrainInstance{}, err
	}
	t.DepartureAt = departureAt
	t.ArrivalAt = arrivalAt
	return t, nil
}

func scanStationRow(row trainRowScanner) (domain.Station, error) {
	var (
		item      domain.Station
		latitude  sql.NullFloat64
		longitude sql.NullFloat64
	)
	if err := row.Scan(&item.ID, &item.Name, &item.NormalizedKey, &latitude, &longitude); err != nil {
		return domain.Station{}, err
	}
	if latitude.Valid {
		item.Latitude = &latitude.Float64
	}
	if longitude.Valid {
		item.Longitude = &longitude.Float64
	}
	return item, nil
}
