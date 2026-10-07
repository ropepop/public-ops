# Archived CPU Lock

This directory preserves the CPU lock setup that was found on example.invalid on
April 15, 2026.

It consists of:

- `home/ropepop/.local/bin/arbuzas-set-cpu-2ghz.sh`: the host boot script
- `ropepop.crontab`: the `@reboot` entry that starts it
- `Dockerfile`: the helper image recipe for `example.invalid/cpu-lock:latest`

## What It Does

At boot, the script waits for Docker, starts a privileged helper container, and
then:

- turns Intel turbo off
- sets the CPU governor to `performance`
- pins min and max CPU frequency to `2GHz`
- verifies the lock on all four CPU cores

The script writes logs to:

- `~/.local/state/example.invalid/cpu-lock.log`

## Rebuild The Helper Image

Historical recovery requires compatible hardware exposing the Intel controls.
The current example.invalid Xeon VM does not expose them; do not install this hook
there. On a compatible host, only when deliberately restoring the archived lock:

```sh
docker build -t example.invalid/cpu-lock:latest /path/to/repo/infra/example.invalid/cpu-lock
```

## Reinstall The Boot Hook

Install the script and crontab entry for the `ropepop` user:

```sh
install -D -m 0755 \
  /path/to/repo/infra/example.invalid/cpu-lock/home/example/.local/bin/arbuzas-set-cpu-2ghz.sh \
  /home/example/.local/bin/arbuzas-set-cpu-2ghz.sh

crontab /path/to/repo/infra/example.invalid/cpu-lock/ropepop.crontab
```
