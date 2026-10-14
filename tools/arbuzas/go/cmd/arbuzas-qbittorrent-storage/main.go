// Existing capped-storage owner. Creation stays in the proved release adapter.
package main

import (
	"bytes"
	"errors"
	"fmt"
	"io"
	"os"
	"os/exec"
	"path/filepath"
	"runtime"
	"strconv"
	"strings"
	"syscall"
	"time"
)

const (
	base              = "/srv/example.invalid/qbittorrent"
	mount             = "/srv/example.invalid/qbittorrent/storage"
	imageFile         = "/srv/example.invalid/qbittorrent/downloads.ext4"
	size       uint64 = 26843545600
	unit              = "srv-arbuzas-qbittorrent-storage.mount"
	loopPolicy        = "arbuzas-qbittorrent-loop.conf"
	ordering          = "10-loop-module-ordering.conf"
	ignoreFile        = mount + "/payload/.incomplete/.ignore"
)

func require(ok bool, message string) error {
	if !ok {
		return errors.New(message)
	}
	return nil
}
func exists(path string) bool    { _, e := os.Lstat(path); return e == nil }
func regular(path string) bool   { m, e := os.Lstat(path); return e == nil && m.Mode().IsRegular() }
func directory(path string) bool { m, e := os.Lstat(path); return e == nil && m.IsDir() }
func lines(path, line string) bool {
	b, e := os.ReadFile(path)
	if e != nil {
		return false
	}
	for _, v := range bytes.Split(b, []byte{'\n'}) {
		if string(v) == line {
			return true
		}
	}
	return false
}

var heldStorageLock *os.File

