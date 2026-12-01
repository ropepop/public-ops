// Idempotent setup; curl remains the existing HTTP platform adapter.
package main

import (
	"bytes"
	"crypto/rand"
	"encoding/base64"
	"encoding/json"
	"errors"
	"fmt"
	"golang.org/x/text/cases"
	"io"
	"math"
	"net/url"
	"os"
	"os/exec"
	"os/signal"
	"path/filepath"
	"reflect"
	"runtime"
	"sort"
	"strconv"
	"strings"
	"syscall"
	"unicode/utf8"
)

const auth = `MediaBrowser Client="example.invalid Jellyfin Bootstrap", Device="example.invalid", DeviceId="arbuzas-jellyfin-bootstrap", Version="1.0.0"`
const ticks = json.Number("144000000000")

var heavy = []string{"DownloadLyrics", "DownloadSubtitles", "KeyframeExtraction", "MoveTrickplayImages", "RefreshChapterImages", "RefreshTrickplayImages", "TaskExtractMediaSegments"}

type object = map[string]any
type apiError struct {
	message string
	status  uint16
}

func (e *apiError) Error() string { return e.message }
func require(ok bool, message string) error {
	if !ok {
		return errors.New(message)
	}
	return nil
}
func fold(v string) string {
	// x/text 15.0 folds Cherokee capitals to lowercase; the deployed full fold
	// keeps their capitals. All other scalar mappings use the pinned library.
	var out strings.Builder
	folder := cases.Fold()
	for _, r := range v {
		if r >= 0x13A0 && r <= 0x13F5 {
			out.WriteRune(r)
		} else {
			out.WriteString(folder.String(string(r)))
		}
	}
	return out.String()
}
func jsonText(v any) string    { b, _ := json.Marshal(v); return string(b) }
func objectOf(v any) object    { m, _ := v.(map[string]any); return m }
func at(v any, key string) any { return objectOf(v)[key] }
func text(v any) string        { s, _ := v.(string); return s }
func array(v any) []any        { a, _ := v.([]any); return a }
func equal(a, b any) bool      { return reflect.DeepEqual(a, b) }
func desired(s string) object {
	var m object
	d := json.NewDecoder(strings.NewReader(s))
	d.UseNumber()
	_ = d.Decode(&m)
	return m
}
func configString(v string) string {
	return `"` + strings.NewReplacer("\\", "\\\\", "\"", "\\\"", "\r", "\\r", "\n", "\\n").Replace(v) + `"`
}

type api struct {
	url             string
	timeout         float64
	expectedVersion string
}

