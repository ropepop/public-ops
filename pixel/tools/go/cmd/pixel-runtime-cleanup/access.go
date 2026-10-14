package main

import (
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"os"
	"path/filepath"
	"runtime"
	"strconv"
	"strings"
	"unicode/utf8"

	"lv.jolkins/pixel-tools/internal/jsonvalue"
)

func accessHash(path string) (string, error) {
	file, err := os.Open(path)
	if err != nil {
		return "", err
	}
	defer file.Close()
	hash := sha256.New()
	if _, err = io.Copy(hash, file); err != nil {
		return "", err
	}
	return hex.EncodeToString(hash.Sum(nil)), nil
}

func accessBinaries(component string) ([]string, error) {
	switch component {
	case "ssh":
		return []string{"dropbearmulti"}, nil
	case "vpn":
		return []string{"tailscale", "tailscaled"}, nil
	}
	return nil, errors.New("unsupported access component")
}

func accessEntries(component string) []string {
	if component == "ssh" {
		return []string{"dropbearmulti", "dropbear", "dropbearkey", "dbclient"}
	}
	return []string{"tailscale", "tailscaled"}
}

func accessSyncDirectory(path string) error {
	file, err := os.Open(path)
	if err != nil {
		return err
	}
	defer file.Close()
	return file.Sync()
}

func accessDirectory(path string) error {
	info, err := os.Lstat(path)
	if err != nil {
		return err
	}
	if !info.IsDir() {
		return errors.New("access directory must not be a symlink")
	}
	return nil
}

func accessWriteAtomic(path string, raw []byte) error {
	parent := filepath.Dir(path)
	file, err := os.CreateTemp(parent, ".access-")
	if err != nil {
		return err
	}
	defer os.Remove(file.Name())
	defer file.Close()
	if _, err = file.Write(raw); err != nil {
		return err
	}
	if err = file.Sync(); err != nil {
		return err
	}
	if err = file.Close(); err != nil {
		return err
	}
	if err = os.Rename(file.Name(), path); err != nil {
		return err
	}
	return accessSyncDirectory(parent)
}

func accessLinkAtomic(path, target string) error {
	parent := filepath.Dir(path)
	temporary, err := os.MkdirTemp(parent, ".link-")
	if err != nil {
		return err
	}
	defer os.RemoveAll(temporary)
	link := filepath.Join(temporary, "link")
	if err = os.Symlink(target, link); err != nil {
		return err
	}
	if err = os.Rename(link, path); err != nil {
		return err
	}
	return accessSyncDirectory(parent)
}

func accessGeneration(text string) bool {
	id, found := strings.CutPrefix(text, "releases/")
	if !found || id == "" {
		return false
	}
	for i := range len(id) {
		c := id[i]
		if !(c >= 'a' && c <= 'z' || c >= 'A' && c <= 'Z' || c >= '0' && c <= '9' || c == '-') {
			return false
		}
	}
	return true
}

func accessTarget(root, name string) (string, error) {
	value, err := os.Readlink(filepath.Join(root, name))
	if os.IsNotExist(err) {
		return "", nil
	}
	if err != nil {
		return "", err
	}
	if !utf8.ValidString(value) || !accessGeneration(value) {
		return "", errors.New("invalid release identity")
	}
	return value, nil
}

func accessText(path string) (string, error) {
	raw, err := os.ReadFile(path)
	if err != nil {
		return "", err
	}
	if !utf8.Valid(raw) {
		return "", errors.New("invalid access text")
	}
	return string(raw), nil
}

