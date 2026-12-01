package telegramweb

import (
	"testing"
	"time"
)

func TestSignedLoginNonce(t *testing.T) {
	key := []byte("test-nonce-secret")
	now := time.Unix(1793924400, 0)
	const existing = "eyJub25jZSI6IjAxMjM0NTY3ODlhYmNkZWYwMTIzNDU2Nzg5YWJjZGVmIiwiZXhwIjoxNzkzOTI1MDAwfQ.s2-F3LIlt_ZddCNzSexCxw47QjqX95so1U7JXBUq5Jw"
	prior, err := ParseLoginNonce(key, existing, now)
	if err != nil || prior.Nonce != "00000000000000000000000000000000" {
		t.Fatalf("could not read existing nonce: %v", err)
	}
	claims, token, err := IssueLoginNonce(key, 10*time.Minute, now)
	if err != nil || len(claims.Nonce) != 32 || claims.ExpiresAt != now.Add(10*time.Minute).Unix() {
		t.Fatalf("invalid issued nonce %v, %v", claims, err)
	}
	atExpiry := time.Unix(claims.ExpiresAt, 0)
	got, err := ParseLoginNonce(key, token, atExpiry)
	if err != nil || got != claims {
		t.Fatalf("could not read issued nonce at expiry: %v", err)
	}
	if _, err := ParseLoginNonce(key, token, atExpiry.Add(time.Second)); err == nil {
		t.Fatal("expired nonce accepted")
	}
	if _, err := ParseLoginNonce([]byte("other-key"), token, now); err == nil {
		t.Fatal("nonce issued under another key accepted")
	}
}
