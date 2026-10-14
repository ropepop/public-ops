package web

import (
	"context"
	"errors"
	"fmt"
	"net"
	"net/http"
	"os"
	"strconv"
	"time"
)

func (a *App) Run(ctx context.Context) error {
	if _, err := newRuntime(a); err != nil {
		return err
	}
	a.spawn(func(context.Context) { a.monitoringLoop() })
	listener, err := net.Listen("tcp", net.JoinHostPort(a.cfg.BindAddr, strconv.Itoa(a.cfg.Port)))
	if err != nil {
		a.Close()
		return err
	}
	fmt.Fprintln(os.Stderr, "ticket-remote listening on", listener.Addr())
	server := &http.Server{Handler: a, ReadHeaderTimeout: 10 * time.Second, MaxHeaderBytes: 1024 * 1024, BaseContext: func(net.Listener) context.Context { return a.ctx }}
	result := make(chan error, 1)
	go func() { result <- server.Serve(listener) }()
	select {
	case <-ctx.Done():
	case err = <-result:
		if err != nil && !errors.Is(err, http.ErrServerClosed) {
			a.Close()
			return err
		}
	}
	finished := make(chan struct{})
	go func() { defer close(finished); a.Close() }()
	shutdown, cancel := context.WithTimeout(context.Background(), 5*time.Second)
	defer cancel()
	_ = server.Shutdown(shutdown)
	select {
	case <-finished:
	case <-shutdown.Done():
		_ = server.Close()
		for _, c := range a.clientList() {
			_ = c.socket.CloseNow()
		}
	}
	return nil
}
func (a *App) Close() {
	a.backgroundMu.Lock()
	if a.closing {
		a.backgroundMu.Unlock()
		return
	}
	a.closing = true
	a.cancel()
	a.backgroundMu.Unlock()
	if a.stream != nil {
		a.stream.close()
	} else {
		a.relay.Close()
	}
	a.background.Wait()
	a.store.Close()
}
