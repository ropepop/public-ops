package mtproto

import (
	"context"

	"github.com/gotd/td/tg"
)

func FetchMessages(ctx context.Context, api *tg.Client, peer tg.InputPeerClass, minID, limit int) ([]*tg.Message, error) {
	result, err := api.MessagesGetHistory(ctx, HistoryRequest(peer, minID, limit))
	if err != nil {
		return nil, err
	}
	return MessagesFromHistory(result), nil
}

func HistoryRequest(peer tg.InputPeerClass, minID, limit int) *tg.MessagesGetHistoryRequest {
	// Telegram history limits are normally capped at 100. When a checkpoint is
	// present, a negative add_offset asks for the first page newer than that ID,
	// rather than the newest page in the chat. Advancing the checkpoint from
	// this bounded forward page prevents bursts larger than one page from being
	// silently skipped.
	limit = BoundedHistoryLimit(limit)
	request := &tg.MessagesGetHistoryRequest{Peer: peer, Limit: limit}
	if minID > 0 {
		request.OffsetID = minID
		request.AddOffset = -limit
		request.MinID = minID
	}
	return request
}

func BoundedHistoryLimit(limit int) int {
	if limit <= 0 {
		return 25
	}
	if limit > 100 {
		return 100
	}
	return limit
}

func MessagesFromHistory(result tg.MessagesMessagesClass) []*tg.Message {
	var raw []tg.MessageClass
	switch value := result.(type) {
	case *tg.MessagesMessages:
		raw = value.Messages
	case *tg.MessagesMessagesSlice:
		raw = value.Messages
	case *tg.MessagesChannelMessages:
		raw = value.Messages
	default:
		return nil
	}
	out := make([]*tg.Message, 0, len(raw))
	for _, item := range raw {
		if msg, ok := item.(*tg.Message); ok {
			out = append(out, msg)
			continue
		}
		// Service and empty constructors still consume a Telegram message ID.
		// Preserve that ID with a textless placeholder so the forward checkpoint
		// cannot become stuck behind a page containing only non-text events.
		if withID, ok := item.(interface{ GetID() int }); ok && withID.GetID() > 0 {
			out = append(out, &tg.Message{ID: withID.GetID()})
		}
	}
	return out
}

func UserID(peer tg.PeerClass) int64 {
	switch value := peer.(type) {
	case *tg.PeerUser:
		return value.UserID
	default:
		return 0
	}
}

func ReplyID(msg *tg.Message) int64 {
	if reply, ok := msg.ReplyTo.(*tg.MessageReplyHeader); ok {
		return int64(reply.ReplyToMsgID)
	}
	return 0
}
