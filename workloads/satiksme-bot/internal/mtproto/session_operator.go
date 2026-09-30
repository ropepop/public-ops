package mtproto

// SDK-only session operations. The native operator owns admission, prompts,
// staging/promotion and dialog display; secrets travel only over private pipes.
import (
	"context"
	"fmt"
	"time"

	"github.com/gotd/td/session"
	"github.com/gotd/td/telegram"
	"github.com/gotd/td/telegram/auth"
	"github.com/gotd/td/tg"
)

type memorySessionStorage struct{ data []byte }

func (s *memorySessionStorage) LoadSession(context.Context) ([]byte, error) {
	if len(s.data) == 0 {
		return nil, session.ErrNotFound
	}
	return append([]byte(nil), s.data...), nil
}
func (s *memorySessionStorage) StoreSession(_ context.Context, data []byte) error {
	s.data = append(s.data[:0], data...)
	return nil
}

type sessionDialog struct {
	Kind        string `json:"kind"`
	ID          int64  `json:"id"`
	Title       string `json:"title"`
	Left        bool   `json:"left"`
	Deactivated bool   `json:"deactivated"`
	Username    string `json:"username"`
	AccessHash  int64  `json:"accessHash"`
}
type pipeAuthenticator struct {
	receive func(context.Context) (adapterCommand, bool)
	write   func(any) error
}

func (a pipeAuthenticator) ask(ctx context.Context, name string) (string, error) {
	if err := a.write(map[string]string{"prompt": name}); err != nil {
		return "", err
	}
	command, ok := a.receive(ctx)
	if !ok {
		return "", ctx.Err()
	}
	if command.Operation != "session-input" {
		return "", fmt.Errorf("invalid session input")
	}
	if command.InputError != "" {
		return "", fmt.Errorf("session input was not entered")
	}
	return command.Value, nil
}
func (a pipeAuthenticator) Phone(ctx context.Context) (string, error) { return a.ask(ctx, "phone") }
func (a pipeAuthenticator) Code(ctx context.Context, _ *tg.AuthSentCode) (string, error) {
	return a.ask(ctx, "code")
}
func (a pipeAuthenticator) Password(ctx context.Context) (string, error) {
	return a.ask(ctx, "password")
}
func (a pipeAuthenticator) AcceptTermsOfService(context.Context, tg.HelpTermsOfService) error {
	return fmt.Errorf("new Telegram account sign-up is not supported")
}
func (a pipeAuthenticator) SignUp(context.Context) (auth.UserInfo, error) {
	return auth.UserInfo{}, fmt.Errorf("new Telegram account sign-up is not supported")
}

func runSessionOperation(ctx context.Context, command adapterCommand, receive func(context.Context) (adapterCommand, bool), write func(any) error) error {
	ctx, cancel := context.WithTimeout(ctx, 5*time.Minute)
	defer cancel()
	if command.APIID <= 0 || command.APIHash == "" {
		return write(map[string]string{"error": "session operation not configured", "code": "session_unconfigured"})
	}
	var storage telegram.SessionStorage = &memorySessionStorage{data: command.SessionData}
	if command.Operation == "session-auth" {
		if command.SessionFile == "" {
			return write(map[string]string{"error": "session operation not configured", "code": "session_unconfigured"})
		}
		storage = &session.FileStorage{Path: command.SessionFile}
	}
	client := telegram.NewClient(command.APIID, command.APIHash, telegram.Options{SessionStorage: storage, NoUpdates: true})
	dialogs := make([]sessionDialog, 0)
	err := client.Run(ctx, func(ctx context.Context) error {
		if command.Operation == "session-auth" {
			if err := client.Auth().IfNecessary(ctx, auth.NewFlow(pipeAuthenticator{receive: receive, write: write}, auth.SendCodeOptions{})); err != nil {
				return err
			}
		}
		status, err := client.Auth().Status(ctx)
		if err != nil {
			return err
		}
		if status == nil || !status.Authorized {
			return ErrSessionUnauthorized
		}
		if command.ListDialogs {
			result, err := client.API().MessagesGetDialogs(ctx, &tg.MessagesGetDialogsRequest{OffsetPeer: &tg.InputPeerEmpty{}, Limit: command.Limit})
			if err != nil {
				return err
			}
			var chats []tg.ChatClass
			switch result := result.(type) {
			case *tg.MessagesDialogs:
				chats = result.Chats
			case *tg.MessagesDialogsSlice:
				chats = result.Chats
			}
			for _, chat := range chats {
				switch v := chat.(type) {
				case *tg.Chat:
					dialogs = append(dialogs, sessionDialog{Kind: "chat", ID: v.ID, Title: v.Title, Left: v.Left, Deactivated: v.Deactivated})
				case *tg.Channel:
					dialogs = append(dialogs, sessionDialog{Kind: "channel", ID: v.ID, Title: v.Title, Left: v.Left, Username: v.Username, AccessHash: v.AccessHash})
				}
			}
		}
		return nil
	})
	if err != nil {
		return write(map[string]string{"error": "telegram session operation failed", "code": ErrorCode(err)})
	}
	return write(map[string]any{"authorized": true, "dialogs": dialogs})
}
