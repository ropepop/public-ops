package main

import (
	"context"
	"database/sql"
	"encoding/hex"
	"errors"
	"math"
	"net/url"
	"os"
	"path/filepath"
	"sort"
	"strconv"
	"strings"
	"syscall"
	"time"
	"unicode/utf8"

	"modernc.org/sqlite"
)

func databaseURI(path string, readOnly bool) string {
	values := url.Values{"_pragma": {"busy_timeout(30000)"}}
	if readOnly {
		values.Set("mode", "ro")
	}
	return (&url.URL{Scheme: "file", Path: path, RawQuery: values.Encode()}).String()
}
func connection(path string, readOnly bool) *sql.DB {
	c, err := sql.Open("sqlite", databaseURI(path, readOnly))
	checked(err)
	c.SetMaxOpenConns(1)
	if err = c.Ping(); err != nil {
		c.Close()
		checked(err)
	}
	return c
}
func queryRows(rows *sql.Rows, err error) [][]any {
	checked(err)
	defer rows.Close()
	columns, err := rows.Columns()
	checked(err)
	var result [][]any
	for rows.Next() {
		values := make([]any, len(columns))
		targets := make([]any, len(columns))
		for i := range values {
			targets[i] = &values[i]
		}
		checked(rows.Scan(targets...))
		for _, v := range values {
			if s, ok := v.(string); ok {
				require(utf8.ValidString(s), "unexpected_failure")
			}
		}
		result = append(result, values)
	}
	checked(rows.Err())
	return result
}
func sqlText(v any) string {
	s, ok := v.(string)
	require(ok && utf8.ValidString(s), "unexpected_failure")
	return s
}
func sqlInt(v any) int64 { n, ok := v.(int64); require(ok, "unexpected_failure"); return n }
func scalarText(c *sql.DB, query string) string {
	var value any
	checked(c.QueryRow(query).Scan(&value))
	return sqlText(value)
}

func backupDatabase() string {
	require(regular(dbPath), "database_missing")
	checked(os.MkdirAll(backups, 0777))
	owner(backups, 0, 0, true)
	mode(backups, 0700)
	timestamp := strings.TrimSpace(output("date", "-u", "+%Y%m%dT%H%M%S%6NZ"))
	dest := filepath.Join(backups, "x-ui-umbrella-"+timestamp+".db")
	file, err := os.OpenFile(dest, os.O_WRONLY|os.O_CREATE|os.O_EXCL, 0600)
	checked(err)
	checked(file.Close())
	success := false
	defer func() {
		if !success {
			_ = syscall.Unlink(dest)
		}
	}()
	source := connection(dbPath, true)
	defer source.Close()
	conn, err := source.Conn(context.Background())
	checked(err)
	defer conn.Close()
	err = conn.Raw(func(driver any) error {
		api, ok := driver.(interface {
			NewBackup(string) (*sqlite.Backup, error)
		})
		if !ok {
			return errors.New("SQLite backup unavailable")
		}
		backup, err := api.NewBackup(databaseURI(dest, false))
		if err != nil {
			return err
		}
		finished := false
		defer func() {
			if !finished {
				_ = backup.Finish()
			}
		}()
		for {
			more, err := backup.Step(100)
			if err == nil && !more {
				break
			}
			if err != nil {
				var code *sqlite.Error
				if !errors.As(err, &code) || (code.Code()&255 != 5 && code.Code()&255 != 6) {
					return err
				}
			}
			time.Sleep(250 * time.Millisecond)
		}
		finished = true
		return backup.Finish()
	})
	checked(err)
	target := connection(dest, false)
	defer target.Close()
	require(scalarText(target, "PRAGMA integrity_check") == "ok", "database_backup_integrity_failed")
	owner(dest, 0, 0, true)
	mode(dest, 0600)
	success = true
	return dest
}

