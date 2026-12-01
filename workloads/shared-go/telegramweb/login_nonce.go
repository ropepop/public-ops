package telegramweb

import (
	"crypto/rand"
	"crypto/subtle"
	"encoding/base64"
	"encoding/hex"
	"encoding/json"
	"errors"
	"fmt"
	"strings"
	"time"
)

type LoginNonceClaims struct {
	Nonce     string `json:"nonce"`
	ExpiresAt int64  `json:"exp"`
}

func IssueLoginNonce(secret []byte, ttl time.Duration, now time.Time) (LoginNonceClaims, string, error) {
	raw := make([]byte, 16)
	if _, err := rand.Read(raw); err != nil {
		return LoginNonceClaims{}, "", fmt.Errorf("generate login nonce: %w", err)
	}
	claims := LoginNonceClaims{Nonce: hex.EncodeToString(raw), ExpiresAt: now.UTC().Add(ttl).Unix()}
	payload, err := json.Marshal(claims)
	if err != nil {
		return LoginNonceClaims{}, "", fmt.Errorf("marshal login nonce claims: %w", err)
	}
	value := base64.RawURLEncoding.EncodeToString(payload) + "." + base64.RawURLEncoding.EncodeToString(hmacSHA256(secret, payload))
	return claims, value, nil
}

func ParseLoginNonce(secret []byte, raw string, now time.Time) (LoginNonceClaims, error) {
	if strings.TrimSpace(raw) == "" {
		return LoginNonceClaims{}, errors.New("missing login nonce")
	}
	parts := strings.Split(raw, ".")
	if len(parts) != 2 {
		return LoginNonceClaims{}, errors.New("invalid login nonce format")
	}
	payload, err := base64.RawURLEncoding.DecodeString(parts[0])
	if err != nil {
		return LoginNonceClaims{}, fmt.Errorf("decode login nonce payload: %w", err)
	}
	signature, err := base64.RawURLEncoding.DecodeString(parts[1])
	if err != nil {
		return LoginNonceClaims{}, fmt.Errorf("decode login nonce signature: %w", err)
	}
	expected := hmacSHA256(secret, payload)
	if len(signature) != len(expected) || subtle.ConstantTimeCompare(signature, expected) != 1 {
		return LoginNonceClaims{}, errors.New("invalid login nonce signature")
	}
	var claims LoginNonceClaims
	if err := json.Unmarshal(payload, &claims); err != nil {
		return LoginNonceClaims{}, fmt.Errorf("decode login nonce claims: %w", err)
	}
	if now.UTC().Unix() > claims.ExpiresAt {
		return LoginNonceClaims{}, errors.New("login nonce expired")
	}
	if strings.TrimSpace(claims.Nonce) == "" {
		return LoginNonceClaims{}, errors.New("invalid login nonce")
	}
	return claims, nil
}
