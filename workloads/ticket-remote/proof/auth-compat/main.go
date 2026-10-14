// Test-only auth/config oracle and independent standard-library crypto receiver.
// legacy_go.py builds this inside the frozen accepted 645ca903 Go module.
package main

import (
	"bufio"
	"context"
	"crypto"
	"crypto/aes"
	"crypto/cipher"
	"crypto/ecdh"
	"crypto/ecdsa"
	"crypto/elliptic"
	"crypto/hkdf"
	"crypto/rand"
	"crypto/rsa"
	"crypto/sha256"
	"crypto/tls"
	"crypto/x509"
	"crypto/x509/pkix"
	"encoding/base64"
	"encoding/json"
	"fmt"
	"github.com/ropepop/ops/workloads/ticket-remote/internal/auth"
	"github.com/ropepop/ops/workloads/ticket-remote/internal/config"
	"io"
	"math/big"
	"net"
	"net/http"
	"os"
	"reflect"
	"strconv"
	"strings"
	"time"
)

func snakeDecode(raw json.RawMessage, target any) error {
	var src map[string]json.RawMessage
	if err := json.Unmarshal(raw, &src); err != nil {
		return err
	}
	out := map[string]json.RawMessage{}
	typ := reflect.TypeOf(target).Elem()
	for i := 0; i < typ.NumField(); i++ {
		name := typ.Field(i).Name
		for key, value := range src {
			if strings.EqualFold(strings.ReplaceAll(key, "_", ""), name) {
				out[name] = value
			}
		}
	}
	// Durations use nanoseconds at the Go API boundary.
	if value, ok := out["HTTPTimeout"]; ok {
		var d struct{ Secs, Nanos int64 }
		if json.Unmarshal(value, &d) == nil {
			out["HTTPTimeout"], _ = json.Marshal(d.Secs*1e9 + d.Nanos)
		}
	}
	body, _ := json.Marshal(out)
	return json.Unmarshal(body, target)
}
func main() {
	if len(os.Args) > 1 && os.Args[1] == "push-provider" {
		pushProvider()
		return
	}
	var key *rsa.PrivateKey
	var cached auth.AccessConfig
	var validator *auth.Validator
	scanner := bufio.NewScanner(os.Stdin)
	scanner.Buffer(make([]byte, 4096), 1024*1024)
	out := json.NewEncoder(os.Stdout)
	for scanner.Scan() {
		func() {
			var r struct {
				Command      string              `json:"command"`
				Access       json.RawMessage     `json:"access"`
				Identity     auth.Identity       `json:"identity"`
				Token        string              `json:"token"`
				Now          string              `json:"now"`
				TTL          int64               `json:"ttl"`
				InvitationID string              `json:"invitationId"`
				SessionID    string              `json:"sessionId"`
				Headers      map[string][]string `json:"headers"`
				Claims       map[string]any      `json:"claims"`
				Kid          string              `json:"kid"`
				Path         string              `json:"path"`
				BackendID    string              `json:"backendId"`
			}
			if err := json.Unmarshal(scanner.Bytes(), &r); err != nil {
				out.Encode(map[string]any{"error": err.Error()})
				return
			}
			fail := func(err error) bool {
				if err != nil {
					out.Encode(map[string]any{"error": err.Error()})
					return true
				}
				return false
			}
			if r.Command == "config" {
				cfg, err := config.Load()
				if !fail(err) {
					out.Encode(map[string]any{"value": cfg})
				}
				return
			}
			if r.Command == "write_backend" {
				if !fail(config.WriteActivePhoneBackendID(r.Path, r.BackendID)) {
					out.Encode(map[string]any{"value": true})
				}
				return
			}
			if r.Command == "push_fixture" {
				server, _ := ecdh.P256().GenerateKey(rand.Reader)
				receiver, _ := ecdh.P256().GenerateKey(rand.Reader)
				secret := make([]byte, 16)
				rand.Read(secret)
				out.Encode(map[string]any{"value": map[string]string{"privateKey": base64.RawURLEncoding.EncodeToString(server.Bytes()), "publicKey": base64.RawURLEncoding.EncodeToString(server.PublicKey().Bytes()), "receiverPrivate": base64.RawURLEncoding.EncodeToString(receiver.Bytes()), "p256dh": base64.RawURLEncoding.EncodeToString(receiver.PublicKey().Bytes()), "auth": base64.RawURLEncoding.EncodeToString(secret)}})
				return
			}
			if r.Command == "push_decrypt" {
				raw, err := base64.RawURLEncoding.DecodeString(r.Token)
				if fail(err) {
					return
				}
				private, _ := base64.RawURLEncoding.DecodeString(r.Claims["private"].(string))
				secret, _ := base64.RawURLEncoding.DecodeString(r.Claims["auth"].(string))
				value, err := decryptPush(raw, private, secret)
				if !fail(err) {
					out.Encode(map[string]any{"value": json.RawMessage(value)})
				}
				return
			}
			if r.Command == "push_verify" {
				parts := strings.Split(r.Token, ".")
				if len(parts) != 3 {
					fail(fmt.Errorf("invalid VAPID JWT"))
					return
				}
				key, _ := base64.RawURLEncoding.DecodeString(r.Claims["public"].(string))
				x, y := elliptic.Unmarshal(elliptic.P256(), key)
				sig, _ := base64.RawURLEncoding.DecodeString(parts[2])
				hash := sha256.Sum256([]byte(parts[0] + "." + parts[1]))
				if x == nil || len(sig) != 64 || !ecdsa.Verify(&ecdsa.PublicKey{Curve: elliptic.P256(), X: x, Y: y}, hash[:], new(big.Int).SetBytes(sig[:32]), new(big.Int).SetBytes(sig[32:])) {
					fail(fmt.Errorf("invalid VAPID signature"))
					return
				}
				claims, _ := base64.RawURLEncoding.DecodeString(parts[1])
				out.Encode(map[string]any{"value": json.RawMessage(claims)})
				return
			}
			if r.Command == "fixture" {
				if key == nil {
					key, _ = rsa.GenerateKey(rand.Reader, 2048)
				}
				h, _ := json.Marshal(map[string]any{"alg": "RS256", "kid": r.Kid})
				c, _ := json.Marshal(r.Claims)
				signed := base64.RawURLEncoding.EncodeToString(h) + "." + base64.RawURLEncoding.EncodeToString(c)
				hash := sha256.Sum256([]byte(signed))
				sig, _ := rsa.SignPKCS1v15(rand.Reader, key, crypto.SHA256, hash[:])
				cert := &x509.Certificate{SerialNumber: big.NewInt(1), Subject: pkix.Name{CommonName: "synthetic-auth-fixture"}, NotBefore: time.Now().Add(-time.Hour), NotAfter: time.Now().Add(time.Hour), KeyUsage: x509.KeyUsageDigitalSignature}
				der, _ := x509.CreateCertificate(rand.Reader, cert, cert, &key.PublicKey, key)
				out.Encode(map[string]any{"value": map[string]any{"token": signed + "." + base64.RawURLEncoding.EncodeToString(sig), "key": map[string]any{"kid": r.Kid, "kty": "RSA", "n": base64.RawURLEncoding.EncodeToString(key.N.Bytes()), "e": base64.RawURLEncoding.EncodeToString(big.NewInt(int64(key.E)).Bytes()), "x5c": []string{base64.StdEncoding.EncodeToString(der)}}}})
				return
			}
			var cfg auth.AccessConfig
			if len(r.Access) > 0 {
				if fail(snakeDecode(r.Access, &cfg)) {
					return
				}
			}
			if validator == nil || !reflect.DeepEqual(cfg, cached) {
				validator = auth.NewValidator(cfg)
				cached = cfg
			}
			now, err := time.Parse(time.RFC3339Nano, r.Now)
			if r.Now == "" {
				now = time.Now()
			} else if fail(err) {
				return
			}
			switch r.Command {
			case "issue_server":
				token, exp, err := validator.IssueServerSession(r.Identity, time.Duration(r.TTL), now)
				if !fail(err) {
					out.Encode(map[string]any{"value": map[string]any{"token": token, "expiresAt": exp.Format(time.RFC3339Nano)}})
				}
			case "server":
				id, info, err := validator.ValidateServerSessionWithInfo(r.Token, now)
				if !fail(err) {
					var i, e any
					if !info.IssuedAt.IsZero() {
						i = info.IssuedAt.Format(time.RFC3339Nano)
					}
					if !info.ExpiresAt.IsZero() {
						e = info.ExpiresAt.Format(time.RFC3339Nano)
					}
					out.Encode(map[string]any{"value": map[string]any{"identity": id, "info": map[string]any{"issued_at": i, "expires_at": e, "version": info.Version, "legacy": info.Legacy}}})
				}
			case "issue_guest":
				token, err := validator.IssueGuestSession(r.InvitationID, r.SessionID, now)
				if !fail(err) {
					out.Encode(map[string]any{"value": token})
				}
			case "guest":
				guest, err := validator.ValidateGuestSession(r.Token, now)
				if !fail(err) {
					out.Encode(map[string]any{"value": guest})
				}
			case "identity":
				req, _ := http.NewRequest("GET", "http://fixture/", nil)
				for k, values := range r.Headers {
					for _, value := range values {
						req.Header.Add(k, value)
					}
				}
				id, err := validator.IdentityFromRequest(context.Background(), req)
				if !fail(err) {
					out.Encode(map[string]any{"value": id, "claims": id.Claims})
				}
			case "oidc":
				id, err := validator.ValidateOIDCJWT(context.Background(), r.Token)
				if !fail(err) {
					out.Encode(map[string]any{"value": id, "claims": id.Claims})
				}
			}
		}()
	}
}

