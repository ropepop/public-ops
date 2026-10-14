package main

import (
	"bytes"
	"crypto/sha256"
	"fmt"
	"os"
	"path/filepath"
	"strings"
	"unicode"
)

const housekeeperRuntime = "alpine:3.22@sha256:14358309a308569c32bdc37e2e0e9694be33a9d99e68afb0f5ff33cc1f695dce"

func digest(value string) bool {
	return strings.HasPrefix(value, "sha256:") && regex(`^[0-9a-f]{64}$`).MatchString(strings.TrimPrefix(value, "sha256:"))
}
func artifactLoad(path string) any {
	b, e := os.ReadFile(path)
	checked(e)
	return decodeJSON(b, "invalid artifact receipt")
}
func nativeArtifact(path string) []byte {
	m, e := os.Lstat(path)
	checked(e)
	require(m.Mode().IsRegular(), "native artifact must be a regular file")
	b, e := os.ReadFile(path)
	checked(e)
	require(len(b) >= 64 && bytes.Equal(b[:6], []byte{0x7f, 'E', 'L', 'F', 2, 1}) && bytes.Equal(b[18:20], []byte{0x3e, 0}), "native artifact is not a Linux amd64 ELF program")
	return b
}
func componentPrograms(component string) ([]string, string) {
	switch component {
	case "qbittorrent_housekeeper":
		return []string{"qbittorrent-housekeeper"}, "/app/qbittorrent-housekeeper"
	case "train_bot":
		return []string{"train-bot", "train-scrape", "train-bundle"}, "/usr/local/bin/train-bot"
	default:
		require(false, "unsupported component artifact")
		return nil, ""
	}
}
func componentReceipt(component, root, release, source string) any {
	programs, entrypoint := componentPrograms(component)
	require(regex(`^[A-Za-z0-9._-]+$`).MatchString(release) && release != "." && release != ".." && digest("sha256:"+source), "invalid component artifact identity")
	canonical, e := filepath.EvalSymlinks(root)
	checked(e)
	absolute, e := filepath.Abs(canonical)
	checked(e)
	require(filepath.IsAbs(root) && absolute == root, "component artifact directory must be an absolute retained directory")
	children, e := os.ReadDir(root)
	checked(e)
	allowed := set(append(append([]string{}, programs...), "ca-certificates.crt", "manifest.json")...)
	for _, entry := range children {
		m, e := entry.Info()
		checked(e)
		require(allowed[entry.Name()] && m.Mode().IsRegular(), "component artifact contains an unexpected entry")
	}
	files := map[string]any{}
	for _, program := range programs {
		path := filepath.Join(root, program)
		b := nativeArtifact(path)
		m, e := os.Stat(path)
		checked(e)
		require(modeBits(m) == 0755, "component artifact executable mode differs")
		files[program] = map[string]any{"size": uint64(len(b)), "sha256": fmt.Sprintf("sha256:%x", sha256.Sum256(b)), "mode": 493}
	}
	caPath := filepath.Join(root, "ca-certificates.crt")
	m, e := os.Lstat(caPath)
	checked(e)
	require(m.Mode().IsRegular() && modeBits(m) == 0644, "component trust bundle must be a readable regular file")
	ca, e := os.ReadFile(caPath)
	checked(e)
	require(bytes.Contains(ca, []byte("-----BEGIN CERTIFICATE-----")), "component trust bundle is empty or invalid")
	files["ca-certificates.crt"] = map[string]any{"size": uint64(len(ca)), "sha256": fmt.Sprintf("sha256:%x", sha256.Sum256(ca)), "mode": 420}
	return map[string]any{"version": 1, "component": component, "release": release, "source": source, "platform": "linux/amd64", "runtime": housekeeperRuntime, "entrypoint": entrypoint, "files": files}
}
func componentCheck(component, root string, expected []string) {
	manifest := filepath.Join(root, "manifest.json")
	m, e := os.Lstat(manifest)
	checked(e)
	require(m.Mode().IsRegular() && modeBits(m) == 0644, "component artifact manifest must be a readable regular file")
	receipt := artifactLoad(manifest)
	release, rok := get(receipt, "release").(string)
	source, sok := get(receipt, "source").(string)
	require(rok, "missing component release")
	require(sok, "missing component source")
	require(len(expected) == 0 || (len(expected) == 2 && expected[0] == release && expected[1] == source), "component artifact does not match selected release source")
	require(strictEqual(receipt, componentReceipt(component, root, release, source)), "component artifact bytes or runtime differ from manifest")
}
func imagePlatform(image any) bool {
	for _, row := range [][2]string{{"Os", "linux"}, {"Architecture", "amd64"}} {
		if s, ok := get(image, row[0]).(string); ok && s != "" && s != row[1] {
			return false
		}
	}
	descriptor := get(image, "Descriptor")
	if _, ok := descriptor.(map[string]any); ok {
		platform := get(descriptor, "platform")
		if _, ok := platform.(map[string]any); ok {
			return strictEqual(get(platform, "os"), "linux") && strictEqual(get(platform, "architecture"), "amd64")
		}
		return platform == nil && strictEqual(get(image, "Os"), "linux") && strictEqual(get(image, "Architecture"), "amd64")
	}
	return strictEqual(get(image, "Os"), "linux") && strictEqual(get(image, "Architecture"), "amd64")
}
func artifactImages(payload any, references []string) map[string]any {
	inspected, ok := payload.([]any)
	require(ok, "invalid image inspection")
	out := map[string]any{}
	for _, reference := range references {
		candidates := []any{}
		for _, image := range inspected {
			if tags, ok := get(image, "RepoTags").([]any); ok {
				for _, tag := range tags {
					if strictEqual(tag, reference) {
						candidates = append(candidates, image)
						break
					}
				}
			}
		}
		require(len(candidates) == 1, "artifact image is absent or ambiguous: "+reference)
		image := candidates[0]
		id, ok := get(image, "Id").(string)
		require(ok, "missing artifact image identity")
		require(digest(id) && imagePlatform(image), "artifact image is not Linux amd64: "+reference)
		_, exists := out[reference]
		require(!exists, "duplicate artifact image")
		out[reference] = image
	}
	return out
}
func artifactIdentity(image, expected any) string {
	config, ok := get(expected, "config").(string)
	if !ok || !digest(config) {
		return "invalid artifact config identity"
	}
	if _, ok := get(image, "Descriptor").(map[string]any); ok {
		manifest, ok := get(expected, "manifest").(string)
		if !ok || !digest(manifest) {
			return "missing artifact platform manifest"
		}
		if !strictEqual(get(get(image, "Descriptor"), "digest"), manifest) || !strictEqual(get(image, "Id"), manifest) {
			return "artifact platform manifest differs"
		}
		if value, ok := get(get(get(image, "Descriptor"), "annotations"), "config.digest").(string); ok && value != config {
			return "artifact manifest config differs"
		}
	} else if !strictEqual(get(image, "Id"), config) {
		return "artifact image config differs"
	}
	return ""
}
func readonlyBind(mount any) bool {
	bind, ok := get(mount, "bind").(map[string]any)
	return strictEqual(get(mount, "type"), "bind") && strictEqual(get(mount, "read_only"), true) && ok && (!has(bind, "create_host_path") || strictEqual(get(bind, "create_host_path"), false))
}
func runArtifacts(args []string) {
	if len(args) > 1 {
		switch args[0] {
		case "artifact-compose-images":
			model := load(args[1])
			services, ok := get(model, "services").(map[string]any)
			require(ok, "missing Compose services")
			selected := args[2:]
			if len(args) == 2 {
				selected = sortedKeys(services)
			}
			require(len(selected) > 0, "no runtime services selected")
			for _, name := range selected {
				image, ok := get(services[name], "image").(string)
				require(ok && image != "" && !strings.HasPrefix(image, "-") && strings.IndexFunc(image, unicode.IsSpace) < 0, "selected Compose service has no valid image")
				fmt.Println(image)
			}
			return
		case "artifact-native":
			for _, path := range args[1:] {
				nativeArtifact(path)
			}
			return
		case "artifact-compose-programs":
			services, ok := get(load(args[1]), "services").(map[string]any)
			require(ok, "missing Compose services")
			for _, component := range []string{"qbittorrent_housekeeper", "train_bot"} {
				if len(args) > 2 && !set(args[2:]...)[component] {
					continue
				}
				service, ok := services[component]
				if !ok {
					continue
				}
				legacyImage := "example.invalid/qbittorrent-housekeeper:"
				applicationTarget := "/app"
				_, entrypoint := componentPrograms(component)
				expectedEntrypoint := []any{entrypoint}
				if component == "train_bot" {
					legacyImage = "example.invalid/train-bot:"
					applicationTarget = "/usr/local/bin"
					expectedEntrypoint = []any{}
				}
				if image, ok := get(service, "image").(string); ok && strings.HasPrefix(image, legacyImage) {
					continue
				}
				if component == "train_bot" {
					command, ok := get(service, "command").([]any)
					require(ok && len(command) == 3 && command[0] == "/bin/sh" && command[1] == "-lc", "Train component command differs")
					body, ok := command[2].(string)
					require(ok && strings.HasSuffix(strings.TrimSpace(body), "exec /usr/local/bin/train-bot"), "Train component command does not execute its program")
					for _, export := range []string{`export SCRAPER_EXECUTABLE="/usr/local/bin/train-scrape"`, `export TRAIN_BUNDLE_EXECUTABLE="/usr/local/bin/train-bundle"`} {
						require(strings.Contains(body, export), "Train component helper override is missing")
					}
				}
				require(strictEqual(get(service, "image"), housekeeperRuntime) && strictEqual(get(service, "entrypoint"), expectedEntrypoint), "component Compose runtime or entrypoint differs")
				volumes, _ := get(service, "volumes").([]any)
				app, ca := []any{}, []any{}
				for _, v := range volumes {
					if strictEqual(get(v, "target"), applicationTarget) {
						app = append(app, v)
					}
					if strictEqual(get(v, "target"), "/etc/ssl/certs/ca-certificates.crt") {
						ca = append(ca, v)
					}
				}
				require(len(app) == 1, "component Compose application bind is missing or ambiguous")
				require(readonlyBind(app[0]), "component Compose application bind must be read only")
				source, ok := get(app[0], "source").(string)
				require(ok, "missing component artifact source")
				require(len(ca) == 1, "component Compose trust bind is missing or ambiguous")
				require(readonlyBind(ca[0]) && strictEqual(get(ca[0], "source"), source+"/ca-certificates.crt"), "component Compose trust bind differs")
				componentCheck(component, source, nil)
			}
			return
		}
	}
	if len(args) == 5 && args[0] == "artifact-component-receipt" {
		output(componentReceipt(args[1], args[2], args[3], args[4]))
		return
	}
	if (len(args) == 3 || len(args) == 5) && args[0] == "artifact-component-check" {
		componentCheck(args[1], args[2], args[3:])
		return
	}
	if len(args) == 4 && args[0] == "artifact-build-check" {
		metadata := artifactLoad(args[1])
		id, ok := get(metadata, "containerimage.digest").(string)
		require(ok, "missing built image digest")
		require(digest(id), "invalid built image digest")
		selected := artifactImages(artifactLoad(args[2]), args[3:])
		require(strictEqual(get(selected[args[3]], "Id"), id), "built image differs from exported artifact")
		return
	}
	if len(args) > 5 && args[0] == "artifact-images-receipt" {
		release, source := args[1], args[2]
		require(regex(`^[A-Za-z0-9._-]+$`).MatchString(release) && digest("sha256:"+source), "invalid artifact source identity")
		references := args[5:]
		for _, reference := range references {
			require(strings.HasPrefix(reference, "example.invalid/") && strings.HasSuffix(reference, ":"+release), "artifact image does not belong to the release")
		}
		inspected := artifactImages(artifactLoad(args[3]), references)
		saved, ok := artifactLoad(args[4]).([]any)
		require(ok, "invalid Docker archive manifest")
		tags := []string{}
		for _, image := range saved {
			if a, ok := get(image, "RepoTags").([]any); ok {
				for _, tag := range a {
					s, _ := tag.(string)
					tags = append(tags, s)
				}
			}
		}
		valid := len(saved) == len(references) && len(tags) == len(references)
		referenceSet := set(references...)
		for _, tag := range tags {
			valid = valid && referenceSet[tag]
		}
		require(valid, "Docker archive contains unselected images or tags")
		out := map[string]any{}
		for _, reference := range references {
			candidates := []any{}
			for _, image := range saved {
				if contains(get(image, "RepoTags"), reference) {
					candidates = append(candidates, image)
				}
			}
			require(len(candidates) == 1, "Docker archive image is absent or ambiguous")
			image := candidates[0]
			expected := map[string]any{"config": get(image, "ConfigId"), "manifest": get(image, "ManifestId")}
			require(strictEqual(get(image, "Platform"), "linux/amd64"), "Docker archive config is not Linux amd64")
			require(artifactIdentity(inspected[reference], expected) == "", artifactIdentity(inspected[reference], expected))
			out[reference] = expected
		}
		output(map[string]any{"version": 1, "release": release, "source": source, "images": out})
		return
	}
	if len(args) > 5 && (args[0] == "artifact-images-check" || args[0] == "artifact-images-cache-check") {
		receipt := artifactLoad(args[1])
		require(strictEqual(get(receipt, "version"), 1) && strictEqual(get(receipt, "release"), args[3]) && strictEqual(get(receipt, "source"), args[4]), "artifact receipt does not match release source")
		entry, ok := get(receipt, "images").(map[string]any)
		require(ok && len(entry) > 0, "missing artifact images")
		references := args[5:]
		valid := len(entry) == len(references)
		for _, reference := range references {
			_, ok := entry[reference]
			valid = valid && ok
		}
		require(valid, "artifact receipt contains unselected images")
		payload := artifactLoad(args[2])
		if args[0] == "artifact-images-cache-check" {
			inspected, ok := payload.([]any)
			require(ok, "invalid image inspection")
			aliases := []string{}
			for _, reference := range sortedKeys(entry) {
				candidates := map[string]any{}
				for _, image := range inspected {
					if imagePlatform(image) && artifactIdentity(image, entry[reference]) == "" {
						if id, ok := get(image, "Id").(string); ok && digest(id) {
							candidates[id] = image
						}
					}
				}
				require(len(candidates) > 0, "artifact image is not cached: "+reference)
				require(len(candidates) == 1, "cached artifact image is ambiguous: "+reference)
				aliases = append(aliases, sortedKeys(candidates)[0]+"\t"+reference)
			}
			fmt.Println(strings.Join(aliases, "\n"))
			return
		}
		inspected := artifactImages(payload, references)
		for _, reference := range sortedKeys(entry) {
			require(artifactIdentity(inspected[reference], entry[reference]) == "", "loaded artifact image differs: "+reference)
		}
		return
	}
	require(false, "invalid artifact command")
}
