package live

import (
	"bytes"
	"context"
	"encoding/json"
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
)

// runNative follows the existing catalog helper packaging contract. A failed
// helper is an error, never an empty successful feed or a Go fallback.
func runNative(ctx context.Context, request, result any) error {
	executable := strings.TrimSpace(os.Getenv("SATIKSME_LIVE_EXECUTABLE"))
	if executable == "" {
		self, err := os.Executable()
		if err != nil {
			return fmt.Errorf("locate live helper: %w", err)
		}
		executable = filepath.Join(filepath.Dir(self), "satiksme-live")
	}
	body, err := json.Marshal(request)
	if err != nil {
		return fmt.Errorf("encode live helper request: %w", err)
	}
	command := exec.CommandContext(ctx, executable)
	command.Stdin = bytes.NewReader(body)
	var stderr bytes.Buffer
	command.Stderr = &stderr
	output, err := command.Output()
	if ctx.Err() != nil {
		return ctx.Err()
	}
	if err != nil {
		return fmt.Errorf("Rust live helper: %w: %s", err, strings.TrimSpace(stderr.String()))
	}
	if err := json.Unmarshal(output, result); err != nil {
		return fmt.Errorf("decode Rust live result: %w", err)
	}
	return nil
}
