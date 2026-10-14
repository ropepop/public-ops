package chatanalyzer

import (
	"bufio"
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"os"
	"os/exec"
	"sort"
	"strconv"
	"strings"
	"time"

	"satiksmebot/internal/config"
	"satiksmebot/internal/jsoncompat"
	"satiksmebot/internal/model"
	"satiksmebot/internal/store"
)

const adapterResponseTimeout = 180 * time.Second
const adapterResponseLimit = 4 << 20

type collectedMessage struct {
	ID               int64  `json:"id"`
	Date             int64  `json:"date"`
	SenderID         int64  `json:"senderId"`
	ReplyToMessageID int64  `json:"replyToMessageId"`
	Text             string `json:"text"`
}

type Collection struct {
	Messages             []store.ChatAnalyzerMessage `json:"messages"`
	CheckpointMessageIDs map[string]int64            `json:"checkpointMessageIds"`
	SkippedStale         int64                       `json:"skippedStale"`
}

type adapterTransport struct {
	child  *exec.Cmd
	input  *os.File
	output *os.File
	reader *bufio.Reader
	wait   chan error
}

type Collector struct {
	Options    config.Config
	Executable string
	transport  *adapterTransport
}

func boundedHistoryLimit(limit int) int {
	if limit <= 0 {
		return 25
	}
	return min(limit, 100)
}

func peerDescriptor(raw string) (map[string]any, error) {
	raw = strings.TrimSpace(raw)
	lower := strings.ToLower(raw)
	integer := func(value, message string) (int64, error) {
		number, err := strconv.ParseInt(strings.TrimSpace(value), 10, 64)
		if err != nil || number == 0 {
			return 0, errors.New(message)
		}
		return number, nil
	}
	abs := func(number int64) int64 {
		if number < 0 {
			return -number
		}
		return number
	}
	if strings.HasPrefix(lower, "chat:") {
		id, err := integer(raw[5:], "invalid Telegram chat descriptor")
		return map[string]any{"kind": "chat", "id": abs(id)}, err
	}
	if strings.HasPrefix(lower, "channel:") {
		parts := strings.Split(raw, ":")
		if len(parts) != 3 {
			return nil, errors.New("channel descriptor must be channel:<id>:<accessHash>")
		}
		id, err := integer(parts[1], "invalid Telegram channel id")
		if err != nil {
			return nil, err
		}
		hash, err := integer(parts[2], "invalid Telegram channel access hash")
		return map[string]any{"kind": "channel", "id": abs(id), "accessHash": hash}, err
	}
	if strings.HasPrefix(raw, "@") || strings.Contains(lower, "t.me/") {
		for _, prefix := range []string{"https://t.me/", "http://t.me/", "t.me/", "@"} {
			raw = strings.TrimPrefix(raw, prefix)
		}
		username := strings.Trim(raw, "/")
		if username == "" {
			return nil, errors.New("telegram username is empty")
		}
		return map[string]any{"kind": "username", "username": username}, nil
	}
	id, err := integer(raw, "unsupported Telegram chat descriptor")
	if err != nil {
		return nil, err
	}
	if id < -1000000000000 {
		return nil, errors.New("telegram supergroup/channel numeric ids need channel:<id>:<accessHash> from the session setup command")
	}
	return map[string]any{"kind": "chat", "id": abs(id)}, nil
}

