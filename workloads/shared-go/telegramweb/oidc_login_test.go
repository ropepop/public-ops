package telegramweb

import (
	"net/url"
	"testing"
)

func TestAuthorizationURLBindsCallbackStateAndProofKey(t *testing.T) {
	req := AuthorizationRequest{ClientID: "123", Origin: "https://train.invalid", RedirectURI: "https://train.invalid/callback",
		State: "fixture-state", CodeChallenge: PKCEChallengeS256("local-pkce-verifier-generated-only-for-this-fixture")}
	target, err := BuildAuthorizationURL(req)
	if err != nil {
		t.Fatal(err)
	}
	want := url.Values{
		"client_id": {req.ClientID}, "origin": {req.Origin}, "redirect_uri": {req.RedirectURI},
		"response_type": {"code"}, "scope": {"openid profile"}, "state": {req.State},
		"code_challenge_method": {"S256"}, "code_challenge": {"s2uyKB-WKAG1wbYWkUOoFkUkphhkk_IB7ngUuNS0MJU"},
	}
	actual, err := url.Parse(target)
	if err != nil || actual.Scheme+"://"+actual.Host+actual.Path != TelegramLoginAuthURL || actual.Query().Encode() != want.Encode() {
		t.Fatalf("incorrect Telegram authorization URL: %s, %v", target, err)
	}
}
