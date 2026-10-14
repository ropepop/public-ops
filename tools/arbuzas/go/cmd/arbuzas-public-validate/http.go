package main

import (
	"bytes"
	"compress/flate"
	"compress/gzip"
	"compress/zlib"
	"context"
	"crypto/tls"
	"crypto/x509"
	"errors"
	"fmt"
	"io"
	"net"
	"net/http"
	"net/http/cookiejar"
	"net/http/httptrace"
	"strings"
	"sync"
	"time"
)

type response struct {
	status  int
	headers map[string]string
	body    []byte
}
type session struct {
	root      string
	transport *http.Transport
}
type idleConnection struct {
	net.Conn
	mutex  sync.Mutex
	active bool
}

func (connection *idleConnection) Read(data []byte) (int, error) {
	connection.mutex.Lock()
	deadline := time.Time{}
	if connection.active {
		deadline = time.Now().Add(10 * time.Second)
	}
	err := connection.SetReadDeadline(deadline)
	connection.mutex.Unlock()
	if err != nil {
		return 0, err
	}
	return connection.Conn.Read(data)
}
func (connection *idleConnection) setActive(active bool) {
	connection.mutex.Lock()
	defer connection.mutex.Unlock()
	connection.active = active
	deadline := time.Time{}
	if active {
		deadline = time.Now().Add(10 * time.Second)
	}
	connection.SetReadDeadline(deadline)
	connection.SetWriteDeadline(deadline)
}
func rawConnection(connection net.Conn) *idleConnection {
	if secured, ok := connection.(*tls.Conn); ok {
		connection = secured.NetConn()
	}
	raw, _ := connection.(*idleConnection)
	return raw
}
func newSession(root string) *session {
	transport := http.DefaultTransport.(*http.Transport).Clone()
	transport.ForceAttemptHTTP2 = false
	transport.TLSNextProto = map[string]func(string, *tls.Conn) http.RoundTripper{}
	if transport.TLSClientConfig == nil {
		transport.TLSClientConfig = &tls.Config{}
	}
	// DefaultTransport.Clone can retain HTTP/2 advertisement after its handler is disabled.
	transport.TLSClientConfig.NextProtos = []string{"http/1.1"}
	transport.MaxIdleConns, transport.MaxIdleConnsPerHost, transport.MaxConnsPerHost = 1, 1, 1
	transport.DisableCompression = true
	transport.TLSHandshakeTimeout = 10 * time.Second
	transport.DialContext = func(ctx context.Context, network, address string) (net.Conn, error) {
		connection, err := (&net.Dialer{Timeout: 10 * time.Second}).DialContext(ctx, network, address)
		if err != nil {
			return nil, err
		}
		return &idleConnection{Conn: connection}, nil
	}
	return &session{root, transport}
}
func (session *session) close() { session.transport.CloseIdleConnections() }

func httpFailureCode(err error, reading bool) (int, bool) {
	var unknown x509.UnknownAuthorityError
	var hostname x509.HostnameError
	var certificate x509.CertificateInvalidError
	if errors.As(err, &unknown) || errors.As(err, &hostname) || errors.As(err, &certificate) {
		return 60, true
	}
	var record tls.RecordHeaderError
	var alert tls.AlertError
	if errors.As(err, &record) || errors.As(err, &alert) {
		return 35, true
	}
	if errors.Is(err, errContentEncoding) {
		return 61, false
	}
	var timeout net.Error
	if errors.Is(err, context.Canceled) || errors.Is(err, context.DeadlineExceeded) || (errors.As(err, &timeout) && timeout.Timeout()) {
		return 28, false
	}
	if reading && errors.Is(err, io.ErrUnexpectedEOF) {
		return 18, false
	}
	if errors.Is(err, io.EOF) {
		return 52, false
	}
	var dns *net.DNSError
	if errors.As(err, &dns) {
		return 6, false
	}
	var operation *net.OpError
	if errors.As(err, &operation) && operation.Op == "remote error" && strings.HasPrefix(operation.Err.Error(), "tls:") {
		return 35, true
	}
	if errors.As(err, &operation) && operation.Op == "dial" {
		return 7, false
	}
	return 56, false
}

var errContentEncoding = errors.New("invalid content encoding")

func decodeBody(raw []byte, encoding string) ([]byte, error) {
	encodings := strings.Split(encoding, ",")
	for i := len(encodings) - 1; i >= 0; i-- {
		var err error
		raw, err = decodeEncoding(raw, encodings[i])
		if err != nil {
			return nil, errContentEncoding
		}
	}
	return raw, nil
}
func decodeEncoding(raw []byte, encoding string) ([]byte, error) {
	var reader io.ReadCloser
	var err error
	switch strings.ToLower(strings.TrimSpace(encoding)) {
	case "gzip":
		reader, err = gzip.NewReader(bytes.NewReader(raw))
	case "deflate":
		reader, err = zlib.NewReader(bytes.NewReader(raw))
		if err != nil {
			reader, err = flate.NewReader(bytes.NewReader(raw)), nil
		}
	case "", "identity":
		return raw, nil
	default:
		return nil, errContentEncoding
	}
	if err != nil {
		return nil, err
	}
	defer reader.Close()
	return io.ReadAll(reader)
}
func latin1(s string) string {
	var out strings.Builder
	for _, b := range []byte(s) {
		out.WriteRune(rune(b))
	}
	return out.String()
}

