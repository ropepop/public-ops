# Tuvumā preview status

This is the recorded October 15, 2026 handover. Recheck the active
source/release, public address and provider cap before changing or reporting
current availability.

- Host: `example.invalid` (`192.0.2.1`), Compose project `example.invalid`.
- Recorded public origin:
  `https://absence-operators-pioneer-cleaners.trycloudflare.com`.
- Database: independent Maincloud `tuvuma-preview`.
- Application: Node26/TypeScript with its locked Sharp and SpacetimeDB SDK.
- Database module: TypeScript. The actual Maincloud upgrade, original Rust
  rollback and restoration of the same JavaScript artifact preserved the
  eighteen private tables, metadata and recorded row counts without deleting data.
- Current file-package release: `20261014T225732Z`, clean source `f02e422f`,
  deployed together with Kontrole. The existing Node base runs the application
  from one read-only release directory; compilation and packaging ran on the Mac.
  All eleven unselected services, including the existing tunnel and address,
  were preserved. Both apps were healthy with no restarts after restoration.
- The actual old full-image Tuvumā release `20261014T214357Z` restored in
  34.856 seconds; the current combined file release restored in 36.441 seconds.
  Both passed standard validation without rebuilding, uploading or changing
  the database. Use each component's actual retained release for legacy rollback;
  a Tuvumā-only release does not contain a Kontrole image for a combined rollback.
- The existing receiver also restored the original application release
  `20261014T205825Z` in 34.816 seconds, then restored `20261014T214357Z` in
  34.168 seconds. Both passed standard validation without rebuilding,
  uploading again or changing the database.
- Account-wide monthly energy limit: 40,000 TeV, last verified enabled at that
  handover. The setting is shared with other databases.
- The existing linked moderator session and fresh owned guest checks passed:
  photo approval, media consent/revocation, blocking, ordinary-user denial,
  messaging, nonce handling, streaming and WebSocket reconnect. Both temporary
  guests were cleaned up. Fresh provider sign-in was not repeated.
- Superseded Rust sources are retired. The verified original database artifact
  remains in the ignored build output for rollback. The explicit history check
  independently reads its immutable Rust baseline from Git; normal development
  and artifact production use JavaScript and do not compile Rust.

## Product constraints and remaining proof

The interface is dark-only, map-first and complete in Latvian, English and
Russian; [design reference](design/README.md) owns the visual requirements.
Public coordinates are rounded to 0.01 degrees. No fabricated own pin or public
profile location appears before a location has been acquired or selected.
Opening the page requests location; before adult entry, a successful reading
centers only the map. Existing sessions use the validated save action.

Location requests cancel when superseded or the relevant screen/chat changes.
Profile edits cannot move location. Exact sharing remains bound to its intended
recipient. Places/gatherings show the rounded point; gathering times reject
past, daylight-saving-gap and over-90-day values. Map changes outside the
selected database snapshot may wait for the existing 60-second or focus refresh.

Desktop/phone viewport checks do not establish physical iPhone GPS accuracy,
Safari permission or keyboard behavior. The automatic-location handover reached
the browser permission request but did not prove acquisition. A later browser
file-picker check was blocked by extension file access; storage/thumbnail tests
do not close that UI gap. Keep these limits explicit until verified.

## Operations

Follow [README](README.md) for checks, provider spending verification and
deployment. Use `--services tuvuma` for app-only changes. Preserve the Quick
Tunnel process; if its origin changes, update the exact authentication callback
and verify login. Guest sessions do not transfer to a new origin.
