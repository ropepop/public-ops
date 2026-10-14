package main

import (
	"os"
	"path/filepath"
	"strings"
	"testing"
)

func TestPrivateCurlDeliveryAndBinaryResponse(t *testing.T) {
	root := t.TempDir()
	program := filepath.Join(root, "curl")
	proof := filepath.Join(root, "request")
	body := "#!/bin/sh\ncat > \"$HTTP_DELIVERY_PROOF\"\nprintf 'HTTP/1.1 100 Continue\\r\\n\\r\\nHTTP/1.1 200 OK\\r\\nX-Latin: caf\\351\\r\\nX-Duplicate: first\\r\\nX-Duplicate: last\\r\\n\\r\\nbody\\000\\377\\n200'\n"
	if err := os.WriteFile(program, []byte(body), 0700); err != nil {
		t.Fatal(err)
	}
	t.Setenv("PATH", root+":"+os.Getenv("PATH"))
	t.Setenv("HTTP_DELIVERY_PROOF", proof)
	r := httpProbe("127.0.0.1", 18081, "/fixture-private-path", "POST")
	if r.status != 200 || r.headers["x-latin"] != "café" || r.headers["x-duplicate"] != "last" || string(r.body) != "body\x00\xff" {
		t.Fatal("response decoding changed")
	}
	stdin, err := os.ReadFile(proof)
	if err != nil {
		t.Fatal(err)
	}
	if !strings.Contains(string(stdin), `url = "http://127.0.0.1:18081/fixture-private-path"`) || !strings.Contains(string(stdin), `request = "POST"`) {
		t.Fatal("private request configuration was not delivered")
	}
}
func TestClosedCurlStdinCannotAcknowledgeRequest(t *testing.T) {
	root := t.TempDir()
	program := filepath.Join(root, "curl")
	proof := filepath.Join(root, "attempts")
	body := "#!/bin/sh\nprintf x >> \"$HTTP_DELIVERY_PROOF\"\nexec 0<&-\nprintf 'HTTP/1.1 200 OK\\r\\n\\r\\nforged\\n200'\n"
	if err := os.WriteFile(program, []byte(body), 0700); err != nil {
		t.Fatal(err)
	}
	t.Setenv("PATH", root+":"+os.Getenv("PATH"))
	t.Setenv("HTTP_DELIVERY_PROOF", proof)
	code := attempt(func() { httpProbe("127.0.0.1", 18081, "/"+strings.Repeat("x", 2<<20), "POST") })
	if code != "subscription_http_probe_failed" {
		t.Fatal("undelivered request acknowledged", code)
	}
	count, err := os.ReadFile(proof)
	if err != nil || string(count) != "x" {
		t.Fatal("request replayed", err)
	}
}
