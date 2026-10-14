package main

import (
	"encoding/json"
	"fmt"
	"os"
	"satiksmebot/internal/catalog"
)

func main() {
	if err := run(); err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
}
func run() error {
	if len(os.Args) != 4 {
		return fmt.Errorf("usage: satiksme-catalog <stops.txt> <routes.txt> <gtfs.zip-or-empty>")
	}
	stops, err := os.ReadFile(os.Args[1])
	if err != nil {
		return fmt.Errorf("read stops: %w", err)
	}
	routes, err := os.ReadFile(os.Args[2])
	if err != nil {
		return fmt.Errorf("read routes: %w", err)
	}
	gtfs, _ := os.ReadFile(os.Args[3])
	value, err := catalog.Import(stops, routes, gtfs)
	if err != nil {
		return err
	}
	return json.NewEncoder(os.Stdout).Encode(value)
}
