package main

import (
	"fmt"
	"os"
	"path/filepath"
	"sort"
	"strconv"
	"strings"
)

type cleanup struct {
	stack, cache, termux, temporary, db, packageName, recheck string
	protected, retained                                    map[string]bool
	artifactAge, logAge                                     string
	dbLimit, logLimit, totalLimit                           uint64
	retiredDNS, frequent, dryRun, rotationActive             bool
}

func parseCleanup(argv []string) (*cleanup, error) {
	owner := &cleanup{
		stack: "/data/local/pixel-stack", cache: "/data/user/0/lv.jolkins.pixelorchestrator/cache",
		termux: "/data/user/0/com.termux/files/home", temporary: "/data/local/tmp",
		db: "/data/user_de/0/giilmkonhuutj.ih.wb/databases/sulogs.db", packageName: "giilmkonhuutj.ih.wb", recheck: "su -c id -u",
		protected: map[string]bool{}, retained: map[string]bool{}, artifactAge: "30", logAge: "30",
		dbLimit: 33554432, logLimit: 1048576, totalLimit: 33554432,
	}
	protected := ""
	for i := 0; i < len(argv); i++ {
		argument := argv[i]
		value := func() string {
			i++
			if i < len(argv) {
				return argv[i]
			}
			return ""
		}
		switch argument {
		case "--dry-run":
			owner.dryRun = true
		case "--frequent":
			owner.frequent = true
		case "--retired-dns":
			owner.retiredDNS = true
		case "--protected-list":
			protected = value()
		case "--stack-base":
			owner.stack = value()
		case "--orchestrator-cache":
			owner.cache = value()
		case "--termux-home":
			owner.termux = value()
		case "--local-tmp":
			owner.temporary = value()
		case "--superuser-log-db":
			owner.db = value()
		case "--superuser-package":
			owner.packageName = value()
		case "--root-recheck-command":
			owner.recheck = value()
		case "--artifact-age-days":
			owner.artifactAge = value()
		case "--log-age-days":
			owner.logAge = value()
		case "--superuser-log-max-bytes", "--known-log-max-bytes", "--stack-log-max-bytes":
			text := value()
			labels := map[string]string{"--superuser-log-max-bytes": "superuser log max bytes", "--known-log-max-bytes": "known log max bytes", "--stack-log-max-bytes": "stack log max bytes"}
			number, err := strconv.ParseUint(text, 10, 64)
			if !wholeNumber(text) || err != nil {
				return nil, fmt.Errorf("%s must be a whole number", labels[argument])
			}
			switch argument {
			case "--superuser-log-max-bytes":
				owner.dbLimit = number
			case "--known-log-max-bytes":
				owner.logLimit = number
			default:
				owner.totalLimit = number
			}
		default:
			return nil, fmt.Errorf("Unsupported argument: %s", argument)
		}
	}
	if !regular(protected) {
		return nil, fmt.Errorf("Protected path list is required")
	}
	paths, err := os.ReadFile(protected)
	if err != nil {
		return nil, fmt.Errorf("Protected path list is required")
	}
	for _, path := range strings.Split(string(paths), "\n") {
		owner.protected[path] = true
	}
	if !wholeNumber(owner.artifactAge) {
		return nil, fmt.Errorf("artifact age must be a whole number of days")
	}
	if !wholeNumber(owner.logAge) {
		return nil, fmt.Errorf("log age must be a whole number of days")
	}
	return owner, nil
}

func outputPaths(raw []byte) []string {
	paths := []string{}
	for _, path := range strings.Split(string(raw), "\n") {
		if path != "" {
			paths = append(paths, path)
		}
	}
	return paths
}

func cleanupBytes(path string) uint64 {
	info, err := os.Stat(path)
	if err != nil {
		return 0
	}
	if info.IsDir() {
		_, raw := commandCode([]string{"du", "-sk", path}, nil, true, false)
		fields := strings.Fields(lossy(raw))
		if len(fields) == 0 {
			return 0
		}
		size, _ := strconv.ParseUint(fields[0], 10, 64)
		if size > ^uint64(0)/1024 {
			return ^uint64(0)
		}
		return size * 1024
	}
	return uint64(info.Size())
}

func record(kind, category string, size uint64, path, detail string) {
	if interrupted.Load() != 0 {
		return
	}
	fmt.Fprintf(os.Stdout, "%s\t%s\t%d\t%s\t%s\n", kind, category, size, path, detail)
}

