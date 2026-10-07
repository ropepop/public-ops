# Historical Boost-Off Boot Hook

This directory preserves the former host setup for disabling Intel turbo boost
without restoring the old `2 GHz` CPU lock. It is not installed on the current
example.invalid Xeon VM, which does not expose the required `intel_pstate` control.
The following instructions describe historical recovery on compatible hardware,
not the current production configuration.

It consists of:

- `home/ropepop/.local/bin/arbuzas-disable-boost.sh`: the reboot hook script
- `ropepop.crontab`: the `@reboot` entry for the `ropepop` user
- `Dockerfile`: the helper image recipe for `example.invalid/cpu-boost-off:latest`

## What It Does

At boot, the script waits for Docker, runs a small privileged helper container,
and writes `1` to the host `no_turbo` control file.

That keeps turbo boost off while still allowing normal dynamic CPU scaling below
turbo range.

The script writes logs to:

- `~/.local/state/example.invalid/cpu-boost-off.log`

## Rebuild The Helper Image

On compatible hardware only:

```sh
docker build -t example.invalid/cpu-boost-off:latest /path/to/repo/infra/example.invalid/cpu-boost-off
```

## Reinstall The Boot Hook

Install the script and crontab entry for the `ropepop` user:

```sh
install -D -m 0755 \
  /path/to/repo/infra/example.invalid/cpu-boost-off/home/example/.local/bin/arbuzas-disable-boost.sh \
  /home/example/.local/bin/arbuzas-disable-boost.sh

crontab /path/to/repo/infra/example.invalid/cpu-boost-off/ropepop.crontab
```