func (session *session) fetch(path, method string, data *string, headers [][2]string, follow bool) (response, error) {
	return session.fetchType(path, method, data, headers, follow, "application/json")
}
func (session *session) postPlain(path, data string) (response, error) {
	return session.fetchType(path, "POST", &data, nil, true, "text/plain")
}
func (session *session) fetchType(path, method string, data *string, headers [][2]string, follow bool, contentType string) (response, error) {
	label := strings.SplitN(path, "?", 2)[0]
	failed := func() error { return fmt.Errorf("public transport: %s %s request failed", method, label) }
	requestHeaders := http.Header{}
	for _, pair := range headers {
		key, value := pair[0], pair[1]
		if data != nil && strings.EqualFold(key, "content-type") {
			continue
		}
		if key == "" || strings.IndexByte(value, 0) >= 0 || strings.ContainsAny(value, "\r\n") {
			return response{}, failed()
		}
		for _, char := range []byte(key) {
			if !(char >= 'a' && char <= 'z' || char >= 'A' && char <= 'Z' || char >= '0' && char <= '9' || char == '-') {
				return response{}, failed()
			}
		}
		requestHeaders.Add(key, value)
	}
	if data != nil {
		requestHeaders.Set("Content-Type", contentType)
	} else if method == "POST" && requestHeaders.Get("Content-Type") == "" {
		requestHeaders.Set("Content-Type", "application/x-www-form-urlencoded")
	}
	requestHeaders.Set("User-Agent", "curl/8.0")
	requestHeaders.Set("Accept-Encoding", "gzip, deflate")
	retry := method == "GET" || method == "HEAD"
	started := time.Now()
	sent, attempts, lastCode := 0, 0, 0
	for attempt := 0; attempt < 2; attempt++ {
		attempts++
		transport := session.transport
		if !retry || attempt > 0 {
			transport = session.transport.Clone()
			transport.DisableKeepAlives = true
		}
		jar, _ := cookiejar.New(nil)
		ctx, cancel := context.WithCancel(context.Background())
		var mutex sync.Mutex
		wire, redirects := 0, 0
		var connections []*idleConnection
		var setup *time.Timer
		trace := &httptrace.ClientTrace{
			GotConn: func(info httptrace.GotConnInfo) {
				if raw := rawConnection(info.Conn); raw != nil {
					raw.setActive(true)
					mutex.Lock()
					connections = append(connections, raw)
					mutex.Unlock()
				}
			},
			GetConn: func(string) {
				mutex.Lock()
				defer mutex.Unlock()
				if setup != nil {
					setup.Stop()
				}
				setup = time.AfterFunc(10*time.Second, cancel)
			},
			WroteHeaders: func() {
				mutex.Lock()
				defer mutex.Unlock()
				wire++
				if setup != nil {
					setup.Stop()
				}
			},
		}
		client := &http.Client{Transport: transport, Jar: jar}
		client.CheckRedirect = func(request *http.Request, via []*http.Request) error {
			if !follow {
				return http.ErrUseLastResponse
			}
			if len(via) > 30 {
				return errors.New("too many redirects")
			}
			mutex.Lock()
			redirects++
			mutex.Unlock()
			return nil
		}
		var input io.Reader
		if data != nil {
			input = strings.NewReader(*data)
		}
		request, err := http.NewRequestWithContext(httptrace.WithClientTrace(ctx, trace), method, session.root+path, input)
		if err != nil {
			cancel()
			if transport != session.transport {
				transport.CloseIdleConnections()
			}
			return response{}, errors.New("public transport: invalid request")
		}
		request.Header = requestHeaders.Clone()
		received, err := client.Do(request)
		reading := false
		result := response{}
		if err == nil {
			result.status = received.StatusCode
			result.headers = map[string]string{}
			for key, values := range received.Header {
				for i, value := range values {
					values[i] = strings.TrimSpace(latin1(value))
				}
				separator := ", "
				key = strings.ToLower(key)
				if key == "content-security-policy" || key == "set-cookie" {
					separator = "\n"
				}
				result.headers[key] = strings.Join(values, separator)
			}
			reading = true
			if method != "HEAD" {
				result.body, err = io.ReadAll(received.Body)
				if err == nil {
					result.body, err = decodeBody(result.body, received.Header.Get("Content-Encoding"))
				}
			}
			received.Body.Close()
		}
		mutex.Lock()
		if setup != nil {
			setup.Stop()
		}
		requests, completed := wire, redirects
		for _, connection := range connections {
			connection.setActive(false)
		}
		mutex.Unlock()
		cancel()
		if transport != session.transport {
			transport.CloseIdleConnections()
		}
		if err == nil {
			return result, nil
		}
		var tlsFailure bool
		lastCode, tlsFailure = httpFailureCode(err, reading)
		if tlsFailure {
			return response{}, fmt.Errorf("public transport: %s %s TLS validation failed curl_code=%d elapsed_millis=%d", method, label, lastCode, time.Since(started).Milliseconds())
		}
		failedTargets := requests - completed
		if failedTargets < 0 {
			failedTargets = 0
		}
		sent += failedTargets
		connectionRetry := lastCode == 28 && requests == 0
		if (!retry && !connectionRetry) || sent >= 2 {
			break
		}
	}
	return response{}, fmt.Errorf("public transport: %s %s failed after %d attempt(s) curl_code=%d elapsed_millis=%d", method, label, attempts, lastCode, time.Since(started).Milliseconds())
}