func sqlValue(v any) any {
	switch x := v.(type) {
	case nil:
		return []any{"Null"}
	case int64:
		return []any{"Integer", strconv.FormatInt(x, 10)}
	case float64:
		bits := math.Float64bits(x)
		raw := make([]byte, 8)
		for i := range raw {
			raw[i] = byte(bits >> uint(56-8*i))
		}
		return []any{"Real", hex.EncodeToString(raw)}
	case string:
		require(utf8.ValidString(x), "unexpected_failure")
		return []any{"Text", x}
	case []byte:
		return []any{"Blob", hex.EncodeToString(x)}
	default:
		panic(failure("unexpected_failure"))
	}
}
func validateDatabase() map[string]int64 {
	require(regular(dbPath), "database_missing")
	c := connection(dbPath, true)
	defer c.Close()
	require(scalarText(c, "PRAGMA integrity_check") == "ok", "database_integrity_failed")
	// Expressions retain SQLite values without declared-DATETIME driver conversion.
	rows := queryRows(c.Query("SELECT CASE WHEN 1 THEN protocol END, CASE WHEN 1 THEN port END, CASE WHEN 1 THEN remark END FROM inbounds WHERE enable = 1"))
	for _, row := range rows {
		sqlText(row[0])
		sqlInt(row[1])
		sqlValue(row[2])
	}
	require(len(rows) == 5, "enabled_inbound_count_mismatch")
	remarks := map[string]bool{}
	protocols := map[string]int64{}
	type endpoint struct {
		protocol string
		port     int64
	}
	var endpoints []endpoint
	for _, row := range rows {
		remarks[string(jsonBytes(sqlValue(row[2])))] = true
		p := strings.ToLower(sqlText(row[0]))
		port := sqlInt(row[1])
		protocols[p]++
		endpoints = append(endpoints, endpoint{p, port})
	}
	require(len(remarks) == 5, "inbound_names_not_unique")
	require(len(protocols) == 3 && protocols["hysteria"] == 1 && protocols["vless"] == 3 && protocols["wireguard"] == 1, "protocol_class_count_mismatch")
	sort.Slice(endpoints, func(i, j int) bool {
		if endpoints[i].protocol != endpoints[j].protocol {
			return endpoints[i].protocol < endpoints[j].protocol
		}
		return endpoints[i].port < endpoints[j].port
	})
	expected := []endpoint{{"hysteria", 8447}, {"vless", 8443}, {"vless", 8446}, {"vless", 18448}, {"wireguard", 51820}}
	for i, v := range endpoints {
		require(v == expected[i], "profile_endpoint_mismatch")
	}
	counts := queryRows(c.Query("SELECT COUNT(*), COUNT(DISTINCT sub_id) FROM clients WHERE enable = 1 AND sub_id IS NOT NULL AND sub_id != ''"))
	clients, identities := sqlInt(counts[0][0]), sqlInt(counts[0][1])
	all := queryRows(c.Query("SELECT COUNT(*) FROM clients WHERE enable = 1"))
	require(clients == 5, "enabled_client_count_mismatch")
	require(sqlInt(all[0][0]) == clients, "enabled_client_without_subscription")
	require(identities == 1, "subscription_identity_count_mismatch")
	attachments := queryRows(c.Query("SELECT COUNT(*), COUNT(DISTINCT ci.client_id), COUNT(DISTINCT ci.inbound_id) FROM client_inbounds AS ci JOIN clients AS c ON c.id = ci.client_id JOIN inbounds AS i ON i.id = ci.inbound_id WHERE c.enable = 1 AND i.enable = 1"))
	require(sqlInt(attachments[0][0]) == 5 && sqlInt(attachments[0][1]) == 5 && sqlInt(attachments[0][2]) == 5, "enabled_client_attachment_mismatch")
	return map[string]int64{"enabled_inbounds": 5, "enabled_clients": 5, "subscription_identities": 1, "protocol_hysteria": 1, "protocol_vless": 3, "protocol_wireguard": 1}
}
func semanticFingerprint(baseline string) string {
	require(regular(dbPath), "database_missing")
	c := connection(dbPath, true)
	defer c.Close()
	schema := connection(baseline, true)
	defer schema.Close()
	var tables []any
	for _, table := range []string{"inbounds", "clients"} {
		var columns []string
		for _, row := range queryRows(schema.Query("PRAGMA table_info(" + table + ")")) {
			name := sqlText(row[1])
			lower := strings.ToLower(name)
			if lower != "up" && lower != "down" && lower != "last_traffic_reset_time" && lower != "last_online" && matches(`^[A-Za-z_][A-Za-z0-9_]*$`, name) {
				columns = append(columns, name)
			}
		}
		hasID := false
		for _, column := range columns {
			if column == "id" {
				hasID = true
			}
		}
		require(len(columns) > 0 && hasID, "database_semantic_schema_invalid")
		var selections []string
		for _, column := range columns {
			selections = append(selections, "CASE WHEN 1 THEN \""+column+"\" END")
		}
		rows := queryRows(c.Query("SELECT " + strings.Join(selections, ", ") + " FROM \"" + table + "\" ORDER BY \"id\""))
		var values []any
		for _, row := range rows {
			var typed []any
			for _, v := range row {
				typed = append(typed, sqlValue(v))
			}
			values = append(values, typed)
		}
		tables = append(tables, []any{table, columns, values})
	}
	// Internal fingerprints compare original typed values; no private data is printed.
	return hash(jsonBytes(tables))
}
func truthy(v any) bool {
	switch x := v.(type) {
	case nil:
		return false
	case bool:
		return x
	case string:
		return x != ""
	case []any:
		return len(x) > 0
	case map[string]any:
		return len(x) > 0
	default:
		n, ok := v.(interface{ Float64() (float64, error) })
		if ok {
			number, err := n.Float64()
			return err != nil || number != 0
		}
		return true
	}
}
func preserveFloor() {
	version := output("docker", "exec", container, "/app/bin/xray-linux-amd64", "version")
	if !strings.HasPrefix(version, "Xray 26.7.11 ") {
		return
	}
	run("docker", "stop", "--time", "30", container)
	c := connection(dbPath, false)
	defer c.Close()
	transaction, err := c.Begin()
	checked(err)
	defer transaction.Rollback()
	rows := queryRows(transaction.Query("SELECT CASE WHEN 1 THEN id END, CASE WHEN 1 THEN stream_settings END FROM inbounds WHERE protocol = 'vless'"))
	for _, row := range rows {
		id := sqlInt(row[0])
		stream := decode([]byte(sqlText(row[1])), "unexpected_failure")
		if reality, ok := get(stream, "realitySettings").(map[string]any); ok && !truthy(reality["minClientVer"]) {
			reality["minClientVer"] = "26.3.27"
			_, err := transaction.Exec("UPDATE inbounds SET stream_settings = ? WHERE id = ?", string(jsonBytes(stream)), id)
			checked(err)
		}
	}
	checked(transaction.Commit())
}
