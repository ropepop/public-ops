package web

import (
	"encoding/binary"
	"encoding/json"
	"testing"
	"time"
)

func mediaFrame(epoch, sequence uint64) []byte {
	now := uint64(nowUS())
	raw := []byte{'T', 'S', 'F', '3', 1}
	for _, v := range []uint64{epoch, sequence, 1, 1, now - 50000, now - 40000, now - 30000, now - 20000, now - 10000, 1, 1000} {
		raw = binary.BigEndian.AppendUint64(raw, v)
	}
	return append(raw, 0, 0, 0, 1, 0x65, 0x88)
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
func TestSlowViewerLatestPictureAndActualReceipt(t *testing.T) {
	q := newVideoQueue()
	config, _ := json.Marshal(canonicalConfig(10, 100000))
	mustMedia(t, q.enqueueConfig(config, nil, nil))
	mustMedia(t, q.configWritten(mediaControl(t, &q)))
	mustMedia(t, q.useful(10))
	mustMedia(t, q.enqueueFrame(mediaFrame(10, 1)))
	first := mediaPicture(t, &q)
	mustMedia(t, q.feedback(mediaFeedback(10, 1, 1, 0)).released)
	mustMedia(t, q.useful(10))
	mustMedia(t, q.streamingUntil.IsZero())
	q.frameWritten(first, time.Now())
	mustMedia(t, q.streamingUntil.Equal(first.expiresAt()) && q.streamingUntil.Before(time.Now().Add(4*time.Second)))
	mustMedia(t, q.receiptDeadline.IsZero())
	mustMedia(t, !q.feedback(mediaFeedback(10, 1, 99, 99)).presented)
	mustMedia(t, q.enqueueFrame(mediaFrame(10, 2)))
	second := mediaPicture(t, &q)
	q.frameWritten(second, time.Now())
	mustMedia(t, q.enqueueFrame(mediaFrame(10, 3)))
	mustMedia(t, q.enqueueFrame(mediaFrame(10, 4)))
	mustMedia(t, q.nextItem() == nil)
	mustMedia(t, !q.feedback(mediaFeedback(10, 2, 2, 2)).released)
	mustMedia(t, q.feedback(mediaFeedback(10, 1, 2, 2)).released)
	latest := mediaPicture(t, &q)
	mustMedia(t, latest.meta.sequence == 4)
	q.frameWritten(latest, time.Now())
	mustMedia(t, !q.feedback(mediaFeedback(10, 1, 3, 3)).presented)
	mustMedia(t, q.expireReceipt(time.Now().Add(4*time.Second)))
	mustMedia(t, q.closeReason == "receipt_timeout" && q.streamingUntil.IsZero())
	mustMedia(t, !q.enqueueFrame(mediaFrame(10, 5)))
}
func TestConfigReplacementFencesCompletionsAndFreshness(t *testing.T) {
	q := newVideoQueue()
	config, _ := json.Marshal(canonicalConfig(10, 100000))
	q.enqueueConfig(config, nil, nil)
	first := mediaControl(t, &q)
	q.configWritten(first)
	clockAt := time.Now()
	probe := func(generation uint64, id string, at time.Time) []byte {
		raw, _ := json.Marshal(map[string]any{"type": "clock_probe", "version": 1, "probeId": id,
			"configGeneration": generation, "clientSendUnixMicros": clockAt.UnixMicro()})
		return q.clockResponse(raw, at.UnixMicro(), at)
	}
	mustMedia(t, len(probe(1, "generation-one-first", clockAt)) > 0)
	mustMedia(t, len(probe(1, "generation-one-throttled", clockAt.Add(100*time.Millisecond))) == 0)
	q.enqueueFrame(mediaFrame(10, 1))
	old := mediaPicture(t, &q)
	q.frameWritten(old, time.Now())
	mustMedia(t, !q.streamingUntil.IsZero())
	expected := uint64(1)
	q.enqueueConfig(config, nil, &expected)
	mustMedia(t, q.streamingUntil.IsZero())
	q.frameWritten(old, time.Now())
	mustMedia(t, q.writtenSequence == 0 && q.streamingUntil.IsZero() && q.receiptDeadline.IsZero())
	mustMedia(t, !q.configWritten(first) && !q.enqueueConfig(config, nil, &expected))
	mustMedia(t, q.configWritten(mediaControl(t, &q)))
	mustMedia(t, len(probe(1, "generation-one-retired", clockAt.Add(125*time.Millisecond))) == 0)
	if len(probe(2, "generation-two-first", clockAt.Add(150*time.Millisecond))) == 0 {
		t.Fatal("the replacement generation must accept its first clock probe immediately")
	}
	mustMedia(t, len(probe(2, "generation-two-throttled", clockAt.Add(200*time.Millisecond))) == 0)
	mustMedia(t, len(probe(2, "generation-two-next", clockAt.Add(400*time.Millisecond))) > 0)
	mustMedia(t, !q.feedback(mediaFeedback(10, 1, 1, 1)).released)
	stale := mediaFrame(10, 2)
	binary.BigEndian.PutUint64(stale[37:45], uint64(nowUS()-3100000))
	mustMedia(t, !q.enqueueFrame(stale))
	future := mediaFrame(10, 3)
	binary.BigEndian.PutUint64(future[37:45], uint64(nowUS()+300000))
	mustMedia(t, !q.enqueueFrame(future))
}
func TestExactCandidateUsesReceiptCreditAndCannotExtendDeadline(t *testing.T) {
	q := newVideoQueue()
	config := canonicalConfig(10, 100000)
	config["controlCodeHandoffVersion"] = 1
	raw, _ := json.Marshal(config)
	q.enqueueConfig(raw, nil, nil)
	q.configWritten(mediaControl(t, &q))
	mustMedia(t, q.armRequest("request-a", 1))
	mediaControl(t, &q)
	q.enqueueFrame(mediaFrame(10, 1))
	q.frameWritten(mediaPicture(t, &q), time.Now())
	deadline := time.Now().UnixMilli() + 10000
	candidate := func(sequence uint64, at int64) Candidate {
		return Candidate{requestID: "request-a", epoch: 10, sequence: sequence, ackDeadlineMS: at}
	}
	mustMedia(t, q.enqueueCandidate(mediaFrame(10, 2), candidate(2, deadline)))
	mustMedia(t, !q.enqueueFrame(mediaFrame(10, 3)) && q.nextItem() == nil)
	mustMedia(t, q.enqueueCandidate(mediaFrame(10, 4), candidate(4, deadline+10000)))
	mustMedia(t, q.feedback(mediaFeedback(10, 1, 1, 1)).released)
	result := mediaPicture(t, &q)
	mustMedia(t, result.meta.sequence == 4 && result.candidate.ackDeadlineMS == deadline)
	mustMedia(t, !q.enqueueCandidate(mediaFrame(10, 5), candidate(5, deadline)))
	q.frameWritten(result, time.Now())
	mustMedia(t, !q.enqueueCandidate(mediaFrame(10, 4), candidate(4, deadline)))
	value, _ := decodeJSON(mediaFeedback(10, 1, 4, 4))
	object(value)["visibility"] = "hidden"
	raw, _ = json.Marshal(value)
	q.feedback(raw)
	mustMedia(t, !q.armed("request-a") && !q.enqueueCandidate(mediaFrame(10, 6), candidate(6, deadline)))
}
func TestConfigReplacementCancelsCandidateTransportOnly(t *testing.T) {
	for _, candidate := range []bool{false, true} {
		q := newVideoQueue()
		config := canonicalConfig(10, 100000)
		config["controlCodeHandoffVersion"] = 1
		raw, _ := json.Marshal(config)
		q.enqueueConfig(raw, nil, nil)
		q.configWritten(mediaControl(t, &q))
		if candidate {
			q.armRequest("request", 1)
			mediaControl(t, &q)
			q.enqueueCandidate(mediaFrame(10, 1), Candidate{requestID: "request", epoch: 10, sequence: 1, ackDeadlineMS: time.Now().UnixMilli() + 10000})
		} else {
			q.enqueueFrame(mediaFrame(10, 1))
		}
		writing := mediaPicture(t, &q)
		client := &Client{video: q, wake: make(chan struct{}, 1), done: make(chan struct{})}
		raw, _ = json.Marshal(canonicalConfig(11, 100001))
		client.config(raw, nil, nil)
		closed := false
		select {
		case <-client.done:
			closed = true
		default:
		}
		mustMedia(t, closed == candidate && writing.meta.epoch == 10)
	}
}
