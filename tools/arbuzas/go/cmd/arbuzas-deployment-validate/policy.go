package main

import (
	"bufio"
	"crypto/sha256"
	"fmt"
	"io"
	"os"
	"path/filepath"
	"runtime"
	"strconv"
	"strings"
	"syscall"
)

func modeBits(m os.FileInfo) uint32 { return uint32(m.Sys().(*syscall.Stat_t).Mode) & 07777 }

func runPrivateConfiguration(args []string) {
	require(len(args) == 2, "private-configuration requires RELEASE all|satiksme")
	release, scope := args[0], args[1]
	require(scope == "all" || scope == "satiksme", "unsupported private configuration validation scope: "+scope)
	privateFile := func(path string, uid, gid uint32) os.FileInfo {
		info, err := os.Lstat(path)
		require(err == nil && info.Mode().IsRegular(), "missing or unsafe private deployment file: "+path)
		metadata := info.Sys().(*syscall.Stat_t)
		require(metadata.Uid == uid && metadata.Gid == gid && modeBits(info) == 0600, "private deployment file has unsafe ownership or mode: "+path)
		return info
	}
	files := []struct {
		path     string
		uid, gid uint32
	}{
		{"/etc/example.invalid/env/satiksme-bot.env", 1001, 1001},
		{"/etc/example.invalid/secrets/satiksme-bot-spacetime.key", 1001, 1001},
		{"/etc/example.invalid/secrets/satiksme-bot-web-session-secret", 1001, 1001},
		{"/etc/example.invalid/secrets/satiksme-telegram-client.secret", 1001, 1001},
		{"/etc/example.invalid/cloudflared/satiksme-bot.json", 501, 50},
		{"/etc/example.invalid/env/train-bot.env", 1001, 1001},
		{"/etc/example.invalid/secrets/train-bot-spacetime.key", 1001, 1001},
		{"/etc/example.invalid/secrets/train-bot-web-session-secret", 1001, 1001},
		{"/etc/example.invalid/cloudflared/train-bot.json", 501, 50},
		{"/etc/example.invalid/env/ticket-remote.env", 1001, 1001},
		{"/etc/example.invalid/env/meshcentral.env", 0, 0},
		{"/etc/example.invalid/env/meshcentral-config.json", 0, 0},
	}
	if scope == "satiksme" {
		files = files[:5]
	}
	for _, file := range files {
		privateFile(file.path, file.uid, file.gid)
	}
	matches := func(path, pattern string) bool {
		raw, err := os.ReadFile(path)
		if err != nil {
			fmt.Fprintln(os.Stderr, err)
			return false
		}
		return regex("(?m)" + pattern).Match(raw)
	}
	environment := "/etc/example.invalid/env/satiksme-bot.env"
	require(!matches(environment, `^SATIKSME_CHAT_ANALYZER_(PHONE|PASSWORD|API_ID|API_HASH|GOOGLE_API_KEY|MODEL_API_KEY)=.+`), "Satiksme analyzer credentials remain inline in the host env")
	require(!matches(environment, `^SATIKSME_CHAT_ANALYZER_MODEL_API_KEY(_FILE)?=`), "retired Satiksme analyzer model-key setting remains in the host env")
	require(matches(environment, `^SATIKSME_CHAT_ANALYZER_ENABLED=false$`), "SATIKSME_CHAT_ANALYZER_ENABLED must remain false in the public container")
	if matches(filepath.Join(release, "infra/example.invalid/docker/compose.yml"), `^  satiksme_analyzer:`) {
		privateFile("/etc/example.invalid/env/satiksme-chat-analyzer.env", 0, 0)
		analyzer := "/etc/example.invalid/env/satiksme-chat-analyzer.env"
		if !matches(analyzer, `^SATIKSME_CHAT_ANALYZER_ENABLED=true$`) {
			os.Exit(1)
		}
		require(!matches(analyzer, `^(BOT_TOKEN|SATIKSME_CHAT_ANALYZER_(PHONE|PASSWORD|API_ID|API_HASH|GOOGLE_API_KEY|MODEL_API_KEY))=.+`), "private analyzer env contains inline credentials or a bot delivery credential")
	}
	_, err := os.Lstat("/srv/example.invalid/satiksme-bot/state/chat-analyzer.session")
	require(err != nil, "Satiksme analyzer session remains exposed inside public application state")
	require(privateFile("/srv/example.invalid/satiksme-chat-analyzer/state/chat-analyzer.session", 0, 0).Size() > 0, "restricted Satiksme analyzer session is empty")
	for _, directory := range []struct{ path, label string }{
		{"/srv/example.invalid/satiksme-chat-analyzer", "private root"},
		{"/srv/example.invalid/satiksme-chat-analyzer/state", "state directory"},
	} {
		info, err := os.Lstat(directory.path)
		require(err == nil && modeBits(info) == 0700 && info.Sys().(*syscall.Stat_t).Uid == 0 && info.Sys().(*syscall.Stat_t).Gid == 0, "Satiksme analyzer "+directory.label+" has unsafe ownership or mode")
	}
	for _, name := range []string{"telegram-api-id.secret", "telegram-api-hash.secret", "google-api-key.secret"} {
		path := "/etc/example.invalid/secrets/satiksme-chat-analyzer/" + name
		if _, err := os.Lstat(path); err == nil {
			require(privateFile(path, 0, 0).Size() > 0, "restricted Satiksme analyzer credential is empty: "+path)
		}
	}
	if info, err := os.Lstat("/etc/example.invalid/env"); err == nil && info.Mode()&os.ModeSymlink != 0 {
		return
	}
	history, err := os.ReadDir("/etc/example.invalid/env")
	checked(err)
	prefix := "*"
	if scope == "satiksme" {
		prefix = "satiksme-bot.env"
	}
	for _, entry := range history {
		for _, suffix := range []string{".bak*", ".before-*", ".retired-*", "~"} {
			match, err := filepath.Match(prefix+suffix, entry.Name())
			checked(err)
			require(!match, "unmanaged host environment history remains under /etc/example.invalid/env")
		}
	}
}
func uploadReceipt(path string) (uint64, string) {
	f, e := os.Open(path)
	checked(e)
	defer f.Close()
	hash := sha256.New()
	size, e := io.Copy(hash, f)
	checked(e)
	return uint64(size), fmt.Sprintf("%x", hash.Sum(nil))
}
func runUploadReceipt(args []string) {
	require(len(args) == 1, "upload-receipt requires FILE")
	size, hash := uploadReceipt(args[0])
	fmt.Printf("%d %s\n", size, hash)
}
func runUploadFinalize(args []string) {
	require(len(args) == 5, "upload-finalize requires STAGING_DIR SOURCE DESTINATION LENGTH SHA256")
	expectedSize, e := strconv.ParseUint(args[3], 10, 64)
	require(e == nil, "invalid upload length")
	require(regex(`^[0-9a-f]{64}$`).MatchString(args[4]), "invalid upload SHA256")
	directory, e := os.Lstat(args[0])
	checked(e)
	source, e := os.Lstat(args[1])
	checked(e)
	require(directory.IsDir() && modeBits(directory) == 0700, "refusing unsafe remote upload staging directory")
	require(source.Mode().IsRegular() && modeBits(source) == 0600, "refusing unsafe remote upload staging file")
	if destination, e := os.Lstat(args[2]); e == nil {
		require(destination.Mode().IsRegular(), "refusing unsafe remote upload target")
	} else if !os.IsNotExist(e) {
		checked(e)
	}
	require(uint64(source.Size()) == expectedSize, "refusing incomplete or changed remote upload")
	size, hash := uploadReceipt(args[1])
	require(size == expectedSize && hash == args[4], "refusing incomplete or changed remote upload")
	checked(os.Rename(args[1], args[2]))
	checked(os.Chmod(args[2], 0600))
	final, e := os.Lstat(args[2])
	checked(e)
	require(final.Mode().IsRegular() && modeBits(final) == 0600, "remote upload target is not a private regular file")
}
func runSourceAdmission(args []string) {
	require(len(args) == 3, "release-source-admission requires PROFILE SOURCE_DIRTY ALLOW_DIRTY")
	profile, source, allow := args[0], args[1], args[2]
	if source == "clean" {
		return
	}
	if profile == "fast" {
		require(allow == "1", fmt.Sprintf("Refusing fast deployment from %s source. Commit the release inputs or explicitly set ARBUZAS_ALLOW_DIRTY_FAST_RELEASE=1 for a temporary iteration release.", source))
		fmt.Println("Explicit temporary dirty fast release allowed; replace it with a clean standard or full release before close-out")
		return
	}
	require(false, fmt.Sprintf("Refusing %s deployment from %s source. Commit the release inputs or use an explicitly targeted fast iteration deploy first.", profile, source))
}

