package web

import (
	"context"
	"crypto/sha256"
	"encoding/base64"
	"encoding/json"
	"io"
	"net/http"
	"net/url"
	"strconv"
	"strings"
	"time"

	"github.com/exampleowner/ops/workloads/ticket-remote/internal/auth"
)

const invitationCookie = "ticket_remote_invitation"
const trialCookie = "ticket_remote_trial"
const invitationFailure = "This invitation cannot grant access. Sign in with an existing account or ask an administrator."

func (a *App) authRoute(req *requestContext, path string) *Response {
	switch path {
	case "/api/v1/auth/start":
		return a.authStart(req)
	case "/api/v1/auth/config":
		if req.r.Method != http.MethodGet {
			return empty(405)
		}
		browser := a.browserConfig(auth.Identity{}, "", Snapshot{}, false)
		return response(200, map[string]any{"ok": true, "auth": browser["auth"], "spacetime": browser["spacetime"]})
	case "/api/v1/auth/session":
		return a.authSession(req)
	case "/api/v1/auth/logout":
		return a.authLogout(req)
	case "/auth/callback":
		return a.authCallback(req)
	}
	return nil
}
func flowCookie(suffix string) string { return "ticket_remote_auth_" + strings.TrimSpace(suffix) }
func safeReturnPath(value string) string {
	value = strings.TrimSpace(value)
	if value == "" || strings.HasPrefix(value, "//") {
		return "/"
	}
	for _, b := range []byte(value) {
		if b < 32 || b == 127 {
			return "/"
		}
	}
	u, err := url.Parse(value)
	if err != nil || u.IsAbs() || u.Host != "" || u.Path == "/auth/callback" {
		return "/"
	}
	if u.Path == "" {
		u.Path = "/"
	}
	q := u.Query()
	q.Del("invite")
	u.RawQuery = q.Encode()
	return u.String()
}
func (a *App) authStart(req *requestContext) *Response {
	if req.r.Method != http.MethodGet {
		return empty(405)
	}
	if !a.usesSpacetimeAuth() {
		return errorPage(400, "SpacetimeAuth login is not enabled.")
	}
	if strings.TrimSpace(a.cfg.Access.OIDCClientID) == "" {
		return errorPage(503, "SpacetimeAuth client is not configured.")
	}
	invite := req.q("invite") == "1"
	if invite {
		token := req.cookie(invitationCookie)
		if token != "" {
			if out := a.allowInvitationCode(req, token); out != nil {
				return out
			}
		}
	}
	verifier, state := randomID()+randomID(), randomID()
	returnTo := safeReturnPath(req.q("returnTo"))
	for _, row := range []struct {
		name, value string
		age         int
	}{{"verifier", verifier, 600}, {"state", state, 600}, {"return_to", returnTo, 600}, {"invite_hash", "", -1}} {
		a.setCookie(req, flowCookie(row.name), row.value, row.age)
	}
	if invite {
		token := req.cookie(invitationCookie)
		if guest, err := a.auth.ValidateGuestSession(req.cookie(trialCookie), time.Now()); err == nil {
			a.closeTrialClients(guest.InvitationID)
		}
		if invitation, err := a.invitationFromRequest(req); err == nil && !ended(invitation) {
			a.rememberInvitationCode(req, token)
			a.setCookie(req, flowCookie("invite_hash"), invitationFingerprint(token), 600)
		}
	}
	next, err := url.Parse(strings.TrimRight(a.cfg.Access.OIDCIssuer, "/") + "/auth")
	if err != nil || next.Scheme == "" || next.Host == "" {
		return errorPage(503, "SpacetimeAuth issuer is invalid.")
	}
	hash := sha256.Sum256([]byte(verifier))
	next.RawQuery = url.Values{"response_type": {"code"}, "client_id": {a.cfg.Access.OIDCClientID}, "redirect_uri": {a.cfg.Access.OIDCRedirect}, "scope": {strings.TrimSpace(a.cfg.Access.OIDCScope)}, "state": {state}, "code_challenge": {base64.RawURLEncoding.EncodeToString(hash[:])}, "code_challenge_method": {"S256"}}.Encode()
	return redirect(302, next.String())
}
func (a *App) authCallback(req *requestContext) *Response {
	if req.r.Method != http.MethodGet {
		return empty(405)
	}
	if message := strings.TrimSpace(req.q("error")); message != "" {
		if description := strings.TrimSpace(req.q("error_description")); description != "" {
			message = description
		}
		return errorPage(401, message)
	}
	code, received := strings.TrimSpace(req.q("code")), strings.TrimSpace(req.q("state"))
	verifier, expected := req.cookie(flowCookie("verifier")), req.cookie(flowCookie("state"))
	returnTo := safeReturnPath(req.cookie(flowCookie("return_to")))
	hash := req.cookie(flowCookie("invite_hash"))
	if hash != "" && code != "" && verifier != "" && expected != "" && received == expected {
		if out := a.allowInvitationCode(req, hash); out != nil {
			return out
		}
	}
	for _, name := range []string{"verifier", "state", "return_to", "invite_hash"} {
		a.setCookie(req, flowCookie(name), "", -1)
	}
	if code == "" || verifier == "" || expected == "" || received != expected {
		return errorPage(401, "Login callback did not match this browser. Start sign-in again.")
	}
	token, err := a.exchangeCode(req.r.Context(), code, verifier)
	if err != nil {
		return errorPage(401, err.Error())
	}
	id, err := a.auth.ValidateOIDCJWT(req.r.Context(), token)
	if err != nil {
		return errorPage(401, err.Error())
	}
	if hash != "" {
		if err := a.redeemInvitationHash(req.r.Context(), hash, id); err != nil {
			return errorPage(403, invitationFailure)
		}
		a.rememberInvitationCode(req, hash)
	}
	snapshot, err := a.freshSnapshot(req.r.Context())
	if err != nil {
		return errorPage(503, "Ticket state is unavailable.")
	}
	if snapshot.MemberRecord(id.Email) == nil {
		return errorPage(403, notMember(id.Email))
	}
	token, _, err = a.auth.IssueServerSession(id, a.cfg.CookieTTL, time.Now())
	if err != nil {
		return errorPage(500, "Ticket session could not be created.")
	}
	a.setAuthCookie(req, token, a.cookieMaxAge())
	if hash != "" {
		a.setCookie(req, trialCookie, "", -1)
		a.setCookie(req, invitationCookie, "", -1)
		returnTo = "/?registered=1"
	}
	a.sessionID(req)
	return redirect(302, returnTo)
}
func (a *App) exchangeCode(ctx context.Context, code, verifier string) (string, error) {
	body := url.Values{"grant_type": {"authorization_code"}, "client_id": {a.cfg.Access.OIDCClientID}, "code": {code}, "redirect_uri": {a.cfg.Access.OIDCRedirect}, "code_verifier": {verifier}}
	req, err := http.NewRequestWithContext(ctx, http.MethodPost, strings.TrimRight(a.cfg.Access.OIDCIssuer, "/")+"/token", strings.NewReader(body.Encode()))
	if err != nil {
		return "", err
	}
	req.Header.Set("Content-Type", "application/x-www-form-urlencoded")
	resp, err := http.DefaultClient.Do(req)
	if err != nil {
		return "", localError("SpacetimeAuth token exchange failed: " + err.Error())
	}
	defer resp.Body.Close()
	var value struct {
		IDToken          string `json:"id_token"`
		Error            string `json:"error"`
		ErrorDescription string `json:"error_description"`
	}
	if err := json.NewDecoder(io.LimitReader(resp.Body, 64*1024)).Decode(&value); err != nil {
		return "", localError("SpacetimeAuth token response was invalid: " + err.Error())
	}
	token := strings.TrimSpace(value.IDToken)
	if resp.StatusCode < 200 || resp.StatusCode >= 300 || token == "" {
		if value.ErrorDescription != "" {
			return "", localError(value.ErrorDescription)
		}
		if value.Error != "" {
			return "", localError(value.Error)
		}
		return "", localError("SpacetimeAuth token exchange failed with HTTP " + strconv.Itoa(resp.StatusCode))
	}
	return token, nil
}
func (a *App) authSession(req *requestContext) *Response {
	if req.r.Method == http.MethodGet {
		projection := req.q("projection")
		accessOnly := projection == "access"
		compact := accessOnly || projection == "viewer"
		opts := memberOptions{requireFresh: true, allowPaused: true}
		if compact {
			opts.snapshotProjection = "membership"
		}
		member, out := a.member(req, opts)
		if out != nil {
			if guest := a.guestAuthSession(req, accessOnly); guest != nil {
				return guest
			}
			if out.Status == 403 {
				return apiError(403, "not_member", "Ticket access was removed.")
			}
			if out.Status == 503 {
				return apiError(503, "state_unavailable", "Ticket state is unavailable.")
			}
			return apiError(401, "auth_required", "SpacetimeAuth login is required.")
		}
		if member.snapshot.Member(member.identity.Email) == nil {
			return response(403, map[string]any{"ok": false, "error": "access_paused", "pauseMessage": text(member.snapshot.MemberRecord(member.identity.Email), "pauseMessage")})
		}
		session := member.sessionID
		if session == "" {
			session = a.sessionID(req)
		}
		a.setCookie(req, "ticket_remote_direct_spacetime", "", -1)
		result := map[string]any{"ok": true, "authenticated": true, "email": member.identity.Email, "accountScopeId": accountScope(member.identity.Email), "sessionId": session}
		if compact {
			result["serverVersion"] = ServerVersion
		} else {
			result["state"] = member.snapshot.Public(member.identity.Email)
		}
		if !accessOnly {
			result["spacetime"] = a.directSession(req.r.Context(), member.identity.Email)
		}
		return response(200, result)
	}
	if req.r.Method != http.MethodPost {
		return empty(405)
	}
	raw, err := req.bytes(32 * 1024)
	if err != nil {
		return apiError(400, "bad_request", "Auth payload was too large.")
	}
	var value struct {
		IDToken string `json:"idToken"`
	}
	if json.Unmarshal(raw, &value) != nil {
		return apiError(400, "bad_request", "Auth payload was invalid.")
	}
	id, err := a.auth.ValidateOIDCJWT(req.r.Context(), strings.TrimSpace(value.IDToken))
	if err != nil {
		return apiError(401, "auth_invalid", err.Error())
	}
	invitation := invitationToken(req.cookie(invitationCookie))
	if invitation != "" {
		if out := a.allowInvitationCode(req, invitation); out != nil {
			return out
		}
		if err := a.redeemInvitationHash(req.r.Context(), invitationFingerprint(invitation), id); err != nil {
			return apiError(403, "invitation_unavailable", invitationFailure)
		}
		a.rememberInvitationCode(req, invitation)
	}
	snapshot, err := a.freshSnapshot(req.r.Context())
	if err != nil {
		return apiError(503, "state_unavailable", "Ticket state is unavailable.")
	}
	if snapshot.MemberRecord(id.Email) == nil {
		return apiError(403, "not_member", notMember(id.Email))
	}
	token, expires, err := a.auth.IssueServerSession(id, a.cfg.CookieTTL, time.Now())
	if err != nil {
		return apiError(500, "session_failed", "Ticket session could not be created.")
	}
	a.setAuthCookie(req, token, a.cookieMaxAge())
	if invitation != "" {
		a.setCookie(req, trialCookie, "", -1)
		a.setCookie(req, invitationCookie, "", -1)
	}
	if snapshot.Member(id.Email) == nil {
		return response(403, map[string]any{"ok": false, "error": "access_paused", "pauseMessage": text(snapshot.MemberRecord(id.Email), "pauseMessage")})
	}
	session := a.sessionID(req)
	return response(200, map[string]any{"ok": true, "authenticated": true, "email": id.Email, "sessionId": session, "state": snapshot.Public(id.Email), "session": map[string]any{"expires": true, "expiresAt": expires.UTC().Format(time.RFC3339)}, "spacetime": a.directSession(req.r.Context(), id.Email)})
}
func (a *App) authLogout(req *requestContext) *Response {
	if req.r.Method != http.MethodPost {
		return empty(405)
	}
	a.setAuthCookie(req, "", -1)
	for _, name := range []string{trialCookie, invitationCookie, "ticket_remote_direct_spacetime"} {
		a.setCookie(req, name, "", -1)
	}
	return response(200, map[string]any{"ok": true})
}
