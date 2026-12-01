package web

import (
	"sync"
	"sync/atomic"

	"github.com/coder/websocket"
)

type Client struct {
	id, email, sessionID, trialPage string
	trial                           *TrialMeter
	videoMu                         sync.Mutex
	video                           VideoQueue
	wake                            chan struct{}
	done                            chan struct{}
	closeOnce                       sync.Once
	presented                       atomic.Bool
	startupTrace                    string
	logMu                           sync.Mutex
	logRate                         Rate
	openingLogged                   atomic.Bool
	socket                          *websocket.Conn
	writer                          chan struct{}
}

func (c *Client) signal() {
	select {
	case c.wake <- struct{}{}:
	default:
	}
}
func (c *Client) text(raw []byte) {
	c.videoMu.Lock()
	ok := c.video.enqueueText(raw)
	c.videoMu.Unlock()
	if ok {
		c.signal()
	}
}
func (c *Client) seedVideo(raw []byte, frame *Frame, sliderMark sliderFrameMark) {
	// A live phone update may have already configured this client.
	var initialGeneration uint64
	c.config(raw, frame, sliderMark, &initialGeneration)
}
func (c *Client) config(raw []byte, frame *Frame, sliderMark sliderFrameMark, expected *uint64) {
	c.videoMu.Lock()
	c.video.publicSliderRevisionOnly = c.trial != nil
	writing := c.video.handoffInflight()
	ok := c.video.enqueueConfig(raw, frame, sliderMark, expected)
	c.videoMu.Unlock()
	if ok {
		if writing {
			c.close("handoff_config_changed")
		} else {
			c.signal()
		}
	}
}
func (c *Client) frame(frame *Frame, sliderMark sliderFrameMark) {
	c.videoMu.Lock()
	ok := c.video.ready && c.video.enqueueFrame(frame, sliderMark)
	c.videoMu.Unlock()
	if ok {
		c.signal()
	}
}
func (c *Client) close(reason string) {
	c.videoMu.Lock()
	if !c.video.closed {
		c.video.close(reason)
	}
	c.videoMu.Unlock()
	c.closeOnce.Do(func() { close(c.done) })
	c.signal()
}
