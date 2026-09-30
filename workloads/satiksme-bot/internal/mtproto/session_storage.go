package mtproto

import (
	"context"
	"fmt"
	"io"
	"os"
	"path/filepath"
	"strings"
	"sync"

	"github.com/gotd/td/session"
)

// AtomicSessionStorage keeps gotd session refreshes crash-safe and private.
type AtomicSessionStorage struct {
	path string
	mu   sync.Mutex
}

func NewAtomicSessionStorage(path string) *AtomicSessionStorage {
	return &AtomicSessionStorage{path: filepath.Clean(strings.TrimSpace(path))}
}

func (s *AtomicSessionStorage) LoadSession(context.Context) ([]byte, error) {
	if s == nil || s.path == "." || s.path == "" {
		return nil, fmt.Errorf("session file is not configured")
	}
	s.mu.Lock()
	defer s.mu.Unlock()
	body, err := os.ReadFile(s.path)
	if os.IsNotExist(err) {
		return nil, session.ErrNotFound
	}
	if err != nil {
		return nil, fmt.Errorf("read Telegram session: %w", err)
	}
	if len(body) == 0 {
		return nil, session.ErrNotFound
	}
	if err := os.Chmod(s.path, 0o600); err != nil {
		return nil, fmt.Errorf("secure Telegram session: %w", err)
	}
	return body, nil
}

func (s *AtomicSessionStorage) StoreSession(_ context.Context, data []byte) error {
	if s == nil || s.path == "." || s.path == "" {
		return fmt.Errorf("session file is not configured")
	}
	if len(data) == 0 {
		return fmt.Errorf("refusing to replace Telegram session with empty data")
	}
	s.mu.Lock()
	defer s.mu.Unlock()
	dir := filepath.Dir(s.path)
	if err := os.MkdirAll(dir, 0o700); err != nil {
		return fmt.Errorf("create Telegram session directory: %w", err)
	}
	tmp, err := os.CreateTemp(dir, ".telegram-session-*")
	if err != nil {
		return fmt.Errorf("create staged Telegram session: %w", err)
	}
	staged := tmp.Name()
	committed := false
	defer func() {
		_ = tmp.Close()
		if !committed {
			_ = os.Remove(staged)
		}
	}()
	if err := tmp.Chmod(0o600); err != nil {
		return fmt.Errorf("secure staged Telegram session: %w", err)
	}
	if _, err := tmp.Write(data); err != nil {
		return fmt.Errorf("write staged Telegram session: %w", err)
	}
	if err := tmp.Sync(); err != nil {
		return fmt.Errorf("sync staged Telegram session: %w", err)
	}
	if err := tmp.Close(); err != nil {
		return fmt.Errorf("close staged Telegram session: %w", err)
	}
	if err := os.Rename(staged, s.path); err != nil {
		return fmt.Errorf("commit Telegram session: %w", err)
	}
	committed = true
	directory, err := os.Open(dir)
	if err != nil {
		return fmt.Errorf("open Telegram session directory: %w", err)
	}
	defer directory.Close()
	if err := directory.Sync(); err != nil {
		return fmt.Errorf("sync Telegram session directory: %w", err)
	}
	return nil
}

// UpdateSessionAtomically runs Telegram authorization against a same-directory
// staging file. The currently working session is not replaced unless the full
// authorization and validation callback succeeds.
func UpdateSessionAtomically(target string, authorize func(stagedSession string) error) error {
	target = filepath.Clean(strings.TrimSpace(target))
	if target == "." || target == string(filepath.Separator) {
		return fmt.Errorf("invalid session file path")
	}
	dir := filepath.Dir(target)
	if err := os.MkdirAll(dir, 0o700); err != nil {
		return fmt.Errorf("create session directory: %w", err)
	}
	tmp, err := os.CreateTemp(dir, ".chat-analyzer-session-*")
	if err != nil {
		return fmt.Errorf("create staged session: %w", err)
	}
	staged := tmp.Name()
	promoted := false
	defer func() {
		_ = tmp.Close()
		if !promoted {
			_ = os.Remove(staged)
		}
	}()
	if err := tmp.Chmod(0o600); err != nil {
		return fmt.Errorf("secure staged session: %w", err)
	}

	current, openErr := os.Open(target)
	switch {
	case openErr == nil:
		if _, err := io.Copy(tmp, current); err != nil {
			_ = current.Close()
			return fmt.Errorf("copy current session to staging: %w", err)
		}
		if err := current.Close(); err != nil {
			return fmt.Errorf("close current session: %w", err)
		}
		if err := tmp.Sync(); err != nil {
			return fmt.Errorf("sync staged session: %w", err)
		}
		if err := tmp.Close(); err != nil {
			return fmt.Errorf("close staged session: %w", err)
		}
	case os.IsNotExist(openErr):
		// gotd distinguishes a missing session from a corrupt empty session.
		if err := tmp.Close(); err != nil {
			return fmt.Errorf("close staged session placeholder: %w", err)
		}
		if err := os.Remove(staged); err != nil {
			return fmt.Errorf("prepare new staged session: %w", err)
		}
	default:
		return fmt.Errorf("open current session: %w", openErr)
	}

	if err := authorize(staged); err != nil {
		return err
	}
	info, err := os.Stat(staged)
	if err != nil {
		return fmt.Errorf("validate staged session: %w", err)
	}
	if !info.Mode().IsRegular() || info.Size() == 0 {
		return fmt.Errorf("authorized session was not persisted")
	}
	if err := os.Chmod(staged, 0o600); err != nil {
		return fmt.Errorf("secure authorized session: %w", err)
	}
	stagedFile, err := os.OpenFile(staged, os.O_RDWR, 0)
	if err != nil {
		return fmt.Errorf("open authorized session for sync: %w", err)
	}
	if err := stagedFile.Sync(); err != nil {
		_ = stagedFile.Close()
		return fmt.Errorf("sync authorized session: %w", err)
	}
	if err := stagedFile.Close(); err != nil {
		return fmt.Errorf("close authorized session: %w", err)
	}
	if err := os.Rename(staged, target); err != nil {
		return fmt.Errorf("promote authorized session: %w", err)
	}
	promoted = true
	if err := syncDirectory(dir); err != nil {
		return err
	}
	return nil
}

func syncDirectory(path string) error {
	dir, err := os.Open(path)
	if err != nil {
		return fmt.Errorf("open session directory for sync: %w", err)
	}
	defer dir.Close()
	if err := dir.Sync(); err != nil {
		return fmt.Errorf("sync session directory: %w", err)
	}
	return nil
}