func accessIdentity(pid uint32) (string, error) {
	if runtime.GOOS == "darwin" {
		code, output := commandCode([]string{"ps", "-p", strconv.FormatUint(uint64(pid), 10), "-o", "lstart="}, nil, false, false)
		if code != 0 || len(output) == 0 {
			return "", os.ErrNotExist
		}
		if !utf8.Valid(output) {
			return "", errors.New("invalid owner identity")
		}
		return fmt.Sprintf("%d:%s", pid, strings.TrimSpace(string(output))), nil
	}
	value, err := accessText(fmt.Sprintf("/proc/%d/stat", pid))
	if err != nil {
		return "", err
	}
	index := strings.LastIndex(value, ") ")
	if index < 0 {
		return "", errors.New("invalid owner identity")
	}
	fields := strings.Fields(value[index+2:])
	if len(fields) > 0 && fields[0] == "Z" {
		return "", os.ErrNotExist
	}
	if len(fields) <= 19 {
		return "", errors.New("missing owner start")
	}
	boot, err := accessText("/proc/sys/kernel/random/boot_id")
	if err != nil {
		return "", err
	}
	return fmt.Sprintf("%d:%s:%s", pid, fields[19], strings.TrimSpace(boot)), nil
}

func accessObject(raw []byte) (map[string]any, error) {
	value, err := jsonvalue.Decode(raw, false)
	if err != nil {
		return nil, err
	}
	object, ok := value.(map[string]any)
	if !ok {
		return nil, errors.New("invalid access object")
	}
	return object, nil
}

func accessPID(value any) (uint64, bool) {
	number, ok := value.(json.Number)
	if !ok {
		return 0, false
	}
	pid, err := strconv.ParseUint(string(number), 10, 64)
	return pid, err == nil
}

func accessJournal(root string) (map[string]any, error) {
	path := filepath.Join(root, "access-update.json")
	if info, err := os.Lstat(path); err == nil && !info.Mode().IsRegular() {
		return nil, errors.New("update journal must be a regular file")
	}
	raw, err := os.ReadFile(path)
	if os.IsNotExist(err) {
		return nil, nil
	}
	if err != nil {
		return nil, err
	}
	value, err := accessObject(raw)
	if err != nil {
		return nil, err
	}
	for _, key := range []string{"previous", "candidate"} {
		text, ok := value[key].(string)
		if !ok || !accessGeneration(text) {
			return nil, errors.New("invalid update target")
		}
	}
	_, owner := value["owner"].(string)
	_, pid := accessPID(value["pid"])
	if !owner || !pid {
		return nil, errors.New("invalid update owner")
	}
	return value, nil
}

func accessOwnerLive(record map[string]any) (bool, error) {
	pid, ok := accessPID(record["pid"])
	if !ok || pid > 1<<32-1 {
		return false, errors.New("invalid owner PID")
	}
	lock, ok := record["lock"].(string)
	lockOwner, ownerOK := record["lockOwner"].(string)
	if !ok || !filepath.IsAbs(lock) || !ownerOK {
		return false, errors.New("invalid mutation lock")
	}
	identity, err := accessIdentity(uint32(pid))
	if err != nil && !os.IsNotExist(err) {
		return false, err
	}
	identityPresent := err == nil
	readLock, err := accessText(filepath.Join(lock, "owner"))
	if err != nil && !os.IsNotExist(err) {
		return false, err
	}
	owner, _ := record["owner"].(string)
	return identityPresent && err == nil && identity == owner && readLock == lockOwner, nil
}

func accessValidate(root, generation, component string) error {
	dir := filepath.Join(root, generation)
	for _, path := range []string{root, filepath.Join(root, "releases"), dir, filepath.Join(dir, "bin")} {
		if err := accessDirectory(path); err != nil {
			return err
		}
	}
	manifestPath := filepath.Join(dir, "executables.json")
	info, err := os.Lstat(manifestPath)
	if err != nil {
		return err
	}
	if !info.Mode().IsRegular() {
		return errors.New("release manifest must be a regular file")
	}
	raw, err := os.ReadFile(manifestPath)
	if err != nil {
		return err
	}
	manifest, err := accessObject(raw)
	if err != nil {
		return err
	}
	names, err := accessBinaries(component)
	if err != nil {
		return err
	}
	for _, name := range names {
		path := filepath.Join(dir, "bin", name)
		info, err := os.Lstat(path)
		if err != nil {
			return err
		}
		if !info.Mode().IsRegular() || info.Size() == 0 || info.Mode().Perm()&0111 == 0 {
			return errors.New("incomplete access generation")
		}
		digest, err := accessHash(path)
		if err != nil {
			return err
		}
		if manifest[name] != digest {
			return errors.New("incomplete access generation")
		}
	}
	if component == "ssh" {
		for _, name := range []string{"dropbear", "dropbearkey", "dbclient"} {
			value, err := os.Readlink(filepath.Join(dir, "bin", name))
			if err != nil {
				return err
			}
			if value != "dropbearmulti" {
				return errors.New("invalid Dropbear alias")
			}
		}
	}
	return nil
}