func (c *Collector) request(ctx context.Context, payload any) (map[string]json.RawMessage, error) {
	t := c.transport
	if t == nil {
		return nil, errors.New("Telegram adapter unavailable")
	}
	if ctx.Err() != nil {
		return nil, errors.New("context canceled")
	}
	ctx, cancel := context.WithTimeout(ctx, adapterResponseTimeout)
	defer cancel()
	// Interrupt blocked private pipes; collection failure drops the whole child.
	stop := context.AfterFunc(ctx, func() { t.input.Close(); t.output.Close() })
	defer stop()
	failure := func(err error) (map[string]json.RawMessage, error) {
		if errors.Is(ctx.Err(), context.DeadlineExceeded) {
			return nil, errors.New("Telegram adapter response deadline exceeded")
		}
		if ctx.Err() != nil {
			return nil, errors.New("context canceled")
		}
		return nil, err
	}
	if err := json.NewEncoder(t.input).Encode(payload); err != nil {
		return failure(err)
	}
	var raw []byte
	for {
		part, err := t.reader.ReadSlice('\n')
		if len(raw)+len(part) > adapterResponseLimit {
			return nil, errors.New("Telegram adapter disconnected or response exceeded limit")
		}
		raw = append(raw, part...)
		if err == bufio.ErrBufferFull {
			continue
		}
		if err != nil {
			if len(raw) == 0 || raw[len(raw)-1] != '\n' {
				err = errors.New("Telegram adapter disconnected or response exceeded limit")
			}
			return failure(err)
		}
		break
	}
	var value map[string]json.RawMessage
	if err := jsoncompat.Decode(raw, &value); err != nil {
		return nil, err
	}
	if _, found := value["error"]; found {
		var code string
		json.Unmarshal(value["code"], &code)
		message := "Telegram collection failed"
		switch code {
		case "session_unauthorized":
			message = "Telegram account session is not authorized"
		case "timeout":
			message = "Telegram collection timeout"
		case "canceled":
			message = "context canceled"
		}
		return nil, errors.New(message)
	}
	if ctx.Err() != nil {
		return failure(ctx.Err())
	}
	return value, nil
}

func startAdapter(executable string) (*adapterTransport, error) {
	child := exec.Command(executable)
	child.Env = []string{}
	for _, name := range []string{"PATH", "HOME", "TZ"} {
		if value, found := os.LookupEnv(name); found {
			child.Env = append(child.Env, name+"="+value)
		}
	}
	input, err := child.StdinPipe()
	if err != nil {
		return nil, err
	}
	output, err := child.StdoutPipe()
	if err != nil {
		input.Close()
		return nil, err
	}
	if err := child.Start(); err != nil {
		input.Close()
		output.Close()
		return nil, fmt.Errorf("start Telegram adapter: %w", err)
	}
	t := &adapterTransport{child: child, input: input.(*os.File), output: output.(*os.File), reader: bufio.NewReader(output), wait: make(chan error, 1)}
	return t, nil
}

func (c *Collector) start(ctx context.Context) error {
	if c.transport != nil {
		return nil
	}
	t, err := startAdapter(c.Executable)
	if err != nil {
		return err
	}
	c.transport = t
	peer, inputError := peerDescriptor(c.Options.SatiksmeChatAnalyzerChatID)
	descriptorError := ""
	if inputError != nil {
		peer = map[string]any{"kind": "invalid"}
		descriptorError = inputError.Error()
	}
	value, err := c.request(ctx, map[string]any{"operation": "configure", "apiId": c.Options.SatiksmeChatAnalyzerAPIID, "apiHash": c.Options.SatiksmeChatAnalyzerAPIHash, "sessionFile": c.Options.SatiksmeChatAnalyzerSessionFile, "chatId": c.Options.SatiksmeChatAnalyzerChatID, "peer": peer, "inputError": descriptorError})
	if err != nil {
		return err
	}
	var configured bool
	json.Unmarshal(value["configured"], &configured)
	if !configured {
		return errors.New("Telegram adapter configuration rejected")
	}
	return nil
}

func (c *Collector) history(ctx context.Context, minID int64, limit int) ([]collectedMessage, error) {
	value, err := c.request(ctx, map[string]any{"operation": "history", "minId": minID, "limit": boundedHistoryLimit(limit)})
	if err != nil {
		return nil, err
	}
	raw, found := value["messages"]
	if !found {
		return nil, errors.New("Telegram history response missing messages")
	}
	var items []json.RawMessage
	if err := jsoncompat.Decode(raw, &items); err != nil {
		return nil, err
	}
	if bytes.Equal(bytes.TrimSpace(raw), []byte("null")) {
		return nil, errors.New("invalid Telegram history messages")
	}
	result := make([]collectedMessage, 0, len(items))
	for _, item := range items {
		var fields map[string]json.RawMessage
		if err := jsoncompat.Decode(item, &fields); err != nil || fields == nil {
			return nil, errors.New("invalid Telegram history message")
		}
		var message collectedMessage
		for _, field := range []struct {
			name   string
			target any
		}{
			{"id", &message.ID}, {"date", &message.Date}, {"senderId", &message.SenderID}, {"replyToMessageId", &message.ReplyToMessageID}, {"text", &message.Text},
		} {
			raw, found := fields[field.name]
			if !found {
				continue
			}
			if bytes.Equal(bytes.TrimSpace(raw), []byte("null")) {
				return nil, errors.New("invalid Telegram history message field")
			}
			if err := json.Unmarshal(raw, field.target); err != nil {
				return nil, err
			}
		}
		result = append(result, message)
	}
	return result, nil
}

