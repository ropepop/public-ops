package phone

import (
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"math/rand/v2"
	"net/url"
	"strconv"
	"strings"
	"sync"
	"time"

	"github.com/coder/websocket"
)

const MaxVideoMessageBytes = 2*1024*1024 + 93
const maxProtocolGeneration = uint64(9_007_199_254_740_991)
const CaptureDemandTTL = 2500 * time.Millisecond

type RelayConfig struct {
	BackendID, AttachName, BaseURL                                          string
	RequestTimeout, ReconnectMinDelay, ReconnectMaxDelay, NoViewerStopDelay time.Duration
}
type Backend struct{ ID, AttachName, BaseURL string }
type Health struct {
	BackendID   string `json:"backendId"`
	AttachName  string `json:"attachName"`
	BaseURL     string `json:"baseUrl"`
	Viewers     int    `json:"viewers"`
	Connected   bool   `json:"connected"`
	Desired     bool   `json:"desired"`
	LastError   string `json:"lastError,omitempty"`
	LastConfig  string `json:"lastConfig,omitempty"`
	LastSeenAt  string `json:"lastSeenAt,omitempty"`
	StreamState string `json:"streamState"`
}
type ClockProbeResult struct{ ServerSendUnixMicros, PhoneReceiveUptimeMicros, PhoneSendUptimeMicros, ServerReceiveUnixMicros int64 }
type Message struct {
	Text, Binary         []byte
	ClockProbe           *ClockProbeResult
	ConnectionGeneration uint64
}
type CaptureDemandReceipt struct {
	StreamEpoch, Generation, ConnectionGeneration uint64
	SentAt, ExpiresAt                             time.Time
}
type connection struct {
	socket     *websocket.Conn
	generation uint64
	ctx        context.Context
	cancel     context.CancelFunc
	writer     chan struct{}
	mu         sync.Mutex
	capture    uint64
	probes     map[string]int64
}
type Relay struct {
	mu                                               sync.Mutex
	cfg                                              RelayConfig
	health                                           Health
	owner                                            uint64
	loopCancel                                       context.CancelFunc
	idleCancel                                       context.CancelFunc
	conn                                             *connection
	idleSequence, connectionGeneration, probeCounter uint64
	onMessage                                        func(Message)
	onDisconnect                                     func(error)
	wg                                               sync.WaitGroup
}