func accessFinishGeneration(stage, component string) error {
	if err := os.Chmod(stage, 0755); err != nil {
		return err
	}
	names, err := accessBinaries(component)
	if err != nil {
		return err
	}
	manifest := map[string]string{}
	for _, name := range names {
		path := filepath.Join(stage, "bin", name)
		info, err := os.Stat(path)
		if err != nil {
			return err
		}
		if info.Size() == 0 {
			return errors.New("empty access executable")
		}
		if err = os.Chmod(path, 0755); err != nil {
			return err
		}
		file, err := os.Open(path)
		if err != nil {
			return err
		}
		err = file.Sync()
		file.Close()
		if err != nil {
			return err
		}
		digest, err := accessHash(path)
		if err != nil {
			return err
		}
		manifest[name] = digest
		if runtime.GOOS == "android" {
			commandCode([]string{"chcon", "u:object_r:shell_data_file:s0", path}, os.Stdout, false, true)
		}
	}
	if component == "ssh" {
		for _, name := range []string{"dropbear", "dropbearkey", "dbclient"} {
			if err := os.Symlink("dropbearmulti", filepath.Join(stage, "bin", name)); err != nil {
				return err
			}
		}
	}
	raw, err := json.Marshal(manifest)
	if err != nil {
		return err
	}
	if err = accessWriteAtomic(filepath.Join(stage, "executables.json"), raw); err != nil {
		return err
	}
	if err = accessSyncDirectory(filepath.Join(stage, "bin")); err != nil {
		return err
	}
	return accessSyncDirectory(stage)
}

func accessCopy(source, destination string) error {
	input, err := os.Open(source)
	if err != nil {
		return err
	}
	defer input.Close()
	output, err := os.OpenFile(destination, os.O_CREATE|os.O_TRUNC|os.O_WRONLY, 0666)
	if err != nil {
		return err
	}
	defer output.Close()
	_, err = io.Copy(output, input)
	return err
}

func accessLegacy(root, component string) (string, error) {
	current, err := accessTarget(root, "current")
	if err != nil {
		return "", err
	}
	if current != "" {
		return current, accessValidate(root, current, component)
	}
	stage, err := os.MkdirTemp(filepath.Join(root, "releases"), ".stage-")
	if err != nil {
		return "", err
	}
	defer os.RemoveAll(stage)
	if err = os.Mkdir(filepath.Join(stage, "bin"), 0777); err != nil {
		return "", err
	}
	names, _ := accessBinaries(component)
	for _, name := range names {
		if err = accessCopy(filepath.Join(root, "bin", name), filepath.Join(stage, "bin", name)); err != nil {
			return "", err
		}
	}
	if err = accessFinishGeneration(stage, component); err != nil {
		return "", err
	}
	digest, err := accessHash(filepath.Join(stage, "executables.json"))
	if err != nil {
		return "", err
	}
	generation := "releases/legacy-" + digest
	if !exists(filepath.Join(root, generation)) {
		if err = os.Rename(stage, filepath.Join(root, generation)); err != nil {
			return "", err
		}
		if err = accessSyncDirectory(filepath.Join(root, "releases")); err != nil {
			return "", err
		}
	}
	if err = accessValidate(root, generation, component); err != nil {
		return "", err
	}
	return generation, accessLinkAtomic(filepath.Join(root, "current"), generation)
}

func accessClearJournal(root string) error {
	if err := os.Remove(filepath.Join(root, "access-update.json")); err != nil {
		return err
	}
	return accessSyncDirectory(root)
}

