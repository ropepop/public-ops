# Kontrole Module

- Canonical operations: [ROOT_OPERATIONS](./ROOT_OPERATIONS.md)
- Active runtime: Docker on example.invalid
- Public host: `https://kontrole.info`
- Persistent state root: `/srv/example.invalid/satiksme-bot`
- Host env file: `/etc/example.invalid/env/satiksme-bot.env`

## Check and deploy

Use the workload's [agent guidance](../../workloads/satiksme-bot/AGENTS.md)
for checks and live acceptance, and [Docker operations](KITTY_GRATION_DOCKER.md)
for configuration, rollback and source/mirror handover. From the repository root:

```bash
./tools/example.invalid/deploy.sh deploy --services satiksme_bot --validation-profile standard --ssh-host example.invalid --ssh-user ropepop
./tools/example.invalid/deploy.sh validate --services satiksme_bot --validation-profile standard --release-id "<release-id>" --ssh-host example.invalid --ssh-user ropepop
```

## Notes

- Catalog and public bundle state now live under `/srv/example.invalid/satiksme-bot`.
- `/etc/example.invalid/env/satiksme-bot.env` should not define `SATIKSME_WEB_BIND_ADDR` or `SATIKSME_WEB_PORT`; example.invalid Docker sets those at runtime.
- `/etc/example.invalid/env/satiksme-bot.env` must define `SATIKSME_WEB_PUBLIC_BASE_URL=https://kontrole.info`, `SATIKSME_WEB_TELEGRAM_BOT_USERNAME=<bot username>`, `SATIKSME_WEB_TELEGRAM_CLIENT_ID=<BotFather Web Login client id>`, and the normal `BOT_TOKEN` for Telegram Mini App signature checks.
- `satiksme_kontrole_bot` is a website wrapper. Its commands and menu button should send users to the Telegram Mini App URL `https://kontrole.info/app`; the public website remains `https://kontrole.info/`, and the public incident feed remains `https://kontrole.info/incidents`.
- `/app` loads Telegram's Mini App bridge and exchanges `Telegram.WebApp.initData` for the normal website session through `/api/v1/auth/telegram/complete`; `/` and `/incidents` do not preload the Mini App bridge.
- BotFather Web Login must allow `https://kontrole.info`; the browser sign-in path uses Telegram's current Login library and verifies the returned `id_token` on the server.
- Browser pages no longer use direct Spacetime auth. Keep `SATIKSME_RUNTIME_SPACETIME_ENABLED=true` for the backend data plane, and leave `SATIKSME_WEB_SPACETIME_ENABLED=false`.
- Keep `SATIKSME_CHAT_ANALYZER_ENABLED=false` unless the Telegram session and the three managed Telegram/Google private files are deliberately restored. Disabled deployments neither require nor pass those credentials; Google uses its single key for discovery and model calls when re-enabled.
- Interactive browser UI must use ArrowJS for changing map, incident list, detail, and status areas. After deploy, verify `document.documentElement.dataset.satiksmeUi === "arrow"` on the served page and check for new browser console errors.
- The active path is the repo-level Docker deploy flow, not workload-local Pixel helpers.
