// Exact image/config rollback for the existing Compose deployment owner.
package main

import (
	"bytes"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"os"
	"os/exec"
	"strconv"
	"strings"
	"unicode/utf8"

	"github.com/exampleowner/ops/tools/example.invalid/internal/releasebind"
)

const originLabel = "id.lv.jolkins.compose-rollback.origin"

func quote(s string) string { return "'" + strings.ReplaceAll(s, "'", "'\\''") + "'" }

func allowed(s, extra string) bool {
	for _, c := range []byte(s) {
		if !(c >= 'a' && c <= 'z' || c >= 'A' && c <= 'Z' || c >= '0' && c <= '9' || strings.ContainsRune(extra, rune(c))) {
			return false
		}
	}
	return true
}

func token(s string) bool { return s != "" && s != "." && s != ".." && allowed(s, "_.-") }

func hex64(s string) bool {
	if len(s) != 64 {
		return false
	}
	for _, c := range []byte(s) {
		if !(c >= '0' && c <= '9' || c >= 'a' && c <= 'f' || c >= 'A' && c <= 'F') {
			return false
		}
	}
	return true
}

func immutableImage(s string) bool {
	i := strings.LastIndex(s, "@sha256:")
	return i > 0 && allowed(s[:i], "/_.:-") && hex64(s[i+8:])
}

func imageProof(reference, image string) string {
	return fmt.Sprintf("[ \"$(docker image inspect --format '{{.Id}}' %s)\" = %s ] || { echo 'immutable rollback image differs' >&2; exit 1; }\n", quote(reference), quote(image))
}

func remote(transport, script string) (string, error) {
	cmd := exec.Command("bash", transport)
	var stdout, stderr bytes.Buffer
	cmd.Stdout, cmd.Stderr = &stdout, &stderr
	stdin, err := cmd.StdinPipe()
	if err != nil {
		return "", err
	}
	if err := cmd.Start(); err != nil {
		stdin.Close()
		return "", err
	}
	// Own the pipe: os/exec's implicit stdin copier suppresses a broken pipe
	// from a transport that exits successfully before receiving the full script.
	if _, err := io.WriteString(stdin, script); err != nil {
		stdin.Close()
		cmd.Process.Kill()
		cmd.Wait()
		return "", err
	}
	stdin.Close()
	if err := cmd.Wait(); err != nil {
		var exit *exec.ExitError
		if errors.As(err, &exit) {
			return "", errors.New("rollback remote command failed (configuration output withheld)")
		}
		return "", err
	}
	if !utf8.Valid(stdout.Bytes()) {
		return "", errors.New("invalid remote output encoding")
	}
	return stdout.String(), nil
}

func get(v any, keys ...string) any {
	for _, key := range keys {
		fields, ok := v.(map[string]any)
		if !ok {
			return nil
		}
		v = fields[key]
	}
	return v
}

func field(v any, key string) (string, error) {
	s, ok := get(v, key).(string)
	if !ok {
		return "", fmt.Errorf("missing rollback field %s", key)
	}
	return s, nil
}

func decode(raw []byte) (any, error) {
	if !utf8.Valid(raw) {
		return nil, errors.New("invalid JSON encoding")
	}
	if jsonBoundaryOffset(raw) >= 0 {
		return nil, errors.New("invalid JSON encoding")
	}
	decoder := json.NewDecoder(bytes.NewReader(raw))
	decoder.UseNumber()
	var value any
	if err := decoder.Decode(&value); err != nil {
		return nil, err
	}
	if err := decoder.Decode(new(any)); err != io.EOF {
		return nil, errors.New("trailing JSON data")
	}
	if !validJSONNumbers(value) {
		return nil, errors.New("JSON number out of range")
	}
	return value, nil
}

