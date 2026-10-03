use crate::{Result, domain::*, time::Time};
use rusqlite::{Connection, OptionalExtension, Params, Row, params};
use std::{collections::BTreeMap, path::Path, sync::Mutex};

pub struct ScheduleCache(Mutex<Connection>);
impl ScheduleCache {
    pub fn open(path: &Path) -> Result<Self> {
        let connection = Connection::open(path)?;
        // The former driver did not install a busy handler or enable foreign keys.
        connection.busy_timeout(std::time::Duration::ZERO)?;
        connection.pragma_update(None, "foreign_keys", "OFF")?;
        Ok(Self(Mutex::new(connection)))
    }
    pub fn migrate(&self) -> Result<()> {
        let mut connection = self.0.lock().unwrap();
        connection.execute_batch("CREATE TABLE IF NOT EXISTS schema_migrations(version TEXT PRIMARY KEY, applied_at TEXT NOT NULL)")?;
        migrate(
            &mut connection,
            "001_init.sql",
            include_str!("../../internal/store/migrations/001_init.sql"),
        )?;
        migrate(
            &mut connection,
            "002_station_checkin.sql",
            include_str!("../../internal/store/migrations/002_station_checkin.sql"),
        )?;
        migrate(
            &mut connection,
            "003_train_mutes.sql",
            include_str!("../../internal/store/migrations/003_train_mutes.sql"),
        )?;
        migrate(
            &mut connection,
            "004_favorite_routes.sql",
            include_str!("../../internal/store/migrations/004_favorite_routes.sql"),
        )?;
        migrate(
            &mut connection,
            "005_train_stops_seq_primary_key.sql",
            include_str!("../../internal/store/migrations/005_train_stops_seq_primary_key.sql"),
        )?;
        migrate(
            &mut connection,
            "006_station_sightings_and_station_coords.sql",
            include_str!(
                "../../internal/store/migrations/006_station_sightings_and_station_coords.sql"
            ),
        )?;
        migrate(
            &mut connection,
            "007_global_station_sighting_alerts.sql",
            include_str!("../../internal/store/migrations/007_global_station_sighting_alerts.sql"),
        )?;
        migrate(
            &mut connection,
            "008_incident_feedback.sql",
            include_str!("../../internal/store/migrations/008_incident_feedback.sql"),
        )?;
        migrate(
            &mut connection,
            "009_incident_vote_events.sql",
            include_str!("../../internal/store/migrations/009_incident_vote_events.sql"),
        )?;
        migrate(
            &mut connection,
            "010_undo_checkouts.sql",
            include_str!("../../internal/store/migrations/010_undo_checkouts.sql"),
        )?;
        migrate(
            &mut connection,
            "011_test_login_tickets.sql",
            include_str!("../../internal/store/migrations/011_test_login_tickets.sql"),
        )?;
        migrate(
            &mut connection,
            "012_route_checkins.sql",
            include_str!("../../internal/store/migrations/012_route_checkins.sql"),
        )?;
        migrate(
            &mut connection,
            "013_location_reports.sql",
            include_str!("../../internal/store/migrations/013_location_reports.sql"),
        )?;
        canonicalize(&mut connection)?;
        Ok(())
    }
    fn query<T>(
        &self,
        sql: &str,
        values: impl Params,
        read: impl FnMut(&Row<'_>) -> rusqlite::Result<T>,
    ) -> Result<Vec<T>> {
        let connection = self.0.lock().unwrap();
        let mut statement = connection.prepare(sql)?;
        Ok(statement
            .query_map(values, read)?
            .collect::<rusqlite::Result<Vec<_>>>()?)
    }
    pub fn trains(&self, date: &str) -> Result<Vec<TrainInstance>> {
        self.query(r#"SELECT id, service_date, from_station, to_station, departure_at, arrival_at, source_version
		FROM train_instances
		WHERE service_date = ?
		ORDER BY departure_at ASC"#, params![date], read_train)
    }
    pub fn trains_window(&self, date: &str, start: Time, end: Time) -> Result<Vec<TrainInstance>> {
        self.query(r#"SELECT id, service_date, from_station, to_station, departure_at, arrival_at, source_version
		FROM train_instances
		WHERE service_date = ?
		AND departure_at >= ? AND departure_at <= ?
		ORDER BY departure_at ASC"#, params![date, start.seconds(), end.seconds()], read_train)
    }
    pub fn station_window(
        &self,
        date: &str,
        id: &str,
        start: Time,
        end: Time,
    ) -> Result<Vec<StationWindowTrain>> {
        self.query(r#"SELECT t.id, t.service_date, t.from_station, t.to_station, t.departure_at, t.arrival_at, t.source_version,
		       ts.station_id, s.name,
		       COALESCE(ts.departure_at, ts.arrival_at, t.departure_at) AS pass_at
		FROM train_instances t
		INNER JOIN train_stops ts ON ts.train_instance_id = t.id
		INNER JOIN stations s ON s.id = ts.station_id
		WHERE t.service_date = ?
		  AND ts.station_id = ?
		  AND COALESCE(ts.departure_at, ts.arrival_at, t.departure_at) >= ?
		  AND COALESCE(ts.departure_at, ts.arrival_at, t.departure_at) <= ?
		ORDER BY pass_at ASC, t.departure_at ASC"#, params![date, id, start.seconds(), end.seconds()], read_station_window)
    }
    pub fn route_window(
        &self,
        date: &str,
        from: &str,
        to: &str,
        start: Time,
        end: Time,
    ) -> Result<Vec<RouteWindowTrain>> {
        self.query(r#"SELECT t.id, t.service_date, t.from_station, t.to_station, t.departure_at, t.arrival_at, t.source_version,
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
		ORDER BY from_pass_at ASC, t.departure_at ASC"#, params![date, from, to, start.seconds(), end.seconds()], read_route_window)
    }
    pub fn stations(&self, date: &str) -> Result<Vec<Station>> {
        self.query(
            r#"SELECT DISTINCT s.id, s.name, s.normalized_key, s.latitude, s.longitude
		FROM stations s
		INNER JOIN train_stops ts ON ts.station_id = s.id
		INNER JOIN train_instances t ON t.id = ts.train_instance_id
		WHERE t.service_date = ?
		ORDER BY s.name ASC"#,
            params![date],
            read_station,
        )
    }
    pub fn destinations(&self, date: &str, from: &str) -> Result<Vec<Station>> {
        self.query(
            r#"SELECT DISTINCT s.id, s.name, s.normalized_key, s.latitude, s.longitude
		FROM train_instances t
		INNER JOIN train_stops ts_from ON ts_from.train_instance_id = t.id
		INNER JOIN train_stops ts_to ON ts_to.train_instance_id = t.id
		INNER JOIN stations s ON s.id = ts_to.station_id
		WHERE t.service_date = ?
		  AND ts_from.station_id = ?
		  AND ts_to.seq > ts_from.seq
		ORDER BY s.name ASC"#,
            params![date, from],
            read_station,
        )
    }
    pub fn terminal_destinations(&self, date: &str, from: &str) -> Result<Vec<Station>> {
        self.query(
            r#"SELECT DISTINCT s.id, s.name, s.normalized_key, s.latitude, s.longitude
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
		ORDER BY s.name ASC"#,
            params![date, from],
            read_station,
        )
    }
    pub fn stops(&self, train: &str) -> Result<Vec<TrainStop>> {
        self.query(r#"SELECT ts.train_instance_id, ts.station_id, s.name, ts.seq, ts.arrival_at, ts.departure_at, s.latitude, s.longitude
		FROM train_stops ts
		INNER JOIN stations s ON s.id = ts.station_id
		WHERE ts.train_instance_id = ?
		ORDER BY ts.seq ASC"#, params![train], read_stop)
    }
    pub fn train(&self, id: &str) -> Result<Option<TrainInstance>> {
        Ok(self.0.lock().unwrap().query_row(r#"SELECT id, service_date, from_station, to_station, departure_at, arrival_at, source_version
		FROM train_instances WHERE id = ? LIMIT 1"#, [id], read_train).optional()?)
    }
    pub fn station(&self, id: &str) -> Result<Option<Station>> {
        Ok(self
            .0
            .lock()
            .unwrap()
            .query_row(
                r#"SELECT id, name, normalized_key, latitude, longitude
		FROM stations
		WHERE id = ?
		LIMIT 1"#,
                [id],
                read_station,
            )
            .optional()?)
    }
    pub fn has_stops(&self, train: &str) -> Result<bool> {
        Ok(self.0.lock().unwrap().query_row(
            "SELECT COUNT(*) FROM train_stops WHERE train_instance_id = ?",
            [train],
            |row| row.get::<_, i64>(0),
        )? > 0)
    }
    pub fn import(
        &self,
        date: &str,
        source: &str,
        trains: &[TrainInstance],
        stops: &BTreeMap<String, Vec<TrainStop>>,
    ) -> Result<()> {
        let mut connection = self.0.lock().unwrap();
        // Preserve the existing two transaction boundaries; remote publication is
        // completed by the owning Store before either local cache transaction.
        let transaction = connection.transaction()?;
        transaction.execute("DELETE FROM train_instances WHERE service_date = ?", [date])?;
        for train in trains {
            transaction.execute("INSERT INTO train_instances(id,service_date,from_station,to_station,departure_at,arrival_at,source_version) VALUES(?,?,?,?,?,?,?)", params![train.id, date, train.from_station, train.to_station, train.departure_at.seconds(), train.arrival_at.seconds(), source])?;
        }
        transaction.commit()?;
        let transaction = connection.transaction()?;
        transaction.execute("DELETE FROM train_stops WHERE train_instance_id IN (SELECT id FROM train_instances WHERE service_date = ?)", [date])?;
        for (train_id, items) in stops {
            for stop in items {
                let name = stop.station_name.trim();
                if name.is_empty() {
                    continue;
                }
                let id = station_id(name);
                transaction.execute("INSERT INTO stations(id,name,normalized_key,latitude,longitude) VALUES(?,?,?,?,?) ON CONFLICT(normalized_key) DO UPDATE SET name=excluded.name,latitude=COALESCE(excluded.latitude,stations.latitude),longitude=COALESCE(excluded.longitude,stations.longitude)",params![id,name,normalize_station(name),stop.latitude,stop.longitude])?;
                transaction.execute("INSERT INTO train_stops(train_instance_id,station_id,seq,arrival_at,departure_at) VALUES(?,?,?,?,?) ON CONFLICT(train_instance_id,seq) DO UPDATE SET station_id=excluded.station_id,seq=excluded.seq,arrival_at=excluded.arrival_at,departure_at=excluded.departure_at",params![train_id,id,stop.seq,stop.arrival_at.map(Time::seconds),stop.departure_at.map(Time::seconds)])?;
            }
        }
        transaction.commit()?;
        Ok(())
    }
    pub fn delete_date(&self, date: &str) -> Result<(usize, usize)> {
        let date = date.trim();
        if date.is_empty() {
            return Ok((0, 0));
        }
        let connection = self.0.lock().unwrap();
        let trains =
            connection.execute("DELETE FROM train_instances WHERE service_date = ?", [date])?;
        let stops = connection.execute("DELETE FROM train_stops WHERE NOT EXISTS(SELECT 1 FROM train_instances t WHERE t.id = train_stops.train_instance_id)", [])?;
        Ok((trains, stops))
    }
    pub fn cleanup(&self, now: Time, cutoff: Time, oldest: &str) -> Result<serde_json::Value> {
        let connection = self.0.lock().unwrap();
        for query in [
            "UPDATE checkins SET is_active=0 WHERE is_active=1 AND auto_checkout_at < ?",
            "UPDATE route_checkins SET is_active=0 WHERE is_active=1 AND expires_at < ?",
            "UPDATE subscriptions SET is_active=0 WHERE is_active=1 AND expires_at < ?",
            "DELETE FROM train_mutes WHERE muted_until < ?",
            "DELETE FROM test_login_tickets WHERE expires_at <= ?",
        ] {
            let _ = connection.execute(query, [now.seconds()]);
        }
        let mut counts = serde_json::json!({});
        for (key, table, column) in [
            ("checkinsDeleted", "checkins", "auto_checkout_at"),
            ("routeCheckinsDeleted", "route_checkins", "expires_at"),
            ("subscriptionsDeleted", "subscriptions", "expires_at"),
            ("reportsDeleted", "report_events", "created_at"),
            (
                "stationSightingsDeleted",
                "station_sighting_events",
                "created_at",
            ),
            (
                "locationReportsDeleted",
                "location_report_events",
                "created_at",
            ),
        ] {
            counts[key] = connection
                .execute(
                    &format!("DELETE FROM {table} WHERE {column} < ?"),
                    [cutoff.seconds()],
                )?
                .into();
        }
        counts["reportsDeleted"] = (counts["reportsDeleted"].as_u64().unwrap()
            + counts["locationReportsDeleted"].as_u64().unwrap())
        .into();
        counts
            .as_object_mut()
            .unwrap()
            .remove("locationReportsDeleted");
        counts["trainsDeleted"] = connection
            .execute(
                "DELETE FROM train_instances WHERE service_date < ?",
                [oldest],
            )?
            .into();
        counts["trainStopsDeleted"] = connection.execute("DELETE FROM train_stops WHERE NOT EXISTS(SELECT 1 FROM train_instances t WHERE t.id=train_stops.train_instance_id)", [])?.into();
        Ok(counts)
    }
}
fn migrate(connection: &mut Connection, name: &str, sql: &str) -> Result<()> {
    if connection.query_row(
        "SELECT COUNT(*) FROM schema_migrations WHERE version=?",
        [name],
        |row| row.get::<_, i64>(0),
    )? > 0
    {
        return Ok(());
    }
    let transaction = connection.transaction()?;
    transaction.execute_batch(sql)?;
    transaction.execute(
        "INSERT INTO schema_migrations(version,applied_at) VALUES(?,?)",
        params![name, Time::now().seconds()],
    )?;
    transaction.commit()?;
    Ok(())
}
fn canonicalize(connection: &mut Connection) -> Result<()> {
    let transaction = connection.transaction()?;
    let stations = transaction
        .prepare("SELECT id,name,normalized_key,latitude,longitude FROM stations ORDER BY id")?
        .query_map([], read_station)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let changed: Vec<_> = stations
        .into_iter()
        .filter(|s| s.id != station_id(&s.name) || s.normalized_key != normalize_station(&s.name))
        .collect();
    if changed.is_empty() {
        return Ok(());
    }
    transaction.execute_batch("PRAGMA defer_foreign_keys=ON")?;
    for station in &changed {
        transaction.execute("DELETE FROM stations WHERE id=?", [&station.id])?;
    }
    for station in &changed {
        let id = station_id(&station.name);
        transaction.execute("INSERT INTO stations(id,name,normalized_key,latitude,longitude) VALUES(?,?,?,?,?) ON CONFLICT(id) DO UPDATE SET latitude=COALESCE(stations.latitude,excluded.latitude),longitude=COALESCE(stations.longitude,excluded.longitude)", params![id,station.name,normalize_station(&station.name),station.latitude,station.longitude])?;
        transaction.execute(
            "UPDATE train_stops SET station_id=? WHERE station_id=?",
            params![id, station.id],
        )?;
    }
    transaction.commit()?;
    Ok(())
}
fn read_time(row: &Row<'_>, index: usize) -> rusqlite::Result<Time> {
    row.get::<_, String>(index)?.parse().map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(
            index,
            rusqlite::types::Type::Text,
            Box::new(error),
        )
    })
}
fn read_optional_time(row: &Row<'_>, index: usize) -> rusqlite::Result<Option<Time>> {
    row.get::<_, Option<String>>(index)?
        .map(|value| {
            value.parse().map_err(|error| {
                rusqlite::Error::FromSqlConversionFailure(
                    index,
                    rusqlite::types::Type::Text,
                    Box::new(error),
                )
            })
        })
        .transpose()
}
fn read_train(row: &Row<'_>) -> rusqlite::Result<TrainInstance> {
    Ok(TrainInstance {
        id: row.get(0)?,
        service_date: row.get(1)?,
        from_station: row.get(2)?,
        to_station: row.get(3)?,
        departure_at: read_time(row, 4)?,
        arrival_at: read_time(row, 5)?,
        source_version: row.get(6)?,
    })
}
fn read_station(row: &Row<'_>) -> rusqlite::Result<Station> {
    Ok(Station {
        id: row.get(0)?,
        name: row.get(1)?,
        normalized_key: row.get(2)?,
        latitude: row.get(3)?,
        longitude: row.get(4)?,
    })
}
fn read_stop(row: &Row<'_>) -> rusqlite::Result<TrainStop> {
    Ok(TrainStop {
        train_instance_id: row.get(0)?,
        station_id: row.get(1)?,
        station_name: row.get(2)?,
        seq: row.get(3)?,
        arrival_at: read_optional_time(row, 4)?,
        departure_at: read_optional_time(row, 5)?,
        latitude: row.get(6)?,
        longitude: row.get(7)?,
    })
}
fn read_station_window(row: &Row<'_>) -> rusqlite::Result<StationWindowTrain> {
    Ok(StationWindowTrain {
        train: read_train(row)?,
        station_id: row.get(7)?,
        station_name: row.get(8)?,
        pass_at: read_time(row, 9)?,
    })
}
fn read_route_window(row: &Row<'_>) -> rusqlite::Result<RouteWindowTrain> {
    Ok(RouteWindowTrain {
        train: read_train(row)?,
        from_station_id: row.get(7)?,
        from_station_name: row.get(8)?,
        to_station_id: row.get(9)?,
        to_station_name: row.get(10)?,
        from_pass_at: read_time(row, 11)?,
        to_pass_at: read_time(row, 12)?,
    })
}
