package scrape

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

// Orchestrator is the process boundary to the owned Go GTFS importer.
type Orchestrator struct {
	executable, url, userAgent, outDir string
	timeout                            time.Duration
	minTrains                          int
}

type RunResult struct {
	Snapshot   SnapshotFile `json:"snapshot"`
	OutputPath string       `json:"output_path"`
	Stats      Stats        `json:"stats"`
}

func NewOrchestrator(executable, url, userAgent string, timeout time.Duration, outDir string, minTrains int) *Orchestrator {
	return &Orchestrator{executable: executable, url: url, userAgent: userAgent, timeout: timeout, outDir: outDir, minTrains: minTrains}
}

func (o *Orchestrator) Run(ctx context.Context, serviceDate time.Time) (RunResult, error) {
	command := exec.CommandContext(ctx, o.executable,
		"--date", serviceDate.Format("2006-01-02"),
		"--out-dir", o.outDir,
		"--min-trains", strconv.Itoa(o.minTrains),
		"--timeout-sec", strconv.FormatInt(int64(o.timeout/time.Second), 10),
		"--vivi-gtfs-url", o.url,
		"--snapshot-stdout")
	command.WaitDelay = time.Second
	command.Env = append(os.Environ(), "TZ="+serviceDate.Location().String(), "SCRAPER_USER_AGENT="+o.userAgent)
	var stderr bytes.Buffer
	command.Stderr = &stderr
	output, err := command.Output()
	if ctx.Err() != nil {
		return RunResult{}, ctx.Err()
	}
	if err != nil {
		return RunResult{}, fmt.Errorf("schedule importer: %w: %s", err, strings.TrimSpace(stderr.String()))
	}
	var result RunResult
	if err := json.Unmarshal(output, &result); err != nil {
		return RunResult{}, fmt.Errorf("decode schedule import: %w", err)
	}
	if len(result.Snapshot.Trains) == 0 || result.Stats.TrainsMerged != len(result.Snapshot.Trains) {
		return RunResult{}, fmt.Errorf("schedule importer returned an incomplete snapshot")
	}
	return result, nil
}
