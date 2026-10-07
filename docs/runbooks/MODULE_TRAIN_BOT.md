# Train Module

- Canonical operations: [ROOT_OPERATIONS](./ROOT_OPERATIONS.md)
- Active runtime: Docker on example.invalid
- Public host: `https://vilciens.kontrole.info`
- Persistent state root: `/srv/example.invalid/train-bot`
- Host env file: `/etc/example.invalid/env/train-bot.env`

## Local Checks

```bash
cd workloads/train-bot
make test
make scrape
(cd web-client && npm run build:arrow)
make build
make docker-image-build
```

## Deploy

```bash
./tools/example.invalid/deploy.sh deploy --ssh-host example.invalid --ssh-user "$USER"
```

## Validate

```bash
./tools/example.invalid/deploy.sh validate --release-id "<release-id>" --ssh-host example.invalid --ssh-user "$USER"
```

## Browser sign in

Use the existing signed-in Brave session or the normal Telegram sign-in flow.
The native service rejects the retired test-login endpoint with HTTP 404;
enabling old settings or minting a test link does not restore that route.

The [historical test-login notes](../../workloads/train-bot/docs/agent-test-login.md)
explain the retained compatibility tooling.

## Notes

- The schedule directory now lives under `/srv/example.invalid/train-bot/data/schedules`.
- `/etc/example.invalid/env/train-bot.env` should not define `TRAIN_WEB_BIND_ADDR`, `TRAIN_WEB_PORT`, or `TRAIN_WEB_PUBLIC_BASE_URL`; example.invalid Docker sets those at runtime from the release hostname.
- Interactive browser UI must use ArrowJS for changing public incident, route, status, and mini app surfaces. After deploy, verify `document.documentElement.dataset.trainUi === "arrow"` on the served page and check for new browser console errors.
- Rollback uses the repo-level deploy script, not workload-local Pixel helpers.