func (owner *cleanup) delete(category, path, detail string) {
	if !exists(path) {
		return
	}
	size, kind := cleanupBytes(path), "SKIP"
	switch {
	case owner.protected[path]:
		detail = "protected"
	case owner.retained[path]:
		detail = "retained_generation"
	case owner.dryRun:
		kind = "CANDIDATE"
	case effect([]string{"rm", "-rf", path}, true):
		kind = "DELETE"
	default:
		kind, detail = "FAIL", "delete_failed:"+detail
	}
	record(kind, category, size, path, detail)
}

func truncateFile(path string) bool {
	file, err := os.Create(path)
	if err != nil {
		return false
	}
	file.Close()
	return true
}

func (owner *cleanup) truncate(category, path, detail string) {
	if interrupted.Load() != 0 || !regular(path) {
		return
	}
	size, kind := cleanupBytes(path), "SKIP"
	switch {
	case owner.protected[path]:
		detail = "protected"
	case owner.dryRun:
		kind = "CANDIDATE"
	case truncateFile(path):
		kind, detail = "DELETE", "truncated:"+detail
	default:
		kind, detail = "FAIL", "truncate_failed:"+detail
	}
	record(kind, category, size, path, detail)
}

func (owner *cleanup) scan(category, detail, root string, tail []string) {
	_, listing := commandCode(append([]string{"find", root}, tail...), nil, true, false)
	for _, path := range outputPaths(listing) {
		if interrupted.Load() != 0 {
			break
		}
		owner.delete(category, path, detail)
	}
}

func (owner *cleanup) oldScan(category, detail, root string, tail []string, days string) {
	owner.scan(category, detail, root, append(append([]string{}, tail...), "-mtime", "+"+days))
}

func (owner *cleanup) logs() []string {
	paths := []string{}
	for _, relative := range []string{
		"logs/adguardhome-service-loop.log", "vpn/logs/pixel-vpn-service-loop.log", "vpn/logs/tailscaled.log", "ssh/logs/pixel-ssh-service-loop.log", "ssh/logs/dropbear.log", "logs/ddns-runner.log",
		"apps/site-notifications/logs/daemon.log", "apps/site-notifications/logs/service-loop.log",
		"apps/subscription-bot/logs/subscription-bot.log", "apps/subscription-bot/logs/subscription-bot-cloudflared.log", "apps/subscription-bot/logs/subscription-web-tunnel-service-loop.log", "apps/subscription-bot/logs/service-loop.log",
		"apps/train-bot/logs/train-bot.log", "apps/train-bot/logs/train-bot-cloudflared.log", "apps/train-bot/logs/train-web-tunnel-service-loop.log", "apps/train-bot/logs/service-loop.log",
		"apps/satiksme-bot/logs/satiksme-bot.log", "apps/satiksme-bot/logs/satiksme-bot-cloudflared.log", "apps/satiksme-bot/logs/satiksme-web-tunnel-service-loop.log", "apps/satiksme-bot/logs/service-loop.log",
		"apps/ticket-screen/logs/ticket-screen-cloudflared.log", "apps/ticket-screen/logs/ticket-web-tunnel-service-loop.log",
	} {
		paths = append(paths, joined(owner.stack, relative))
	}
	return paths
}

func (owner *cleanup) tailTo(path, destination string) bool {
	if interrupted.Load() != 0 {
		return false
	}
	output, err := os.Create(destination)
	if err != nil {
		return false
	}
	defer output.Close()
	code, _ := commandCode([]string{"tail", "-c", strconv.FormatUint(owner.logLimit, 10), path}, output, true, false)
	return code == 0
}

func (owner *cleanup) rotateLog(path string, rotation bool) {
	if !regular(path) {
		return
	}
	size := cleanupBytes(path)
	if size <= owner.logLimit {
		return
	}
	category := "runtime_log"
	if rotation {
		category = "runtime_log_rotation"
	}
	if owner.protected[path] {
		record("SKIP", category, size, path, "protected")
		return
	}
	if owner.dryRun {
		detail := "oversize:known_runtime_log"
		if rotation {
			detail = "oversize_rotation"
		}
		record("CANDIDATE", category, size, path, detail)
		return
	}
	temporary, target := path+".pixel-cleanup-tmp", path+".1"
	if rotation {
		target = path
	}
	if owner.tailTo(path, temporary) && effect([]string{"mv", "-f", temporary, target}, true) && (rotation || interrupted.Load() == 0 && truncateFile(path)) {
		detail := "rotated:known_runtime_log"
		if rotation {
			detail = "bounded_rotation"
		}
		record("DELETE", category, size-owner.logLimit, path, detail)
	} else {
		effect([]string{"rm", "-f", temporary}, false)
		detail := "rotate_failed:known_runtime_log"
		if rotation {
			detail = "rotation_bound_failed"
		}
		record("FAIL", category, size, path, detail)
	}
}