func (a api) call(method, path, token string, payload any, expectJSON, long bool) (any, error) {
	if strings.ContainsAny(token, "\r\n") {
		return nil, errors.New("Jellyfin authentication returned an invalid session")
	}
	authorization := auth
	if token != "" {
		authorization += `, Token="` + token + `"`
	}
	config := "header = " + configString("Accept: application/json") + "\nheader = " + configString("Authorization: "+authorization) + "\n"
	if payload != nil {
		config += "header = " + configString("Content-Type: application/json") + "\ndata-binary = " + configString(jsonText(payload)) + "\n"
	}
	timeout := a.timeout
	if long && timeout < 300 {
		timeout = 300
	}
	cmd := exec.Command("curl", "--disable", "--silent", "--show-error", "--config", "-", "--request", method, "--url", a.url+path, "--max-time", strconv.FormatFloat(timeout, 'f', -1, 64), "--write-out", "\n%{http_code}")
	configureChild(cmd)
	input, e := cmd.StdinPipe()
	if e != nil {
		return nil, errors.New("could not start Jellyfin HTTP adapter")
	}
	var stdout, stderr bytes.Buffer
	cmd.Stdout = &stdout
	cmd.Stderr = &stderr
	if e = cmd.Start(); e != nil {
		input.Close()
		return nil, errors.New("could not start Jellyfin HTTP adapter")
	}
	if _, e = io.WriteString(input, config); e != nil {
		input.Close()
		_ = cmd.Process.Kill()
		_ = cmd.Wait()
		return nil, errors.New("could not deliver Jellyfin request")
	}
	_ = input.Close()
	if e = cmd.Wait(); e != nil {
		var exit *exec.ExitError
		if errors.As(e, &exit) {
			return nil, errors.New("could not reach Jellyfin at " + a.url)
		}
		return nil, errors.New("could not collect Jellyfin response")
	}
	out := stdout.Bytes()
	split := bytes.LastIndexByte(out, '\n')
	if split < 0 {
		return nil, errors.New("Jellyfin HTTP adapter returned no status")
	}
	status, e := strconv.ParseUint(strings.TrimPrefix(string(out[split+1:]), "+"), 10, 16)
	if e != nil {
		return nil, errors.New("invalid Jellyfin HTTP status")
	}
	if status >= 400 {
		return nil, &apiError{fmt.Sprintf("Jellyfin API %s %s returned HTTP %d", method, path, status), uint16(status)}
	}
	body := out[:split]
	if len(body) == 0 || !expectJSON {
		return nil, nil
	}
	if !utf8.Valid(body) || !validJSONStrings(body) {
		return nil, fmt.Errorf("Jellyfin API %s %s returned invalid JSON", method, path)
	}
	d := json.NewDecoder(bytes.NewReader(body))
	d.UseNumber()
	var v any
	if e = d.Decode(&v); e != nil {
		return nil, fmt.Errorf("Jellyfin API %s %s returned invalid JSON", method, path)
	}
	var extra any
	if d.Decode(&extra) != io.EOF {
		return nil, fmt.Errorf("Jellyfin API %s %s returned invalid JSON", method, path)
	}
	if !validNumbers(v) {
		return nil, fmt.Errorf("Jellyfin API %s %s returned invalid JSON", method, path)
	}
	return v, nil
}

func validNumbers(v any) bool {
	switch value := v.(type) {
	case json.Number:
		n, e := strconv.ParseFloat(string(value), 64)
		return e == nil && !math.IsInf(n, 0) && !math.IsNaN(n)
	case []any:
		for _, item := range value {
			if !validNumbers(item) {
				return false
			}
		}
	case map[string]any:
		for _, item := range value {
			if !validNumbers(item) {
				return false
			}
		}
	}
	return true
}