// Retain serde's Unicode admission and limit of 127 nested containers.
func jsonBoundaryOffset(raw []byte) int {
	inside, depth := false, 0
	for i := 0; i < len(raw); i++ {
		if raw[i] == '"' {
			inside = !inside
			continue
		}
		if !inside {
			switch raw[i] {
			case '{', '[':
				depth++
				if depth == 128 {
					return i
				}
			case '}', ']':
				depth--
			}
			continue
		}
		if raw[i] != '\\' {
			continue
		}
		i++
		if i >= len(raw) {
			return i
		}
		if raw[i] != 'u' {
			continue
		}
		if i+4 >= len(raw) {
			return i
		}
		n, err := strconv.ParseUint(string(raw[i+1:i+5]), 16, 16)
		if err != nil {
			return i
		}
		i += 4
		if n >= 0xdc00 && n <= 0xdfff {
			return i
		}
		if n >= 0xd800 && n <= 0xdbff {
			if i+6 >= len(raw) || raw[i+1] != '\\' || raw[i+2] != 'u' {
				return min(i+1, len(raw))
			}
			low, err := strconv.ParseUint(string(raw[i+3:i+7]), 16, 16)
			if err != nil || low < 0xdc00 || low > 0xdfff {
				return min(i+6, len(raw))
			}
			i += 6
		}
	}
	return -1
}

func validJSONNumbers(value any) bool {
	switch value := value.(type) {
	case json.Number:
		_, err := value.Float64()
		return err == nil
	case []any:
		for _, item := range value {
			if !validJSONNumbers(item) {
				return false
			}
		}
	case map[string]any:
		for _, item := range value {
			if !validJSONNumbers(item) {
				return false
			}
		}
	}
	return true
}

func encode(v any) (string, error) {
	var b bytes.Buffer
	encoder := json.NewEncoder(&b)
	encoder.SetEscapeHTML(false)
	if err := encoder.Encode(v); err != nil {
		return "", err
	}
	return strings.TrimSuffix(b.String(), "\n"), nil
}

func containers(transport, service string) ([]any, error) {
	if !token(service) {
		return nil, errors.New("invalid service name")
	}
	raw, err := remote(transport, "set -eu\nids=$(docker ps -aq --filter label=com.docker.compose.project=example.invalid --filter "+quote("label=com.docker.compose.service="+service)+")\nif [ -n \"$ids\" ]; then docker inspect $ids; else printf '[]'; fi\n")
	if err != nil {
		return nil, err
	}
	v, err := decode([]byte(raw))
	rows, ok := v.([]any)
	if err != nil || !ok {
		return nil, errors.New("invalid container inspection")
	}
	if len(rows) > 1 {
		return nil, fmt.Errorf("multiple containers for %s", service)
	}
	return rows, nil
}

func compose(release, directory string) string {
	return "COMPOSE_PROFILES=tuvuma-preview docker compose --project-name example.invalid --env-file " + quote(release+"/release.env") + " --project-directory " + quote(directory) + " -f " + quote(release+"/infra/example.invalid/docker/compose.yml")
}

func bindOrigin(transport string, container any, root, current string) (string, error) {
	mounts, _ := get(container, "Mounts").([]any)
	origin, containerMounts, hostMounts := "", "", ""
	var pid uint64
	for _, mount := range mounts {
		if get(mount, "Type") != "bind" {
			continue
		}
		source, err := field(mount, "Source")
		if err != nil {
			return "", err
		}
		var suffix string
		if strings.HasPrefix(source, current+"/") {
			suffix = strings.TrimPrefix(source, current+"/")
		} else if strings.HasPrefix(source, root+"/") {
			release, rest, ok := strings.Cut(strings.TrimPrefix(source, root+"/"), "/")
			if !ok || !token(release) {
				return "", errors.New("invalid release bind")
			}
			suffix = rest
		} else {
			continue
		}
		if pid == 0 {
			number, ok := get(container, "State", "Pid").(json.Number)
			if ok {
				var parseError error
				pid, parseError = strconv.ParseUint(number.String(), 10, 64)
				if parseError != nil {
					pid = 0
				}
			}
			if pid == 0 {
				return "", errors.New("cannot prove retained binds of a stopped container")
			}
			containerMounts, err = remote(transport, fmt.Sprintf("cat /proc/%d/mountinfo", pid))
			if err != nil {
				return "", err
			}
			hostMounts, err = remote(transport, "cat /proc/self/mountinfo")
			if err != nil {
				return "", err
			}
		}
		destination, err := field(mount, "Destination")
		if err != nil {
			return "", err
		}
		actual, err := releasebind.Source(containerMounts, hostMounts, destination, root)
		if err != nil {
			return "", err
		}
		if !strings.HasPrefix(actual, root+"/") {
			return "", errors.New("bind is outside retained releases")
		}
		release, actualSuffix, ok := strings.Cut(strings.TrimPrefix(actual, root+"/"), "/")
		if !ok {
			return "", errors.New("invalid retained bind")
		}
		if !token(release) || suffix != actualSuffix || origin != "" && origin != release {
			return "", errors.New("retained bind configuration provenance disagrees")
		}
		// Recovery needs the same retained inode, not a replacement with its path.
		mounted := fmt.Sprintf("/proc/%d/root%s", pid, destination)
		_, err = remote(transport, fmt.Sprintf("test -e %s && [ \"$(stat -Lc '%%d:%%i' %s)\" = \"$(stat -Lc '%%d:%%i' %s)\" ]", quote(actual), quote(actual), quote(mounted)))
		if err != nil {
			return "", err
		}
		origin = release
	}
	return origin, nil
}