func saturatingAdd(a, b uint64) uint64 {
	if b > ^uint64(0)-a {
		return ^uint64(0)
	}
	return a + b
}

func (owner *cleanup) logTotal(extras bool) uint64 {
	total := uint64(0)
	for _, path := range owner.logs() {
		suffixes := []string{"", ".1"}
		if extras {
			suffixes = append(suffixes, ".2", ".3", ".old")
		}
		for _, suffix := range suffixes {
			total = saturatingAdd(total, cleanupBytes(path+suffix))
		}
		if extras {
			_, listing := commandCode([]string{"find", parentPath(path), "-mindepth", "1", "-maxdepth", "1", "-name", filepath.Base(path)+".bak*"}, nil, true, false)
			for _, extra := range outputPaths(listing) {
				total = saturatingAdd(total, cleanupBytes(extra))
			}
		}
	}
	return total
}

func (owner *cleanup) maintainLogs() {
	for _, path := range owner.logs() {
		owner.rotateLog(path, false)
		owner.rotateLog(path+".1", true)
		for _, suffix := range []string{".2", ".3", ".old"} {
			owner.delete("runtime_log_rotation", path+suffix, "extra_rotation")
		}
		owner.scan("runtime_log_rotation", "extra_backup_rotation", parentPath(path), []string{"-mindepth", "1", "-maxdepth", "1", "-type", "f", "-name", filepath.Base(path)+".bak*"})
	}
	remaining := owner.logTotal(false)
	for _, rotation := range []bool{true, false} {
		for _, path := range owner.logs() {
			if remaining <= owner.totalLimit {
				break
			}
			if rotation {
				path += ".1"
			}
			size := cleanupBytes(path)
			if size == 0 {
				continue
			}
			if rotation {
				owner.delete("runtime_log_total", path, "over_total_limit_rotation")
			} else {
				owner.truncate("runtime_log_total", path, "over_total_limit_active")
			}
			removed := !exists(path)
			if !rotation {
				removed = cleanupBytes(path) == 0
			}
			if !owner.protected[path] && (owner.dryRun || removed) {
				if remaining < size {
					remaining = 0
				} else {
					remaining -= size
				}
			}
		}
	}
}

func (owner *cleanup) recheckRoot() bool { return effect([]string{"sh", "-c", owner.recheck}, true) }

func (owner *cleanup) dbBytes() uint64 {
	return cleanupBytes(owner.db) + cleanupBytes(owner.db+"-wal") + cleanupBytes(owner.db+"-shm")
}

func (owner *cleanup) backupsExist() bool {
	for _, suffix := range []string{"", "-wal", "-shm"} {
		if exists(owner.db + ".pixel-cleanup-backup" + suffix) {
			return true
		}
	}
	return false
}

func (owner *cleanup) deleteBackups() bool {
	return effect([]string{"rm", "-f", owner.db + ".pixel-cleanup-backup", owner.db + ".pixel-cleanup-backup-wal", owner.db + ".pixel-cleanup-backup-shm"}, false)
}

func (owner *cleanup) rollback() bool {
	if !owner.rotationActive {
		return true
	}
	ok := true
	for _, suffix := range []string{"", "-wal", "-shm"} {
		backup, target := owner.db+".pixel-cleanup-backup"+suffix, owner.db+suffix
		if exists(backup) {
			removed := effect([]string{"rm", "-f", target}, false)
			restored := effect([]string{"mv", backup, target}, false)
			ok = ok && removed && restored
		}
	}
	owner.rotationActive = false
	return ok
}

func (owner *cleanup) recover() bool {
	if !owner.backupsExist() {
		return true
	}
	owner.rotationActive = true
	kind, detail, ok := "FAIL", "interrupted_rotation_recovery_failed", false
	if exists(owner.db) && owner.recheckRoot() {
		owner.rotationActive = false
		if owner.deleteBackups() {
			kind, detail, ok = "DELETE", "reconciled_interrupted_success", true
		} else {
			detail = "interrupted_backup_delete_failed"
		}
	} else if owner.rollback() {
		kind, detail, ok = "SKIP", "recovered_interrupted_rotation", true
	}
	record(kind, "superuser_log_db", 0, owner.db, detail)
	return ok
}