func accessRecover(root, component string, force bool) error {
	record, err := accessJournal(root)
	if err != nil || record == nil {
		return err
	}
	candidate := record["candidate"].(string)
	confirmed, err := accessTarget(root, "confirmed")
	if err != nil {
		return err
	}
	if confirmed == candidate {
		if err = accessValidate(root, candidate, component); err != nil {
			return err
		}
		return accessClearJournal(root)
	}
	live, err := accessOwnerLive(record)
	if err != nil {
		return err
	}
	if force && !live {
		return errors.New("rollback no longer owns the access update")
	}
	if !force && live {
		return nil
	}
	previous := record["previous"].(string)
	if err = accessValidate(root, previous, component); err != nil {
		return err
	}
	if err = accessLinkAtomic(filepath.Join(root, "current"), previous); err != nil {
		return err
	}
	return accessClearJournal(root)
}

func accessInstall(root, component, archive, expected string, ownerPID uint32, lock string, activate bool) error {
	digest, err := accessHash(archive)
	_, decodeErr := hex.DecodeString(expected)
	if len(expected) != 64 || decodeErr != nil || err != nil || digest != expected {
		return errors.New("access artifact checksum mismatch")
	}
	owner, err := accessIdentity(ownerPID)
	if err != nil {
		return err
	}
	lockOwner, err := accessText(filepath.Join(lock, "owner"))
	if err != nil {
		return err
	}
	if strings.TrimSpace(lockOwner) == "" {
		return errors.New("missing mutation owner")
	}
	if err = os.MkdirAll(root, 0777); err != nil {
		return err
	}
	if err = accessDirectory(root); err != nil {
		return err
	}
	for _, name := range []string{"releases", "bin"} {
		path := filepath.Join(root, name)
		if _, err := os.Lstat(path); err != nil {
			if err = os.Mkdir(path, 0777); err != nil {
				return err
			}
		}
		if err = accessDirectory(path); err != nil {
			return err
		}
	}
	if err = accessRecover(root, component, false); err != nil {
		return err
	}
	if record, err := accessJournal(root); err != nil {
		return err
	} else if record != nil {
		return errors.New("access update already active")
	}
	candidate := "releases/" + expected
	names, _ := accessBinaries(component)
	if !exists(filepath.Join(root, candidate)) {
		stage, err := os.MkdirTemp(filepath.Join(root, "releases"), ".stage-")
		if err != nil {
			return err
		}
		defer os.RemoveAll(stage)
		if err = os.Mkdir(filepath.Join(stage, "bin"), 0777); err != nil {
			return err
		}
		code, raw := commandCode([]string{"tar", "-tf", archive}, nil, false, false)
		if code != 0 || !utf8.Valid(raw) {
			return errors.New("invalid access archive")
		}
		for _, name := range names {
			plain := "bin/" + name
			matches := []string{}
			for _, line := range strings.Split(string(raw), "\n") {
				line = strings.TrimSuffix(line, "\r")
				if line == plain || line == "./"+plain {
					matches = append(matches, line)
				}
			}
			if len(matches) != 1 {
				return errors.New("missing or duplicate access executable")
			}
			output, err := os.Create(filepath.Join(stage, plain))
			if err != nil {
				return err
			}
			code, _ = commandCode([]string{"tar", "-xOf", archive, matches[0]}, output, false, false)
			output.Close()
			if code != 0 {
				return errors.New("access extraction failed")
			}
		}
		if err = accessFinishGeneration(stage, component); err != nil {
			return err
		}
		discard, err := os.OpenFile(os.DevNull, os.O_WRONLY, 0)
		if err != nil {
			return err
		}
		defer discard.Close()
		for _, name := range names {
			arguments := []string{filepath.Join(stage, "bin", name)}
			if component == "ssh" {
				arguments = append(arguments, "dropbear", "-V")
			} else if name == "tailscale" {
				arguments = append(arguments, "version")
			} else {
				arguments = append(arguments, "--version")
			}
			if code, _ := commandCode(arguments, discard, false, false); code != 0 {
				return errors.New("candidate executable rejected")
			}
		}
		if err = os.Rename(stage, filepath.Join(root, candidate)); err != nil {
			return err
		}
		if err = accessSyncDirectory(filepath.Join(root, "releases")); err != nil {
			return err
		}
	}
	if err = accessValidate(root, candidate, component); err != nil {
		return err
	}
	if !activate {
		if err = accessLinkAtomic(filepath.Join(root, "staged"), candidate); err != nil {
			return err
		}
		fmt.Printf("__PIXEL_RELEASE_META__ current_path=%s previous_target= installed_target=%s\n", filepath.Join(root, "current"), filepath.Join(root, candidate))
		return nil
	}
	previous, err := accessTarget(root, "current")
	if err != nil {
		return err
	}
	if previous != "" {
		if err = accessValidate(root, previous, component); err != nil {
			return err
		}
	} else {
		complete := true
		for _, name := range names {
			complete = complete && exists(filepath.Join(root, "bin", name))
		}
		if complete {
			previous, err = accessLegacy(root, component)
			if err != nil {
				return err
			}
		} else {
			empty := true
			for _, name := range accessEntries(component) {
				_, err := os.Lstat(filepath.Join(root, "bin", name))
				empty = empty && err != nil
			}
			if !empty {
				return errors.New("incomplete existing access installation")
			}
			if err = accessLinkAtomic(filepath.Join(root, "current"), candidate); err != nil {
				return err
			}
			previous = candidate
		}
	}
	confirmed, err := accessTarget(root, "confirmed")
	if err != nil {
		return err
	}
	if confirmed == "" {
		if err = accessLinkAtomic(filepath.Join(root, "confirmed"), previous); err != nil {
			return err
		}
		confirmed = previous
	}
	if confirmed != previous {
		return errors.New("current generation is not confirmed")
	}
	for _, name := range accessEntries(component) {
		if err = accessLinkAtomic(filepath.Join(root, "bin", name), "../current/bin/"+name); err != nil {
			return err
		}
		actual, err := accessHash(filepath.Join(root, "bin", name))
		if err != nil {
			return err
		}
		expected, err := accessHash(filepath.Join(root, previous, "bin", name))
		if err != nil {
			return err
		}
		if actual != expected {
			return errors.New("stable access path mismatch")
		}
	}
	if candidate != previous {
		raw, err := json.Marshal(map[string]any{"previous": previous, "candidate": candidate, "pid": ownerPID, "owner": owner, "lock": lock, "lockOwner": lockOwner})
		if err != nil {
			return err
		}
		if err = accessWriteAtomic(filepath.Join(root, "access-update.json"), raw); err != nil {
			return err
		}
		if err = accessLinkAtomic(filepath.Join(root, "current"), candidate); err != nil {
			if rollback := accessRecover(root, component, true); rollback != nil {
				return rollback
			}
			return err
		}
	}
	fmt.Printf("__PIXEL_RELEASE_META__ current_path=%s previous_target=%s installed_target=%s\n", filepath.Join(root, "current"), filepath.Join(root, previous), filepath.Join(root, candidate))
	return nil
}

