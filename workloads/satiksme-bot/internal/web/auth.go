package web

import (
	"errors"
	"net/http"
	"strings"
	"time"

	"github.com/exampleowner/ops/workloads/shared-go/telegramweb"
)

const (
	sessionCookieName    = "satiksme_app_session"
	loginStateCookieName = "satiksme_login_state"
	loginNonceCookieName = "satiksme_login_nonce"
	sessionTTL           = 30 * 24 * time.Hour
	defaultAppLanguage   = "lv"
)

type telegramUser = telegramweb.User

type telegramAuth = telegramweb.Auth

type sessionClaims = telegramweb.SessionClaims

func loadSessionSecret(path string) ([]byte, error) {
	return telegramweb.LoadSessionSecret(path, "satiksme web session secret")
}

func verifyTelegramAuthAge(auth telegramAuth, maxAge time.Duration, now time.Time) error {
	if maxAge <= 0 || auth.AuthDate.IsZero() {
		return nil
	}
	if now.UTC().Sub(auth.AuthDate.UTC()) > maxAge {
		return errors.New("Telegram login is too old")
	}
	return nil
}

func issueSessionCookie(secret []byte, auth telegramAuth, now time.Time) (*http.Cookie, error) {
	return issueSessionCookieWithSameSite(secret, auth, now, http.SameSiteLaxMode)
}

func issueMiniAppSessionCookie(secret []byte, auth telegramAuth, now time.Time) (*http.Cookie, error) {
	return issueSessionCookieWithSameSite(secret, auth, now, http.SameSiteNoneMode)
}

func issueSessionCookieWithSameSite(secret []byte, auth telegramAuth, now time.Time, sameSite http.SameSite) (*http.Cookie, error) {
	return telegramweb.IssueSessionCookie(secret, telegramweb.SessionConfig{
		CookieName:       sessionCookieName,
		SessionTTL:       sessionTTL,
		SameSite:         sameSite,
		LanguageResolver: sessionLanguageCode,
	}, auth, now)
}

func parseSession(secret []byte, raw string, now time.Time) (sessionClaims, error) {
	return telegramweb.ParseSession(secret, raw, now)
}

func issueLoginNonceCookie(secret []byte, ttl time.Duration, now time.Time) (telegramweb.LoginNonceClaims, *http.Cookie, error) {
	if ttl <= 0 {
		ttl = 10 * time.Minute
	}
	claims, value, err := telegramweb.IssueLoginNonce(secret, ttl, now)
	if err != nil {
		return telegramweb.LoginNonceClaims{}, nil, err
	}
	return claims, &http.Cookie{
		Name:     loginNonceCookieName,
		Value:    value,
		Path:     "/",
		HttpOnly: true,
		MaxAge:   int(ttl.Seconds()),
		Secure:   true,
		SameSite: http.SameSiteLaxMode,
	}, nil
}

func clearSessionCookie(path string) *http.Cookie {
	return expiredCookie(sessionCookieName, path)
}

func clearLoginStateCookie(path string) *http.Cookie {
	return expiredCookie(loginStateCookieName, path)
}

func clearLoginNonceCookie(path string) *http.Cookie {
	return expiredCookie(loginNonceCookieName, path)
}

func sessionLanguageCode(raw string) string {
	language := strings.ToLower(strings.TrimSpace(raw))
	if language == "" {
		return defaultAppLanguage
	}
	return language
}

func expiredCookie(name string, path string) *http.Cookie {
	path = strings.TrimSpace(path)
	if path == "" {
		path = "/"
	}
	return &http.Cookie{
		Name:     name,
		Value:    "",
		Path:     path,
		HttpOnly: true,
		MaxAge:   -1,
		Secure:   true,
		SameSite: http.SameSiteLaxMode,
		Expires:  time.Unix(0, 0).UTC(),
	}
}