func (owner *cleanup) maintainDB() {
	if owner.protected[owner.db] {
		record("SKIP", "superuser_log_db", owner.dbBytes(), owner.db, "protected")
		return
	}
	if owner.dryRun && owner.backupsExist() {
		record("CANDIDATE", "superuser_log_db", owner.dbBytes(), owner.db, "pending_rotation_recovery")
		return
	}
	if !owner.recover() || interrupted.Load() != 0 {
		return
	}
	size, kind, detail := owner.dbBytes(), "SKIP", ""
	switch {
	case !exists(owner.db) && !exists(owner.db+"-wal") && !exists(owner.db+"-shm"):
		detail = "missing"
	case owner.protected[owner.db]:
		detail = "protected"
	case size <= owner.dbLimit:
		detail = "within_size_limit"
	case owner.dryRun:
		kind, detail = "CANDIDATE", "over_size_limit"
	case !owner.recheckRoot():
		kind, detail = "FAIL", "root_recheck_failed_before_rotation"
	}
	if detail != "" {
		record(kind, "superuser_log_db", size, owner.db, detail)
		return
	}
	effect([]string{"am", "force-stop", owner.packageName}, true)
	owner.rotationActive, kind = true, "FAIL"
	prepared := true
	for _, suffix := range []string{"", "-wal", "-shm"} {
		source, backup := owner.db+suffix, owner.db+".pixel-cleanup-backup"+suffix
		if exists(source) && !effect([]string{"mv", source, backup}, true) {
			prepared = false
			break
		}
	}
	if interrupted.Load() != 0 {
		return
	}
	switch {
	case !prepared:
		detail = "rotation_prepare_and_rollback_failed"
		if owner.rollback() {
			detail = "rotation_prepare_failed_rolled_back"
		}
	case !owner.recheckRoot():
		detail = "root_recheck_and_rollback_failed"
		if owner.rollback() {
			detail = "root_recheck_failed_rolled_back"
		}
	default:
		owner.rotationActive = false
		owner.deleteBackups()
		detail = "rotated_over_size_limit"
		if owner.backupsExist() {
			detail = "backup_delete_failed"
		} else {
			kind = "DELETE"
		}
	}
	record(kind, "superuser_log_db", size, owner.db, detail)
}

func (owner *cleanup) retainNewest(root, prefix string, notifier bool) {
	entries, err := os.ReadDir(root)
	if err != nil {
		return
	}
	paths := []string{}
	for _, entry := range entries {
		if strings.HasPrefix(lossy([]byte(entry.Name())), prefix) {
			paths = append(paths, joined(root, entry.Name()))
		}
	}
	sort.Slice(paths, func(i, j int) bool {
		a, ae := os.Lstat(paths[i])
		b, be := os.Lstat(paths[j])
		if ae == nil && be == nil && !a.ModTime().Equal(b.ModTime()) {
			return a.ModTime().After(b.ModTime())
		}
		if (ae == nil) != (be == nil) {
			return ae == nil
		}
		return paths[i] < paths[j]
	})
	count := 0
	for _, path := range paths {
		if notifier {
			name := lossy([]byte(filepath.Base(path)))
			if !strings.HasPrefix(name, "site-notifier-bundle-") || !strings.HasSuffix(name, ".tar") {
				continue
			}
			stamp := strings.TrimSuffix(strings.TrimPrefix(name, "site-notifier-bundle-"), ".tar")
			date := strings.TrimPrefix(stamp, "site-notifier-")
			if date == stamp || len(date) != 16 || date[8] != 'T' || date[15] != 'Z' || !wholeNumber(date[:8]+date[9:15]) {
				continue
			}
			for _, peer := range []string{joined(root, "source-"+stamp+".tar"), joined(joined(parentPath(root), "component-releases"), "site_notifier-"+stamp)} {
				if exists(peer) {
					owner.retained[peer] = true
				}
			}
		}
		owner.retained[path] = true
		count++
		if count == 2 {
			break
		}
	}
}

func cleanupMain() int {
	installSignals()
	owner, err := parseCleanup(os.Args[1:])
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		return 2
	}
	defer owner.rollback()
	owner.run()
	if sig := interrupted.Load(); sig != 0 {
		return 128 + int(sig)
	}
	return 0
}
