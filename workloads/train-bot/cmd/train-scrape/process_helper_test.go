package main

import (
	"bytes"
	"context"
	"encoding/json"
	"fmt"
	"os"
	"os/exec"
	"strconv"
	"strings"
	"time"
)

type testImporter struct {
	executable, url, userAgent, outDir string
	timeout                            time.Duration
	minTrains                          int
}

type testRunResult struct {
	Snapshot   Snapshot `json:"snapshot"`
	OutputPath string   `json:"output_path"`
	Stats      Stats    `json:"stats"`
}

func newTestImporter(executable, url, userAgent string, timeout time.Duration, outDir string, minTrains int) *testImporter {
	return &testImporter{executable: executable, url: url, userAgent: userAgent, timeout: timeout, outDir: outDir, minTrains: minTrains}
}

func (o *testImporter) Run(ctx context.Context, serviceDate time.Time) (testRunResult, error) {
	command := exec.CommandContext(ctx, o.executable,
		"--date", serviceDate.Format("2006-01-02"),
		"--out-dir", o.outDir,
		"--min-trains", strconv.Itoa(o.minTrains),
		"--timeout-sec", strconv.FormatInt(int64(o.timeout/time.Second), 10),
		"--vivi-gtfs-url", o.url,
		"--snapshot-stdout")
	command.Env = append(os.Environ(), "TZ="+serviceDate.Location().String(), "SCRAPER_USER_AGENT="+o.userAgent)
	var stderr bytes.Buffer
	command.Stderr = &stderr
	output, err := command.Output()
	if ctx.Err() != nil {
		return testRunResult{}, ctx.Err()
	}
	if err != nil {
		return testRunResult{}, fmt.Errorf("schedule importer: %w: %s", err, strings.TrimSpace(stderr.String()))
	}
	var result testRunResult
	if err := json.Unmarshal(output, &result); err != nil {
		return testRunResult{}, fmt.Errorf("decode schedule import: %w", err)
	}
	if len(result.Snapshot.Trains) == 0 || result.Stats.TrainsMerged != len(result.Snapshot.Trains) {
		return testRunResult{}, fmt.Errorf("schedule importer returned an incomplete snapshot")
	}
	return result, nil
}