// Independent RFC 8291 receiver using the Go standard crypto implementation.
func decryptPush(raw, private, auth []byte) ([]byte, error) {
	if len(raw) < 21 {
		return nil, fmt.Errorf("short encrypted content header")
	}
	keyLen := int(raw[20])
	if len(raw) < 21+keyLen+16 {
		return nil, fmt.Errorf("short encrypted body")
	}
	receiver, err := ecdh.P256().NewPrivateKey(private)
	if err != nil {
		return nil, err
	}
	sender, err := ecdh.P256().NewPublicKey(raw[21 : 21+keyLen])
	if err != nil {
		return nil, err
	}
	shared, err := receiver.ECDH(sender)
	if err != nil {
		return nil, err
	}
	info := append(append([]byte("WebPush: info\x00"), receiver.PublicKey().Bytes()...), sender.Bytes()...)
	ikm, err := hkdf.Key(sha256.New, shared, auth, string(info), 32)
	if err != nil {
		return nil, err
	}
	key, err := hkdf.Key(sha256.New, ikm, raw[:16], "Content-Encoding: aes128gcm\x00", 16)
	if err != nil {
		return nil, err
	}
	nonce, err := hkdf.Key(sha256.New, ikm, raw[:16], "Content-Encoding: nonce\x00", 12)
	if err != nil {
		return nil, err
	}
	block, err := aes.NewCipher(key)
	if err != nil {
		return nil, err
	}
	aead, err := cipher.NewGCM(block)
	if err != nil {
		return nil, err
	}
	plain, err := aead.Open(nil, nonce, raw[21+keyLen:], nil)
	if err != nil {
		return nil, err
	}
	for len(plain) > 0 && plain[len(plain)-1] == 0 {
		plain = plain[:len(plain)-1]
	}
	if len(plain) == 0 || plain[len(plain)-1] != 2 {
		return nil, fmt.Errorf("missing final record delimiter")
	}
	return plain[:len(plain)-1], nil
}