var allServices = []string{"train_bot", "satiksme_bot", "satiksme_analyzer", "ticket_phone_bridge", "ticket_remote_spacetime_sidecar", "ticket_remote", "train_tunnel", "satiksme_tunnel", "ticket_remote_tunnel", "qbittorrent", "qbittorrent_housekeeper", "meshcentral", "tiny_vless", "tuvuma", "tuvuma_tunnel"}
var serviceGroups = map[string][]string{
	"train":               {"train_bot", "train_tunnel"},
	"satiksme":            {"satiksme_bot", "satiksme_analyzer", "satiksme_tunnel"},
	"ticket_phone_bridge": {"ticket_phone_bridge"},
	"ticket_remote":       {"ticket_phone_bridge", "ticket_remote_spacetime_sidecar", "ticket_remote", "ticket_remote_tunnel"},
	"qbittorrent":         {"qbittorrent", "qbittorrent_housekeeper"},
	"jellyfin":            {"jellyfin"},
	"meshcentral":         {"meshcentral"},
	"tiny_vless":          {},
	"tuvuma":              {"tuvuma", "tuvuma_tunnel"},
}
var buildServices = []string{"train_bot", "satiksme_bot", "ticket_phone_bridge", "ticket_remote_spacetime_sidecar", "ticket_remote", "qbittorrent", "qbittorrent_housekeeper", "meshcentral"}
var pullServices = []string{"train_tunnel", "satiksme_tunnel", "ticket_remote_tunnel"}
var defaultTunnels = []string{"train_tunnel", "satiksme_tunnel", "ticket_remote_tunnel"}

