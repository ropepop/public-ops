package telegramweb

import (
	"context"
	"crypto/rand"
	"crypto/rsa"
	"encoding/base64"
	"encoding/json"
	"maps"
	"net/http"
	"net/http/httptest"
	"net/url"
	"strings"
	"testing"
	"time"
)

func TestVerifySignedLogin(t *testing.T) {
	privateKey, err := rsa.GenerateKey(rand.Reader, 2048)
	if err != nil {
		t.Fatalf("GenerateKey() error = %v", err)
	}
	issuer := &Issuer{privateKey: privateKey, publicKey: &privateKey.PublicKey, keyID: oidcKeyID(&privateKey.PublicKey)}
	jwksServer := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, _ *http.Request) {
		_ = json.NewEncoder(w).Encode(issuer.JWKS())
	}))
	defer jwksServer.Close()

	verifier, err := NewLoginVerifier(LoginVerifierConfig{
		ClientID: "31411",
		JWKSURL:  jwksServer.URL,
	})
	if err != nil {
		t.Fatalf("NewLoginVerifier() error = %v", err)
	}
	defer verifier.Close()
	now := time.Date(2026, 4, 23, 12, 0, 0, 0, time.UTC)
	base := map[string]any{
		"iss": TelegramLoginIssuer, "aud": "31411", "id": 777001,
		"iat": now.Unix(), "exp": now.Add(5 * time.Minute).Unix(), "auth_date": now.Unix(),
		"sub": "telegram-login-test-user", "nonce": "nonce-123", "name": "Satiksme Tester",
	}
	sign := func(claims map[string]any) string {
		t.Helper()
		token, err := issuer.SignClaims(claims)
		if err != nil {
			t.Fatal(err)
		}
		return token
	}
	token := sign(base)
	claims, err := verifier.VerifyIDToken(context.Background(), token, "nonce-123", now)
	if err != nil || claims.TelegramID != 777001 || claims.Name != "Satiksme Tester" {
		t.Fatalf("valid token: claims=%+v err=%v", claims, err)
	}
	for field, bad := range map[string]any{
		"iss": "https://other.invalid", "aud": "wrong-client", "id": nil,
		"exp": now.Add(-time.Minute).Unix(), "nonce": "different",
	} {
		altered := maps.Clone(base)
		altered[field] = bad
		if _, err := verifier.VerifyIDToken(context.Background(), sign(altered), "nonce-123", now); err == nil {
			t.Fatalf("accepted a signed token with invalid %s", field)
		}
	}
	parts := strings.Split(token, ".")
	signature, err := base64.RawURLEncoding.DecodeString(parts[2])
	if err != nil {
		t.Fatal(err)
	}
	signature[0] ^= 0xff
	parts[2] = base64.RawURLEncoding.EncodeToString(signature)
	if _, err := verifier.VerifyIDToken(context.Background(), strings.Join(parts, "."), "nonce-123", now); err == nil {
		t.Fatal("tampered signature accepted")
	}
}

func TestSSOCodeBindsPeerAndVerifierAndCanOnlyBeUsedOnce(t *testing.T) {
	privateKey, err := rsa.GenerateKey(rand.Reader, 2048)
	if err != nil {
		t.Fatal(err)
	}
	cfg := SSOConfig{
		Origin: "https://a.invalid", Issuer: "https://a.invalid/issuer", ClientID: "a",
		PeerOrigin: "https://b.invalid", PeerIssuer: "https://b.invalid/issuer",
		PeerClientID: "b", PeerJWKSURL: "https://b.invalid/keys",
	}
	issuer := &Issuer{privateKey: privateKey, keyID: oidcKeyID(&privateKey.PublicKey)}
	sso, err := NewSSO(cfg, issuer, []byte("disposable-test-secret"))
	if err != nil {
		t.Fatal(err)
	}
	defer sso.Close()
	now := time.Now()
	verifier := strings.Repeat("v", 43)
	auth := Auth{AuthDate: now, User: User{ID: 123}}
	authorize := AuthorizeRequest{ResponseType: "code", ClientID: cfg.PeerClientID,
		RedirectURI: cfg.PeerOrigin + "/auth/sso/callback", CodeChallengeMethod: "S256",
		CodeChallenge: PKCEChallengeS256(verifier), State: strings.Repeat("s", 43),
		Nonce: strings.Repeat("n", 43), Prompt: "none"}
	wrongPeer := authorize
	wrongPeer.RedirectURI = "https://unrelated.invalid/auth/sso/callback"
	if _, err := sso.Authorize(wrongPeer, auth, now.Add(time.Hour).Unix(), now); err == nil {
		t.Fatal("authorization accepted a redirect to a different peer")
	}
	callback, err := sso.Authorize(authorize, auth, now.Add(time.Hour).Unix(), now)
	if err != nil {
		t.Fatal(err)
	}
	parsed, err := url.Parse(callback)
	if err != nil || parsed.Query().Get("state") != authorize.State {
		t.Fatalf("incorrect authorization callback %q: %v", callback, err)
	}
	token := TokenRequest{GrantType: "authorization_code", ClientID: cfg.PeerClientID,
		RedirectURI: authorize.RedirectURI, Code: parsed.Query().Get("code"), Purpose: LoginPurpose,
		CodeVerifier: strings.Repeat("x", 43)}
	if _, err := sso.Token(token, now); err == nil {
		t.Fatal("incorrect proof was accepted")
	}
	token.CodeVerifier = verifier
	if response, err := sso.Token(token, now); err != nil || response.Assertion == "" {
		t.Fatalf("valid code exchange failed: %v", err)
	}
	if _, err := sso.Token(token, now); err == nil {
		t.Fatal("authorization code could be used twice")
	}
}