func call(command string, args ...string) (bool, string, error) {
	cmd := exec.Command(command, args...)
	configureChild(cmd)
	if heldStorageLock != nil {
		cmd.ExtraFiles = []*os.File{heldStorageLock}
	}
	var out bytes.Buffer
	cmd.Stdout = &out
	e := cmd.Run()
	if e != nil {
		var exit *exec.ExitError
		if !errors.As(e, &exit) {
			return false, "", fmt.Errorf("could not run %s: %v", command, e)
		}
	}
	return e == nil, strings.TrimSpace(strings.ToValidUTF8(out.String(), "�")), nil
}
func outputLines(s string) []string {
	if s == "" {
		return nil
	}
	lines := strings.Split(strings.TrimSuffix(s, "\n"), "\n")
	for i := range lines {
		lines[i] = strings.TrimSuffix(lines[i], "\r")
	}
	return lines
}
func run(command string, args ...string) (string, error) {
	ok, out, e := call(command, args...)
	if e != nil {
		return "", e
	}
	if !ok {
		return "", fmt.Errorf("%s failed while managing qBittorrent storage", command)
	}
	return out, nil
}
func available(command string) bool {
	for _, p := range filepath.SplitList(os.Getenv("PATH")) {
		m, e := os.Stat(filepath.Join(p, command))
		if e == nil && m.Mode().IsRegular() && m.Mode().Perm()&0111 != 0 {
			return true
		}
	}
	return false
}
func nonempty(path string) (bool, error) {
	m, e := os.Stat(path)
	if e != nil || !m.IsDir() {
		return false, nil
	}
	f, e := os.Open(path)
	if e != nil {
		return false, e
	}
	defer f.Close()
	v, e := f.Readdirnames(1)
	if len(v) > 0 {
		return true, nil
	}
	if e != nil && e != io.EOF {
		return false, e
	}
	return false, nil
}
func image(path string) error {
	if e := require(exists(path), "missing image: "+path); e != nil {
		return e
	}
	if e := require(regular(path), "image is not a regular non-symlink file: "+path); e != nil {
		return e
	}
	m, e := os.Stat(path)
	if e != nil {
		return e
	}
	if uint64(m.Size()) != size {
		return fmt.Errorf("existing image is %d bytes; expected %d; refusing to resize or reformat it", m.Size(), size)
	}
	_, fs, e := call("blkid", "-p", "-s", "TYPE", "-o", "value", path)
	if e != nil {
		return e
	}
	_, label, e := call("blkid", "-p", "-s", "LABEL", "-o", "value", path)
	if e != nil {
		return e
	}
	if e = require(fs == "ext4", "existing image is not ext4; refusing to reformat it"); e != nil {
		return e
	}
	if e = require(label == "ARBUZAS_QBT", "existing image label is not ARBUZAS_QBT; refusing to adopt it"); e != nil {
		return e
	}
	blocks := uint64(m.Sys().(*syscall.Stat_t).Blocks)
	allocated := blocks * 512
	if blocks > ^uint64(0)/512 {
		allocated = ^uint64(0)
	}
	if allocated < size {
		return fmt.Errorf("image is sparse (%d/%d bytes allocated); refusing an uncapped backing file", allocated, size)
	}
	_, out, e := call("tune2fs", "-l", path)
	if e != nil {
		return e
	}
	reserved := "unknown"
	for _, line := range outputLines(out) {
		if strings.HasPrefix(line, "Reserved block count:") {
			reserved = strings.TrimSpace(strings.TrimPrefix(line, "Reserved block count:"))
			break
		}
	}
	return require(reserved == "0", "ext4 reserved block count is "+reserved+", expected 0")
}
func mounted() (bool, error) { ok, _, e := call("findmnt", "-rn", "-M", mount); return ok, e }
func activeMount() error {
	ok, e := mounted()
	if e != nil {
		return e
	}
	if !ok {
		return fmt.Errorf("%s is not mounted", mount)
	}
	source, e := run("findmnt", "-rn", "-M", mount, "-o", "SOURCE")
	if e != nil {
		return e
	}
	fs, e := run("findmnt", "-rn", "-M", mount, "-o", "FSTYPE")
	if e != nil {
		return e
	}
	if fs != "ext4" {
		return fmt.Errorf("%s has filesystem %s, expected ext4", mount, fs)
	}
	options, e := run("findmnt", "-rn", "-M", mount, "-o", "OPTIONS")
	if e != nil {
		return e
	}
	for _, option := range []string{"rw", "nosuid", "nodev", "noexec", "noatime"} {
		found := false
		for _, v := range strings.Split(options, ",") {
			if v == option {
				found = true
			}
		}
		if !found {
			return fmt.Errorf("%s is missing required mount option: %s", mount, option)
		}
	}
	_, loops, e := call("losetup", "-j", imageFile, "--noheadings", "-O", "NAME")
	if e != nil {
		return e
	}
	found := false
	for _, v := range outputLines(loops) {
		f := strings.Fields(v)
		if len(f) > 0 && f[0] == source {
			found = true
		}
	}
	if !found {
		return fmt.Errorf("%s is not backed by %s", mount, imageFile)
	}
	marker := mount + "/payload/.arbuzas-qbittorrent-volume"
	if !regular(marker) {
		return fmt.Errorf("mounted filesystem has no valid %s; refusing to adopt it", marker)
	}
	if !lines(marker, "format=arbuzas-qbittorrent-volume-v1") {
		return errors.New("mounted filesystem marker format is unknown")
	}
	return require(lines(marker, fmt.Sprintf("size_bytes=%d", size)), "mounted filesystem marker has the wrong size")
}
func ignore() error {
	if !regular(ignoreFile) {
		return fmt.Errorf("missing safe Jellyfin ignore marker: %s", ignoreFile)
	}
	m, e := os.Stat(ignoreFile)
	if e != nil {
		return e
	}
	return require(m.Size() == 0, "Jellyfin ignore marker must be empty: "+ignoreFile)
}

type storage struct{ release, uid, gid string }

