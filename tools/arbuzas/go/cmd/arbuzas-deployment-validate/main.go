package main

import (
	"fmt"
	"os"
	"strings"
	"time"
	"unicode/utf8"
)

const artifactHelp = "artifact-image-version SERVICE IMAGE; artifact-compose-version MODEL SERVICE; artifact-compose-images MODEL [SERVICE...]; artifact-compose-programs MODEL [SERVICE...]; artifact-native FILE...; artifact-component-inputs COMPONENT RELEASE_DIRECTORY; artifact-tuvuma-dependencies RETAINED_DIRECTORY NEW_MANIFEST; artifact-component-receipt COMPONENT DIRECTORY RELEASE SOURCE [INPUTS]; artifact-component-check COMPONENT DIRECTORY [RELEASE SOURCE [INPUTS]]; artifact-component-reuse COMPONENT DIRECTORY SOURCE INPUTS; artifact-ticket-trust-check CA_FILE CHECKED_MANIFEST; artifact-components-admit RELEASE_DIR RELEASE SOURCE USER HOUSEKEEPER_RELEASE HOUSEKEEPER_RECEIPT SIDECAR_RELEASE SIDECAR_SOURCE SIDECAR_INPUTS SIDECAR_RECEIPT [SERVICE...]; artifact-build-check METADATA INSPECT REF; artifact-images-receipt RELEASE SOURCE INSPECT ARCHIVE REFERENCES...; artifact-images-check RECEIPT INSPECT RELEASE SOURCE REFERENCES...; artifact-images-cache-check RECEIPT INSPECT RELEASE SOURCE REFERENCES..."
const deploymentHelp = "arbuzas-deployment-validate private-configuration RELEASE all|satiksme; ticket-workload RELEASE ENV_FILE ACTIVE_BACKEND_FILE PORT TICKET_HOST TRAIN_HOST TUVUMA_BIT; public-state SERVICE; public-container FILE SERVICE TUNNEL NETWORK; release-identity FILE; qbittorrent-inspect FILE HOUSEKEEPER INTERNAL WEB PEER; qbittorrent-policy PREFERENCES STATUS ENV BUILD HOST INTERNAL PEER; qbittorrent-network FILE; jellyfin-password FILE; jellyfin-inspect FILE USER INTERNAL WEB; jellyfin-network FILE; meshcentral-state; meshcentral-inspect FILE HOSTPORT EXPECTED_IMAGE LEGACY_BIT; netdata-route-state FILE PORT; netdata-route-previous FILE PORT; netdata-route-post BEFORE AFTER PORT; tailnet-self-name; bundle-cleanup train|satiksme ABSOLUTE_ROOT ...; upload-finalize STAGING_DIR SOURCE DESTINATION LENGTH SHA256; upload-receipt FILE; service-plan PROFILE REQUEST...; release-source-admission PROFILE SOURCE_DIRTY ALLOW_DIRTY; automatic-gc-policy PHASE INPUTS...; automatic-gc-due STAMP_FILE NOW INTERVAL; private-log-inventory CLASSIFICATION_FILE OPTIONS..."

func run(args []string) {
	if len(args) > 0 {
		switch {
		case strings.HasPrefix(args[0], "artifact-"):
			runArtifacts(args)
			return
		case args[0] == "private-log-inventory":
			require(len(args) > 1, "private-log-inventory requires classification file")
			os.Exit(runInventory(args[1], args[2:]))
		}
		switch args[0] {
		case "private-configuration":
			runPrivateConfiguration(args[1:])
			return
		case "ticket-workload":
			runTicketWorkload(args[1:])
			return
		case "--help", "-h":
			fmt.Println(artifactHelp)
			fmt.Println(deploymentHelp)
			return
		case "bundle-cleanup":
			runBundleCleanup(args[1:])
			return
		case "upload-receipt":
			runUploadReceipt(args[1:])
			return
		case "upload-finalize":
			runUploadFinalize(args[1:])
			return
		case "service-plan":
			runServicePlan(args[1:])
			return
		case "release-source-admission":
			runSourceAdmission(args[1:])
			return
		case "automatic-gc-policy":
			runAutomaticGCPolicy(args[1:])
			return
		case "automatic-gc-due":
			runAutomaticGCDue(args[1:])
			return
		}
	}
	if len(args) == 2 {
		switch args[0] {
		case "public-state":
			publicState(args[1])
			return
		case "release-identity":
			version := get(load(args[1]), "version")
			_, ok := version.(map[string]any)
			require(ok, "internal health is missing version object")
			for _, row := range [][2]string{{"releaseId", "EXPECTED_RELEASE_ID"}, {"commit", "EXPECTED_RELEASE_SOURCE_COMMIT"}, {"dirty", "EXPECTED_RELEASE_SOURCE_DIRTY"}, {"sourceSha256", "EXPECTED_RELEASE_SOURCE_SHA256"}} {
				want, ok := os.LookupEnv(row[1])
				require(ok, "missing "+row[1])
				got := py(defaultValue(version, row[0], ""), false)
				require(got == want, fmt.Sprintf("version.%s=%s, expected %s", row[0], py(got, true), py(want, true)))
				require(got != "" && got != "unknown" && got != "nogit" && got != "dev", "release identity contains an unknown build fact")
			}
			built, ok := get(version, "buildTime").(string)
			require(ok, "release identity is missing build time")
			_, e := time.Parse(time.RFC3339, built)
			require(e == nil, "release identity build time is invalid")
			return
		case "qbittorrent-network":
			network(load(args[1]), false)
			return
		case "jellyfin-network":
			network(load(args[1]), true)
			return
		case "jellyfin-password":
			b, err := os.ReadFile(args[1])
			require(err == nil && utf8.Valid(b), "Jellyfin admin password file is empty, short, or malformed")
			value := strings.TrimFunc(string(b), whitespace)
			require(utf8.RuneCountInString(value) >= 32 && strings.IndexFunc(value, whitespace) < 0, "Jellyfin admin password file is empty, short, or malformed")
			return
		}
	}
	if len(args) == 1 && args[0] == "meshcentral-state" {
		runMeshcentralState()
		return
	}
	if len(args) == 5 && args[0] == "meshcentral-inspect" {
		runMeshcentralInspect(args[1], args[2], args[3], args[4])
		return
	}
	if len(args) == 5 && args[0] == "public-container" {
		publicContainer(load(args[1]), args[2], args[3], args[4])
		return
	}
	if len(args) == 6 && args[0] == "qbittorrent-inspect" {
		qbitInspect(load(args[1]), load(args[2]), args[3], args[4], args[5])
		return
	}
	if len(args) == 8 && args[0] == "qbittorrent-policy" {
		qbitPolicy(load(args[1]), load(args[2]), readUTF8(args[3]), load(args[4]), args[5], args[6], args[7])
		return
	}
	if len(args) == 5 && args[0] == "jellyfin-inspect" {
		jellyInspect(load(args[1]), args[2], args[3], args[4])
		return
	}
	require(runPlatform(args), "invalid deployment validator arguments; use --help")
}
func main() {
	defer func() {
		if v := recover(); v != nil {
			if e, ok := v.(validationError); ok {
				fmt.Fprintln(os.Stderr, string(e))
				os.Exit(1)
			}
			panic(v)
		}
	}()
	run(os.Args[1:])
}
