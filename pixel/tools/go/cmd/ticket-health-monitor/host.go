package main

import (
	"encoding/json"
	"math"
	"strconv"
	"strings"
)

func integerText(value int64) string { return strconv.FormatInt(value, 10) }
func httpProbe(url string, expected int, timeout float64) object {
	result := run([]string{"curl", "--disable", "--silent", "--show-error", "--proto", "=https", "--max-time", strconv.FormatFloat(timeout, 'f', -1, 64), "--dump-header", "-", "--user-agent", "pixel-ticket-health-monitor/" + version, url}, timeout)
	if result.code != 0 {
		return object{"ok": false, "status": nil}
	}
	response := result.out
	var status any
	location := ""
	for strings.HasPrefix(response, "HTTP/") {
		end, separator := strings.Index(response, "\r\n\r\n"), 4
		if end < 0 {
			end, separator = strings.Index(response, "\n\n"), 2
		}
		if end < 0 {
			return object{"ok": false, "status": nil}
		}
		header := strings.Split(response[:end], "\n")
		fields := strings.Fields(header[0])
		status = nil
		if len(fields) > 1 {
			if number, err := strconv.ParseUint(fields[1], 10, 16); err == nil {
				status = int64(number)
			}
		}
		location = ""
		for _, line := range header[1:] {
			if key, value, ok := strings.Cut(line, ":"); ok && strings.EqualFold(key, "location") {
				location = strings.TrimSpace(value)
			}
		}
		response = response[end+separator:]
	}
	body := response
	if len(body) > 65536 {
		body = decoded([]byte(body[:65536]))
	}
	payload := safeJSON(body)
	statusNumber, hasStatus := integer(status, 0, 65535)
	report := object{"ok": hasStatus && statusNumber == int64(expected) && (expected != 302 || strings.HasPrefix(location, "/api/v1/auth/start?")), "status": status}
	for _, key := range []string{"ok", "status", "serverVersion", "assetVersion"} {
		if value, exists := payload[key]; exists {
			report["body_"+key] = value
		}
	}
	return report
}
func collectPublic(c any) object {
	limit := timeout(c, "timeout_seconds")
	root := httpProbe(str(get(c, "page_url")), 302, limit)
	live := httpProbe(str(get(c, "livez_url")), 200, limit)
	protected := httpProbe(str(get(c, "protected_health_url")), 401, limit)
	return object{"ok": yes(root["ok"]) && yes(live["ok"]) && yes(protected["ok"]), "root_http": root["status"], "livez_http": live["status"], "unauthenticated_health_http": protected["status"], "server_version": live["body_serverVersion"], "asset_version": live["body_assetVersion"]}
}
func parseMeminfo(output string) any {
	var total int64
	available := int64(-1)
	for _, line := range lines(output, 128) {
		fields := strings.Fields(line)
		if len(fields) != 3 || fields[2] != "kB" || !digits(fields[1]) {
			continue
		}
		number, err := strconv.ParseInt(fields[1], 10, 64)
		if err != nil {
			continue
		}
		switch fields[0] {
		case "MemTotal:":
			total = number
		case "MemAvailable:":
			available = number
		}
	}
	if total <= 0 || available < 0 || available > total {
		return nil
	}
	return object{"total_mib": rounded(float64(total)/1024, 1), "available_mib": rounded(float64(available)/1024, 1), "used_percent": rounded(float64(total-available)*100/float64(total), 1)}
}
func parseDisk(output string) any {
	rows := lines(output, 16)
	for i := len(rows) - 1; i >= 0; i-- {
		fields := strings.Fields(rows[i])
		count := len(fields)
		if count < 6 || !strings.HasSuffix(fields[count-2], "%") {
			continue
		}
		percent, err := strconv.ParseInt(strings.TrimSuffix(fields[count-2], "%"), 10, 64)
		if err != nil || percent < 0 {
			continue
		}
		total, e1 := strconv.ParseInt(fields[count-5], 10, 64)
		used, e2 := strconv.ParseInt(fields[count-4], 10, 64)
		available, e3 := strconv.ParseInt(fields[count-3], 10, 64)
		if e1 == nil && e2 == nil && e3 == nil && total > 0 && used >= 0 && available >= 0 {
			return object{"total_mib": rounded(float64(total)/1024, 1), "used_mib": rounded(float64(used)/1024, 1), "available_mib": rounded(float64(available)/1024, 1), "used_percent": percent}
		}
	}
	return nil
}
func percent(value any, maximum float64) any {
	raw, ok := value.(string)
	if !ok {
		encoded, _ := json.Marshal(value)
		raw = string(encoded)
	}
	raw = strings.TrimSpace(raw)
	if !strings.HasSuffix(raw, "%") {
		return nil
	}
	raw = strings.TrimSuffix(raw, "%")
	pieces := strings.Split(raw, ".")
	if len(pieces) > 2 {
		return nil
	}
	for _, part := range pieces {
		if !digits(part) {
			return nil
		}
	}
	number, err := strconv.ParseFloat(raw, 64)
	if err != nil || number > maximum {
		return nil
	}
	return rounded(number, 2)
}
func dockerStats(output string, names []string) object {
	rows := object{}
	allowed := map[string]bool{}
	for _, name := range names {
		allowed[name] = true
	}
	for _, line := range lines(output, 32) {
		item := safeJSON(strings.TrimSpace(line))
		if item == nil {
			continue
		}
		name := str(item["Name"])
		if !allowed[name] {
			continue
		}
		if _, exists := rows[name]; exists {
			continue
		}
		row := object{"cpu_percent": percent(item["CPUPerc"], 100000), "memory_percent": percent(item["MemPerc"], 100), "pids": asInt(item["PIDs"], -1)}
		usage := strings.TrimSpace(str(item["MemUsage"]))
		if usage != "" && len(usage) <= 48 && asciiAllowed(usage, ".%+ /-") {
			row["memory_usage"] = usage
		}
		rows[name] = row
	}
	return rows
}
func collectHost(c any) object {
	sshConfig := get(c, "ssh")
	reachable := ssh(sshConfig, "true").code == 0
	containers, endpoints := object{}, object{}
	result := object{"ok": reachable, "ssh": reachable, "containers": containers, "endpoints": endpoints}
	if !reachable {
		result["error"] = "ssh_unreachable"
		return result
	}
	names := []string{}
	for _, item := range get(c, "containers").([]any) {
		name := str(get(item, "name"))
		names = append(names, name)
		response := ssh(sshConfig, "docker inspect --format '{{json .State}}' "+quote(name))
		var state object
		if response.code == 0 {
			state = safeJSON(strings.TrimSpace(response.out))
		}
		var summary object
		if len(state) > 0 {
			status := enumValue(get(state, "Status"), "created running paused restarting removing exited dead", "other", true)
			health := enumValue(get(state, "Health", "Status"), "starting healthy unhealthy", "other", true)
			summary = object{"ok": yes(state["Running"]) && status == "running" && (!yes(get(item, "health_required")) || health == "healthy"), "status": status, "health": health, "failing_streak": optionalInt(get(state, "Health", "FailingStreak"), 0, 1000000)}
		} else {
			summary = object{"ok": false, "status": "missing", "health": nil, "failing_streak": nil}
		}
		containers[name] = summary
	}
	for _, item := range get(c, "container_endpoints").([]any) {
		url := quote(str(get(item, "url")))
		nodeProbe := quote(`fetch(process.argv[1],{signal:AbortSignal.timeout(5000),redirect:"manual"}).then(async r=>{if(!r.ok)throw Error();for await(const chunk of r.body)process.stdout.write(chunk)}).catch(()=>process.exit(1))`)
		inner := "if command -v curl >/dev/null 2>&1; then curl -fsS --max-time 5 " + url + "; elif command -v wget >/dev/null 2>&1; then wget -qO- -T 5 " + url + "; elif command -v node >/dev/null 2>&1; then node -e " + nodeProbe + " " + url + "; else exit 127; fi"
		response := ssh(sshConfig, "docker exec "+quote(str(get(item, "container")))+" sh -lc "+quote(inner))
		var payload object
		if response.code == 0 {
			payload = safeJSON(strings.TrimSpace(response.out))
		}
		status := enumValue(payload["status"], "ok healthy ready live starting degraded error unhealthy unavailable", "other", true)
		endpoints[str(get(item, "name"))] = object{"ok": response.code == 0 && payload != nil && (yes(payload["ok"]) || status == "ok" || status == "healthy"), "status": status}
	}
	mem := ssh(sshConfig, "cat /proc/meminfo")
	disk := ssh(sshConfig, "df -Pk /")
	up := ssh(sshConfig, "cat /proc/uptime")
	quoted := []string{}
	for _, name := range names {
		quoted = append(quoted, quote(name))
	}
	stats := ssh(sshConfig, "docker stats --no-stream --format '{{json .}}' "+strings.Join(quoted, " "))
	var memory, rootDisk, uptime any
	if mem.code == 0 {
		memory = parseMeminfo(mem.out)
	}
	if disk.code == 0 {
		rootDisk = parseDisk(disk.out)
	}
	if fields := strings.Fields(up.out); up.code == 0 && len(fields) > 0 {
		if number, err := strconv.ParseFloat(fields[0], 64); err == nil && !math.IsNaN(number) && !math.IsInf(number, 0) && number >= 0 && number <= float64(math.MaxInt64) {
			if number >= float64(math.MaxInt64) {
				uptime = int64(math.MaxInt64)
			} else {
				uptime = int64(number)
			}
		}
	}
	docker := object{}
	if stats.code == 0 {
		docker = dockerStats(stats.out, names)
	}
	resourceOK := memory != nil && rootDisk != nil && uptime != nil && len(docker) == len(names)
	for _, row := range docker {
		resourceOK = resourceOK && get(row, "cpu_percent") != nil && get(row, "memory_percent") != nil && asInt(get(row, "pids"), -1) >= 0
	}
	result["resource_summary"] = object{"ok": resourceOK, "uptime_seconds": uptime, "memory": memory, "root_disk": rootDisk, "docker": docker}
	for _, row := range containers {
		resourceOK = resourceOK && yes(get(row, "ok"))
	}
	for _, row := range endpoints {
		resourceOK = resourceOK && yes(get(row, "ok"))
	}
	result["ok"] = resourceOK
	return result
}
