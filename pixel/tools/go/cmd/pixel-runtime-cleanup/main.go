package main

import (
	"fmt"
	"os"
)

func main() {
	mode := ""
	if len(os.Args) > 1 {
		mode = os.Args[1]
	}
	code := 0
	switch mode {
	case "access-release":
		code = accessMain()
	case "--preview-capability":
		fmt.Println("cleanup-preview-v1")
	case "pixel-ticket-start.sh", "pixel-ticket-stop.sh", "pixel-ticket-health.sh":
		code = lifecycleMain(mode)
	case "pixel-management-health.sh":
		code = managementMain()
	default:
		code = cleanupMain()
	}
	os.Exit(code)
}