func accessConfirm(root, component string) error {
	record, err := accessJournal(root)
	if err != nil || record == nil {
		return err
	}
	live, err := accessOwnerLive(record)
	if err != nil {
		return err
	}
	if !live {
		return errors.New("access update owner changed before confirmation")
	}
	candidate := record["candidate"].(string)
	current, err := accessTarget(root, "current")
	if err != nil {
		return err
	}
	if current != candidate {
		return errors.New("candidate changed before confirmation")
	}
	if err = accessValidate(root, candidate, component); err != nil {
		return err
	}
	if err = accessLinkAtomic(filepath.Join(root, "previous"), record["previous"].(string)); err != nil {
		return err
	}
	if err = accessLinkAtomic(filepath.Join(root, "confirmed"), candidate); err != nil {
		return err
	}
	return accessClearJournal(root)
}

func accessPrune(root, component, processRoot string) error {
	record, err := accessJournal(root)
	if err != nil || record != nil {
		return err
	}
	retained := map[string]bool{}
	for _, name := range []string{"current", "confirmed", "previous", "staged"} {
		value, err := accessTarget(root, name)
		if err != nil {
			return err
		}
		retained[value] = true
	}
	processes, err := os.ReadDir(processRoot)
	if err != nil {
		return nil
	}
	executing := []string{}
	for _, process := range processes {
		if !wholeNumber(process.Name()) {
			continue
		}
		path, err := os.Readlink(filepath.Join(processRoot, process.Name(), "exe"))
		if err == nil {
			executing = append(executing, path)
		} else if !os.IsNotExist(err) {
			return nil
		}
	}
	releases, err := os.ReadDir(filepath.Join(root, "releases"))
	if err != nil {
		return err
	}
	for _, entry := range releases {
		if !entry.IsDir() {
			continue
		}
		generation := "releases/" + lossy([]byte(entry.Name()))
		path := filepath.Join(root, "releases", entry.Name())
		held := retained[generation]
		for _, executable := range executing {
			held = held || executable == path || strings.HasPrefix(executable, path+"/")
		}
		if held {
			continue
		}
		if strings.HasPrefix(entry.Name(), ".stage-") || accessValidate(root, generation, component) == nil {
			if err = os.RemoveAll(path); err != nil {
				return err
			}
		}
	}
	return accessSyncDirectory(filepath.Join(root, "releases"))
}