// Disposable HTTPS provider reached only through its loopback CONNECT proxy.
func pushProvider() {
	key, _ := ecdsa.GenerateKey(elliptic.P256(), rand.Reader)
	cert := &x509.Certificate{SerialNumber: big.NewInt(1), DNSNames: []string{"web.push.apple.com"}, NotBefore: time.Now().Add(-time.Hour), NotAfter: time.Now().Add(time.Hour), KeyUsage: x509.KeyUsageDigitalSignature, ExtKeyUsage: []x509.ExtKeyUsage{x509.ExtKeyUsageServerAuth}, BasicConstraintsValid: true}
	der, _ := x509.CreateCertificate(rand.Reader, cert, cert, &key.PublicKey, key)
	listener, err := net.Listen("tcp", "127.0.0.1:0")
	if err != nil {
		panic(err)
	}
	defer listener.Close()
	out := json.NewEncoder(os.Stdout)
	out.Encode(map[string]string{"proxy": "http://" + listener.Addr().String(), "certificate": base64.RawURLEncoding.EncodeToString(der)})
	for {
		conn, err := listener.Accept()
		if err != nil {
			return
		}
		func() {
			defer conn.Close()
			conn.SetDeadline(time.Now().Add(10 * time.Second))
			connect, err := http.ReadRequest(bufio.NewReader(conn))
			if err != nil {
				return
			}
			if connect.Method != "CONNECT" || connect.Host != "web.push.apple.com:443" {
				return
			}
			io.WriteString(conn, "HTTP/1.1 200 Connection Established\r\n\r\n")
			secured := tls.Server(conn, &tls.Config{Certificates: []tls.Certificate{{Certificate: [][]byte{der}, PrivateKey: key}}, MinVersion: tls.VersionTLS12})
			defer secured.Close()
			request, err := http.ReadRequest(bufio.NewReader(secured))
			if err != nil {
				return
			}
			body, _ := io.ReadAll(request.Body)
			request.Body.Close()
			out.Encode(map[string]any{"path": request.URL.Path, "headers": request.Header, "body": base64.RawURLEncoding.EncodeToString(body)})
			code, _ := strconv.Atoi(strings.TrimPrefix(request.URL.Path, "/"))
			if code == 0 {
				code = 201
			}
			fmt.Fprintf(secured, "HTTP/1.1 %d %s\r\nContent-Length: 0\r\nConnection: close\r\nLocation: https://web.push.apple.com/201\r\n\r\n", code, http.StatusText(code))
		}()
	}
}