func requireFixedBinds(transport string, container any, root, current string) error {
	mounts, ok := get(container, "Mounts").([]any)
	if !ok {
		return errors.New("missing container mounts")
	}
	for _, mount := range mounts {
		kind, err := field(mount, "Type")
		if err != nil {
			return err
		}
		if kind != "bind" && kind != "volume" && kind != "tmpfs" {
			return errors.New("unproved container mount type")
		}
		if kind != "bind" {
			continue
		}
		source, err := field(mount, "Source")
		if err != nil {
			return err
		}
		if !strings.HasPrefix(source, "/") {
			return errors.New("unproved container bind source")
		}
		canonical, err := remote(transport, "test -e "+quote(source)+" && readlink -f "+quote(source))
		if err != nil {
			return err
		}
		canonical = strings.TrimSpace(canonical)
		if !strings.HasPrefix(canonical, "/") || canonical == root || strings.HasPrefix(canonical, root+"/") || canonical == current || strings.HasPrefix(canonical, current+"/") {
			return errors.New("missing image origin has a release-owned or unproved bind")
		}
	}
	return nil
}

func serviceModel(model any, name string) (map[string]any, bool) {
	service, ok := get(model, "services", name).(map[string]any)
	return service, ok
}

func pin(model any, name, image, origin string) error {
	service := get(model, "services", name)
	if service == nil {
		return errors.New("service absent in prior Compose")
	}
	fields, ok := service.(map[string]any)
	if !ok {
		return errors.New("invalid Compose service")
	}
	delete(fields, "build")
	fields["image"] = image
	if _, exists := fields["labels"]; !exists {
		fields["labels"] = map[string]any{}
	}
	labels, ok := fields["labels"].(map[string]any)
	if !ok {
		return errors.New("invalid Compose labels")
	}
	labels[originLabel] = origin
	return nil
}

