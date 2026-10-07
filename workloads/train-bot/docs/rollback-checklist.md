# Train rollback checklist

Identify and verify the last known-good release and its complete source/image
before acting. From the repository root:

```sh
./tools/example.invalid/deploy.sh rollback --release-id "<previous-release-id>" --services train_bot --ssh-host example.invalid --ssh-user ropepop
./tools/example.invalid/deploy.sh validate --release-id "<previous-release-id>" --services train_bot --ssh-host example.invalid --ssh-user ropepop
```

Confirm the public app serves a valid snapshot, the expected version and the
affected authenticated journey. Verify Telegram delivery only to an authorized
target when that behavior is affected. Preserve the failed release and explain
the failure; complete the root mirror/source handover.
