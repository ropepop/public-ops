package main

import (
	"bytes"
	"crypto/rand"
	"crypto/sha256"
	"encoding/base64"
	"encoding/hex"
	"encoding/json"
	"fmt"
	"os"
	"path/filepath"
	"regexp"
	"sort"
	"strconv"
	"strings"
	"syscall"
	"unicode/utf8"

	"github.com/exampleowner/ops/tools/example.invalid/internal/configutil"
)

const imageRepository = "example.invalid/tiny-vless-3.8.5-go1.27.3-xray26.10.31"
const container = "tiny-vless-3xui"
const dbPath = "/opt/tiny-vless/db/x-ui.db"
const backups = "/srv/example.invalid/tiny-vless/backups"
const pendingPath = "/srv/example.invalid/tiny-vless/pending-rollback.json"
const envPath = "/etc/example.invalid/env/tiny-vless.env"
const secrets = "/etc/example.invalid/secrets/tiny-vless"
const certPath = secrets + "/cert"
const capability = secrets + "/capability.secret"
const legacyID = secrets + "/legacy-subscription-id.secret"
const composePath = "/opt/tiny-vless/docker-compose.yml"
const nginxLimits = "/etc/systemd/system/nginx.service.d/tiny-vless-clearnet-sub-limits.conf"
const nginxSite = "/etc/nginx/sites-available/tiny-vless-clearnet-sub.conf"
const nginxEnabled = "/etc/nginx/sites-enabled/tiny-vless-clearnet-sub.conf"
const policyPath = "/usr/local/libexec/tiny-vless-host-policy"
const ratePath = "/usr/local/sbin/tiny-vless-rate-limit"

var units = []string{"tiny-vless-abuse-blocks.service", "tiny-vless-rate-limit.service", "tiny-vless-rate-limit.timer"}
var links = [][2]string{{"/opt/tiny-vless/.env", envPath}, {"/etc/tiny-vless-clearnet-sub/capability.secret", capability}, {"/etc/tiny-vless-clearnet-sub/legacy-subscription-id.secret", legacyID}, {"/opt/tiny-vless/cert", certPath}}

type managedFile struct {
	origin, dest string
	mode         uint32
}

var files = []managedFile{
	{"docker-compose.yml", composePath, 0644},
	{"clearnet-sub/nginx.conf.template", "/opt/tiny-vless/clearnet-sub/nginx.conf.template", 0644},
	{"clearnet-sub/nginx.service-limits.conf", nginxLimits, 0644},
	{"host/tiny-vless-abuse-blocks", "/usr/local/sbin/tiny-vless-abuse-blocks", 0755},
	{"host/tiny-vless-rate-limit", ratePath, 0755},
	{"host/tiny-vless-abuse-blocks.service", "/etc/systemd/system/tiny-vless-abuse-blocks.service", 0644},
	{"host/tiny-vless-rate-limit.service", "/etc/systemd/system/tiny-vless-rate-limit.service", 0644},
	{"host/tiny-vless-rate-limit.timer", "/etc/systemd/system/tiny-vless-rate-limit.timer", 0644},
}
var reserved = []string{"0.0.0.0/8", "192.0.2.1/8", "192.0.2.1/10", "127.0.0.0/8", "192.0.2.1/16", "192.0.2.1/12", "192.0.2.1/24", "192.0.2.0/24", "192.0.2.1/16", "192.0.2.1/15", "198.51.100.0/24", "203.0.113.0/24", "192.0.2.1/4", "192.0.2.1/4"}

type failure string

