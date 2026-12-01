package main

import (
	"context"
	"fmt"
	"os"
	"os/signal"
	"syscall"
	_ "time/tzdata"

	"github.com/exampleowner/ops/workloads/ticket-remote/internal/config"
	"github.com/exampleowner/ops/workloads/ticket-remote/internal/web"
)

func main() {
	args := os.Args[1:]
	if len(args) > 0 && (args[0] == "activation-report" || args[0] == "trace-spacetime") {
		os.Exit(web.RunReport(args[0], args[1:]))
	}
	if err := run(); err != nil {
		fmt.Fprintln(os.Stderr, "ticket-remote:", err)
		os.Exit(1)
	}
}
func run() error {
	cfg, err := config.Load()
	if err != nil {
		return fmt.Errorf("load config: %w", err)
	}
	app, err := web.New(cfg)
	if err != nil {
		return err
	}
	defer app.Close()
	ctx, cancel := signal.NotifyContext(context.Background(), os.Interrupt, syscall.SIGTERM)
	defer cancel()
	if err = app.Bootstrap(ctx); err != nil {
		return fmt.Errorf("bootstrap state: %w", err)
	}
	return app.Run(ctx)
}
