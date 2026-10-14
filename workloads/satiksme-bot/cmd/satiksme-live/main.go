package main

import (
	"fmt"
	"os"
	"satiksmebot/internal/live"
)

func main() {
	if err := live.RunCLI(os.Stdin, os.Stdout); err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
}
