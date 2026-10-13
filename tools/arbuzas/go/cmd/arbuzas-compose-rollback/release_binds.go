package main

import (
	"errors"
	"strings"
	"unicode/utf8"
)

func mountPath(encoded string) (string, error) {
	decoded := make([]byte, 0, len(encoded))
	for i := 0; i < len(encoded); {
		if encoded[i] != '\\' {
			decoded = append(decoded, encoded[i])
			i++
			continue
		}
		if i+4 > len(encoded) {
			return "", errors.New("invalid mount path escape")
		}
		var value int
		for _, digit := range []byte(encoded[i+1 : i+4]) {
			if digit < '0' || digit > '7' {
				return "", errors.New("invalid mount path escape")
			}
			value = value*8 + int(digit-'0')
		}
		if value > 255 {
			return "", errors.New("invalid mount path escape")
		}
		decoded = append(decoded, byte(value))
		i += 4
	}
	if !utf8.Valid(decoded) {
		return "", errors.New("invalid mount path encoding")
	}
	return string(decoded), nil
}

// Match path components without resolving parent traversal or filesystem links.
func pathParts(path string) []string {
	var parts []string
	if strings.HasPrefix(path, "/") {
		parts = append(parts, "/")
	} else if strings.HasPrefix(path, ".") && (path == "." || strings.HasPrefix(path, "./")) {
		parts = append(parts, ".")
	}
	for _, part := range strings.Split(path, "/") {
		if part != "" && part != "." {
			parts = append(parts, part)
		}
	}
	return parts
}

func pathSuffix(path, prefix string) ([]string, bool) {
	parts, base := pathParts(path), pathParts(prefix)
	if len(base) > len(parts) {
		return nil, false
	}
	for i := range base {
		if base[i] != parts[i] {
			return nil, false
		}
	}
	return parts[len(base):], true
}

func retainedSource(containerMounts, hostMounts, destination, releases string) (string, error) {
	device, filesystemRoot, found := "", "", false
	for _, line := range strings.Split(containerMounts, "\n") {
		fields := strings.Fields(line)
		if len(fields) < 6 {
			continue
		}
		mounted, err := mountPath(fields[4])
		if err != nil {
			return "", err
		}
		if mounted != destination {
			continue
		}
		if found {
			return "", errors.New("ambiguous retained bind")
		}
		filesystemRoot, err = mountPath(fields[3])
		if err != nil {
			return "", err
		}
		device, found = fields[2], true
	}
	if !found {
		return "", errors.New("missing retained bind mount")
	}
	// FSROOT is relative to its filesystem; /tmp tmpfs needs its host mountpoint.
	paths := map[string]string{}
	for _, line := range strings.Split(hostMounts, "\n") {
		fields := strings.Fields(line)
		if len(fields) < 6 || fields[2] != device {
			continue
		}
		hostRoot, err := mountPath(fields[3])
		if err != nil {
			return "", err
		}
		relative, ok := pathSuffix(filesystemRoot, hostRoot)
		if !ok {
			continue
		}
		candidate, err := mountPath(fields[4])
		if err != nil {
			return "", err
		}
		if len(relative) > 0 {
			if !strings.HasSuffix(candidate, "/") {
				candidate += "/"
			}
			candidate += strings.Join(relative, "/")
		}
		if _, ok := pathSuffix(candidate, releases); ok {
			paths[strings.Join(pathParts(candidate), "/")] = candidate
		}
	}
	if len(paths) != 1 {
		return "", errors.New("bind is outside retained releases or ambiguous")
	}
	for _, candidate := range paths {
		return candidate, nil
	}
	panic("unreachable")
}
