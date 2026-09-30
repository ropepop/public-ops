package mtproto

// This adapter owns only gotd's wire protocol and unchanged session storage.
// The native worker owns checkpoints, pagination, queue state and every effect.
import (
	"bufio"
	"context"
	"encoding/json"
	"fmt"
	"io"
	"strings"

	"github.com/gotd/td/telegram"
	"github.com/gotd/td/tg"
)

type adapterCommand struct {
	Operation   string      `json:"operation"`
	APIID       int         `json:"apiId"`
	APIHash     string      `json:"apiHash"`
	SessionFile string      `json:"sessionFile"`
	ChatID      string      `json:"chatId"`
	Peer        adapterPeer `json:"peer"`
	MinID       int         `json:"minId"`
	Limit       int         `json:"limit"`
	SessionData []byte      `json:"sessionData"`
	Value       string      `json:"value"`
	InputError  string      `json:"inputError"`
	ListDialogs bool        `json:"listDialogs"`
}
type adapterPeer struct {
	Kind       string `json:"kind"`
	ID         int64  `json:"id"`
	AccessHash int64  `json:"accessHash"`
	Username   string `json:"username"`
}
type adapterMessage struct {
	ID               int    `json:"id"`
	Date             int    `json:"date"`
	SenderID         int64  `json:"senderId"`
	ReplyToMessageID int64  `json:"replyToMessageId"`
	Text             string `json:"text"`
}

// RunMTProtoAdapter speaks private NDJSON over inherited pipes. Secrets never
// appear in arguments, responses or logs. EOF cancels an in-flight request.
func RunMTProtoAdapter(ctx context.Context, input io.Reader, output io.Writer) error {
	ctx, cancel := context.WithCancel(ctx)
	defer cancel()
	commands := make(chan adapterCommand)
	go func() {
		defer cancel()
		defer close(commands)
		scanner := bufio.NewScanner(input)
		scanner.Buffer(make([]byte, 4096), 1<<20)
		for scanner.Scan() {
			var command adapterCommand
			if json.Unmarshal(scanner.Bytes(), &command) != nil {
				return
			}
			select {
			case commands <- command:
			case <-ctx.Done():
				return
			}
		}
	}()
	receive := func(ctx context.Context) (adapterCommand, bool) {
		select {
		case command, ok := <-commands:
			return command, ok
		case <-ctx.Done():
			return adapterCommand{}, false
		}
	}
	write := func(value any) error { return json.NewEncoder(output).Encode(value) }
	command, ok := receive(ctx)
	if !ok {
		return nil
	}
	if command.Operation == "session-auth" || command.Operation == "session-status" {
		return runSessionOperation(ctx, command, receive, write)
	}
	if command.Operation != "configure" || command.APIID <= 0 || command.APIHash == "" || command.SessionFile == "" || command.ChatID == "" {
		return write(map[string]string{"error": "telegram chat collector is not configured", "code": "collector_unconfigured"})
	}
	apiID, apiHash := command.APIID, strings.TrimSpace(command.APIHash)
	sessionFile, configuredPeer, configuredInputError := strings.TrimSpace(command.SessionFile), command.Peer, command.InputError
	if err := write(map[string]bool{"configured": true}); err != nil {
		return err
	}
	for {
		command, ok = receive(ctx)
		if !ok || command.Operation == "shutdown" {
			return nil
		}
		if command.Operation != "start" {
			return fmt.Errorf("unexpected adapter operation")
		}
		client := telegram.NewClient(apiID, apiHash, telegram.Options{SessionStorage: NewAtomicSessionStorage(sessionFile), NoUpdates: true})
		err := client.Run(ctx, func(ctx context.Context) error {
			status, err := client.Auth().Status(ctx)
			if err != nil {
				return err
			}
			if status == nil || !status.Authorized {
				return ErrSessionUnauthorized
			}
			if configuredInputError != "" {
				return fmt.Errorf("%s", configuredInputError)
			}
			peer, err := ResolvePeer(ctx, client.API(), configuredPeer)
			if err != nil {
				return err
			}
			identity := adapterPeer{}
			switch peer := peer.(type) {
			case *tg.InputPeerChat:
				identity.Kind, identity.ID = "chat", peer.ChatID
			case *tg.InputPeerChannel:
				identity.Kind, identity.ID = "channel", peer.ChannelID
			}
			if err := write(map[string]any{"peer": identity}); err != nil {
				return err
			}
			for {
				command, ok := receive(ctx)
				if !ok {
					return ctx.Err()
				}
				if command.Operation == "finish" {
					return nil
				}
				if command.Operation != "history" {
					return fmt.Errorf("unexpected adapter operation")
				}
				messages, err := FetchMessages(ctx, client.API(), peer, command.MinID, command.Limit)
				if err != nil {
					return err
				}
				rows := make([]adapterMessage, 0, len(messages))
				for _, msg := range messages {
					if msg == nil {
						continue
					}
					rows = append(rows, rawMessage(msg))
				}
				if err := write(map[string]any{"messages": rows}); err != nil {
					return err
				}
			}
		})
		if ctx.Err() != nil {
			return nil
		}
		if err != nil {
			// Only bounded codes cross the process boundary; remote errors may
			// contain source descriptors or sensitive request material.
			code := ErrorCode(err)
			if err := write(map[string]string{"error": "telegram collection failed", "code": code}); err != nil {
				return err
			}
		} else if err := write(map[string]bool{"finished": true}); err != nil {
			return err
		}
	}
}

func rawMessage(msg *tg.Message) adapterMessage {
	return adapterMessage{ID: msg.ID, Date: msg.Date, SenderID: UserID(msg.FromID), ReplyToMessageID: ReplyID(msg), Text: msg.Message}
}
