package main

import (
	"bytes"
	"context"
	"os"
	"path/filepath"
	"reflect"
	"testing"

	"modernc.org/sqlite"
)

func TestInstalledSQLiteOnlineBackupAndRawValues(t *testing.T) {
	root := t.TempDir()
	sourcePath := filepath.Join(root, "source.db")
	dest := filepath.Join(root, "backup.db")
	writer := connection(sourcePath, false)
	defer writer.Close()
	for _, statement := range []string{"PRAGMA journal_mode=WAL", "CREATE TABLE values_fixture (n, i, f, b, s, d DATETIME)", "INSERT INTO values_fixture VALUES (NULL,1,1.0,X'0001ff','1','2026-10-14 12:30:00')", "CREATE TABLE pages (payload BLOB)"} {
		if _, err := writer.Exec(statement); err != nil {
			t.Fatal(err)
		}
	}
	if _, err := writer.Exec("INSERT INTO pages VALUES (?)", bytes.Repeat([]byte{0xa5}, 1<<20)); err != nil {
		t.Fatal(err)
	}
	if info, err := os.Stat(sourcePath + "-wal"); err != nil || info.Size() == 0 {
		t.Fatal("fixture has no committed WAL data", err)
	}
	reader := connection(sourcePath, true)
	defer reader.Close()
	if _, err := reader.Exec("INSERT INTO pages VALUES (NULL)"); err == nil {
		t.Fatal("read-only connection allowed a write")
	}
	var busy int
	if err := reader.QueryRow("PRAGMA busy_timeout").Scan(&busy); err != nil || busy != 30000 {
		t.Fatal("busy handler changed", busy, err)
	}
	raw := queryRows(reader.Query("SELECT CASE WHEN 1 THEN n END, CASE WHEN 1 THEN i END, CASE WHEN 1 THEN f END, CASE WHEN 1 THEN b END, CASE WHEN 1 THEN s END, CASE WHEN 1 THEN d END FROM values_fixture"))[0]
	if raw[0] != nil || reflect.TypeOf(raw[1]) != reflect.TypeOf(int64(0)) || reflect.TypeOf(raw[2]) != reflect.TypeOf(float64(0)) || !reflect.DeepEqual(raw[3], []byte{0, 1, 0xff}) || raw[4] != "1" || raw[5] != "2026-10-14 12:30:00" {
		t.Fatal("SQLite storage classes or raw datetime text changed", raw)
	}
	seen := map[string]bool{}
	for _, v := range raw[:5] {
		value := string(jsonBytes(sqlValue(v)))
		if seen[value] {
			t.Fatal("distinct storage classes collide")
		}
		seen[value] = true
	}
	file, err := os.OpenFile(dest, os.O_CREATE|os.O_EXCL|os.O_WRONLY, 0600)
	if err != nil {
		t.Fatal(err)
	}
	if err = file.Close(); err != nil {
		t.Fatal(err)
	}
	conn, err := reader.Conn(context.Background())
	if err != nil {
		t.Fatal(err)
	}
	defer conn.Close()
	err = conn.Raw(func(driver any) error {
		backup, err := driver.(interface {
			NewBackup(string) (*sqlite.Backup, error)
		}).NewBackup(databaseURI(dest, false))
		if err != nil {
			return err
		}
		defer backup.Finish()
		for {
			more, err := backup.Step(100)
			if err != nil {
				return err
			}
			if !more {
				return nil
			}
		}
	})
	if err != nil {
		t.Fatal(err)
	}
	copy := connection(dest, true)
	defer copy.Close()
	if scalarText(copy, "PRAGMA integrity_check") != "ok" {
		t.Fatal("backup integrity failed")
	}
	var count, byteCount int
	if err := copy.QueryRow("SELECT COUNT(*), SUM(length(payload)) FROM pages").Scan(&count, &byteCount); err != nil || count != 1 || byteCount != 1<<20 {
		t.Fatal("committed WAL content lost", count, byteCount, err)
	}
	clone := queryRows(copy.Query("SELECT CASE WHEN 1 THEN n END, CASE WHEN 1 THEN i END, CASE WHEN 1 THEN f END, CASE WHEN 1 THEN b END, CASE WHEN 1 THEN s END, CASE WHEN 1 THEN d END FROM values_fixture"))[0]
	if !reflect.DeepEqual(clone, raw) {
		t.Fatal("backup changed original storage values")
	}
	info, err := os.Stat(dest)
	if err != nil || info.Mode().Perm() != 0600 {
		t.Fatal("backup destination is not private", err)
	}
}
