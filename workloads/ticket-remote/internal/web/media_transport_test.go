package web

import (
	"context"
	"encoding/binary"
	"encoding/json"
	"net/http"
	"net/http/httptest"
	"testing"
	"time"

	"github.com/coder/websocket"
	"github.com/exampleowner/ops/workloads/ticket-remote/internal/phone"
)

func mediaFrame(epoch, sequence uint64) []byte {
	now := uint64(nowUS())
	raw := []byte{'T', 'S', 'F', '3', 1}
	for _, v := range []uint64{epoch, sequence, 1, 1, now - 50000, now - 40000, now - 30000, now - 20000, now - 10000, 1, 1000} {
		raw = binary.BigEndian.AppendUint64(raw, v)
	}
	return append(raw, 0, 0, 0, 1, 0x65, 0x88)
}
func TestViewersShareTheCalibratedPictureAndKeepTheirOwnReceipts(t *testing.T) {
	now := nowUS()
	config, _ := json.Marshal(canonicalConfig(10, 100000))
	hub := Hub{epoch: 10, valid: true, configRaw: config, clockBounded: true, clockAt: now,
		clockGeneration: 7, clockOffset: 2000, uncertainty: 100}
	input := mediaFrame(10, 1)
	captured := parseFrame(input).stages[0]
	first := hub.forward(input, now)
	mustMedia(t, first != nil && &first.data[0] == &input[0])
	wire := parseFrame(first.data)
	mustMedia(t, wire.stages == first.stages && wire.stages[0] == captured+2000 &&
		wire.calibration == first.calibration && wire.uncertainty == first.uncertainty)
	live, joining := newVideoQueue(), newVideoQueue()
	mustMedia(t, live.enqueueConfig(config, nil, sliderFrameMark{}, nil))
	mustMedia(t, live.configWritten(mediaControl(t, &live)) && live.enqueueFrame(first, sliderFrameMark{}))
	_, cached, mark := hub.warmStart(now)
	mustMedia(t, cached == first && joining.enqueueConfig(config, cached, mark, nil))
	mustMedia(t, joining.configWritten(mediaControl(t, &joining)))
	slow := mediaPicture(t, &joining)
	delivered := mediaPicture(t, &live)
	mustMedia(t, slow.Frame == first && delivered.Frame == first && slow != delivered)
	live.frameWritten(delivered, time.Now())
	mustMedia(t, live.feedback(mediaFeedback(10, 1, 1, 1)).presented && joining.presented == 0)
	next := hub.forward(mediaFrame(10, 2), nowUS())
	mustMedia(t, next != nil && next != first && live.enqueueFrame(next, sliderFrameMark{}))
	mustMedia(t, hub.lastFrame == next && live.pending.Frame == next && slow.sequence == 1 && parseFrame(slow.data).sequence == 1)
}

func TestViewerOpeningKeepsNewerConfigurationAndPicture(t *testing.T) {
	client := &Client{video: newVideoQueue()}
	cached, _ := json.Marshal(canonicalConfig(10, 100000))
	live, _ := json.Marshal(canonicalConfig(11, 101000))
	client.config(live, parseFrame(mediaFrame(11, 2)), sliderFrameMark{}, nil)
	client.seedVideo(cached, parseFrame(mediaFrame(10, 1)), sliderFrameMark{})

	config := mediaControl(t, &client.video)
	if config.epoch != 11 {
		t.Fatalf("opening sent cached epoch %d over live epoch 11", config.epoch)
	}
	picture := mediaPicture(t, &client.video)
	if picture.epoch != 11 || picture.sequence != 2 {
		t.Fatalf("opening sent picture %d:%d, want 11:2", picture.epoch, picture.sequence)
	}
}