// encoding/json otherwise replaces unpaired UTF-16 escapes that serde rejects.
func validJSONStrings(b []byte) bool {
	depth := 0
	for i := 0; i < len(b); i++ {
		// serde's remaining-depth128 guard rejects the128th object/array.
		if b[i] == '{' || b[i] == '[' {
			depth++
			if depth >= 128 {
				return false
			}
		}
		if b[i] == '}' || b[i] == ']' {
			depth--
		}
		if b[i] != '"' {
			continue
		}
		i++
		for i < len(b) && b[i] != '"' {
			if b[i] != '\\' {
				i++
				continue
			}
			i++
			if i >= len(b) {
				return false
			}
			if b[i] != 'u' {
				i++
				continue
			}
			if i+4 >= len(b) {
				return false
			}
			n, e := strconv.ParseUint(string(b[i+1:i+5]), 16, 16)
			if e != nil {
				return false
			}
			i += 5
			if n >= 0xDC00 && n <= 0xDFFF {
				return false
			}
			if n >= 0xD800 && n <= 0xDBFF {
				if i+5 >= len(b) || b[i] != '\\' || b[i+1] != 'u' {
					return false
				}
				lo, e := strconv.ParseUint(string(b[i+2:i+6]), 16, 16)
				if e != nil || lo < 0xDC00 || lo > 0xDFFF {
					return false
				}
				i += 6
			}
		}
	}
	return true
}
func (a api) get(path, token string) (any, error) {
	return a.call("GET", path, token, nil, true, false)
}
func (a api) post(path, token string, v any) error {
	_, e := a.call("POST", path, token, v, false, false)
	return e
}
func (a api) info() (any, error) {
	v, e := a.get("/System/Info/Public", "")
	if e != nil {
		return nil, e
	}
	if objectOf(v) == nil {
		return nil, errors.New("Jellyfin public system information is malformed")
	}
	if at(v, "Version") != a.expectedVersion {
		return nil, fmt.Errorf("Jellyfin version is %s, expected %s", jsonText(at(v, "Version")), jsonText(a.expectedVersion))
	}
	return v, nil
}
func (a api) authenticate(name, password string) (string, any, error) {
	v, e := a.call("POST", "/Users/AuthenticateByName", "", object{"Username": name, "Pw": password}, true, false)
	if e != nil {
		return "", nil, e
	}
	if objectOf(v) == nil {
		return "", nil, errors.New("Jellyfin authentication response is malformed")
	}
	token := text(at(v, "AccessToken"))
	if token == "" || objectOf(at(v, "User")) == nil {
		return "", nil, errors.New("Jellyfin authentication did not return a session")
	}
	return token, at(v, "User"), nil
}
func (a api) logout(token string) { _ = a.post("/Sessions/Logout", token, object{}) }
func (a api) passwordless(name string) (bool, error) {
	token, user, e := a.authenticate(name, "")
	if e != nil {
		var ae *apiError
		if errors.As(e, &ae) && ae.status == 401 {
			return false, nil
		}
		return false, e
	}
	a.logout(token)
	n, ok := at(user, "Name").(string)
	return ok && fold(n) == fold(name), nil
}
func password(path string) (string, error) {
	if !filepath.IsAbs(path) {
		return "", errors.New("--admin-password-file must be an absolute path")
	}
	m, e := os.Lstat(path)
	if e != nil {
		return "", errors.New("missing administrator password file: " + path)
	}
	if !m.Mode().IsRegular() {
		return "", errors.New("administrator password file must be a regular non-symlink: " + path)
	}
	fd, e := syscall.Open(path, syscall.O_RDONLY|syscall.O_NOFOLLOW|syscall.O_NONBLOCK, 0)
	if e != nil {
		return "", errors.New("could not open administrator password file")
	}
	f := os.NewFile(uintptr(fd), path)
	defer f.Close()
	m, e = f.Stat()
	if e != nil {
		return "", errors.New("could not inspect administrator password file")
	}
	if !m.Mode().IsRegular() {
		return "", errors.New("administrator password file must be regular")
	}
	if m.Sys().(*syscall.Stat_t).Uid != 0 {
		return "", errors.New("administrator password file must be owned by root: " + path)
	}
	if m.Mode().Perm()&0077 != 0 {
		return "", errors.New("administrator password file must not be accessible by group or others: " + path)
	}
	if m.Size() > 4096 {
		return "", errors.New("administrator password file is unexpectedly large")
	}
	b, e := io.ReadAll(io.LimitReader(f, 4097))
	if e != nil {
		return "", errors.New("could not read administrator password file")
	}
	if len(b) > 4096 {
		return "", errors.New("administrator password file is unexpectedly large")
	}
	b = bytes.TrimRight(b, "\r\n")
	if bytes.ContainsAny(b, "\r\n\x00") {
		return "", errors.New("administrator password must be a single text line")
	}
	if !utf8.Valid(b) {
		return "", errors.New("administrator password must be UTF-8 text")
	}
	n := utf8.RuneCount(b)
	if n < 24 || n > 256 {
		return "", errors.New("administrator password must contain between 24 and 256 characters")
	}
	return string(b), nil
}
func objects(v any, label string) ([]object, error) {
	list, ok := v.([]any)
	if !ok {
		return nil, fmt.Errorf("Jellyfin %s list is malformed", label)
	}
	out := make([]object, 0, len(list))
	for _, item := range list {
		m := objectOf(item)
		if m == nil {
			return nil, fmt.Errorf("Jellyfin %s list is malformed", label)
		}
		out = append(out, m)
	}
	return out, nil
}
func users(a api, token string) (map[string]object, error) {
	v, e := a.get("/Users", token)
	if e != nil {
		return nil, e
	}
	list, e := objects(v, "user")
	if e != nil {
		return nil, e
	}
	out := map[string]object{}
	for _, u := range list {
		name := text(u["Name"])
		if name == "" {
			return nil, errors.New("Jellyfin returned a user without a name")
		}
		key := fold(name)
		if _, ok := out[key]; ok {
			return nil, errors.New("Jellyfin contains duplicate user name: " + name)
		}
		out[key] = u
	}
	return out, nil
}
func policy(u object) (object, error) {
	m := objectOf(u["Policy"])
	if m == nil {
		return nil, fmt.Errorf("Jellyfin user %s has no policy", jsonText(u["Name"]))
	}
	return m, nil
}
func merge(v any, want object) (object, error) {
	m := objectOf(v)
	if m == nil {
		return nil, errors.New("Jellyfin configuration is malformed")
	}
	for k, v := range want {
		m[k] = v
	}
	return m, nil
}
func mediaPolicy() object {
	return desired(`{"IsAdministrator":false,"IsHidden":false,"IsDisabled":false,"EnableCollectionManagement":false,"EnableSubtitleManagement":false,"EnableLyricManagement":false,"EnableRemoteControlOfOtherUsers":false,"EnableSharedDeviceControl":false,"EnableRemoteAccess":true,"EnableLiveTvManagement":false,"EnableLiveTvAccess":false,"EnableMediaPlayback":true,"EnableAudioPlaybackTranscoding":true,"EnableVideoPlaybackTranscoding":false,"EnablePlaybackRemuxing":true,"ForceRemoteSourceTranscoding":false,"EnableContentDeletion":false,"EnableContentDeletionFromFolders":[],"EnableContentDownloading":true,"EnableSyncTranscoding":false,"EnableMediaConversion":false,"EnablePublicSharing":false,"EnableAllDevices":true,"EnableAllFolders":true,"EnableAllChannels":true}`)
}
func libraryOptions() object {
	return desired(`{"Enabled":true,"EnablePhotos":false,"EnableRealtimeMonitor":true,"EnableLUFSScan":false,"EnableChapterImageExtraction":false,"ExtractChapterImagesDuringLibraryScan":false,"EnableTrickplayImageExtraction":false,"ExtractTrickplayImagesDuringLibraryScan":false,"SaveLocalMetadata":false,"SaveSubtitlesWithMedia":false,"SaveLyricsWithMedia":false,"SaveTrickplayWithMedia":false,"SubtitleDownloadLanguages":[],"AutomaticallyAddToCollection":false,"PathInfos":[{"Path":"/media"}]}`)
}
func networkOptions() object {
	return desired(`{"AutoDiscovery":false,"EnableUPnP":false,"EnableRemoteAccess":true,"EnablePublishedServerUriByRequest":true}`)
}
func encodingOptions() object {
	return desired(`{"TranscodingTempPath":"/transcodes","HardwareAccelerationType":"none","EnableHardwareEncoding":false}`)
}
func startup(a api, admin, secret string) error {
	info, e := a.info()
	if e != nil {
		return e
	}
	if at(info, "StartupWizardCompleted") == true {
		return nil
	}
	if _, e = a.get("/Startup/User", ""); e != nil {
		return e
	}
	for _, r := range []struct {
		path  string
		value any
	}{{"/Startup/Configuration", object{"ServerName": "Kidigration Media", "UICulture": "en-US", "MetadataCountryCode": "LV", "PreferredMetadataLanguage": "en"}}, {"/Startup/User", object{"Name": admin, "Password": secret}}, {"/Startup/RemoteAccess", object{"EnableRemoteAccess": true, "EnableAutomaticPortMapping": false}}, {"/Startup/Complete", object{}}} {
		if e = a.post(r.path, "", r.value); e != nil {
			return e
		}
	}
	return nil
}
func reconcileUsers(a api, token, admin, media string) error {
	byName, e := users(a, token)
	if e != nil {
		return e
	}
	administrator, ok := byName[fold(admin)]
	if !ok {
		return errors.New("missing Jellyfin administrator: " + admin)
	}
	if _, ok = byName[fold(media)]; !ok {
		if _, e = a.call("POST", "/Users/New", token, object{"Name": media}, true, false); e != nil {
			return e
		}
		byName, e = users(a, token)
		if e != nil {
			return e
		}
	}
	u, ok := byName[fold(media)]
	if !ok {
		return errors.New("could not create Jellyfin media user: " + media)
	}
	for _, r := range []struct {
		user object
		want object
	}{{administrator, object{"IsAdministrator": true, "IsHidden": true, "IsDisabled": false}}, {u, mediaPolicy()}} {
		p, e := policy(r.user)
		if e != nil {
			return e
		}
		p, e = merge(p, r.want)
		if e != nil {
			return e
		}
		if e = a.post("/Users/"+text(r.user["Id"])+"/Policy", token, p); e != nil {
			return e
		}
	}
	ok, e = a.passwordless(media)
	if e != nil {
		return e
	}
	if !ok {
		return a.post("/Users/Password?userId="+url.QueryEscape(text(u["Id"])), token, object{"ResetPassword": true})
	}
	return nil
}
func reconcileConfig(a api, token string) error {
	current, e := a.get("/System/Configuration/network", token)
	if e != nil {
		return e
	}
	if objectOf(current) == nil {
		return errors.New("Jellyfin network configuration is malformed")
	}
	proxies := map[string]bool{"192.0.2.1": true}
	for _, p := range array(at(current, "KnownProxies")) {
		if s, ok := p.(string); ok && s != "" {
			proxies[s] = true
		}
	}
	sorted := make([]string, 0, len(proxies))
	for p := range proxies {
		sorted = append(sorted, p)
	}
	sort.Strings(sorted)
	want := networkOptions()
	want["KnownProxies"] = sorted
	merged, e := merge(current, want)
	if e != nil {
		return e
	}
	if e = a.post("/System/Configuration/network", token, merged); e != nil {
		return e
	}
	current, e = a.get("/System/Configuration/encoding", token)
	if e != nil {
		return e
	}
	if objectOf(current) == nil {
		return errors.New("Jellyfin encoding configuration is malformed")
	}
	merged, e = merge(current, encodingOptions())
	if e != nil {
		return e
	}
	return a.post("/System/Configuration/encoding", token, merged)
}
func libraries(a api, token string) ([]object, error) {
	v, e := a.get("/Library/VirtualFolders", token)
	if e != nil {
		return nil, e
	}
	return objects(v, "library")
}
func libraryMatches(list []object) []object {
	out := []object{}
	for _, l := range list {
		if l["Name"] == "Torrent Library" {
			out = append(out, l)
		}
	}
	return out
}
func reconcileLibrary(a api, token string) error {
	list, e := libraries(a, token)
	if e != nil {
		return e
	}
	matches := libraryMatches(list)
	if len(matches) > 1 {
		return errors.New("Jellyfin contains duplicate library: Torrent Library")
	}
	for _, l := range list {
		if l["Name"] != "Torrent Library" {
			for _, p := range array(l["Locations"]) {
				if p == "/media" {
					return fmt.Errorf("another Jellyfin library already uses /media: %s", jsonText(l["Name"]))
				}
			}
		}
	}
	if len(matches) == 0 {
		if _, e = a.call("POST", "/Library/VirtualFolders?name=Torrent+Library&collectionType=mixed&paths=%2Fmedia&refreshLibrary=true", token, object{"LibraryOptions": libraryOptions()}, false, true); e != nil {
			return e
		}
		list, e = libraries(a, token)
		if e != nil {
			return e
		}
		matches = libraryMatches(list)
	}
	if len(matches) != 1 {
		return errors.New("could not create Jellyfin library: Torrent Library")
	}
	l := matches[0]
	if l["CollectionType"] != "mixed" {
		return fmt.Errorf("Torrent Library has collection type %s, expected 'mixed'", jsonText(l["CollectionType"]))
	}
	if !equal(l["Locations"], []any{"/media"}) {
		return fmt.Errorf("Torrent Library locations are %s, expected ['/media']", jsonText(l["Locations"]))
	}
	if objectOf(l["LibraryOptions"]) == nil {
		return errors.New("Torrent Library options are malformed")
	}
	opts, e := merge(l["LibraryOptions"], libraryOptions())
	if e != nil {
		return e
	}
	return a.post("/Library/VirtualFolders/LibraryOptions", token, object{"Id": l["ItemId"], "LibraryOptions": opts})
}
func tasks(a api, token string) (map[string]object, error) {
	v, e := a.get("/ScheduledTasks", token)
	if e != nil {
		return nil, e
	}
	list, e := objects(v, "scheduled task")
	if e != nil {
		return nil, e
	}
	out := map[string]object{}
	for _, t := range list {
		if key, ok := t["Key"].(string); ok {
			out[key] = t
		}
	}
	return out, nil
}
func reconcileTasks(a api, token string) error {
	list, e := tasks(a, token)
	if e != nil {
		return e
	}
	refresh, ok := list["RefreshLibrary"]
	if !ok {
		return errors.New("Jellyfin has no RefreshLibrary scheduled task")
	}
	if e = a.post("/ScheduledTasks/"+text(refresh["Id"])+"/Triggers", token, []any{object{"Type": "DailyTrigger", "TimeOfDayTicks": ticks}}); e != nil {
		return e
	}
	for _, key := range heavy {
		task, ok := list[key]
		if !ok {
			return errors.New("Jellyfin has no expected scheduled task: " + key)
		}
		if e = a.post("/ScheduledTasks/"+text(task["Id"])+"/Triggers", token, []any{}); e != nil {
			return e
		}
	}
	return nil
}
func mismatch(problems *[]string, current any, want object, prefix string) {
	keys := make([]string, 0, len(want))
	for key := range want {
		keys = append(keys, key)
	}
	sort.Strings(keys)
	for _, key := range keys {
		value := want[key]
		if !equal(at(current, key), value) {
			*problems = append(*problems, fmt.Sprintf("%s %s is %s, expected %s", prefix, key, jsonText(at(current, key)), jsonText(value)))
		}
	}
}
func verify(a api, token, admin, media string) error {
	problems := []string{}
	info, e := a.info()
	if e != nil {
		return e
	}
	if at(info, "StartupWizardCompleted") != true {
		problems = append(problems, "startup wizard is not complete")
	}
	list, e := users(a, token)
	if e != nil {
		return e
	}
	if u, ok := list[fold(admin)]; ok {
		p, e := policy(u)
		if e != nil {
			return e
		}
		if p["IsAdministrator"] != true {
			problems = append(problems, "administrator is not an administrator")
		}
		if p["IsHidden"] != true {
			problems = append(problems, "administrator is not hidden")
		}
	} else {
		problems = append(problems, "missing administrator '"+admin+"'")
	}
	if u, ok := list[fold(media)]; ok {
		p, e := policy(u)
		if e != nil {
			return e
		}
		expected := object{}
		full := mediaPolicy()
		for _, key := range []string{"IsAdministrator", "IsHidden", "IsDisabled", "EnableMediaPlayback", "EnableAudioPlaybackTranscoding", "EnableVideoPlaybackTranscoding", "EnablePlaybackRemuxing", "EnableContentDeletion", "EnableSyncTranscoding", "EnableMediaConversion", "EnablePublicSharing"} {
			expected[key] = full[key]
		}
		mismatch(&problems, p, expected, "media policy")
		ok, e := a.passwordless(media)
		if e != nil {
			return e
		}
		if !ok {
			problems = append(problems, "media user is not passwordless")
		}
	} else {
		problems = append(problems, "missing media user '"+media+"'")
	}
	public, e := a.get("/Users/Public", "")
	if e != nil {
		return e
	}
	if p, ok := public.([]any); ok {
		visible := map[string]bool{}
		for _, u := range p {
			if name, ok := at(u, "Name").(string); ok {
				visible[name] = true
			}
		}
		if !visible[media] {
			problems = append(problems, "media user is not visible on the login screen")
		}
		if visible[admin] {
			problems = append(problems, "administrator is visible on the login screen")
		}
	} else {
		problems = append(problems, "public user list is malformed")
	}
	libs, e := libraries(a, token)
	if e != nil {
		return e
	}
	matches := libraryMatches(libs)
	if len(matches) != 1 {
		problems = append(problems, "expected one 'Torrent Library' library")
	} else {
		l := matches[0]
		if l["CollectionType"] != "mixed" {
			problems = append(problems, "torrent library is not mixed content")
		}
		if !equal(l["Locations"], []any{"/media"}) {
			problems = append(problems, "torrent library is not rooted at /media")
		}
		if objectOf(l["LibraryOptions"]) != nil {
			mismatch(&problems, l["LibraryOptions"], libraryOptions(), "library option")
		} else {
			problems = append(problems, "torrent library options are malformed")
		}
	}
	network, e := a.get("/System/Configuration/network", token)
	if e != nil {
		return e
	}
	if objectOf(network) != nil {
		mismatch(&problems, network, networkOptions(), "network setting")
		found := false
		for _, p := range array(at(network, "KnownProxies")) {
			if p == "192.0.2.1" {
				found = true
			}
		}
		if !found {
			problems = append(problems, "Docker gateway is not a known Jellyfin proxy")
		}
	} else {
		problems = append(problems, "network configuration is malformed")
	}
	encoding, e := a.get("/System/Configuration/encoding", token)
	if e != nil {
		return e
	}
	if objectOf(encoding) != nil {
		if at(encoding, "TranscodingTempPath") != "/transcodes" {
			problems = append(problems, "transcoding temporary path is not /transcodes")
		}
		if at(encoding, "HardwareAccelerationType") != "none" {
			problems = append(problems, "hardware acceleration is not disabled")
		}
		if at(encoding, "EnableHardwareEncoding") != false {
			problems = append(problems, "hardware encoding is not disabled")
		}
	} else {
		problems = append(problems, "encoding configuration is malformed")
	}
	scheduled, e := tasks(a, token)
	if e != nil {
		return e
	}
	if task, ok := scheduled["RefreshLibrary"]; ok {
		t := array(task["Triggers"])
		good := len(t) == 1 && at(t[0], "Type") == "DailyTrigger" && at(t[0], "TimeOfDayTicks") == ticks
		if !good {
			problems = append(problems, "library fallback scan is not scheduled once daily at 04:00")
		}
	} else {
		problems = append(problems, "RefreshLibrary scheduled task is missing")
	}
	for _, key := range heavy {
		if task, ok := scheduled[key]; ok {
			if !equal(task["Triggers"], []any{}) {
				problems = append(problems, "scheduled task "+key+" is not disabled")
			}
		} else {
			problems = append(problems, "scheduled task "+key+" is missing")
		}
	}
	if len(problems) > 0 {
		return errors.New("Jellyfin configuration drift:\n  - " + strings.Join(problems, "\n  - "))
	}
	return nil
}
func run() error {
	raw := os.Args[1:]
	if len(raw) == 2 && raw[0] == "create-password" {
		return createPassword(raw[1])
	}
	args := []string{}
	for _, arg := range raw {
		if strings.HasPrefix(arg, "--") {
			if k, v, ok := strings.Cut(arg, "="); ok {
				args = append(args, k, v)
				continue
			}
		}
		args = append(args, arg)
	}
	for _, arg := range args {
		if arg == "--help" || arg == "-h" {
			fmt.Println("arbuzas-jellyfin-bootstrap bootstrap|check --url URL --admin-password-file PATH [--admin-name NAME] [--media-name NAME] [--timeout SECONDS] [--expected-version VERSION]; create-password PATH")
			return nil
		}
	}
	if len(args) == 0 || (args[0] != "bootstrap" && args[0] != "check") {
		return errors.New("bootstrap or check is required")
	}
	options := map[string]string{}
	for i := 1; i < len(args); i += 2 {
		key := args[i]
		switch key {
		case "--url", "--admin-password-file", "--admin-name", "--media-name", "--timeout", "--expected-version":
		default:
			return errors.New("unknown argument: " + key)
		}
		if i+1 >= len(args) {
			return errors.New("missing value for " + key)
		}
		options[key] = args[i+1]
	}
	host, ok := options["--url"]
	if !ok {
		return errors.New("--url is required")
	}
	path, ok := options["--admin-password-file"]
	if !ok {
		return errors.New("--admin-password-file is required")
	}
	rawTimeout, ok := options["--timeout"]
	if !ok {
		rawTimeout = "30"
	}
	timeout, e := strconv.ParseFloat(rawTimeout, 64)
	if e != nil || strings.ContainsAny(rawTimeout, "_xXpP") || math.IsInf(timeout, 0) || math.IsNaN(timeout) || timeout <= 0 {
		return errors.New("--timeout must be positive")
	}
	admin, ok := options["--admin-name"]
	if !ok {
		admin = "JellyfinAdmin"
	}
	media, ok := options["--media-name"]
	if !ok {
		media = "Media"
	}
	secret, e := password(path)
	if e != nil {
		return e
	}
	expectedVersion := options["--expected-version"]
	if _, ok := options["--expected-version"]; !ok {
		expectedVersion = "12.4.0"
	}
	switch expectedVersion {
	case "12.1.0", "12.4.0":
	default:
		return errors.New("--expected-version is not a supported retained release")
	}
	a := api{strings.TrimRight(host, "/"), timeout, expectedVersion}
	if args[0] == "check" {
		info, e := a.info()
		if e != nil {
			return e
		}
		if at(info, "StartupWizardCompleted") != true {
			return errors.New("Jellyfin startup wizard is not complete")
		}
	} else {
		if e = startup(a, admin, secret); e != nil {
			return e
		}
	}
	token, _, e := a.authenticate(admin, secret)
	if e != nil {
		return e
	}
	e = func() error {
		if args[0] == "bootstrap" {
			if e = reconcileUsers(a, token, admin, media); e != nil {
				return e
			}
			if e = reconcileConfig(a, token); e != nil {
				return e
			}
			if e = reconcileLibrary(a, token); e != nil {
				return e
			}
			if e = reconcileTasks(a, token); e != nil {
				return e
			}
		}
		return verify(a, token, admin, media)
	}()
	a.logout(token)
	if e != nil {
		return e
	}
	if args[0] == "bootstrap" {
		fmt.Println("Jellyfin bootstrap complete")
	} else {
		fmt.Println("Jellyfin configuration verified")
	}
	return nil
}
func createPassword(path string) error {
	if !filepath.IsAbs(path) {
		return errors.New("password path must be absolute")
	}
	var random [48]byte
	if _, e := rand.Read(random[:]); e != nil {
		return e
	}
	encoded := base64.RawURLEncoding.EncodeToString(random[:]) + "\n"
	// Keep parent traversal lexical: cleaning .. could cross a different symlink.
	parent := strings.TrimRight(path, "/")
	if parent == "" {
		return errors.New("missing password directory")
	}
	parent = parent[:strings.LastIndexByte(parent, '/')+1]
	f, e := os.CreateTemp(parent, ".jellyfin-password.")
	if e != nil {
		return e
	}
	defer os.Remove(f.Name())
	signal.Ignore(syscall.SIGXFSZ)
	if _, e = io.WriteString(f, encoded); e != nil {
		f.Close()
		return e
	}
	if e = f.Sync(); e != nil {
		f.Close()
		return e
	}
	if e = f.Close(); e != nil {
		return e
	}
	return os.Link(f.Name(), path)
}
func main() {
	// Linux parent-death signals follow the creating thread; retain it through wait.
	runtime.LockOSThread()
	defer runtime.UnlockOSThread()
	if e := run(); e != nil {
		fmt.Fprintln(os.Stderr, "Jellyfin bootstrap:", e)
		os.Exit(1)
	}
}