func capture(transport, state, root, current string, services []string) error {
	previous, err := remote(transport, "readlink -f "+quote(current))
	if err != nil {
		return err
	}
	previous = strings.TrimSpace(previous)
	releaseID := strings.TrimPrefix(previous, root+"/")
	if releaseID == previous || !token(releaseID) {
		return errors.New("current release outside release root")
	}
	saved := make([]any, 0, len(services))
	for _, name := range services {
		rows, err := containers(transport, name)
		if err != nil {
			return err
		}
		if len(rows) == 0 {
			saved = append(saved, map[string]any{"name": name, "absent": true})
			continue
		}
		container := rows[0]
		image, err := field(container, "Image")
		if err != nil {
			return err
		}
		if !strings.HasPrefix(image, "sha256:") || !hex64(strings.TrimPrefix(image, "sha256:")) {
			return errors.New("invalid running image ID")
		}
		original, err := field(get(container, "Config"), "Image")
		if err != nil {
			return err
		}
		pinned := image
		if immutableImage(original) {
			if _, err := remote(transport, imageProof(original, image)); err != nil {
				return err
			}
			pinned = original
		}
		labels := get(container, "Config", "Labels")
		restoredOrigin, restored := get(labels, originLabel).(string)
		mountedOrigin, err := bindOrigin(transport, container, root, current)
		if err != nil {
			return err
		}
		origin := releaseID
		if restored {
			if !token(restoredOrigin) || original != image && !immutableImage(original) {
				return errors.New("invalid exact-rollback provenance")
			}
			origin = restoredOrigin
		} else if strings.HasPrefix(original, "example.invalid/") {
			i := strings.LastIndexByte(original, ':')
			if i < 0 || !token(original[i+1:]) {
				return errors.New("owned image has no retained release tag")
			}
			origin = original[i+1:]
		} else if mountedOrigin != "" {
			origin = mountedOrigin
		}
		if mountedOrigin != "" && mountedOrigin != origin {
			return errors.New("image and retained bind configuration provenance disagree")
		}
		imageOrigin, currentModel := origin, false
		if !restored && strings.HasPrefix(original, "example.invalid/") {
			presence, err := remote(transport, "if [ -e "+quote(root+"/"+origin)+" ] || [ -L "+quote(root+"/"+origin)+" ]; then printf present; else printf absent; fi")
			if err != nil {
				return err
			}
			switch presence {
			case "present":
			case "absent":
				if err := requireFixedBinds(transport, container, root, current); err != nil {
					return err
				}
				env, config := quote(previous+"/release.env"), quote(previous+"/infra/example.invalid/docker/compose.yml")
				if _, err := remote(transport, "test -f "+env+" && test ! -L "+env+" && test -f "+config+" && test ! -L "+config); err != nil {
					return err
				}
				origin, currentModel = releaseID, true
			default:
				return errors.New("cannot establish original release presence")
			}
		}
		release := root + "/" + origin
		defaultDirectory := release + "/infra/example.invalid/docker"
		workingDirectory, hasWorkingDirectory := get(labels, "com.docker.compose.project.working_dir").(string)
		if currentModel && hasWorkingDirectory && workingDirectory != current+"/infra/example.invalid/docker" && workingDirectory != root+"/"+imageOrigin+"/infra/example.invalid/docker" {
			return errors.New("prior Compose project directory outside retained release")
		}
		directory := defaultDirectory
		if !restored && !currentModel && hasWorkingDirectory {
			directory = workingDirectory
		}
		if directory != current+"/infra/example.invalid/docker" && directory != defaultDirectory {
			return errors.New("prior Compose project directory outside retained release")
		}
		raw, err := remote(transport, compose(release, directory)+" config --format json")
		if err != nil {
			return err
		}
		model, err := decode([]byte(raw))
		if err != nil {
			return errors.New("invalid resolved Compose configuration")
		}
		service, isService := serviceModel(model, name)
		if currentModel {
			if !isService {
				return errors.New("service absent in retained current Compose")
			}
			service["image"] = original
		}
		// Hash the resolved model with the dependency selection used by up --no-deps.
		if dependencies, ok := get(labels, "com.docker.compose.depends_on").(string); ok {
			if deps, ok := service["depends_on"].(map[string]any); ok {
				for key := range deps {
					keep := false
					for _, item := range strings.Split(dependencies, ",") {
						if strings.SplitN(item, ":", 2)[0] == key {
							keep = true
						}
					}
					if !keep {
						delete(deps, key)
					}
				}
				if len(deps) == 0 {
					delete(service, "depends_on")
				}
			}
		}
		if restored {
			if err := pin(model, name, pinned, origin); err != nil {
				return err
			}
		}
		modelJSON, err := encode(model)
		if err != nil {
			return err
		}
		hash, err := remote(transport, "COMPOSE_PROFILES=tuvuma-preview docker compose --project-name example.invalid -f - config --hash "+quote(name)+" <<'ARBUZAS_ROLLBACK_JSON' || exit $?\n"+modelJSON+"\nARBUZAS_ROLLBACK_JSON\ndocker image inspect "+quote(image)+" >/dev/null\n")
		if err != nil {
			return err
		}
		expected, ok := get(labels, "com.docker.compose.config-hash").(string)
		if !ok {
			return errors.New("running container has no Compose config hash")
		}
		parts := strings.Fields(hash)
		if len(parts) != 2 || parts[0] != name || parts[1] != expected {
			return fmt.Errorf("prior Compose configuration does not match running %s; refusing deployment", name)
		}
		// Freeze only release-owned paths. State and secrets retain their own paths.
		volumes, _ := service["volumes"].([]any)
		for _, volume := range volumes {
			if get(volume, "type") == "bind" {
				if source, ok := get(volume, "source").(string); ok && strings.HasPrefix(source, current+"/") {
					volume.(map[string]any)["source"] = release + "/" + strings.TrimPrefix(source, current+"/")
				}
			}
		}
		if err := pin(model, name, pinned, origin); err != nil {
			return err
		}
		saved = append(saved, map[string]any{"name": name, "image": image, "originalImage": original, "origin": origin, "model": model})
	}
	raw, err := encode(map[string]any{"version": 1, "previous": previous, "current": current, "services": saved})
	if err != nil {
		return err
	}
	file, err := os.OpenFile(state, os.O_WRONLY|os.O_CREATE|os.O_EXCL, 0o600)
	if err != nil {
		return err
	}
	defer file.Close()
	if _, err := io.WriteString(file, raw); err != nil {
		return err
	}
	if err := file.Sync(); err != nil {
		return err
	}
	fmt.Printf("Captured %d selected Compose services for exact rollback\n", len(saved))
	return nil
}

