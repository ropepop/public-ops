# Cloudflare Tunnel upgrade notice — 27 October 2026

Verified around 22:23 UTC on 26 October (27 October in Riga). This addresses the
Cloudflare email requiring cloudflared 2026.10.2 or newer, or 2026.10.3 or newer
for non-Homebrew macOS installations. See the
[vendor advisory](https://blog.cloudflare.com/emudhra-certificate-compromise/)
and the [earlier server patching report](SECURITY_PATCHING_2026-10-22.md).

## Mac update completed

- Upgraded the existing Homebrew installation from 2026.2.0 to 2026.10.3,
  Homebrew's current stable formula at execution. Homebrew verified and poured
  its official bottle; no alternate installation was introduced.
- `cloudflared --version` reports 2026.10.3. The ordinary command resolves through
  `/opt/homebrew/bin/cloudflared` to the 2026.10.3 keg.
- `brew list --versions cloudflared` lists only 2026.10.3. A scoped cleanup,
  previewed first, removed only the superseded 2026.2.0 keg (37.2 MB).
- The Homebrew service remains inactive (`status: none`), and no cloudflared
  process was running after verification. No tunnel or login-start service was
  started.
- Homebrew's standard automatic update also updated Homebrew 7.0.10 to 7.0.11,
  its portable Ruby, and tap metadata. No other installed formula or cask was
  upgraded, and no additional tap trust was granted.

## Server and Cloudflare account verified

All four running `example.invalid` tunnel containers report cloudflared 2026.10.3,
matching the existing pinned image. Each reports four live tunnel connections.
No additional host-installed executable or cloudflared systemd service was found.
No server configuration, image, route, credentials or runtime was changed.

| Tunnel | Account status | Connected replicas | Version | Public HTTPS GET |
| --- | --- | --- | --- | --- |
| train-bot | Healthy | 1 | 2026.10.3 | `vilciens.kontrole.info`: 200 |
| satiksme-bot | Healthy | 1 | 2026.10.3 | `kontrole.info`: 200 |
| ticket-remote | Healthy | 1 | 2026.10.3 | `example.invalid`: 200 |
| dzimumakts | Healthy | 1 | 2026.10.3 | `dzimumakts.lv`: 200 |

All four public requests passed certificate verification. Direct live process
checks and the authenticated Cloudflare dashboard agree on the versions.
The account displayed eight tunnels total, with no status filter: the other four
(`HATunnel`, `clawdex-host`, `pixel-ha`, `ticket-screen`) were Down with zero
connected replicas and no reported version. They were not restarted or deleted;
their dormant installation versions and hosts are not established by this check.
Any future reconnection must use a patched executable.

The dashboard was accessed through the existing Brave profile and saved sign-in.
Browser accessibility capture failed after the login redirect; the supported
native Brave accessibility view provided the login and inventory evidence.
No security configuration or tunnel setting was changed. Task-created tabs were
closed, preserving user tabs and the existing profile.

## Pixel passive inventory and remaining dormant files

The documented pinned SSH connection reached the Pixel 9a. A process-name-only
check found no running cloudflared. Four executable files remain under
`/data/local/pixel-stack/apps/`:

- `train-bot/bin/cloudflared`
- `satiksme-bot/bin/cloudflared`
- `subscription-bot/bin/cloudflared`
- `ticket-screen/chroot/bin/cloudflared`

All four have identical SHA256
`03c5d58e283f521d752dc4436014eb341092edf076eb1095953ab82debe54a8e`.
Static inspection finds the embedded string 2026.2.0, consistent with old
executables; this is not an executed version check. The current runtime registry
and shipped assets exclude cloudflared. Retired bots are excluded from supported
components; Ticket starts its Android service rather than the historical chroot.
The installed Ticket start script contains no cloudflared or chroot reference.
No current startup caller was found for these files.

The files and credentials were preserved as planned. No retired binary was
executed, copied, removed or modified, and no foreground or physical phone action
was performed. These dormant files must be updated or removed before manual or
historical procedures reuse them; they are not counted as patched installations.

## Acceptance and limits

The outdated Mac installation is patched, and every connector currently active
in the inspected Cloudflare account meets the notice. Dormant account entries and
Pixel files remain explicitly recorded above. Public response and connection
checks do not establish authenticated application journeys or physical-device
actions. No application code or server deployment was needed. Documentation link
and whitespace checks accompany the source handover; the pre-existing unrelated
`error.log` is preserved.
