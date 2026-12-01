package main

import (
	"context"
	"os"
	"path/filepath"
	"reflect"
	"testing"

	"modernc.org/sqlite"
)

func TestReadOnlySQLiteBackupIncludesCommittedWAL(t *testing.T) {
	root := t.TempDir()
	source, dest := filepath.Join(root, "source.db"), filepath.Join(root, "backup.db")
	writer := connection(source, false)
	defer writer.Close()
	for _, sql := range []string{"PRAGMA journal_mode=WAL", "CREATE TABLE data (n, value)", "INSERT INTO data VALUES (1, X'00ff')"} {
		if _, err := writer.Exec(sql); err != nil {
			t.Fatal(err)
		}
	}
	if wal, err := os.Stat(source + "-wal"); err != nil || wal.Size() == 0 {
		t.Fatal("fixture has no committed WAL data", err)
	}
	reader := connection(source, true)
	defer reader.Close()
	if _, err := reader.Exec("DELETE FROM data"); err == nil {
		t.Fatal("read-only connection accepted a write")
	}
	if err := os.WriteFile(dest, nil, 0600); err != nil {
		t.Fatal(err)
	}
	conn, err := reader.Conn(context.Background())
	if err != nil {
		t.Fatal(err)
	}
	defer conn.Close()
	err = conn.Raw(func(driver any) error {
		api := driver.(interface {
			NewBackup(string) (*sqlite.Backup, error)
		})
		backup, err := api.NewBackup(databaseURI(dest, false))
		if err != nil {
			return err
		}
		if _, err = backup.Step(-1); err != nil {
			backup.Finish()
			return err
		}
		return backup.Finish()
	})
	if err != nil {
		t.Fatal(err)
	}
	copy := connection(dest, true)
	defer copy.Close()
	if got := queryRows(copy.Query("SELECT n, value FROM data")); !reflect.DeepEqual(got, [][]any{{int64(1), []byte{0, 255}}}) {
		t.Fatal("committed values changed during backup", got)
	}
	if info, err := os.Stat(dest); err != nil || info.Mode().Perm() != 0600 || scalarText(copy, "PRAGMA integrity_check") != "ok" {
		t.Fatal("backup failed its privacy or integrity check", err)
	}
}
