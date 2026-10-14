package main

import (
	"crypto/tls"
	"crypto/x509"
	"net/http"
	"net/http/httptest"
	"testing"
)

func TestTrustedTLSReadsHTTP1WithDualProtocolServer(t *testing.T) {
	server := httptest.NewUnstartedServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if r.ProtoMajor != 1 {
			t.Errorf("request uses HTTP/%d", r.ProtoMajor)
		}
		w.Write([]byte("public TLS fixture"))
	}))
	server.EnableHTTP2 = true
	server.StartTLS()
	defer server.Close()
	owner := newSession(server.URL)
	defer owner.close()
	configuration := owner.transport.TLSClientConfig
	if configuration == nil {
		configuration = &tls.Config{}
	} else {
		configuration = configuration.Clone()
	}
	roots := x509.NewCertPool()
	roots.AddCert(server.Certificate())
	configuration.RootCAs = roots
	owner.transport.TLSClientConfig = configuration
	for i := 0; i < 2; i++ {
		result, err := owner.fetch("/", "GET", nil, nil, false)
		if err != nil {
			t.Fatal(err)
		}
		if result.status != 200 || string(result.body) != "public TLS fixture" {
			t.Fatalf("incomplete TLS response status=%d", result.status)
		}
	}
}

func TestFramingRejectsConflictingTelegramPolicies(t *testing.T) {
	allowed := "default-src self; frame-ancestors https://web.telegram.org"
	for _, c := range []struct {
		policy, frame      string
		telegram, accepted bool
	}{
		{allowed, "", true, true},
		{allowed + "\nframe-ancestors 'none'", "", true, false},
		{allowed + "\nframe-ancestors 'self'", "", true, false},
		{"frame-ancestors 'none'", "DENY", false, true},
	} {
		accepted := func() (ok bool) {
			ok = true
			defer func() {
				if failure := recover(); failure != nil {
					if _, expected := failure.(validationError); !expected {
						panic(failure)
					}
					ok = false
				}
			}()
			framing("/app", response{headers: map[string]string{"content-security-policy": c.policy, "x-frame-options": c.frame}}, c.telegram)
			return
		}()
		if accepted != c.accepted {
			t.Errorf("policy %q accepted=%t, want %t", c.policy, accepted, c.accepted)
		}
	}
}