func appendUnique(values, added []string) []string {
	present := set(values...)
	for _, v := range added {
		if !present[v] {
			values = append(values, v)
			present[v] = true
		}
	}
	return values
}
func filterServices(values []string, keep func(string) bool) []string {
	out := []string{}
	for _, v := range values {
		if keep(v) {
			out = append(out, v)
		}
	}
	return out
}
func servicePlan(args []string) (string, string) {
	profile := ""
	if len(args) > 0 {
		profile = args[0]
	}
	if !set("fast", "standard", "full")[profile] {
		return "", fmt.Sprintf("Unknown validation profile: %s; expected fast, standard, or full", profile)
	}
	targeted := len(args) > 1
	compose, diagnostic := []string{}, []string{}
	validation := []string{}
	for _, service := range args[1:] {
		group := ""
		targets := []string{}
		switch service {
		case "train_bot", "train_tunnel":
			group = "train"
			targets = serviceGroups[group]
		case "satiksme_bot", "satiksme_analyzer", "satiksme_tunnel":
			group = "satiksme"
			targets = serviceGroups[group]
		case "ticket_phone_bridge":
			group = "ticket_phone_bridge"
			targets = serviceGroups[group]
		case "ticket_remote":
			group = "ticket_remote"
			targets = []string{"ticket_remote"}
		case "ticket_remote_spacetime_sidecar":
			group = "ticket_remote"
			targets = []string{"ticket_remote_spacetime_sidecar"}
		case "ticket_remote_tunnel":
			group = "ticket_remote"
			targets = []string{service}
		case "qbittorrent":
			group = "qbittorrent"
			targets = serviceGroups[group]
		case "qbittorrent_housekeeper":
			group = "qbittorrent"
			targets = []string{service}
		case "jellyfin":
			group = "jellyfin"
			targets = serviceGroups[group]
		case "meshcentral":
			group = "meshcentral"
			targets = serviceGroups[group]
		case "tiny_vless":
			group = "tiny_vless"
			targets = serviceGroups[group]
		case "tuvuma":
			group = "tuvuma"
			targets = []string{service}
		case "tuvuma_tunnel":
			group = "tuvuma"
			targets = serviceGroups[group]
		default:
			return "", "Unknown service: " + service
		}
		compose = appendUnique(compose, targets)
		diagnostic = appendUnique(diagnostic, serviceGroups[group])
		validation = appendUnique(validation, []string{group})
	}
	if !targeted {
		diagnostic = filterServices(allServices, func(s string) bool { return !set("tiny_vless", "tuvuma", "tuvuma_tunnel")[s] })
	}
	build, pull, tunnels := buildServices, pullServices, defaultTunnels
	if targeted {
		build = filterServices(compose, func(s string) bool { return set(buildServices...)[s] || s == "tuvuma" })
		pull = filterServices(compose, func(s string) bool { return set(pullServices...)[s] || s == "tuvuma_tunnel" })
		if set(args[1:]...)["tiny_vless"] {
			build = append(build, "tiny_vless")
		}
		tunnels = filterServices(compose, func(s string) bool { return strings.HasSuffix(s, "_tunnel") })
	}
	all := filterServices(allServices, func(s string) bool { return !strings.HasSuffix(s, "_tunnel") && !set("tiny_vless", "tuvuma")[s] })
	targetedWord := "0"
	if targeted {
		targetedWord = "1"
	}
	return fmt.Sprintf("targeted\t%s\ncompose\t%s\ndiagnostic\t%s\nvalidation\t%s\nbuild\t%s\npull\t%s\ntunnels\t%s\nall\t%s\nall_tunnels\t%s\n", targetedWord, strings.Join(compose, " "), strings.Join(diagnostic, " "), strings.Join(validation, " "), strings.Join(build, " "), strings.Join(pull, " "), strings.Join(tunnels, " "), strings.Join(all, " "), strings.Join(defaultTunnels, " ")), ""
}
func runServicePlan(args []string) {
	out, message := servicePlan(args)
	if message != "" {
		fmt.Fprintln(os.Stderr, message)
		os.Exit(2)
	}
	_, e := io.WriteString(os.Stdout, out)
	if e != nil {
		os.Exit(1)
	}
}
func digits(value string) bool { return regex(`^[0-9]+$`).MatchString(value) }
func gcResult(v string) bool {
	require(v == "ok" || v == "failed", "automatic-gc-policy result must be ok or failed")
	return v == "ok"
}
func runAutomaticGCPolicy(args []string) {
	next, message := "", ""
	if len(args) == 2 && args[0] == "interval" {
		if digits(args[1]) {
			next = "check"
		} else {
			next = "skip"
			message = "Cleanup warning: invalid automatic cleanup interval; the release remains successful"
		}
	} else if len(args) == 3 && args[0] == "cooldown" {
		next = "skip"
		if !gcResult(args[1]) {
			message = "Cleanup warning: automatic cleanup cooldown could not be checked; skipping cleanup without affecting the release"
		} else if args[2] == "recent" {
			message = "Cleanup: automatic Docker/release cleanup already succeeded within 24 hours"
		} else if args[2] == "due" {
			next = "apply"
			message = "Cleanup: applying unused-image, old-release, and seven-day build-cache policy"
		} else {
			message = "Cleanup warning: automatic cleanup cooldown returned an invalid status; skipping cleanup without affecting the release"
		}
	} else if len(args) == 3 && args[0] == "applied" {
		if gcResult(args[1]) {
			next = "stamp"
		} else {
			next = "skip"
			message = "Cleanup warning: Docker/release cleanup failed on " + args[2] + ", but the release remains successful"
		}
	} else if len(args) == 2 && args[0] == "stamped" {
		next = "done"
		if !gcResult(args[1]) {
			message = "Cleanup warning: cleanup succeeded but its cooldown marker could not be written"
		}
	} else {
		require(false, "automatic-gc-policy requires interval VALUE; cooldown ok|failed STATUS; applied ok|failed HOST; or stamped ok|failed")
	}
	fmt.Printf("%s\t%s\n", next, message)
}
func gcStamp(path string) string {
	m, e := os.Lstat(path)
	if e != nil || !m.Mode().IsRegular() {
		return "0"
	}
	f, e := os.Open(path)
	if e != nil {
		return "0"
	}
	defer f.Close()
	line, e := bufio.NewReader(f).ReadBytes('\n')
	if e != nil || len(line) == 0 || line[len(line)-1] != '\n' {
		return "0"
	}
	line = line[:len(line)-1]
	if runtime.GOOS == "darwin" {
		if i := strings.IndexByte(string(line), 0); i >= 0 {
			line = line[:i]
		}
	} else {
		line = []byte(strings.ReplaceAll(string(line), "\x00", ""))
	}
	value := strings.Trim(string(line), " \t")
	if digits(value) {
		return value
	}
	return "0"
}
func gcInteger(value string) (int64, bool) {
	negative := strings.HasPrefix(value, "-")
	if negative {
		value = value[1:]
	} else {
		value = strings.TrimPrefix(value, "+")
	}
	if !digits(value) {
		return 0, false
	}
	base := uint64(10)
	if strings.HasPrefix(value, "0") {
		base = 8
	}
	parsed := uint64(0)
	for _, digit := range []byte(value) {
		d := uint64(digit - '0')
		if d >= base {
			return 0, false
		}
		parsed = parsed*base + d
	}
	if negative {
		parsed = 0 - parsed
	}
	return int64(parsed), true
}
func runAutomaticGCDue(args []string) {
	require(len(args) == 3, "automatic-gc-due requires STAMP_FILE NOW INTERVAL")
	now, nok := gcInteger(args[1])
	last, lok := gcInteger(gcStamp(args[0]))
	interval, iok := gcInteger(args[2])
	if nok && lok && iok {
		if now-last >= interval {
			fmt.Println("due")
		} else {
			fmt.Println("recent")
		}
	} else {
		fmt.Fprintln(os.Stderr, "Cleanup warning: invalid automatic cleanup arithmetic; skipping cleanup without affecting the release")
		fmt.Println("recent")
	}
}
