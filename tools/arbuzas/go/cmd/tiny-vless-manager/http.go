package main

import (
	"bytes"
	"io"
	"os/exec"
	"runtime"
	"strconv"
	"strings"
)

func curlString(value string) string {
	r := strings.NewReplacer("\\", "\\\\", "\"", "\\\"", "\r", "\\r", "\n", "\\n")
	return "\"" + r.Replace(value) + "\""
}

type response struct {
	status  uint16
	headers map[string]string
	body    []byte
}

func httpProbe(address string, port uint16, path, method string) response {
	config := "url = " + curlString("http://"+address+":"+strconv.Itoa(int(port))+path) + "\nrequest = " + curlString(method) + "\nheader = " + curlString("Host: "+address) + "\nheader = " + curlString("Accept: text/plain, application/octet-stream") + "\nheader = " + curlString("Accept-Encoding;") + "\nheader = " + curlString("Connection: close") + "\nuser-agent = " + curlString("arbuzas-tiny-vless-validation/1") + "\n"
	cmd := exec.Command("curl", "--disable", "--silent", "--config", "-", "--max-time", "10", "--connect-timeout", "10", "--noproxy", "*", "--proto", "=http", "--path-as-is", "--http1.1", "--include", "--write-out", "\n%{http_code}")
	cmd.SysProcAttr = httpProcessAttributes()
	stdin, err := cmd.StdinPipe()
	require(err == nil, "subscription_http_probe_failed")
	var buffer bytes.Buffer
	cmd.Stdout = &buffer
	runtime.LockOSThread()
	defer runtime.UnlockOSThread()
	err = cmd.Start()
	require(err == nil, "subscription_http_probe_failed")
	n, err := io.WriteString(stdin, config)
	_ = stdin.Close()
	if err != nil || n != len(config) {
		_ = cmd.Process.Kill()
		_ = cmd.Wait()
		panic(failure("subscription_http_probe_failed"))
	}
	require(cmd.Wait() == nil, "subscription_http_probe_failed")
	raw := buffer.Bytes()
	split := bytes.LastIndexByte(raw, '\n')
	require(split >= 0, "subscription_http_probe_failed")
	statusText := strings.TrimPrefix(string(raw[split+1:]), "+")
	require(matches(`^[0-9]+$`, statusText), "subscription_http_probe_failed")
	status, err := strconv.ParseUint(statusText, 10, 16)
	require(err == nil, "subscription_http_probe_failed")
	payload := raw[:split]
	headers := map[string]string{}
	for {
		end := bytes.Index(payload, []byte("\r\n\r\n"))
		require(end >= 0, "subscription_http_probe_failed")
		var decoded strings.Builder
		for _, b := range payload[:end] {
			decoded.WriteRune(rune(b))
		}
		block := lines(decoded.String())
		payload = payload[end+4:]
		if len(block) > 0 && strings.HasPrefix(block[0], "HTTP/1.1 100 ") {
			continue
		}
		if len(block) > 1 {
			for _, line := range block[1:] {
				if key, value, found := strings.Cut(line, ":"); found {
					headers[strings.ToLower(key)] = strings.TrimSpace(value)
				}
			}
		}
		break
	}
	return response{uint16(status), headers, append([]byte(nil), payload...)}
}
func validateResponse(address string, port uint16) {
	route, id := subscriptionRoute()
	cap := strings.TrimSpace(text(capability))
	require(matches(`^[0-9a-f]{64}$`, cap), "capability_shape_invalid")
	upstream := httpProbe("127.0.0.1", 12096, route+id, "GET")
	legacy := httpProbe(address, port, "/"+cap+".dat", "GET")
	canonical := "/" + cap + "/raw/" + id
	public := httpProbe(address, port, canonical, "GET")
	wrong := httpProbe(address, port, "/"+randomHex(32)+".dat", "GET")
	query := httpProbe(address, port, canonical+"?view=html", "GET")
	post := httpProbe(address, port, canonical, "POST")
	require(upstream.status == 200 && len(upstream.body) > 0, "subscription_upstream_invalid")
	require(legacy.status == 200 && public.status == 200, "subscription_public_status_invalid")
	require(bytes.Equal(legacy.body, upstream.body) && bytes.Equal(public.body, upstream.body), "subscription_public_body_mismatch")
	require(wrong.status == 404 && query.status == 404 && post.status == 404, "subscription_concealment_invalid")
	h := public.headers
	_, cookie := h["set-cookie"]
	_, page := h["profile-web-page-url"]
	require(strings.Contains(strings.ToLower(h["cache-control"]), "no-store") && strings.ToLower(h["referrer-policy"]) == "no-referrer" && strings.Contains(strings.ToLower(h["x-robots-tag"]), "noindex") && !cookie && !page, "subscription_headers_invalid")
}
