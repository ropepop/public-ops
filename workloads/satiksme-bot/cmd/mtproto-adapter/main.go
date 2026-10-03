package main

import (
	"context"
	"os"
	"os/signal"
	"syscall"

	"satiksmebot/internal/mtproto"
)

func main() {
	ctx, cancel := signal.NotifyContext(context.Background(), syscall.SIGINT, syscall.SIGTERM)
	defer cancel()
	if mtproto.RunMTProtoAdapter(ctx, os.Stdin, os.Stdout) != nil {
		os.Exit(1)
	}
}