func require(ok bool, code string) {
	if !ok {
		panic(failure(code))
	}
}
func checked(err error) { require(err == nil, "unexpected_failure") }
func attempt(fn func()) (code string) {
	defer func() {
		if p := recover(); p != nil {
			if f, ok := p.(failure); ok {
				code = string(f)
			} else {
				code = "unexpected_failure"
			}
		}
	}()
	fn()
	return ""
}
func matches(pattern, value string) bool { return regexp.MustCompile(pattern).MatchString(value) }
func exists(path string) bool            { _, err := os.Lstat(path); return err == nil }
func regular(path string) bool {
	info, err := os.Lstat(path)
	return err == nil && info.Mode().IsRegular()
}
func read(path string) []byte { raw, err := os.ReadFile(path); checked(err); return raw }
func text(path string) string {
	raw := read(path)
	require(utf8.Valid(raw), "unexpected_failure")
	return string(raw)
}
func hash(raw []byte) string { sum := sha256.Sum256(raw); return hex.EncodeToString(sum[:]) }
func permissionMode(mode uint32) os.FileMode {
	v := os.FileMode(mode & 0777)
	if mode&04000 != 0 {
		v |= os.ModeSetuid
	}
	if mode&02000 != 0 {
		v |= os.ModeSetgid
	}
	if mode&01000 != 0 {
		v |= os.ModeSticky
	}
	return v
}
func mode(path string, permissions uint32) { checked(os.Chmod(path, permissionMode(permissions))) }
func owner(path string, uid, gid uint32, follow bool) {
	if follow {
		checked(os.Chown(path, int(uid), int(gid)))
	} else {
		checked(os.Lchown(path, int(uid), int(gid)))
	}
}
func randomHex(length int) string {
	raw := make([]byte, length)
	_, err := rand.Read(raw)
	checked(err)
	return hex.EncodeToString(raw)
}
func temporary(parent, prefix string) (string, *os.File) {
	creationParent := parent
	if creationParent == "" {
		creationParent = "."
	}
	checked(os.MkdirAll(creationParent, 0777))
	if parent != "" && !strings.HasSuffix(parent, "/") {
		parent += "/"
	}
	for i := 0; i < 20; i++ {
		path := parent + prefix + randomHex(16)
		file, err := os.OpenFile(path, os.O_RDWR|os.O_CREATE|os.O_EXCL, 0600)
		if err == nil {
			return path, file
		}
		if !os.IsExist(err) {
			checked(err)
		}
	}
	panic(failure("unexpected_failure"))
}
func atomic(path string, raw []byte, permissions, uid, gid uint32) {
	dir, leaf := filepath.Split(path)
	name, file := temporary(dir, "."+leaf+".")
	defer syscall.Unlink(name)
	defer file.Close()
	mode(name, permissions)
	n, err := file.Write(raw)
	checked(err)
	require(n == len(raw), "unexpected_failure")
	checked(file.Sync())
	owner(name, uid, gid, true)
	checked(file.Close())
	checked(os.Rename(name, path))
	mode(path, permissions)
}
func jsonBytes(v any) []byte {
	var b bytes.Buffer
	e := json.NewEncoder(&b)
	e.SetEscapeHTML(false)
	checked(e.Encode(v))
	return bytes.TrimSuffix(b.Bytes(), []byte{'\n'})
}
func decode(raw []byte, code string) any {
	v, err := configutil.DecodeJSON(raw)
	require(err == nil, code)
	return v
}
func get(v any, keys ...string) any { return configutil.Get(v, keys...) }
func asString(v any) string         { s, _ := v.(string); return s }
func uintNumber(v any) (uint64, bool) {
	n, ok := v.(json.Number)
	if !ok || strings.ContainsAny(n.String(), ".eE") {
		return 0, false
	}
	u, err := strconv.ParseUint(n.String(), 10, 64)
	return u, err == nil
}
func intNumber(v any) (int64, bool) {
	n, ok := v.(json.Number)
	if !ok || strings.ContainsAny(n.String(), ".eE") {
		return 0, false
	}
	u, err := strconv.ParseInt(n.String(), 10, 64)
	return u, err == nil
}
func equal(a, b any) bool { return configutil.Equal(a, b) }
func sortedKeys[V any](values map[string]V) []string {
	names := make([]string, 0, len(values))
	for name := range values {
		names = append(names, name)
	}
	sort.Strings(names)
	return names
}

type snapshot struct {
	Kind     string  `json:"kind"`
	Payload  *string `json:"payload"`
	Encoding string  `json:"payload_encoding"`
	Mode     *uint32 `json:"mode"`
	UID      *uint32 `json:"uid"`
	GID      *uint32 `json:"gid"`
}

func ptr[T any](v T) *T { return &v }
func base64Decode(value, code string) []byte {
	require(!strings.ContainsAny(value, "\r\n"), code)
	raw, err := base64.StdEncoding.Strict().DecodeString(value)
	require(err == nil, code)
	return raw
}
func parseSnapshot(v any) snapshot {
	_, ok := v.(map[string]any)
	require(ok, "pending_rollback_invalid")
	kind := asString(get(v, "kind"))
	encoding := asString(get(v, "payload_encoding"))
	var payload *string
	switch kind {
	case "file":
		require(encoding == "base64", "pending_rollback_invalid")
		s, ok := get(v, "payload").(string)
		require(ok, "pending_rollback_invalid")
		base64Decode(s, "pending_rollback_invalid")
		payload = ptr(s)
	case "symlink":
		require(encoding == "text", "pending_rollback_invalid")
		s, ok := get(v, "payload").(string)
		require(ok, "pending_rollback_invalid")
		payload = ptr(s)
	case "missing":
	default:
		panic(failure("pending_rollback_invalid"))
	}
	integer := func(key string) *uint32 {
		value := get(v, key)
		if value == nil {
			return nil
		}
		n, ok := uintNumber(value)
		require(ok && n <= 0xffffffff, "pending_rollback_invalid")
		return ptr(uint32(n))
	}
	return snapshot{kind, payload, encoding, integer("mode"), integer("uid"), integer("gid")}
}
func capture(path string) snapshot {
	info, err := os.Lstat(path)
	if os.IsNotExist(err) {
		return snapshot{Kind: "missing", Encoding: "text"}
	}
	checked(err)
	stat, ok := info.Sys().(*syscall.Stat_t)
	require(ok, "unexpected_failure")
	s := snapshot{UID: ptr(stat.Uid), GID: ptr(stat.Gid)}
	if info.Mode()&os.ModeSymlink != 0 {
		value, err := os.Readlink(path)
		checked(err)
		require(utf8.ValidString(value), "unexpected_failure")
		s.Kind = "symlink"
		s.Payload = ptr(value)
		s.Encoding = "text"
	} else {
		require(info.Mode().IsRegular(), "managed_path_not_file")
		s.Kind = "file"
		s.Payload = ptr(base64.StdEncoding.EncodeToString(read(path)))
		s.Encoding = "base64"
		s.Mode = ptr(uint32(stat.Mode) & 07777)
	}
	return s
}
func remove(path string) {
	if !exists(path) {
		return
	}
	info, err := os.Lstat(path)
	checked(err)
	if info.IsDir() {
		checked(removeDirectory(path))
	} else {
		checked(syscall.Unlink(path))
	}
}
func restore(path string, s snapshot) {
	if exists(path) {
		info, err := os.Lstat(path)
		checked(err)
		require(!info.IsDir(), "rollback_path_not_file")
		if s.Kind != "file" {
			checked(syscall.Unlink(path))
		}
	}
	switch s.Kind {
	case "missing":
	case "symlink":
		checked(os.MkdirAll(filepath.Dir(path), 0777))
		require(s.Payload != nil, "rollback_snapshot_invalid")
		checked(os.Symlink(*s.Payload, path))
		if s.UID != nil && s.GID != nil {
			owner(path, *s.UID, *s.GID, false)
		}
	case "file":
		require(s.Payload != nil && s.Mode != nil, "rollback_snapshot_invalid")
		uid, gid := uint32(0), uint32(0)
		if s.UID != nil {
			uid = *s.UID
		}
		if s.GID != nil {
			gid = *s.GID
		}
		atomic(path, base64Decode(*s.Payload, "rollback_snapshot_invalid"), *s.Mode, uid, gid)
	default:
		panic(failure("rollback_snapshot_invalid"))
	}
}