func (c *Collector) Collect(ctx context.Context, db *store.SpacetimeStore, now time.Time) (Collection, error) {
	result, err := c.collect(ctx, db, now)
	if err != nil {
		c.Shutdown()
		return Collection{}, err
	}
	return result, nil
}

func (c *Collector) collect(ctx context.Context, db *store.SpacetimeStore, now time.Time) (Collection, error) {
	result := Collection{Messages: []store.ChatAnalyzerMessage{}, CheckpointMessageIDs: map[string]int64{}}
	if err := c.start(ctx); err != nil {
		return result, err
	}
	value, err := c.request(ctx, map[string]string{"operation": "start"})
	if err != nil {
		return result, err
	}
	var peer map[string]json.RawMessage
	if err := jsoncompat.Decode(value["peer"], &peer); err != nil {
		return result, errors.New("Telegram adapter did not resolve checkpoint identity")
	}
	var kind string
	var id int64
	if json.Unmarshal(peer["kind"], &kind) != nil || kind != "chat" && kind != "channel" || json.Unmarshal(peer["id"], &id) != nil || bytes.Equal(bytes.TrimSpace(peer["id"]), []byte("null")) {
		return result, errors.New("Telegram adapter did not resolve checkpoint identity")
	}
	chat := kind + ":" + strconv.FormatInt(id, 10)
	cursor, found, err := db.GetChatAnalyzerCheckpoint(ctx, chat)
	if err != nil {
		return result, err
	}
	limit, pages := c.Options.SatiksmeChatAnalyzerCollectionPageSize, 4
	if !found {
		limit, pages = 1, 1
	}
	for page := 0; page < pages; page++ {
		rows, err := c.history(ctx, cursor, limit)
		if err != nil {
			return Collection{}, err
		}
		next, fresh := cursor, false
		for _, msg := range rows {
			if msg.ID <= cursor {
				continue
			}
			next = max(next, msg.ID)
			if !found || strings.TrimSpace(msg.Text) == "" {
				continue
			}
			date := now
			if msg.Date > 0 {
				date = time.Unix(msg.Date, 0).UTC()
			}
			if date.Before(now.Add(-c.Options.SatiksmeChatAnalyzerMaxMessageAge)) {
				result.SkippedStale++
				continue
			}
			fresh = true
			result.Messages = append(result.Messages, store.ChatAnalyzerMessage{ID: chat + ":" + strconv.FormatInt(msg.ID, 10), ChatID: chat, MessageID: msg.ID, SenderID: msg.SenderID, SenderStableID: model.TelegramStableID(msg.SenderID), SenderNickname: model.GenericNickname(max(msg.SenderID, 0)), Text: msg.Text, MessageDate: date, ReceivedAt: now, ReplyToMessageID: msg.ReplyToMessageID, Status: "pending"})
		}
		if next > cursor {
			result.CheckpointMessageIDs[chat] = next
		}
		if fresh || next <= cursor {
			break
		}
		cursor = next
		if page+1 < pages {
			timer := time.NewTimer(250 * time.Millisecond)
			select {
			case <-ctx.Done():
				timer.Stop()
				return Collection{}, errors.New("context canceled")
			case <-timer.C:
			}
		}
	}
	sort.SliceStable(result.Messages, func(i, j int) bool { return result.Messages[i].MessageID < result.Messages[j].MessageID })
	end, err := c.request(ctx, map[string]string{"operation": "finish"})
	if err != nil {
		return Collection{}, err
	}
	var finished bool
	json.Unmarshal(end["finished"], &finished)
	if !finished {
		return Collection{}, errors.New("Telegram adapter did not finish collection")
	}
	return result, nil
}

func (c *Collector) Shutdown() {
	t := c.transport
	c.transport = nil
	shutdownAdapter(t)
}

func shutdownAdapter(t *adapterTransport) {
	if t == nil {
		return
	}
	t.input.Close()
	go func() { t.wait <- t.child.Wait() }()
	timer := time.NewTimer(5 * time.Second)
	defer timer.Stop()
	select {
	case <-t.wait:
	case <-timer.C:
		t.child.Process.Kill()
		<-t.wait
	}
	t.output.Close()
}