func NewRelay(cfg RelayConfig) *Relay {
	return &Relay{cfg: cfg, health: Health{BackendID: cfg.BackendID, AttachName: cfg.AttachName, BaseURL: cfg.BaseURL, StreamState: "idle"}}
}
func (r *Relay) SetHandlers(message func(Message), disconnected func(error)) {
	r.mu.Lock()
	r.onMessage, r.onDisconnect = message, disconnected
	r.mu.Unlock()
}
func (r *Relay) Snapshot() Health {
	r.mu.Lock()
	defer r.mu.Unlock()
	h := r.health
	h.StreamState = "idle"
	if h.Desired {
		h.StreamState = "connecting"
	}
	if h.Connected {
		h.StreamState = "streaming"
	}
	return h
}
func (r *Relay) AddViewer() {
	r.mu.Lock()
	defer r.mu.Unlock()
	r.idleSequence++
	if r.idleCancel != nil {
		r.idleCancel()
		r.idleCancel = nil
	}
	r.health.Viewers++
	r.health.Desired = true
	if r.loopCancel == nil {
		r.startLocked()
	}
}
func (r *Relay) RemoveViewer() {
	r.mu.Lock()
	if r.health.Viewers > 0 {
		r.health.Viewers--
	}
	if r.health.Viewers != 0 || !r.health.Desired {
		r.mu.Unlock()
		return
	}
	r.idleSequence++
	if r.idleCancel != nil {
		r.idleCancel()
	}
	ctx, cancel := context.WithCancel(context.Background())
	r.idleCancel = cancel
	sequence, delay := r.idleSequence, r.cfg.NoViewerStopDelay
	r.wg.Add(1)
	r.mu.Unlock()
	go func() {
		defer r.wg.Done()
		defer cancel()
		timer := time.NewTimer(delay)
		defer timer.Stop()
		select {
		case <-ctx.Done():
			return
		case <-timer.C:
		}
		r.mu.Lock()
		if r.idleSequence == sequence && r.health.Viewers == 0 && r.health.Desired {
			r.idleCancel = nil
			r.health.Desired = false
			r.detachLocked()
		}
		r.mu.Unlock()
	}()
}
func (r *Relay) Close() {
	r.mu.Lock()
	r.idleSequence++
	if r.idleCancel != nil {
		r.idleCancel()
		r.idleCancel = nil
	}
	r.health.Desired = false
	r.health.Viewers = 0
	r.detachLocked()
	r.mu.Unlock()
}
func (r *Relay) Wait(ctx context.Context) {
	done := make(chan struct{})
	go func() { r.wg.Wait(); close(done) }()
	select {
	case <-done:
	case <-ctx.Done():
	}
}
func (r *Relay) SwitchBackend(backend Backend) {
	r.mu.Lock()
	defer r.mu.Unlock()
	base := strings.TrimRight(strings.TrimSpace(backend.BaseURL), "/")
	same := r.health.BackendID == strings.TrimSpace(backend.ID) && r.health.BaseURL == base
	r.health.AttachName = strings.TrimSpace(backend.AttachName)
	r.cfg.AttachName = r.health.AttachName
	if same {
		return
	}
	r.idleSequence++
	if r.idleCancel != nil {
		r.idleCancel()
		r.idleCancel = nil
	}
	r.detachLocked()
	r.health.LastError = ""
	r.health.LastConfig = ""
	r.health.LastSeenAt = ""
	r.health.BackendID = strings.TrimSpace(backend.ID)
	r.health.BaseURL = base
	r.cfg.BackendID, r.cfg.BaseURL = r.health.BackendID, base
	if r.health.Desired && r.health.Viewers > 0 {
		r.startLocked()
	}
}
func (r *Relay) detachLocked() {
	if r.loopCancel != nil {
		r.loopCancel()
		r.loopCancel = nil
	}
	if r.conn != nil {
		r.conn.cancel()
		r.conn.socket.CloseNow()
		r.conn = nil
	}
	r.health.Connected = false
}
func (r *Relay) startLocked() {
	r.owner++
	owner, cfg := r.owner, r.cfg
	ctx, cancel := context.WithCancel(context.Background())
	r.loopCancel = cancel
	r.wg.Add(1)
	go r.run(ctx, owner, cfg)
}
func (r *Relay) shouldRun(owner uint64) bool {
	r.mu.Lock()
	defer r.mu.Unlock()
	return r.owner == owner && r.health.Desired && r.health.Viewers > 0
}
func (r *Relay) emit(value Message) {
	r.mu.Lock()
	handler := r.onMessage
	r.mu.Unlock()
	if handler != nil {
		handler(value)
	}
}
func (r *Relay) run(ctx context.Context, owner uint64, cfg RelayConfig) {
	defer r.wg.Done()
	defer func() {
		r.mu.Lock()
		defer r.mu.Unlock()
		if r.owner != owner {
			return
		}
		r.loopCancel = nil
		if r.health.Desired && r.health.Viewers > 0 {
			r.startLocked()
		}
	}()
	delay := cfg.ReconnectMinDelay
	for ctx.Err() == nil && r.shouldRun(owner) {
		connectedAt, err := r.connectOnce(ctx, owner, cfg)
		if ctx.Err() != nil || !r.shouldRun(owner) {
			return
		}
		if err != nil {
			r.mu.Lock()
			r.health.LastError = err.Error()
			r.mu.Unlock()
			raw, _ := json.Marshal(map[string]any{"type": "phone", "state": "reconnecting", "message": err.Error()})
			r.emit(Message{Text: raw})
		}
		if !connectedAt.IsZero() && time.Since(connectedAt) >= 10*time.Second {
			delay = cfg.ReconnectMinDelay
			// Give an established connection one immediate retry before backing off again.
			continue
		}
		wait := delay
		if delay > 1 {
			half := delay / 2
			wait = half + time.Duration(rand.Int64N(int64(delay-half)+1))
		}
		timer := time.NewTimer(wait)
		select {
		case <-ctx.Done():
			timer.Stop()
			return
		case <-timer.C:
		}
		if delay > cfg.ReconnectMaxDelay/2 {
			delay = cfg.ReconnectMaxDelay
		} else {
			delay *= 2
		}
	}
}
func (r *Relay) connectOnce(ctx context.Context, owner uint64, cfg RelayConfig) (time.Time, error) {
	endpoint, err := websocketURL(cfg.BaseURL)
	if err != nil {
		return time.Time{}, err
	}
	dialCtx, cancel := context.WithTimeout(ctx, cfg.RequestTimeout)
	socket, _, err := websocket.Dial(dialCtx, endpoint, &websocket.DialOptions{CompressionMode: websocket.CompressionDisabled})
	cancel()
	if err != nil {
		return time.Time{}, fmt.Errorf("dial phone video: %w", err)
	}
	socket.SetReadLimit(MaxVideoMessageBytes)
	connectionCtx, cancelConnection := context.WithCancel(ctx)
	r.mu.Lock()
	if r.owner != owner || !r.health.Desired || ctx.Err() != nil {
		r.mu.Unlock()
		cancelConnection()
		socket.CloseNow()
		return time.Time{}, nil
	}
	if r.connectionGeneration >= maxProtocolGeneration {
		r.connectionGeneration = 1
	} else {
		r.connectionGeneration++
	}
	c := &connection{socket: socket, generation: r.connectionGeneration, ctx: connectionCtx, cancel: cancelConnection, writer: make(chan struct{}, 1), probes: make(map[string]int64)}
	c.writer <- struct{}{}
	r.conn = c
	r.health.Connected = true
	r.health.LastError = ""
	r.health.LastSeenAt = time.Now().UTC().Format(time.RFC3339)
	r.mu.Unlock()
	at := time.Now()
	activity := make(chan struct{}, 1)
	results := make(chan error, 2)
	var loops sync.WaitGroup
	loops.Add(2)
	go func() { defer loops.Done(); results <- r.read(c, activity) }()
	go func() { defer loops.Done(); results <- r.liveness(c, activity) }()
	select {
	case <-ctx.Done():
		err = ctx.Err()
	case err = <-results:
	}
	cancelConnection()
	socket.CloseNow()
	loops.Wait()
	r.mu.Lock()
	current := r.conn == c
	if current {
		r.conn = nil
		r.health.Connected = false
	}
	disconnected := r.onDisconnect
	r.mu.Unlock()
	if current && disconnected != nil {
		disconnected(err)
	}
	return at, err
}
func (r *Relay) read(c *connection, activity chan<- struct{}) error {
	for {
		kind, raw, err := c.socket.Read(c.ctx)
		if err != nil {
			return err
		}
		r.mu.Lock()
		if r.conn != c {
			r.mu.Unlock()
			return nil
		}
		r.health.LastSeenAt = time.Now().UTC().Format(time.RFC3339)
		if kind == websocket.MessageText && bytes.Contains(raw, []byte(`"type":"config"`)) {
			r.health.LastConfig = string(raw)
		}
		r.mu.Unlock()
		select {
		case activity <- struct{}{}:
		default:
		}
		message := Message{ConnectionGeneration: c.generation}
		if kind == websocket.MessageText {
			var value map[string]any
			if json.Unmarshal(raw, &value) == nil && value["type"] == "clock_probe_result" {
				if clock := consumeProbe(c, raw, time.Now().UnixMicro()); clock != nil {
					message.ClockProbe = clock
				} else {
					continue
				}
			} else {
				message.Text = raw
			}
		} else if kind == websocket.MessageBinary {
			message.Binary = raw
		} else {
			continue
		}
		r.emit(message)
	}
}
func (r *Relay) liveness(c *connection, activity <-chan struct{}) error {
	if err := r.clockProbe(c); err != nil {
		return err
	}
	clock := time.NewTicker(2 * time.Second)
	defer clock.Stop()
	idle := time.NewTimer(4 * time.Second)
	defer idle.Stop()
	for {
		select {
		case <-c.ctx.Done():
			return c.ctx.Err()
		case <-activity:
			idle.Reset(4 * time.Second)
		case <-clock.C:
			if err := r.clockProbe(c); err != nil {
				return err
			}
		case <-idle.C:
			ctx, cancel := context.WithTimeout(c.ctx, 3*time.Second)
			err := c.socket.Ping(ctx)
			cancel()
			if err != nil {
				return fmt.Errorf("phone media liveness: %w", err)
			}
			idle.Reset(4 * time.Second)
		}
	}
}
func lockWriter(ctx context.Context, c *connection) error {
	select {
	case <-ctx.Done():
		return ctx.Err()
	case <-c.ctx.Done():
		return errors.New("phone media socket retired")
	case <-c.writer:
		if c.ctx.Err() != nil {
			c.writer <- struct{}{}
			return errors.New("phone media socket retired")
		}
		return nil
	}
}
func (r *Relay) clockProbe(c *connection) error {
	ctx, cancel := context.WithTimeout(c.ctx, 3*time.Second)
	defer cancel()
	if err := lockWriter(ctx, c); err != nil {
		return err
	}
	defer func() { c.writer <- struct{}{} }()
	t0 := time.Now().UnixMicro()
	r.mu.Lock()
	if r.conn != c {
		r.mu.Unlock()
		return errors.New("phone media socket retired")
	}
	r.probeCounter++
	id := fmt.Sprintf("p-%016x", r.probeCounter)
	r.mu.Unlock()
	c.mu.Lock()
	if len(c.probes) >= 4 {
		clear(c.probes)
	}
	c.probes[id] = t0
	c.mu.Unlock()
	raw, _ := json.Marshal(map[string]any{"type": "clock_probe", "probeId": id, "serverSendUnixMicros": t0})
	if err := c.socket.Write(ctx, websocket.MessageText, raw); err != nil {
		c.mu.Lock()
		delete(c.probes, id)
		c.mu.Unlock()
		return err
	}
	return nil
}
func (r *Relay) SendCaptureDemand(ctx context.Context, epoch uint64) (CaptureDemandReceipt, error) {
	if epoch == 0 || epoch > maxProtocolGeneration {
		return CaptureDemandReceipt{}, errors.New("capture demand stream epoch is invalid")
	}
	r.mu.Lock()
	c := r.conn
	r.mu.Unlock()
	if c == nil {
		return CaptureDemandReceipt{}, errors.New("phone media socket is not current")
	}
	ctx, cancel := context.WithTimeout(ctx, CaptureDemandTTL)
	defer cancel()
	if err := lockWriter(ctx, c); err != nil {
		return CaptureDemandReceipt{}, err
	}
	defer func() { c.writer <- struct{}{} }()
	r.mu.Lock()
	if r.conn != c || !r.health.Desired {
		r.mu.Unlock()
		return CaptureDemandReceipt{}, errors.New("phone media socket is not current")
	}
	r.mu.Unlock()
	c.mu.Lock()
	if c.capture >= maxProtocolGeneration {
		c.mu.Unlock()
		return CaptureDemandReceipt{}, errors.New("capture demand generation exhausted")
	}
	c.capture++
	generation := c.capture
	c.mu.Unlock()
	raw, _ := json.Marshal(map[string]any{"type": "capture_demand", "version": 1, "streamEpoch": epoch, "generation": generation, "ttlMillis": 2500})
	at := time.Now()
	if err := c.socket.Write(ctx, websocket.MessageText, raw); err != nil {
		return CaptureDemandReceipt{}, err
	}
	r.mu.Lock()
	current := r.conn == c && r.health.Desired
	r.mu.Unlock()
	if !current {
		return CaptureDemandReceipt{}, errors.New("phone media socket changed during capture demand")
	}
	return CaptureDemandReceipt{epoch, generation, c.generation, at, at.Add(CaptureDemandTTL)}, nil
}
func (r *Relay) ControlCodeHandoff(ctx context.Context, epoch, generation uint64) error {
	r.mu.Lock()
	c := r.conn
	r.mu.Unlock()
	if c == nil || c.generation != generation {
		return errors.New("phone media socket changed")
	}
	ctx, cancel := context.WithTimeout(ctx, 3*time.Second)
	defer cancel()
	if err := lockWriter(ctx, c); err != nil {
		return err
	}
	defer func() { c.writer <- struct{}{} }()
	raw, _ := json.Marshal(map[string]any{"type": "control_code_handoff", "version": 1, "streamEpoch": strconv.FormatUint(epoch, 10)})
	return c.socket.Write(ctx, websocket.MessageText, raw)
}
func consumeProbe(c *connection, raw []byte, received int64) *ClockProbeResult {
	d := json.NewDecoder(bytes.NewReader(raw))
	token, err := d.Token()
	if err != nil || token != json.Delim('{') {
		return nil
	}
	fields := map[string]json.RawMessage{}
	for d.More() {
		key, err := d.Token()
		if err != nil {
			return nil
		}
		name, ok := key.(string)
		if !ok {
			return nil
		}
		switch name {
		case "type", "probeId", "serverSendUnixMicros", "phoneReceiveUptimeMicros", "phoneSendUptimeMicros":
		default:
			return nil
		}
		if _, exists := fields[name]; exists {
			return nil
		}
		var value json.RawMessage
		if d.Decode(&value) != nil || bytes.Equal(value, []byte("null")) {
			return nil
		}
		fields[name] = value
	}
	if _, err = d.Token(); err != nil || len(fields) != 5 {
		return nil
	}
	var extra any
	if d.Decode(&extra) != io.EOF {
		return nil
	}
	var kind, id string
	var t0, t1, t2 int64
	if json.Unmarshal(fields["type"], &kind) != nil || json.Unmarshal(fields["probeId"], &id) != nil || json.Unmarshal(fields["serverSendUnixMicros"], &t0) != nil || json.Unmarshal(fields["phoneReceiveUptimeMicros"], &t1) != nil || json.Unmarshal(fields["phoneSendUptimeMicros"], &t2) != nil || kind != "clock_probe_result" || !validProbeID(id) || t0 <= 0 || t1 <= 0 || t2 < t1 {
		return nil
	}
	c.mu.Lock()
	want, ok := c.probes[id]
	delete(c.probes, id)
	c.mu.Unlock()
	if !ok || want != t0 {
		return nil
	}
	return &ClockProbeResult{t0, t1, t2, received}
}
func validProbeID(id string) bool {
	if len(id) == 0 || len(id) > 64 {
		return false
	}
	for _, b := range []byte(id) {
		if !(b >= 'a' && b <= 'z' || b >= 'A' && b <= 'Z' || b >= '0' && b <= '9' || strings.ContainsRune("._:-", rune(b))) {
			return false
		}
	}
	return true
}
func websocketURL(base string) (string, error) {
	if strings.TrimSpace(base) == "" {
		return "", errors.New("phone base URL is empty")
	}
	u, err := url.Parse(strings.TrimRight(base, "/"))
	if err != nil {
		return "", err
	}
	switch u.Scheme {
	case "http", "ws":
		u.Scheme = "ws"
	case "https", "wss":
		u.Scheme = "wss"
	default:
		return "", errors.New("unsupported phone base URL scheme")
	}
	u.Path = strings.TrimRight(u.Path, "/") + "/api/v1/stream"
	u.RawQuery = ""
	return u.String(), nil
}