func TestQueuedViewerConfigWakesPhoneBeforeBrowserWrite(t *testing.T) {
	ctx, cancel := context.WithTimeout(context.Background(), 3*time.Second)
	defer cancel()
	const epoch = 10
	requests := make(chan uint64, 2)
	server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, req *http.Request) {
		socket, err := websocket.Accept(w, req, nil)
		if err != nil {
			return
		}
		defer socket.CloseNow()
		config, _ := json.Marshal(canonicalConfig(epoch, 100000))
		if err := socket.Write(ctx, websocket.MessageText, config); err != nil {
			return
		}
		for {
			_, raw, err := socket.Read(ctx)
			if err != nil {
				return
			}
			msg, _ := decodeJSON(raw)
			if command := object(msg); text(command, "type") == "capture_demand" {
				got, _ := uintValue(command["streamEpoch"])
				select {
				case requests <- got:
				case <-ctx.Done():
					return
				}
			}
		}
	}))
	defer server.Close()
	relay := phone.NewRelay(phone.RelayConfig{
		BaseURL: server.URL, RequestTimeout: time.Second,
		ReconnectMinDelay: time.Second, ReconnectMaxDelay: time.Second,
	})
	client := &Client{video: newVideoQueue(), done: make(chan struct{})}
	app := &App{relay: relay, clients: map[string]*Client{"viewer": client}}
	run, stop := context.WithCancel(ctx)
	r := &Runtime{app: app, ctx: run, cancel: stop}
	relay.SetHandlers(r.phoneEvent, nil)
	defer func() { r.close(); relay.Wait(ctx) }()
	start := time.Now()
	relay.AddViewer()
	select {
	case got := <-requests:
		if got != epoch {
			t.Fatalf("initial capture used epoch %d, want %d", got, epoch)
		}
		t.Logf("local private dial and first capture demand: %v", time.Since(start))
	case <-time.After(500 * time.Millisecond):
		t.Fatal("phone waited for the browser to write its queued config")
	}
	for range 4 {
		r.requestCapture()
	}
	select {
	case got := <-requests:
		t.Fatalf("queued config issued another demand for epoch %d", got)
	case <-time.After(30 * time.Millisecond):
	}
	client.videoMu.Lock()
	defer client.videoMu.Unlock()
	mustMedia(t, client.video.enqueueFrame(parseFrame(mediaFrame(epoch, 1)), sliderFrameMark{}))
	mustMedia(t, mediaControl(t, &client.video).epoch == epoch)
	mustMedia(t, mediaPicture(t, &client.video).epoch == epoch)
}

func TestPageWarmthFollowsItsOwnDeadline(t *testing.T) {
	ctx, cancel := context.WithCancel(context.Background())
	relay := phone.NewRelay(phone.RelayConfig{})
	r := &Runtime{app: &App{relay: relay}, ctx: ctx, cancel: cancel, leases: map[string]*lease{}, refs: map[string]int{}}
	defer r.close()
	const session, run = "viewer", "ticket.startup.00000000000000000000000000000000"
	// A delayed page cannot grant another thirty seconds after its warm deadline.
	r.openPage(session, run, time.Now().Add(-31*time.Minute))
	if relay.Snapshot().Viewers != 0 {
		t.Fatal("an expired page still kept the phone warm")
	}
	r.openPage(session, run, time.Now())
	trace := r.joinOpening(session, run)
	if trace == "" {
		t.Fatal("socket could not join its page opening")
	}
	r.retainOpening(session, 30*time.Second, "public_open_grace", trace)
	r.releaseOpening(session, trace, true)
	if relay.Snapshot().Viewers != 1 {
		t.Fatal("releasing socket grace also released the page")
	}
	r.quiesce()
	if relay.Snapshot().Viewers != 0 {
		t.Fatal("cold reset retained page warmth")
	}
}

func mediaFeedback(epoch, generation, received, presented uint64) []byte {
	raw, _ := json.Marshal(map[string]any{"type": "stream_feedback", "version": 2, "epoch": epoch, "configGeneration": generation, "receivedSequence": received, "decodedSequence": received, "renderedSequence": received, "presentedSequence": presented, "renderedKeyframeSequence": received, "decoderQueueSize": 0, "renderedVisualAgeMillis": 55, "ageKnown": true, "visibility": "visible"})
	return raw
}
func mustMedia(t *testing.T, ok bool) {
	t.Helper()
	if !ok {
		t.Fatal("current media transport contract failed")
	}
}
func mediaControl(t *testing.T, q *VideoQueue) *Control {
	t.Helper()
	item := q.nextItem()
	if item == nil || item.control == nil {
		t.Fatal("configuration/control must precede picture")
	}
	return item.control
}
func mediaPicture(t *testing.T, q *VideoQueue) *QueuedFrame {
	t.Helper()
	item := q.nextItem()
	if item == nil || item.frame == nil {
		t.Fatal("expected admitted picture")
	}
	return item.frame
}