func (s storage) paths() [3][2]string {
	return [3][2]string{{s.release + "/etc/systemd/system/" + unit, "/etc/systemd/system/" + unit}, {s.release + "/../host-security/modules-load/" + loopPolicy, "/etc/modules-load.d/" + loopPolicy}, {s.release + "/../host-security/systemd/" + unit + ".d/" + ordering, "/etc/systemd/system/" + unit + ".d/" + ordering}}
}
func (s storage) samePolicy(index int) error {
	p := s.paths()[index]
	if !regular(p[0]) {
		return errors.New("missing policy source: " + p[0])
	}
	if !regular(p[1]) {
		return errors.New("missing installed policy: " + p[1])
	}
	a, e := os.ReadFile(p[0])
	if e != nil {
		return e
	}
	b, e := os.ReadFile(p[1])
	if e != nil {
		return e
	}
	return require(bytes.Equal(a, b), "installed policy differs from the release copy")
}
func (s storage) installPolicy(index int) (bool, error) {
	p := s.paths()[index]
	if !regular(p[0]) {
		return false, errors.New("missing policy source: " + p[0])
	}
	if exists(p[1]) && !regular(p[1]) {
		return false, errors.New("refusing unsafe installed policy path: " + p[1])
	}
	a, e := os.ReadFile(p[0])
	if e != nil {
		return false, e
	}
	b, e := os.ReadFile(p[1])
	changed := e != nil || !bytes.Equal(a, b)
	if changed {
		if _, e = run("install", "-d", "-m", "0755", filepath.Dir(p[1])); e != nil {
			return false, e
		}
		if _, e = run("install", "-m", "0644", p[0], p[1]); e != nil {
			return false, e
		}
	}
	return changed, nil
}
func (s storage) loopPolicy() error {
	if e := s.samePolicy(1); e != nil {
		return e
	}
	if e := s.samePolicy(2); e != nil {
		return e
	}
	m, e := os.Stat("/dev/loop-control")
	return require(e == nil && m.Mode()&os.ModeCharDevice != 0, "loop driver is not active: /dev/loop-control is absent")
}
func (s storage) service() error {
	if e := s.samePolicy(0); e != nil {
		return e
	}
	for _, action := range []string{"is-enabled", "is-active"} {
		ok, _, e := call("systemctl", action, "--quiet", unit)
		if e != nil {
			return e
		}
		if !ok {
			return fmt.Errorf("%s is not %s", unit, strings.TrimPrefix(action, "is-"))
		}
	}
	return nil
}
func (s storage) ownedDirectory(path, mode string) error {
	if exists(path) {
		if !directory(path) {
			return errors.New("refusing unsafe managed directory: " + path)
		}
	} else {
		if _, e := run("install", "-d", "-m", mode, path); e != nil {
			return e
		}
	}
	if _, e := run("chown", s.uid+":"+s.gid, path); e != nil {
		return e
	}
	_, e := run("chmod", mode, path)
	return e
}
func (s storage) ensureIgnore() error {
	for _, p := range []string{mount + "/payload", mount + "/payload/.incomplete"} {
		if e := s.ownedDirectory(p, "0750"); e != nil {
			return e
		}
	}
	if exists(ignoreFile) {
		if !regular(ignoreFile) {
			return errors.New("refusing unsafe Jellyfin ignore marker: " + ignoreFile)
		}
	} else {
		if _, e := run("install", "-o", s.uid, "-g", s.gid, "-m", "0640", "/dev/null", ignoreFile); e != nil {
			return e
		}
	}
	m, e := os.Stat(ignoreFile)
	if e != nil {
		return e
	}
	if m.Size() != 0 {
		return errors.New("Jellyfin ignore marker must be empty: " + ignoreFile)
	}
	if _, e = run("chown", s.uid+":"+s.gid, ignoreFile); e != nil {
		return e
	}
	if _, e = run("chmod", "0640", ignoreFile); e != nil {
		return e
	}
	return ignore()
}
func (s storage) verify() error {
	if e := s.loopPolicy(); e != nil {
		return e
	}
	if e := image(imageFile); e != nil {
		return e
	}
	if e := activeMount(); e != nil {
		return e
	}
	return s.service()
}
func (s storage) noSwap() error {
	if !available("docker") {
		return nil
	}
	out, e := run("docker", "ps", "-q", "--no-trunc")
	if e != nil {
		return e
	}
	for _, id := range outputLines(out) {
		valid := len(id) == 64
		for _, c := range []byte(id) {
			if !(c >= '0' && c <= '9' || c >= 'a' && c <= 'f') {
				valid = false
			}
		}
		if !valid {
			return errors.New("Docker returned an invalid full container ID: " + id)
		}
		limits, e := run("docker", "inspect", "--format", "{{.HostConfig.Memory}} {{.HostConfig.MemorySwap}}", id)
		if e != nil {
			return e
		}
		fields := strings.Fields(limits)
		if len(fields) < 2 {
			continue
		}
		memory := fields[0]
		n, e := strconv.ParseUint(strings.TrimPrefix(memory, "+"), 10, 64)
		if e != nil || n == 0 || fields[1] != memory {
			continue
		}
		if _, e = run("docker", "update", "--memory", memory, "--memory-swap", memory, id); e != nil {
			return e
		}
		scope := "docker-" + id + ".scope"
		ok, _, e := call("systemctl", "is-active", "--quiet", scope)
		if e != nil {
			return e
		}
		if !ok {
			return errors.New("missing active Docker systemd scope: " + scope)
		}
		if _, e = run("systemctl", "set-property", "--runtime", scope, "MemorySwapMax=0"); e != nil {
			return e
		}
		limit, e := run("systemctl", "show", "--property=MemorySwapMax", "--value", scope)
		if e != nil {
			return e
		}
		if limit != "0" {
			return fmt.Errorf("%s retained MemorySwapMax=%s", scope, limit)
		}
		group, e := run("systemctl", "show", "--property=ControlGroup", "--value", scope)
		if e != nil {
			return e
		}
		if !strings.HasSuffix(group, "/"+scope) || !strings.HasPrefix(strings.TrimSuffix(group, "/"+scope), "/") {
			return fmt.Errorf("unexpected control group for %s: %s", scope, group)
		}
		if !lines("/sys/fs/cgroup"+group+"/memory.swap.max", "0") {
			return errors.New(scope + " did not retain a zero cgroup swap limit")
		}
	}
	return nil
}
func (s storage) install(lock *os.File) error {
	if _, e := s.installPolicy(1); e != nil {
		return e
	}
	orderChanged, e := s.installPolicy(2)
	if e != nil {
		return e
	}
	if _, e = run("modprobe", "loop"); e != nil {
		return e
	}
	if e = s.loopPolicy(); e != nil {
		return e
	}
	for _, p := range []string{base, mount} {
		if exists(p) && !directory(p) {
			return errors.New("refusing unsafe directory path: " + p)
		}
	}
	for _, p := range []string{base + "/config", base + "/downloads"} {
		if exists(p) {
			return errors.New("refusing unmanaged legacy path outside the capped filesystem: " + p)
		}
	}
	if _, e = run("install", "-d", "-m", "0750", base, mount); e != nil {
		return e
	}
	if !exists(imageFile) {
		adapter := s.release + "/create-image.sh"
		if !regular(adapter) {
			return errors.New("missing retained qBittorrent image creation adapter")
		}
		self, e := os.Executable()
		if e != nil {
			return e
		}
		cmd := exec.Command("bash", adapter, self, "3")
		configureChild(cmd)
		cmd.ExtraFiles = []*os.File{lock}
		if e = cmd.Run(); e != nil {
			var exit *exec.ExitError
			if !errors.As(e, &exit) {
				return fmt.Errorf("could not run bash: %v", e)
			}
			return errors.New("bash failed while managing qBittorrent storage")
		}
	}
	if e = image(imageFile); e != nil {
		return e
	}
	unitChanged, e := s.installPolicy(0)
	if e != nil {
		return e
	}
	if unitChanged || orderChanged {
		if _, e = run("systemctl", "daemon-reload"); e != nil {
			return e
		}
	}
	enabled, _, e := call("systemctl", "is-enabled", "--quiet", unit)
	if e != nil {
		return e
	}
	if !enabled {
		if _, e = run("systemctl", "enable", unit); e != nil {
			return e
		}
	}
	if unitChanged || !enabled || orderChanged {
		if e = s.noSwap(); e != nil {
			return e
		}
	}
	active, e := mounted()
	if e != nil {
		return e
	}
	if !active {
		busy, e := nonempty(mount)
		if e != nil {
			return e
		}
		if busy {
			return fmt.Errorf("%s became nonempty before mount; refusing to hide its contents", mount)
		}
		if _, e = run("systemctl", "start", unit); e != nil {
			return e
		}
	}
	if e = activeMount(); e != nil {
		return e
	}
	for _, p := range []string{mount + "/config", mount + "/config/qBittorrent"} {
		if e = s.ownedDirectory(p, "0750"); e != nil {
			return e
		}
	}
	if e = s.ensureIgnore(); e != nil {
		return e
	}
	_, e = run("find", mount+"/config", "-xdev", "-mindepth", "1", "-exec", "chown", "-h", s.uid+":"+s.gid, "{}", "+")
	return e
}
func lockStorage() (*os.File, error) {
	if _, e := run("install", "-d", "-m", "0755", "/run/lock"); e != nil {
		return nil, e
	}
	f, e := os.OpenFile("/run/lock/arbuzas-qbittorrent-storage.lock", os.O_WRONLY|os.O_CREATE|os.O_TRUNC, 0666)
	if e != nil {
		return nil, e
	}
	deadline := time.Now().Add(120 * time.Second)
	for {
		e = syscall.Flock(int(f.Fd()), syscall.LOCK_EX|syscall.LOCK_NB)
		if e == nil {
			return f, nil
		}
		if e != syscall.EWOULDBLOCK {
			f.Close()
			return nil, e
		}
		if !time.Now().Before(deadline) {
			f.Close()
			return nil, errors.New("timed out waiting for storage lock: /run/lock/arbuzas-qbittorrent-storage.lock")
		}
		time.Sleep(100 * time.Millisecond)
	}
}
func mainRun() error {
	args := os.Args[1:]
	for _, v := range args {
		if v == "--help" || v == "-h" {
			fmt.Println("arbuzas-qbittorrent-storage install|prepare-media|check --release-dir PATH [--uid UID --gid GID]\n       arbuzas-qbittorrent-storage verify-image --image-file PATH")
			return nil
		}
	}
	action := "check"
	if len(args) > 0 {
		action = args[0]
	}
	if action != "install" && action != "prepare-media" && action != "check" && action != "verify-image" {
		return errors.New("expected install, prepare-media, check or verify-image")
	}
	s := storage{release: "/etc/example.invalid/current/infra/example.invalid/qbittorrent"}
	var imagePath *string
	for i := 1; i < len(args); i += 2 {
		key := args[i]
		if i+1 >= len(args) {
			return errors.New("missing value for " + key)
		}
		v := args[i+1]
		switch key {
		case "--release-dir":
			s.release = v
		case "--uid":
			s.uid = v
		case "--gid":
			s.gid = v
		case "--image-file":
			imagePath = &v
		default:
			return errors.New("unknown argument: " + key)
		}
	}
	if action == "install" || action == "prepare-media" {
		for _, p := range [][2]string{{"uid", s.uid}, {"gid", s.gid}} {
			n, e := strconv.ParseUint(p[1], 10, 32)
			valid := len(p[1]) > 0 && !strings.HasPrefix(p[1], "0") && e == nil && n > 0
			for _, c := range []byte(p[1]) {
				if c < '0' || c > '9' {
					valid = false
				}
			}
			if !valid {
				return fmt.Errorf("%s requires a positive --%s", action, p[0])
			}
		}
	} else if s.uid != "" || s.gid != "" {
		return fmt.Errorf("%s does not accept uid/gid", action)
	}
	if os.Geteuid() != 0 {
		return errors.New("must run as root")
	}
	if action == "verify-image" {
		if imagePath == nil {
			return errors.New("verify-image requires --image-file")
		}
		return image(*imagePath)
	}
	if imagePath != nil {
		return errors.New("--image-file is only accepted by verify-image")
	}
	if !filepath.IsAbs(s.release) {
		return errors.New("--release-dir must be absolute")
	}
	for _, cmd := range []string{"blkid", "cmp", "fallocate", "find", "findmnt", "flock", "losetup", "mkfs.ext4", "modprobe", "stat", "systemctl", "tune2fs"} {
		if !available(cmd) {
			return errors.New("missing required command: " + cmd)
		}
	}
	lock, e := lockStorage()
	if e != nil {
		return e
	}
	heldStorageLock = lock
	defer func() { heldStorageLock = nil; lock.Close() }()
	switch action {
	case "check":
		if e = s.verify(); e != nil {
			return e
		}
		return ignore()
	case "prepare-media":
		if e = s.verify(); e != nil {
			return e
		}
		return s.ensureIgnore()
	default:
		return s.install(lock)
	}
}
func main() {
	// Linux parent-death signals follow the creating thread; retain it through wait.
	runtime.LockOSThread()
	defer runtime.UnlockOSThread()
	if e := mainRun(); e != nil {
		fmt.Fprintln(os.Stderr, "qBittorrent storage:", e)
		os.Exit(1)
	}
}