func accessRun(arguments []string) error {
	if len(arguments) == 0 {
		return errors.New("missing access operation")
	}
	if len(arguments) < 2 {
		return errors.New("missing access root")
	}
	operation, root := arguments[0], arguments[1]
	if !filepath.IsAbs(root) || !utf8.ValidString(root) {
		return errors.New("access root must be an absolute owned path")
	}
	for _, component := range strings.Split(root, "/") {
		if component == ".." {
			return errors.New("access root must be an absolute owned path")
		}
	}
	if len(arguments) < 3 {
		return errors.New("missing access component")
	}
	component := arguments[2]
	if _, err := accessBinaries(component); err != nil {
		return err
	}
	if (operation == "install" || operation == "stage") && !exists(root) {
		if err := os.MkdirAll(root, 0777); err != nil {
			return err
		}
	}
	if err := accessDirectory(root); err != nil {
		return err
	}
	var err error
	root, err = filepath.EvalSymlinks(root)
	if err != nil {
		return err
	}
	switch {
	case (operation == "install" || operation == "stage") && len(arguments) == 7:
		pid, err := strconv.ParseUint(strings.TrimPrefix(arguments[5], "+"), 10, 32)
		if err != nil {
			return err
		}
		return accessInstall(root, component, arguments[3], arguments[4], uint32(pid), arguments[6], operation == "install")
	case operation == "recover" && len(arguments) == 3:
		return accessRecover(root, component, false)
	case operation == "rollback" && len(arguments) == 3:
		record, err := accessJournal(root)
		if err != nil {
			return err
		}
		active := false
		if record != nil {
			current, _ := accessTarget(root, "current")
			confirmed, _ := accessTarget(root, "confirmed")
			active = current == record["candidate"] && confirmed != record["candidate"]
		}
		if err = accessRecover(root, component, true); err != nil {
			return err
		}
		fmt.Printf("restart_required=%t\n", active)
		return nil
	case operation == "confirm" && len(arguments) == 3:
		return accessConfirm(root, component)
	case operation == "pending" && len(arguments) == 3:
		record, err := accessJournal(root)
		if err != nil {
			return err
		}
		pending := false
		if record != nil {
			confirmed, err := accessTarget(root, "confirmed")
			if err != nil {
				return err
			}
			pending = confirmed != record["candidate"]
		}
		fmt.Printf("pending=%t\n", pending)
		return nil
	case operation == "prune" && len(arguments) == 3:
		return accessPrune(root, component, "/proc")
	}
	return errors.New("invalid access operation")
}

func accessMain() int {
	if err := accessRun(os.Args[2:]); err != nil {
		fmt.Fprintf(os.Stderr, "Access release failed: %v\n", err)
		return 1
	}
	return 0
}
