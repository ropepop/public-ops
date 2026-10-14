package main

import "testing"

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
