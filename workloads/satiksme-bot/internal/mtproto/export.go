package mtproto

import (
	"context"
	"fmt"

	"github.com/gotd/td/tg"
)

// Export metadata excludes Telegram users, names, forwarded identities and media
// payloads. Sender numbers cross only the existing private pipe for pseudonymizing.
type exportMessage struct {
	ID                  int    `json:"id"`
	Date                int    `json:"date"`
	EditDate            int    `json:"editDate"`
	SenderID            int64  `json:"senderId"`
	SenderKind          string `json:"senderKind"`
	ReplyToMessageID    int    `json:"replyToMessageId"`
	ReplyToTopMessageID int    `json:"replyToTopMessageId"`
	ReplyToSameChat     bool   `json:"replyToSameChat"`
	Kind                string `json:"kind"`
	Text                string `json:"text"`
	MediaKind           string `json:"mediaKind"`
	ServiceKind         string `json:"serviceKind"`
	Forwarded           bool   `json:"forwarded"`
	GroupedID           int64  `json:"groupedId"`
}

func exportHistoryRequest(peer tg.InputPeerClass, offsetID, limit int) *tg.MessagesGetHistoryRequest {
	return &tg.MessagesGetHistoryRequest{Peer: peer, OffsetID: max(offsetID, 0), Limit: BoundedHistoryLimit(limit)}
}

func fetchExportHistory(ctx context.Context, api *tg.Client, peer tg.InputPeerClass, offsetID, limit int) ([]exportMessage, error) {
	result, err := api.MessagesGetHistory(ctx, exportHistoryRequest(peer, offsetID, limit))
	if err != nil {
		return nil, err
	}
	return exportMessages(result, peer, false)
}

func fetchExportParents(ctx context.Context, api *tg.Client, peer tg.InputPeerClass, ids []int) ([]exportMessage, error) {
	if len(ids) == 0 || len(ids) > 100 {
		return nil, fmt.Errorf("invalid export parent page")
	}
	inputs := make([]tg.InputMessageClass, 0, len(ids))
	for _, id := range ids {
		if id <= 0 {
			return nil, fmt.Errorf("invalid export parent id")
		}
		inputs = append(inputs, &tg.InputMessageID{ID: id})
	}
	var result tg.MessagesMessagesClass
	var err error
	if channel, ok := peer.(*tg.InputPeerChannel); ok {
		result, err = api.ChannelsGetMessages(ctx, &tg.ChannelsGetMessagesRequest{
			Channel: &tg.InputChannel{ChannelID: channel.ChannelID, AccessHash: channel.AccessHash}, ID: inputs})
	} else {
		result, err = api.MessagesGetMessages(ctx, inputs)
	}
	if err != nil {
		return nil, err
	}
	return exportMessages(result, peer, true)
}

func sameExportPeer(peer tg.InputPeerClass, other tg.PeerClass) bool {
	switch source := peer.(type) {
	case *tg.InputPeerChat:
		value, ok := other.(*tg.PeerChat)
		return ok && source.ChatID == value.ChatID
	case *tg.InputPeerChannel:
		value, ok := other.(*tg.PeerChannel)
		return ok && source.ChannelID == value.ChannelID
	default:
		return false
	}
}

func exportMessages(result tg.MessagesMessagesClass, peer tg.InputPeerClass, parents bool) ([]exportMessage, error) {
	var messages []tg.MessageClass
	switch value := result.(type) {
	case *tg.MessagesMessages:
		messages = value.Messages
	case *tg.MessagesMessagesSlice:
		messages = value.Messages
	case *tg.MessagesChannelMessages:
		messages = value.Messages
	default:
		return nil, fmt.Errorf("unexpected export history constructor")
	}
	rows := make([]exportMessage, 0, len(messages))
	for _, item := range messages {
		if item == nil {
			return nil, fmt.Errorf("invalid export history entry")
		}
		row := exportMessage{ID: item.GetID(), ReplyToSameChat: true}
		var sender tg.PeerClass
		var reply tg.MessageReplyHeaderClass
		switch msg := item.(type) {
		case *tg.Message:
			if parents && !sameExportPeer(peer, msg.PeerID) {
				continue
			}
			row.Kind, row.Date, row.EditDate, row.Text = "message", msg.Date, msg.EditDate, msg.Message
			row.Forwarded, row.GroupedID = msg.FwdFrom.Date != 0, msg.GroupedID
			if msg.Media != nil {
				row.MediaKind = msg.Media.TypeName()
			}
			sender, reply = msg.FromID, msg.ReplyTo
		case *tg.MessageService:
			if parents && !sameExportPeer(peer, msg.PeerID) {
				continue
			}
			row.Kind, row.Date = "service", msg.Date
			if msg.Action != nil {
				row.ServiceKind = msg.Action.TypeName()
			}
			sender, reply = msg.FromID, msg.ReplyTo
		case *tg.MessageEmpty:
			if parents {
				continue // unavailable parents are explicit in the export manifest
			}
			row.Kind = "empty"
		default:
			continue
		}
		switch value := sender.(type) {
		case *tg.PeerUser:
			row.SenderKind, row.SenderID = "user", value.UserID
		case *tg.PeerChannel:
			row.SenderKind, row.SenderID = "channel", value.ChannelID
		case *tg.PeerChat:
			row.SenderKind, row.SenderID = "chat", value.ChatID
		}
		if header, ok := reply.(*tg.MessageReplyHeader); ok {
			row.ReplyToMessageID, row.ReplyToTopMessageID = header.ReplyToMsgID, header.ReplyToTopID
			row.ReplyToSameChat = header.ReplyToPeerID == nil || sameExportPeer(peer, header.ReplyToPeerID)
		}
		if row.ID > 0 {
			rows = append(rows, row)
		}
	}
	return rows, nil
}