type savedFile struct {
	Path  string
	Value snapshot
}

func restoreManaged(saved []savedFile) {
	for i := len(saved) - 1; i >= 0; i-- {
		restore(saved[i].Path, saved[i].Value)
	}
}
func nativeLauncher(action string) string {
	return "#!/bin/sh\nexec /usr/local/libexec/tiny-vless-host-policy " + action + " \"$@\"\n"
}
func nativeSource(source string) bool {
	return text(filepath.Join(source, "host/tiny-vless-rate-limit")) == nativeLauncher("rate-limit")
}
func managedFiles(source string) []managedFile {
	result := make([]managedFile, 0, len(files)+1)
	for _, f := range files {
		result = append(result, managedFile{filepath.Join(source, f.origin), f.dest, f.mode})
	}
	if nativeSource(source) {
		release := source
		for i := 0; i < 3; i++ {
			require(release != "." && release != "/", "source_native_artifact_invalid")
			release = filepath.Dir(release)
		}
		result = append(result, managedFile{filepath.Join(release, "generated/native/tiny-vless-host-policy"), policyPath, 0755})
	}
	return result
}
func imageReference(source string) string {
	release := filepath.Base(filepath.Clean(filepath.Join(source, "../../..")))
	require(matches(`^[A-Za-z0-9._-]+$`, release) && release != "." && release != "..", "source_release_invalid")
	return imageRepository + ":" + release
}
func managedContents(source string, f managedFile) []byte {
	raw := read(f.origin)
	if f.dest == composePath {
		raw = bytes.ReplaceAll(raw, []byte(imageRepository+":${ARBUZAS_RELEASE_ID}"), []byte(imageReference(source)))
	}
	return raw
}
func stage(source string) ([]savedFile, map[string]bool) {
	var saved []savedFile
	changed := map[string]bool{}
	code := attempt(func() {
		managed := managedFiles(source)
		sort.SliceStable(managed, func(i, j int) bool { return managed[i].dest == policyPath && managed[j].dest != policyPath })
		for _, f := range managed {
			s := capture(f.dest)
			saved = append(saved, savedFile{f.dest, s})
			raw := managedContents(source, f)
			if s.Kind != "file" || s.Payload == nil || *s.Payload != base64.StdEncoding.EncodeToString(raw) || s.Mode == nil || *s.Mode != f.mode || s.UID == nil || *s.UID != 0 || s.GID == nil || *s.GID != 0 {
				changed[f.dest] = true
				atomic(f.dest, raw, f.mode, 0, 0)
			}
		}
	})
	if code != "" {
		restoreManaged(saved)
		panic(failure(code))
	}
	return saved, changed
}
func allowedSnapshotPaths(paths map[string]bool) bool {
	allowed := map[string]bool{}
	for _, f := range files {
		allowed[f.dest] = true
	}
	if len(paths) == len(allowed) {
		for p := range allowed {
			if !paths[p] {
				return false
			}
		}
		return true
	}
	allowed[policyPath] = true
	if len(paths) != len(allowed) {
		return false
	}
	for p := range allowed {
		if !paths[p] {
			return false
		}
	}
	return true
}
func requireRoot() { require(os.Geteuid() == 0, "root_required") }

func printLine(format string, args ...any) { _, err := fmt.Printf(format+"\n", args...); checked(err) }
