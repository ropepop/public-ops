package mtproto

import (
	"context"
	"fmt"

	"github.com/gotd/td/tg"
)

// The analyzer admits descriptors and names checkpoints; this boundary only constructs
// SDK peers and resolves a prepared username through Telegram.
func ResolvePeer(ctx context.Context, api *tg.Client, peer adapterPeer) (tg.InputPeerClass, error) {
	switch peer.Kind {
	case "chat":
		if peer.ID == 0 {
			return nil, fmt.Errorf("invalid prepared Telegram peer")
		}
		return &tg.InputPeerChat{ChatID: peer.ID}, nil
	case "channel":
		if peer.ID == 0 || peer.AccessHash == 0 {
			return nil, fmt.Errorf("invalid prepared Telegram peer")
		}
		return &tg.InputPeerChannel{ChannelID: peer.ID, AccessHash: peer.AccessHash}, nil
	case "username":
		if peer.Username == "" {
			return nil, fmt.Errorf("invalid prepared Telegram peer")
		}
	default:
		return nil, fmt.Errorf("invalid prepared Telegram peer")
	}
	resolved, err := api.ContactsResolveUsername(ctx, &tg.ContactsResolveUsernameRequest{
		Username: peer.Username,
	})
	if err != nil {
		return nil, err
	}
	switch peer := resolved.Peer.(type) {
	case *tg.PeerChat:
		return &tg.InputPeerChat{ChatID: peer.ChatID}, nil
	case *tg.PeerChannel:
		for _, chat := range resolved.Chats {
			channel, ok := chat.(*tg.Channel)
			if !ok || channel.ID != peer.ChannelID {
				continue
			}
			return &tg.InputPeerChannel{ChannelID: channel.ID, AccessHash: channel.AccessHash}, nil
		}
		return nil, fmt.Errorf("resolved Telegram channel without an access hash")
	default:
		return nil, fmt.Errorf("Telegram descriptor did not resolve to a group or channel")
	}
}