func restore(transport, state string) error {
	raw, err := os.ReadFile(state)
	if err != nil {
		return err
	}
	data, err := decode(raw)
	if err != nil {
		return errors.New("invalid rollback snapshot")
	}
	if get(data, "version") != json.Number("1") {
		return errors.New("unsupported rollback snapshot")
	}
	saved, ok := get(data, "services").([]any)
	if !ok {
		return errors.New("missing services")
	}
	preflight := "set -eu\numask 077\ntmp=$(mktemp -d /tmp/arbuzas-compose-rollback.XXXXXX)\ntrap 'rm -rf \"$tmp\"' EXIT\n"
	apply, cleanup := "", ""
	for i, item := range saved {
		name, err := field(item, "name")
		if err != nil {
			return err
		}
		if !token(name) {
			return errors.New("invalid saved service")
		}
		if get(item, "absent") == true {
			cleanup += "ids=$(docker ps -aq --filter label=com.docker.compose.project=example.invalid --filter " + quote("label=com.docker.compose.service="+name) + ")\nif [ -n \"$ids\" ]; then docker rm -f $ids >/dev/null; fi\n"
			continue
		}
		image, err := field(item, "image")
		if err != nil {
			return err
		}
		model := get(item, "model")
		// Old version-one snapshots must prove their original immutable reference.
		if original, ok := get(item, "originalImage").(string); ok && immutableImage(original) {
			preflight += imageProof(original, image)
			service, ok := serviceModel(model, name)
			if !ok {
				return errors.New("invalid Compose service")
			}
			service["image"] = original
		}
		modelJSON, err := encode(model)
		if err != nil {
			return err
		}
		cmd := fmt.Sprintf("COMPOSE_PROFILES=tuvuma-preview docker compose --project-name example.invalid -f \"$tmp/%d.json\"", i)
		preflight += fmt.Sprintf("docker image inspect %s >/dev/null\ncat >\"$tmp/%d.json\" <<'ARBUZAS_ROLLBACK_JSON'\n%s\nARBUZAS_ROLLBACK_JSON\n%s config >/dev/null\n", quote(image), i, modelJSON, cmd)
		apply += cmd + " up -d --no-build --pull never --force-recreate --no-deps " + quote(name) + "\nids=$(docker ps -aq --filter label=com.docker.compose.project=example.invalid --filter " + quote("label=com.docker.compose.service="+name) + ")\n[ -n \"$ids\" ] && [ \"$(docker inspect --format '{{.Image}}' $ids)\" = " + quote(image) + " ] || { echo 'rollback image verification failed for " + name + "' >&2; exit 1; }\n"
	}
	previous, err := field(data, "previous")
	if err != nil {
		return err
	}
	current, err := field(data, "current")
	if err != nil {
		return err
	}
	preflight += "ln -sfn " + quote(previous) + " " + quote(current) + "\n" + apply + cleanup
	if _, err := remote(transport, preflight); err != nil {
		return err
	}
	fmt.Println("Restored selected Compose services with exact saved images")
	return nil
}

func main() {
	a := os.Args[1:]
	var err error
	switch {
	case len(a) >= 6 && a[0] == "capture":
		err = capture(a[1], a[2], a[3], a[4], a[5:])
	case len(a) == 3 && a[0] == "restore":
		err = restore(a[1], a[2])
	default:
		err = errors.New("usage: arbuzas-compose-rollback capture TRANSPORT STATE RELEASES CURRENT SERVICE... | restore TRANSPORT STATE")
	}
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
}
