# Train Module

- Canonical operations: [ROOT_OPERATIONS](./ROOT_OPERATIONS.md)
- Active runtime: Docker on example.invalid
- Public host: `https://vilciens.kontrole.info`
- Persistent state root: `/srv/example.invalid/train-bot`
- Host env file: `/etc/example.invalid/env/train-bot.env`

## Check and deploy

Use the workload's [agent guidance](../../workloads/train-bot/AGENTS.md)
for checks and live acceptance, and [Docker operations](KITTY_GRATION_DOCKER.md)
for configuration, rollback and source/mirror handover. From the repository root:

```bash
./tools/example.invalid/deploy.sh deploy --services train_bot --validation-profile standard --ssh-host example.invalid --ssh-user ropepop
./tools/example.invalid/deploy.sh validate --services train_bot --validation-profile standard --release-id "<release-id>" --ssh-host example.invalid --ssh-user ropepop
```

## Browser sign in

Use the existing signed-in Brave session or normal Telegram sign-in. The
native service returns HTTP 404 for the retired test-login endpoint; old
settings and generated links cannot restore it.

## Notes

- The schedule directory now lives under `/srv/example.invalid/train-bot/data/schedules`.
- `/etc/example.invalid/env/train-bot.env` should not define `TRAIN_WEB_BIND_ADDR`, `TRAIN_WEB_PORT`, or `TRAIN_WEB_PUBLIC_BASE_URL`; example.invalid Docker sets those at runtime from the release hostname.
- Interactive browser UI must use ArrowJS for changing public incident, route, status, and mini app surfaces. After deploy, verify `document.documentElement.dataset.trainUi === "arrow"` on the served page and check for new browser console errors.
- Rollback uses the repo-level deploy script, not workload-local Pixel helpers.
