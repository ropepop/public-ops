#!/usr/bin/env python3
"""Read-only Ticket health collector and contract evaluator.

This intentionally contains no repair or deployment path. It produces a compact, atomic latest
snapshot and writes timestamped evidence only for degraded or blocked runs.
"""

from __future__ import annotations

import argparse
import json
import math
import os
import re
import signal
import shlex
import subprocess
import sys
import tempfile
import threading
import time
import urllib.error
import urllib.parse
import urllib.request
from dataclasses import dataclass
from datetime import datetime, timezone
from pathlib import Path
from typing import Any, Callable, Iterable, Mapping, Sequence


VERSION = "2"
SAFE_NAME = re.compile(r"^[A-Za-z0-9_.-]+$")
SAFE_TICKET_ID = re.compile(r"^[A-Za-z0-9_.:-]+$")
SAFE_IDENTITY = re.compile(r"^[0-9a-f]{64}$")
TERMINAL_COMMAND_STATES = {"succeeded", "failed", "expired", "canceled", "cancelled", "completed"}
STREAM_COMMAND_STATES = TERMINAL_COMMAND_STATES | {"pending", "running", "warming", "closed"}
ENDPOINT_STATUS_STATES = {"ok", "healthy", "ready", "live", "starting", "degraded", "error", "unhealthy", "unavailable"}
DESIRED_REASON_STATES = {
  "admin_force", "admin_stop", "no_viewers", "relay_viewer_added", "relay_viewer_removed",
  "relay_viewer_updated", "viewer_heartbeat", "viewer_timeout",
}
PHONE_STREAM_STATES = {
  "idle", "starting", "streaming", "live", "stopped", "control_active", "control_transition",
  "control_exit", "recovering", "unavailable", "capture_blocked", "waiting_keyframe",
  "stale_recovering", "preparing_phone", "browser_decode_recovering", "timing_uncertain", "unknown",
  "client_disconnected",
}
RELAY_STREAM_VERDICTS = {
  "idle", "live", "preparing_phone", "waiting_keyframe", "stale_recovering",
  "browser_decode_recovering", "timing_uncertain", "unavailable", "unknown",
}
PIXEL_SESSION_STATES = {
  "idle", "starting", "live", "stopped", "control_active", "control_transition", "control_exit",
  "soft_recovery", "recovering", "needs_attention", "unavailable", "client_disconnected",
}
PIXEL_STREAM_VERDICTS = {
  "idle", "live", "starting", "waiting_keyframe", "stale_recovering", "recovering",
  "capture_blocked", "unavailable", "unknown",
}
HARDWARE_VISIBILITY_STATES = {
  "visible", "idle", "unknown", "not_checked", "not_run", "unavailable", "blocked", "hidden", "black", "error",
}
PIXEL_TICKET_STATES = {
  "idle", "starting", "live", "stopped", "control_active", "control_transition", "control_exit",
  "soft_recovery", "needs_attention", "unavailable", "client_disconnected",
}
VIVI_STATES = {
  "TICKET_DETAIL", "TICKET_LIST", "GENERATED_CONTROL_CODE", "CONTROL_CODE_POPUP", "LOGIN",
  "NO_TICKETS", "ROUTE_HOME", "CART", "UNKNOWN_VIVI", "OTHER_VIVI",
}
RECOVERY_STAGE_STATES = {"idle", "running", "healthy", "recovering", "blocked", "failed", "stopped", "none"}
RECOVERY_RESULT_STATES = {"none", "pending", "succeeded", "failed", "recovered", "skipped", "not_needed"}
RECOVERY_FAILURE_REASONS = {
  "timeout", "phone_not_ready", "capture_unavailable", "capture_blocked", "stream_start_failed",
  "ticket_not_ready", "vivi_attention_required", "foreground_mismatch", "unknown",
}
MAX_MONITORED_CONTAINERS = 32
MAX_RESOURCE_LINES = 128
MAX_METRIC_TEXT = 48
MAX_COMMAND_CAPTURE_BYTES = 262144
MAX_EVIDENCE_REPORTS = 1000
MANAGED_EVIDENCE_DIRECTORY = re.compile(r"^\d{8}T\d{6}Z$")
SAFE_COMMAND = re.compile(r"^[A-Za-z0-9_./+-]+$")
SAFE_PIXEL_SERIAL = re.compile(r"^[A-Za-z0-9_.:-]+$")
DOCKER_CONTAINER_STATES = {"created", "running", "paused", "restarting", "removing", "exited", "dead"}
DOCKER_HEALTH_STATES = {"starting", "healthy", "unhealthy"}
ADB_STATES = {"device", "offline", "unauthorized", "unknown"}
HEALTHY_IDLE_SESSION_STATES = {"idle", "stopped", "client_disconnected"}


@dataclass(frozen=True)
class CommandResult:
  returncode: int
  stdout: str
  stderr: str


CommandRunner = Callable[[Sequence[str], float], CommandResult]


def utc_now() -> str:
  return datetime.now(timezone.utc).replace(microsecond=0).isoformat().replace("+00:00", "Z")


def _drain_bounded(stream: Any, sink: list[bytes]) -> None:
  retained = bytearray()
  try:
    while True:
      chunk = stream.read(8192)
      if not chunk:
        break
      remaining = MAX_COMMAND_CAPTURE_BYTES - len(retained)
      if remaining > 0:
        retained.extend(chunk[:remaining])
  except OSError:
    pass
  finally:
    try:
      stream.close()
    except OSError:
      pass
    sink.append(bytes(retained))


def _decode_bounded(data: bytes) -> str:
  text = data.decode("utf-8", errors="replace")
  encoded = text.encode("utf-8")
  if len(encoded) <= MAX_COMMAND_CAPTURE_BYTES:
    return text
  return encoded[:MAX_COMMAND_CAPTURE_BYTES].decode("utf-8", errors="ignore")


def default_runner(args: Sequence[str], timeout_seconds: float) -> CommandResult:
  try:
    process = subprocess.Popen(
      list(args),
      stdout=subprocess.PIPE,
      stderr=subprocess.PIPE,
      env={**os.environ, "LC_ALL": "C"},
      start_new_session=True,
    )
  except OSError as error:
    return CommandResult(124, "", str(error))
  assert process.stdout is not None and process.stderr is not None
  stdout_capture: list[bytes] = []
  stderr_capture: list[bytes] = []
  stdout_reader = threading.Thread(target=_drain_bounded, args=(process.stdout, stdout_capture), daemon=True)
  stderr_reader = threading.Thread(target=_drain_bounded, args=(process.stderr, stderr_capture), daemon=True)
  stdout_reader.start()
  stderr_reader.start()
  timed_out = False
  try:
    process.wait(timeout=timeout_seconds)
  except subprocess.TimeoutExpired:
    timed_out = True
    try:
      os.killpg(process.pid, signal.SIGKILL)
    except (OSError, ProcessLookupError):
      process.kill()
    process.wait()
  stdout_reader.join()
  stderr_reader.join()
  stdout = _decode_bounded(stdout_capture[0] if stdout_capture else b"")
  stderr = _decode_bounded(stderr_capture[0] if stderr_capture else b"")
  if timed_out and len(stderr.encode("utf-8")) < MAX_COMMAND_CAPTURE_BYTES - 32:
    stderr = f"{stderr}\ncommand timed out".lstrip()
  return CommandResult(124 if timed_out else int(process.returncode or 0), stdout, stderr)


def load_json(path: Path) -> dict[str, Any]:
  def reject_duplicate_keys(pairs: list[tuple[str, Any]]) -> dict[str, Any]:
    result: dict[str, Any] = {}
    for key, value in pairs:
      if key in result:
        raise ValueError(f"{path} contains duplicate JSON key: {key}")
      result[key] = value
    return result

  with path.open("r", encoding="utf-8") as handle:
    value = json.load(handle, object_pairs_hook=reject_duplicate_keys)
  if not isinstance(value, dict):
    raise ValueError(f"{path} must contain a JSON object")
  return value


def _require_mapping(value: Any, name: str) -> Mapping[str, Any]:
  if not isinstance(value, Mapping):
    raise ValueError(f"{name} must be an object")
  return value


def _require_exact_mapping(value: Any, name: str, expected_keys: set[str]) -> Mapping[str, Any]:
  mapping = _require_mapping(value, name)
  if set(mapping) != expected_keys:
    raise ValueError(f"{name} must contain exactly: {', '.join(sorted(expected_keys))}")
  return mapping


def _require_bool(value: Any, name: str) -> bool:
  if type(value) is not bool:
    raise ValueError(f"{name} must be a boolean")
  return value


def _require_string(value: Any, name: str, *, maximum_length: int = 512, allow_empty: bool = False) -> str:
  if not isinstance(value, str):
    raise ValueError(f"{name} must be a string")
  if (not value and not allow_empty) or len(value) > maximum_length or any(ord(char) < 32 for char in value):
    raise ValueError(f"{name} is empty, too long, or contains control characters")
  return value


def _require_command(value: Any, name: str) -> str:
  command = _require_string(value, name, maximum_length=256)
  if not SAFE_COMMAND.fullmatch(command):
    raise ValueError(f"{name} contains unsupported characters")
  return command


def _require_https_url(value: Any, name: str) -> str:
  url = _require_string(value, name, maximum_length=2048)
  try:
    parsed = urllib.parse.urlsplit(url)
    port = parsed.port
  except ValueError as error:
    raise ValueError(f"{name} is not a valid URL") from error
  if (
    parsed.scheme != "https"
    or not parsed.hostname
    or not re.fullmatch(r"[A-Za-z0-9.-]+", parsed.hostname)
    or parsed.username is not None
    or parsed.password is not None
    or parsed.query
    or parsed.fragment
    or (port is not None and not 1 <= port <= 65535)
  ):
    raise ValueError(f"{name} must be a credential-free HTTPS URL without query or fragment")
  return url


def _require_loopback_http_url(value: Any, name: str) -> str:
  url = _require_string(value, name, maximum_length=2048)
  try:
    parsed = urllib.parse.urlsplit(url)
    port = parsed.port
  except ValueError as error:
    raise ValueError(f"{name} is not a valid URL") from error
  if (
    parsed.scheme != "http"
    or parsed.hostname != "127.0.0.1"
    or port is None
    or not 1 <= port <= 65535
    or parsed.username is not None
    or parsed.password is not None
    or parsed.query
    or parsed.fragment
    or not re.fullmatch(r"/[A-Za-z0-9_./-]*", parsed.path)
  ):
    raise ValueError(f"{name} must use credential-free loopback HTTP with a valid port and path")
  return url


def _require_number(value: Any, name: str, *, minimum: float, maximum: float) -> float:
  if isinstance(value, bool) or not isinstance(value, (int, float)):
    raise ValueError(f"{name} must be numeric")
  parsed = float(value)
  if not math.isfinite(parsed) or parsed < minimum or parsed > maximum:
    raise ValueError(f"{name} must be between {minimum:g} and {maximum:g}")
  return parsed


def _validate_high_threshold(value: Any, name: str, *, maximum: float) -> None:
  pair = _require_mapping(value, name)
  if set(pair) != {"warning", "failure"}:
    raise ValueError(f"{name} must contain exactly warning and failure")
  warning = _require_number(pair["warning"], f"{name}.warning", minimum=0, maximum=maximum)
  failure = _require_number(pair["failure"], f"{name}.failure", minimum=0, maximum=maximum)
  if warning >= failure:
    raise ValueError(f"{name}.warning must be lower than failure")


def _validate_low_threshold(value: Any, name: str, *, maximum: float) -> None:
  pair = _require_mapping(value, name)
  if set(pair) != {"warning_below", "failure_below"}:
    raise ValueError(f"{name} must contain exactly warning_below and failure_below")
  warning = _require_number(pair["warning_below"], f"{name}.warning_below", minimum=0, maximum=maximum)
  failure = _require_number(pair["failure_below"], f"{name}.failure_below", minimum=0, maximum=maximum)
  if failure >= warning:
    raise ValueError(f"{name}.failure_below must be lower than warning_below")


def _validate_thresholds(value: Any) -> None:
  thresholds = _require_mapping(value, "thresholds")
  if set(thresholds) != {"pixel_frame_age_millis", "relay_frame_age_millis", "resources"}:
    raise ValueError("thresholds must contain exactly frame ages and resources")
  _require_number(thresholds["pixel_frame_age_millis"], "thresholds.pixel_frame_age_millis", minimum=1, maximum=60000)
  _require_number(thresholds["relay_frame_age_millis"], "thresholds.relay_frame_age_millis", minimum=1, maximum=60000)
  resources = _require_mapping(thresholds["resources"], "thresholds.resources")
  if set(resources) != {"host", "pixel"}:
    raise ValueError("thresholds.resources must contain exactly host and pixel")
  host = _require_mapping(resources["host"], "thresholds.resources.host")
  if set(host) != {"memory_used_percent", "root_disk_used_percent", "container_cpu_percent", "container_memory_percent"}:
    raise ValueError("thresholds.resources.host has unexpected fields")
  _validate_high_threshold(host["memory_used_percent"], "thresholds.resources.host.memory_used_percent", maximum=100)
  _validate_high_threshold(host["root_disk_used_percent"], "thresholds.resources.host.root_disk_used_percent", maximum=100)
  _validate_high_threshold(host["container_cpu_percent"], "thresholds.resources.host.container_cpu_percent", maximum=10000)
  _validate_high_threshold(host["container_memory_percent"], "thresholds.resources.host.container_memory_percent", maximum=100)
  pixel = _require_mapping(resources["pixel"], "thresholds.resources.pixel")
  if set(pixel) != {"battery_level_percent", "battery_temperature_c", "thermal_status", "memory_used_percent", "data_disk_used_percent"}:
    raise ValueError("thresholds.resources.pixel has unexpected fields")
  _validate_low_threshold(pixel["battery_level_percent"], "thresholds.resources.pixel.battery_level_percent", maximum=100)
  _validate_high_threshold(pixel["battery_temperature_c"], "thresholds.resources.pixel.battery_temperature_c", maximum=100)
  _validate_high_threshold(pixel["thermal_status"], "thresholds.resources.pixel.thermal_status", maximum=6)
  _validate_high_threshold(pixel["memory_used_percent"], "thresholds.resources.pixel.memory_used_percent", maximum=100)
  _validate_high_threshold(pixel["data_disk_used_percent"], "thresholds.resources.pixel.data_disk_used_percent", maximum=100)


def validate_config(config: Mapping[str, Any]) -> None:
  expected_top_level = {
    "version", "enabled", "paused_reason", "repair_mode", "public", "ssh", "containers",
    "container_endpoints", "spacetime", "pixel", "thresholds", "reporting", "standby_devices",
  }
  if set(config) != expected_top_level:
    raise ValueError(f"config must contain exactly: {', '.join(sorted(expected_top_level))}")
  if type(config.get("version")) is not int or config["version"] != 1:
    raise ValueError("config version must be 1")
  _require_bool(config["enabled"], "enabled")
  _require_string(config["paused_reason"], "paused_reason", maximum_length=256, allow_empty=True)
  if config.get("repair_mode") != "disabled":
    raise ValueError("repair_mode must remain disabled; repairs require an explicit external workflow")

  public = _require_exact_mapping(
    config["public"], "public", {"page_url", "livez_url", "protected_health_url", "timeout_seconds"}
  )
  _require_https_url(public["page_url"], "public.page_url")
  _require_https_url(public["livez_url"], "public.livez_url")
  _require_https_url(public["protected_health_url"], "public.protected_health_url")
  _require_number(public["timeout_seconds"], "public.timeout_seconds", minimum=0.1, maximum=120)

  ssh = _require_exact_mapping(
    config["ssh"], "ssh", {"binary", "host", "user", "connect_timeout_seconds", "command_timeout_seconds"}
  )
  _require_command(ssh["binary"], "ssh.binary")
  if not SAFE_NAME.fullmatch(_require_string(ssh["host"], "ssh.host", maximum_length=253)):
    raise ValueError("ssh.host contains unsupported characters")
  if not SAFE_NAME.fullmatch(_require_string(ssh["user"], "ssh.user", maximum_length=64)):
    raise ValueError("ssh.user contains unsupported characters")
  _require_number(ssh["connect_timeout_seconds"], "ssh.connect_timeout_seconds", minimum=1, maximum=120)
  _require_number(ssh["command_timeout_seconds"], "ssh.command_timeout_seconds", minimum=1, maximum=300)

  containers = config["containers"]
  if not isinstance(containers, list) or not containers:
    raise ValueError("containers must be a non-empty array")
  if len(containers) > MAX_MONITORED_CONTAINERS:
    raise ValueError(f"at most {MAX_MONITORED_CONTAINERS} containers may be monitored")
  container_names: list[str] = []
  for index, raw_container in enumerate(containers):
    container = _require_exact_mapping(raw_container, f"containers[{index}]", {"name", "health_required"})
    name = _require_string(container["name"], f"containers[{index}].name", maximum_length=128)
    if not SAFE_NAME.fullmatch(name):
      raise ValueError("container name contains unsupported characters")
    _require_bool(container["health_required"], f"containers[{index}].health_required")
    container_names.append(name)
  if len(set(container_names)) != len(container_names):
    raise ValueError("container names must be unique")

  endpoints = config["container_endpoints"]
  if not isinstance(endpoints, list) or not endpoints or len(endpoints) > MAX_MONITORED_CONTAINERS * 2:
    raise ValueError("container_endpoints must be a non-empty bounded array")
  endpoint_names: list[str] = []
  for index, raw_endpoint in enumerate(endpoints):
    endpoint = _require_exact_mapping(raw_endpoint, f"container_endpoints[{index}]", {"name", "container", "url"})
    name = _require_string(endpoint["name"], f"container_endpoints[{index}].name", maximum_length=128)
    container_name = _require_string(endpoint["container"], f"container_endpoints[{index}].container", maximum_length=128)
    if not SAFE_NAME.fullmatch(name):
      raise ValueError("endpoint name contains unsupported characters")
    if not SAFE_NAME.fullmatch(container_name):
      raise ValueError("endpoint container contains unsupported characters")
    if container_name not in container_names:
      raise ValueError("endpoint container must be one of the configured containers")
    _require_loopback_http_url(endpoint["url"], f"container_endpoints[{index}].url")
    endpoint_names.append(name)
  if len(set(endpoint_names)) != len(endpoint_names):
    raise ValueError("endpoint names must be unique")

  spacetime = _require_exact_mapping(
    config["spacetime"], "spacetime",
    {"binary", "server", "database", "ticket_id", "expected_operator_identity", "timeout_seconds"},
  )
  _require_command(spacetime["binary"], "spacetime.binary")
  _require_https_url(spacetime["server"], "spacetime.server")
  if not SAFE_NAME.fullmatch(_require_string(spacetime["database"], "spacetime.database", maximum_length=128)):
    raise ValueError("spacetime.database contains unsupported characters")
  if not SAFE_TICKET_ID.fullmatch(_require_string(spacetime["ticket_id"], "spacetime.ticket_id", maximum_length=128)):
    raise ValueError("spacetime.ticket_id contains unsupported characters")
  if not SAFE_IDENTITY.fullmatch(_require_string(
    spacetime["expected_operator_identity"], "spacetime.expected_operator_identity", maximum_length=64
  )):
    raise ValueError("spacetime.expected_operator_identity must be a 64-character public identity")
  _require_number(spacetime["timeout_seconds"], "spacetime.timeout_seconds", minimum=1, maximum=120)

  pixel = _require_exact_mapping(
    config["pixel"], "pixel", {"adb_binary", "serial", "timeout_seconds", "curl_path", "health_url"}
  )
  _require_command(pixel["adb_binary"], "pixel.adb_binary")
  if not SAFE_PIXEL_SERIAL.fullmatch(_require_string(pixel["serial"], "pixel.serial", maximum_length=128)):
    raise ValueError("pixel.serial contains unsupported characters")
  _require_number(pixel["timeout_seconds"], "pixel.timeout_seconds", minimum=1, maximum=120)
  curl_path = _require_string(pixel["curl_path"], "pixel.curl_path", maximum_length=512)
  if not curl_path.startswith("/") or not SAFE_COMMAND.fullmatch(curl_path):
    raise ValueError("pixel.curl_path must be a safe absolute path")
  _require_loopback_http_url(pixel["health_url"], "pixel.health_url")

  _validate_thresholds(config["thresholds"])

  reporting = _require_exact_mapping(
    config["reporting"], "reporting", {"max_degraded_evidence_reports"}
  )
  retention = reporting["max_degraded_evidence_reports"]
  if type(retention) is not int or not 1 <= retention <= MAX_EVIDENCE_REPORTS:
    raise ValueError(f"reporting.max_degraded_evidence_reports must be an integer from 1 to {MAX_EVIDENCE_REPORTS}")

  standby_devices = config["standby_devices"]
  if not isinstance(standby_devices, list) or len(standby_devices) > 16:
    raise ValueError("standby_devices must be a bounded array")
  normalized_standby: list[str] = []
  for index, value in enumerate(standby_devices):
    serial = _require_string(value, f"standby_devices[{index}]", maximum_length=128)
    if not SAFE_PIXEL_SERIAL.fullmatch(serial):
      raise ValueError(f"standby_devices[{index}] contains unsupported characters")
    normalized_standby.append(serial)
  if len(set(normalized_standby)) != len(normalized_standby):
    raise ValueError("standby_devices must be unique")


def _safe_json(body: str) -> dict[str, Any] | None:
  try:
    value = json.loads(body)
  except (json.JSONDecodeError, TypeError):
    return None
  return value if isinstance(value, dict) else None


def http_probe(url: str, expected_status: int, timeout_seconds: float) -> dict[str, Any]:
  request = urllib.request.Request(url, headers={"User-Agent": f"pixel-ticket-health-monitor/{VERSION}"})
  body = ""
  try:
    with urllib.request.urlopen(request, timeout=timeout_seconds) as response:
      status = response.status
      body = response.read(65536).decode("utf-8", errors="replace")
  except urllib.error.HTTPError as error:
    status = error.code
    body = error.read(65536).decode("utf-8", errors="replace")
  except (urllib.error.URLError, TimeoutError, OSError) as error:
    return {"ok": False, "status": None, "error": type(error).__name__}
  parsed = _safe_json(body) or {}
  result: dict[str, Any] = {"ok": status == expected_status, "status": status}
  for key in ("ok", "status", "serverVersion", "assetVersion"):
    if key in parsed:
      result[f"body_{key}"] = parsed[key]
  return result


def ssh_base(config: Mapping[str, Any]) -> list[str]:
  return [
    str(config.get("binary", "ssh")),
    "-o", "BatchMode=yes",
    "-o", f"ConnectTimeout={int(config.get('connect_timeout_seconds', 8))}",
    "-o", "ConnectionAttempts=1",
    f"{config['user']}@{config['host']}",
  ]


def ssh_run(config: Mapping[str, Any], remote_command: str, runner: CommandRunner) -> CommandResult:
  timeout = float(config.get("command_timeout_seconds", 12))
  return runner([*ssh_base(config), remote_command], timeout)


def _parse_meminfo(output: str) -> dict[str, Any] | None:
  values: dict[str, int] = {}
  for line in output.splitlines()[:MAX_RESOURCE_LINES]:
    match = re.fullmatch(r"\s*(MemTotal|MemAvailable):\s+(\d+)\s+kB\s*", line)
    if match:
      values[match.group(1)] = int(match.group(2))
  total = values.get("MemTotal", 0)
  available = values.get("MemAvailable", -1)
  if total <= 0 or available < 0 or available > total:
    return None
  return {
    "total_mib": round(total / 1024, 1),
    "available_mib": round(available / 1024, 1),
    "used_percent": round((total - available) * 100 / total, 1),
  }


def _parse_disk_usage(output: str) -> dict[str, Any] | None:
  lines = [line.strip() for line in output.splitlines()[:16] if line.strip()]
  for line in reversed(lines):
    parts = line.split()
    if len(parts) < 6 or not parts[-2].endswith("%"):
      continue
    try:
      total_kib = int(parts[-5])
      used_kib = int(parts[-4])
      available_kib = int(parts[-3])
      used_percent = int(parts[-2][:-1])
    except ValueError:
      continue
    if total_kib <= 0 or min(used_kib, available_kib, used_percent) < 0:
      continue
    return {
      "total_mib": round(total_kib / 1024, 1),
      "used_mib": round(used_kib / 1024, 1),
      "available_mib": round(available_kib / 1024, 1),
      "used_percent": used_percent,
    }
  return None


def _parse_uptime_seconds(output: str) -> int | None:
  try:
    uptime = int(float(output.strip().split()[0]))
  except (IndexError, TypeError, ValueError):
    return None
  return uptime if uptime >= 0 else None


def _parse_percent(value: Any, *, maximum: float) -> float | None:
  match = re.fullmatch(r"\s*(\d+(?:\.\d+)?)%\s*", str(value))
  if not match:
    return None
  parsed = float(match.group(1))
  return round(parsed, 2) if parsed <= maximum else None


def _bounded_metric(value: Any) -> str | None:
  text = str(value).strip()
  if not text or len(text) > MAX_METRIC_TEXT:
    return None
  if not re.fullmatch(r"[0-9A-Za-z.%+ /-]+", text):
    return None
  return text


def _parse_docker_stats(output: str, allowed_names: Sequence[str]) -> dict[str, dict[str, Any]]:
  allowed = set(allowed_names[:MAX_MONITORED_CONTAINERS])
  summaries: dict[str, dict[str, Any]] = {}
  for line in output.splitlines()[:MAX_MONITORED_CONTAINERS]:
    payload = _safe_json(line.strip())
    if not payload:
      continue
    name = str(payload.get("Name", ""))
    if name not in allowed or name in summaries:
      continue
    memory_usage = _bounded_metric(payload.get("MemUsage", ""))
    summary: dict[str, Any] = {
      "cpu_percent": _parse_percent(payload.get("CPUPerc"), maximum=100000),
      "memory_percent": _parse_percent(payload.get("MemPerc"), maximum=100),
      "pids": _as_int(payload.get("PIDs"), -1),
    }
    if memory_usage is not None:
      summary["memory_usage"] = memory_usage
    summaries[name] = summary
  return summaries


def _collect_host_resources(
  ssh_config: Mapping[str, Any],
  container_names: Sequence[str],
  runner: CommandRunner,
) -> dict[str, Any]:
  memory_result = ssh_run(ssh_config, "cat /proc/meminfo", runner)
  disk_result = ssh_run(ssh_config, "df -Pk /", runner)
  uptime_result = ssh_run(ssh_config, "cat /proc/uptime", runner)
  stats_command = "docker stats --no-stream --format " + shlex.quote("{{json .}}")
  if container_names:
    stats_command += " " + " ".join(shlex.quote(name) for name in container_names)
  stats_result = ssh_run(ssh_config, stats_command, runner)

  memory = _parse_meminfo(memory_result.stdout) if memory_result.returncode == 0 else None
  root_disk = _parse_disk_usage(disk_result.stdout) if disk_result.returncode == 0 else None
  uptime_seconds = _parse_uptime_seconds(uptime_result.stdout) if uptime_result.returncode == 0 else None
  docker = _parse_docker_stats(stats_result.stdout, container_names) if stats_result.returncode == 0 else {}
  ok = (
    memory is not None
    and root_disk is not None
    and uptime_seconds is not None
    and len(docker) == len(container_names)
    and all(
      item.get("cpu_percent") is not None
      and item.get("memory_percent") is not None
      and item.get("pids", -1) >= 0
      for item in docker.values()
    )
  )
  return {
    "ok": ok,
    "uptime_seconds": uptime_seconds,
    "memory": memory,
    "root_disk": root_disk,
    "docker": docker,
  }


def collect_public(config: Mapping[str, Any]) -> dict[str, Any]:
  timeout = float(config.get("timeout_seconds", 10))
  root = http_probe(str(config["page_url"]), 200, timeout)
  livez = http_probe(str(config["livez_url"]), 200, timeout)
  protected = http_probe(str(config["protected_health_url"]), 401, timeout)
  return {
    "ok": root["ok"] and livez["ok"] and protected["ok"],
    "root_http": root["status"],
    "livez_http": livez["status"],
    "unauthenticated_health_http": protected["status"],
    "server_version": livez.get("body_serverVersion"),
    "asset_version": livez.get("body_assetVersion"),
  }


def collect_host(
  ssh_config: Mapping[str, Any],
  containers: Iterable[Mapping[str, Any]],
  endpoints: Iterable[Mapping[str, Any]],
  runner: CommandRunner,
) -> dict[str, Any]:
  container_list = list(containers)[:MAX_MONITORED_CONTAINERS]
  endpoint_list = list(endpoints)
  reachability = ssh_run(ssh_config, "true", runner)
  result: dict[str, Any] = {
    "ok": reachability.returncode == 0,
    "ssh": reachability.returncode == 0,
    "containers": {},
    "endpoints": {},
  }
  if reachability.returncode != 0:
    result["error"] = "ssh_unreachable"
    return result

  for item in container_list:
    name = str(item["name"])
    command = f"docker inspect --format '{{{{json .State}}}}' {shlex.quote(name)}"
    inspected = ssh_run(ssh_config, command, runner)
    state = _safe_json(inspected.stdout.strip()) if inspected.returncode == 0 else None
    if not state:
      summary = {"ok": False, "status": "missing", "health": None, "failing_streak": None}
    else:
      raw_health = state.get("Health")
      health = raw_health if isinstance(raw_health, Mapping) else {}
      status = _enum_or_fallback(state.get("Status"), DOCKER_CONTAINER_STATES, fallback="other")
      health_status = _enum_or_fallback(health.get("Status"), DOCKER_HEALTH_STATES, fallback="other")
      raw_failing_streak = health.get("FailingStreak")
      failing_streak = (
        raw_failing_streak
        if type(raw_failing_streak) is int and 0 <= raw_failing_streak <= 1_000_000
        else None
      )
      running = state.get("Running") is True and status == "running"
      health_required = bool(item.get("health_required", False))
      summary = {
        "ok": running and (not health_required or health_status == "healthy"),
        "status": status,
        "health": health_status,
        "failing_streak": failing_streak,
      }
    result["containers"][name] = summary

  for item in endpoint_list:
    name = str(item["name"])
    container = str(item["container"])
    url = str(item["url"])
    inner = (
      f"if command -v curl >/dev/null 2>&1; then curl -fsS --max-time 5 {shlex.quote(url)}; "
      f"elif command -v wget >/dev/null 2>&1; then wget -qO- -T 5 {shlex.quote(url)}; else exit 127; fi"
    )
    command = f"docker exec {shlex.quote(container)} sh -lc {shlex.quote(inner)}"
    checked = ssh_run(ssh_config, command, runner)
    payload = _safe_json(checked.stdout.strip()) if checked.returncode == 0 else None
    endpoint_status = _sanitize_endpoint_status(payload.get("status") if payload else None)
    endpoint_ok = checked.returncode == 0 and payload is not None and (
      payload.get("ok") is True or endpoint_status in {"ok", "healthy"}
    )
    result["endpoints"][name] = {
      "ok": endpoint_ok,
      "status": endpoint_status,
    }

  resource_summary = _collect_host_resources(
    ssh_config,
    [str(item["name"]) for item in container_list],
    runner,
  )
  result["resource_summary"] = resource_summary
  result["ok"] = result["ok"] and all(v["ok"] for v in result["containers"].values()) and all(
    v["ok"] for v in result["endpoints"].values()
  ) and bool(resource_summary["ok"])
  return result


def _parse_sql_table_parts(output: str) -> tuple[list[str], list[dict[str, str]], bool]:
  cells_by_row: list[list[str]] = []
  for raw_line in output.replace("│", "|").splitlines():
    line = raw_line.strip().strip("|").strip()
    if not line or all(char in "-+=: ─┼┬┴╭╮╰╯├┤┌┐└┘" for char in line):
      continue
    cells = [_normalize_cli_cell(cell) for cell in line.split("|")] if "|" in line else [_normalize_cli_cell(line)]
    if any(cells):
      cells_by_row.append(cells)
  if not cells_by_row:
    return [], [], True
  header = cells_by_row[0]
  malformed = not header or any(not cell for cell in header) or len(set(header)) != len(header)
  parsed_rows: list[dict[str, str]] = []
  for row in cells_by_row[1:]:
    if len(row) != len(header):
      malformed = True
      continue
    parsed_rows.append(dict(zip(header, row)))
  return header, parsed_rows, malformed


def parse_sql_table(output: str) -> list[dict[str, str]]:
  _header, rows, malformed = _parse_sql_table_parts(output)
  return [] if malformed else rows


def _normalize_cli_cell(value: str) -> str:
  """Remove one CLI display quote pair without altering the value inside it."""
  text = value.strip()
  if len(text) >= 2 and text[0] == text[-1] and text[0] in {'"', "'"}:
    return text[1:-1]
  return text


def _row_value(row: Mapping[str, str], name: str, default: str = "") -> str:
  wanted = re.sub(r"[^a-z0-9]", "", name.lower())
  for key, value in row.items():
    if re.sub(r"[^a-z0-9]", "", key.lower()) == wanted:
      return value
  return default


def _as_bool(value: Any) -> bool:
  if isinstance(value, bool):
    return value
  return str(value).strip().lower() in {"true", "1", "yes"}


def _as_int(value: Any, default: int = 0) -> int:
  try:
    return int(str(value).strip())
  except (TypeError, ValueError):
    return default


def _strict_bool(value: str) -> bool:
  normalized = value.strip().lower()
  if normalized == "true":
    return True
  if normalized == "false":
    return False
  raise RuntimeError("spacetime_data_invalid")


def _strict_int(value: str, *, minimum: int, maximum: int) -> int:
  normalized = value.strip()
  if not re.fullmatch(r"-?\d+", normalized):
    raise RuntimeError("spacetime_data_invalid")
  parsed = int(normalized)
  if parsed < minimum or parsed > maximum:
    raise RuntimeError("spacetime_data_invalid")
  return parsed


def _enum_or_fallback(
  value: Any,
  allowed: set[str],
  *,
  fallback: str,
  lowercase: bool = True,
) -> str | None:
  if value is None:
    return None
  if not isinstance(value, str):
    return fallback
  text = value.strip()
  if not text:
    return None
  normalized = text.lower() if lowercase else text
  return normalized if normalized in allowed else fallback


def _sanitize_endpoint_status(value: Any) -> str | None:
  return _enum_or_fallback(value, ENDPOINT_STATUS_STATES, fallback="other")


def _strict_enum(value: str, allowed: set[str]) -> str:
  normalized = value.strip().lower()
  if normalized not in allowed:
    raise RuntimeError("spacetime_data_invalid")
  return normalized


def _strict_optional_json_bool(status: Mapping[str, Any], key: str) -> bool | None:
  value = status.get(key)
  if value is None:
    return None
  if type(value) is not bool:
    raise RuntimeError("spacetime_data_invalid")
  return value


def _strict_optional_json_int(status: Mapping[str, Any], key: str) -> int | None:
  value = status.get(key)
  if value is None:
    return None
  if type(value) is not int or value < -1 or value > 10**12:
    raise RuntimeError("spacetime_data_invalid")
  return value


def _strict_optional_json_enum(status: Mapping[str, Any], key: str, allowed: set[str]) -> str | None:
  value = status.get(key)
  if value is None:
    return None
  if not isinstance(value, str):
    raise RuntimeError("spacetime_data_invalid")
  return _strict_enum(value, allowed)


def _verify_spacetime_operator(config: Mapping[str, Any], runner: CommandRunner) -> str | None:
  result = runner(
    [str(config.get("binary", "spacetime")), "login", "show"],
    float(config.get("timeout_seconds", 12)),
  )
  if result.returncode != 0:
    return "spacetime_operator_identity_unavailable"
  match = re.fullmatch(r"\s*You are logged in as ([0-9a-f]{64})\s*", result.stdout)
  if not match:
    return "spacetime_operator_identity_unavailable"
  if match.group(1) != str(config["expected_operator_identity"]):
    return "spacetime_operator_identity_mismatch"
  return None


def spacetime_sql(
  config: Mapping[str, Any],
  sql: str,
  expected_columns: Sequence[str],
  runner: CommandRunner,
) -> list[dict[str, str]]:
  args = [
    str(config.get("binary", "spacetime")), "sql", "--yes",
    "-s", str(config["server"]), str(config["database"]), sql,
  ]
  result = runner(args, float(config.get("timeout_seconds", 12)))
  if result.returncode != 0:
    raise RuntimeError("spacetime_query_failed")
  columns, rows, malformed = _parse_sql_table_parts(result.stdout)
  if malformed or columns != list(expected_columns):
    raise RuntimeError("spacetime_query_schema_invalid")
  return rows


def collect_spacetime(config: Mapping[str, Any], runner: CommandRunner) -> dict[str, Any]:
  identity_error = _verify_spacetime_operator(config, runner)
  if identity_error:
    return {"ok": False, "error": identity_error, "operator_identity_verified": False}
  ticket = str(config["ticket_id"])
  ticket_sql = ticket.replace("'", "''")
  try:
    desired_rows = spacetime_sql(
      config,
      f"SELECT desiredActive, viewerCount, reason FROM ticketremote_stream_desired_state WHERE ticketId = '{ticket_sql}';",
      ["desiredActive", "viewerCount", "reason"],
      runner,
    )
    phone_rows = spacetime_sql(
      config,
      f"SELECT streamState, desiredActive, statusJson FROM ticketremote_phone_current_report WHERE ticketId = '{ticket_sql}';",
      ["streamState", "desiredActive", "statusJson"],
      runner,
    )
    relay_rows = spacetime_sql(
      config,
      f"SELECT videoClients, streamVerdict, lastFrameAgoMillis, statusJson FROM ticketremote_relay_current_report WHERE ticketId = '{ticket_sql}';",
      ["videoClients", "streamVerdict", "lastFrameAgoMillis", "statusJson"],
      runner,
    )
    command_rows = spacetime_sql(
      config,
      f"SELECT status FROM ticketremote_stream_command WHERE ticketId = '{ticket_sql}';",
      ["status"],
      runner,
    )
    if len(desired_rows) != 1 or len(phone_rows) != 1 or len(relay_rows) != 1:
      raise RuntimeError("spacetime_current_state_missing")

    desired = desired_rows[0]
    phone = phone_rows[0]
    relay = relay_rows[0]
    desired_active = _strict_bool(desired["desiredActive"])
    viewer_count = _strict_int(desired["viewerCount"], minimum=0, maximum=1_000_000)
    phone_stream_state = _strict_enum(phone["streamState"], PHONE_STREAM_STATES)
    phone_desired_active = _strict_bool(phone["desiredActive"])
    relay_video_clients = _strict_int(relay["videoClients"], minimum=0, maximum=1_000_000)
    relay_stream_verdict = _strict_enum(relay["streamVerdict"], RELAY_STREAM_VERDICTS)
    relay_last_frame_ago_millis = _strict_int(relay["lastFrameAgoMillis"], minimum=-1, maximum=10**12)
    phone_status = _safe_json(phone["statusJson"])
    relay_status = _safe_json(relay["statusJson"])
    if phone_status is None or relay_status is None:
      raise RuntimeError("spacetime_data_invalid")
    command_statuses = [_strict_enum(row["status"], STREAM_COMMAND_STATES) for row in command_rows]
    selected_phone_status = _select_phone_status(phone_status, strict=True)
    selected_relay_status = _select_relay_status(relay_status, strict=True)
  except RuntimeError as error:
    return {"ok": False, "error": str(error), "operator_identity_verified": True}

  return {
    "ok": True,
    "operator_identity_verified": True,
    "desired_active": desired_active,
    "viewer_count": viewer_count,
    "desired_reason": _enum_or_fallback(desired["reason"], DESIRED_REASON_STATES, fallback="other"),
    "phone_stream_state": phone_stream_state,
    "phone_desired_active": phone_desired_active,
    "phone_status": selected_phone_status,
    "relay_video_clients": relay_video_clients,
    "relay_stream_verdict": relay_stream_verdict,
    "relay_last_frame_ago_millis": relay_last_frame_ago_millis,
    "relay_status": selected_relay_status,
    "pending_stream_commands": sum(1 for status in command_statuses if status not in TERMINAL_COMMAND_STATES),
  }


def _dig(value: Mapping[str, Any], *keys: str, default: Any = None) -> Any:
  current: Any = value
  for key in keys:
    if not isinstance(current, Mapping) or key not in current:
      return default
    current = current[key]
  return current


def _select_phone_status(status: Mapping[str, Any], *, strict: bool = False) -> dict[str, Any]:
  if strict:
    return {
      "stream_active": _strict_optional_json_bool(status, "streamActive"),
      "stream_verdict": _strict_optional_json_enum(status, "streamVerdict", PIXEL_STREAM_VERDICTS),
      "session_state": _strict_optional_json_enum(status, "sessionState", PIXEL_SESSION_STATES),
    }
  return {
    "stream_active": status.get("streamActive") if type(status.get("streamActive")) is bool else None,
    "stream_verdict": _enum_or_fallback(status.get("streamVerdict"), PIXEL_STREAM_VERDICTS, fallback="other"),
    "session_state": _enum_or_fallback(status.get("sessionState"), PIXEL_SESSION_STATES, fallback="other"),
  }


def _select_relay_status(status: Mapping[str, Any], *, strict: bool = False) -> dict[str, Any]:
  if strict:
    return {
      "phone_connected": _strict_optional_json_bool(status, "phoneConnected"),
      "phone_desired": _strict_optional_json_bool(status, "phoneDesired"),
      "phone_stream_state": _strict_optional_json_enum(status, "phoneStreamState", PHONE_STREAM_STATES),
      "live": _strict_optional_json_bool(status, "live"),
      "last_frame_ago_millis": _strict_optional_json_int(status, "lastFrameAgoMillis"),
    }
  return {
    "phone_connected": status.get("phoneConnected") if type(status.get("phoneConnected")) is bool else None,
    "phone_desired": status.get("phoneDesired") if type(status.get("phoneDesired")) is bool else None,
    "phone_stream_state": _enum_or_fallback(status.get("phoneStreamState"), PHONE_STREAM_STATES, fallback="other"),
    "live": status.get("live") if type(status.get("live")) is bool else None,
    "last_frame_ago_millis": status.get("lastFrameAgoMillis") if type(status.get("lastFrameAgoMillis")) is int else None,
  }


def _adb(pixel: Mapping[str, Any], runner: CommandRunner, *args: str, timeout: float | None = None) -> CommandResult:
  return runner(
    [str(pixel.get("adb_binary", "adb")), "-s", str(pixel["serial"]), *args],
    timeout or float(pixel.get("timeout_seconds", 10)),
  )


def _safe_health_bool(value: Any) -> bool | None:
  return value if type(value) is bool else None


def _safe_health_int(value: Any, *, minimum: int = -1, maximum: int = 10**12) -> int | None:
  if type(value) is not int or value < minimum or value > maximum:
    return None
  return value


def _safe_failure_token(value: Any) -> str | None:
  if value is None or value == "":
    return None
  return _enum_or_fallback(value, RECOVERY_FAILURE_REASONS, fallback="reported")


def _select_pixel_health(health: Mapping[str, Any]) -> dict[str, Any]:
  return {
    "ok": _safe_health_bool(health.get("ok")),
    "session_state": _enum_or_fallback(health.get("sessionState"), PIXEL_SESSION_STATES, fallback="other"),
    "stream_active": _safe_health_bool(health.get("streamActive")),
    "stream_verdict": _enum_or_fallback(health.get("streamVerdict"), PIXEL_STREAM_VERDICTS, fallback="other"),
    "visible_frame_age_millis": _safe_health_int(_dig(health, "visibleFrame", "lastFrameAgoMillis")),
    "hardware_h264": {
      "active": _safe_health_bool(_dig(health, "hardwareH264", "active")),
      "available": _safe_health_bool(_dig(health, "hardwareH264", "available")),
      "visibility": _enum_or_fallback(
        _dig(health, "hardwareH264", "lastVisibilityCheckResult"),
        HARDWARE_VISIBILITY_STATES,
        fallback="other",
      ),
    },
    "stream_pipeline": {
      "video_clients": _safe_health_int(_dig(health, "streamPipeline", "videoClients"), minimum=0),
      "encoder_running": _safe_health_bool(_dig(health, "streamPipeline", "encoderRunning")),
      "last_frame_sent_ago_millis": _safe_health_int(_dig(health, "streamPipeline", "lastFrameSentAgoMillis")),
    },
    "ticket_state": _enum_or_fallback(_dig(health, "ticketState", "state"), PIXEL_TICKET_STATES, fallback="other"),
    "vivi_state": _enum_or_fallback(
      _dig(health, "viviState", "state"),
      VIVI_STATES,
      fallback="OTHER_VIVI",
      lowercase=False,
    ),
    "recovery": {
      "desired_stage": _enum_or_fallback(
        _dig(health, "recovery", "desiredRecoveryStage"), RECOVERY_STAGE_STATES, fallback="other"
      ),
      "desired_result": _enum_or_fallback(
        _dig(health, "recovery", "lastDesiredRecoveryResult"), RECOVERY_RESULT_STATES, fallback="other"
      ),
      "desired_failure": _safe_failure_token(_dig(health, "recovery", "lastDesiredRecoveryFailureReason")),
      "stream_stage": _enum_or_fallback(
        _dig(health, "recovery", "streamStage"), RECOVERY_STAGE_STATES, fallback="other"
      ),
      "stream_result": _enum_or_fallback(
        _dig(health, "recovery", "lastStreamRecoveryResult"), RECOVERY_RESULT_STATES, fallback="other"
      ),
    },
  }


def _raw_enum_valid(value: Any, allowed: set[str], *, lowercase: bool = True) -> bool:
  if not isinstance(value, str):
    return False
  normalized = value.strip().lower() if lowercase else value.strip()
  return normalized in allowed


def _raw_int_valid(value: Any, *, minimum: int = -1, maximum: int = 10**12) -> bool:
  return type(value) is int and minimum <= value <= maximum


def _pixel_health_contract_valid(health: Mapping[str, Any]) -> bool:
  if type(health.get("ok")) is not bool:
    return False
  if not _raw_enum_valid(health.get("sessionState"), PIXEL_SESSION_STATES):
    return False
  if type(health.get("streamActive")) is not bool:
    return False
  if not _raw_enum_valid(health.get("streamVerdict"), PIXEL_STREAM_VERDICTS):
    return False

  hardware = health.get("hardwareH264")
  if not isinstance(hardware, Mapping):
    return False
  if type(hardware.get("active")) is not bool or type(hardware.get("available")) is not bool:
    return False
  if not _raw_enum_valid(hardware.get("lastVisibilityCheckResult"), HARDWARE_VISIBILITY_STATES):
    return False

  recovery = health.get("recovery")
  if not isinstance(recovery, Mapping):
    return False
  if not _raw_enum_valid(recovery.get("desiredRecoveryStage"), RECOVERY_STAGE_STATES):
    return False
  if not _raw_enum_valid(recovery.get("lastDesiredRecoveryResult"), RECOVERY_RESULT_STATES):
    return False
  if not _raw_enum_valid(recovery.get("streamStage"), RECOVERY_STAGE_STATES):
    return False
  if not _raw_enum_valid(recovery.get("lastStreamRecoveryResult"), RECOVERY_RESULT_STATES):
    return False
  failure_reason = recovery.get("lastDesiredRecoveryFailureReason")
  if failure_reason is not None and not isinstance(failure_reason, str):
    return False

  ticket_state = health.get("ticketState")
  vivi_state = health.get("viviState")
  if not isinstance(ticket_state, Mapping) or not _raw_enum_valid(ticket_state.get("state"), PIXEL_TICKET_STATES):
    return False
  if not isinstance(vivi_state, Mapping) or not _raw_enum_valid(vivi_state.get("state"), VIVI_STATES, lowercase=False):
    return False

  if health["streamActive"] is False:
    return True

  visible_frame = health.get("visibleFrame")
  pipeline = health.get("streamPipeline")
  if not isinstance(visible_frame, Mapping) or not _raw_int_valid(visible_frame.get("lastFrameAgoMillis"), minimum=0):
    return False
  if not isinstance(pipeline, Mapping):
    return False
  if not _raw_int_valid(pipeline.get("videoClients"), minimum=0):
    return False
  if type(pipeline.get("encoderRunning")) is not bool:
    return False
  if not _raw_int_valid(pipeline.get("lastFrameSentAgoMillis"), minimum=0):
    return False
  return True


def _parse_battery(output: str) -> dict[str, Any] | None:
  fields: dict[str, int] = {}
  for line in output.splitlines()[:MAX_RESOURCE_LINES]:
    match = re.fullmatch(r"\s*(level|status|temperature):\s*(-?\d+)\s*", line)
    if match:
      fields[match.group(1)] = int(match.group(2))
  level = fields.get("level")
  temperature = fields.get("temperature")
  status = fields.get("status")
  if level is None or not 0 <= level <= 100 or temperature is None or status is None:
    return None
  return {
    "level_percent": level,
    "temperature_c": round(temperature / 10, 1),
    "status_code": status,
  }


def _parse_thermal_status(output: str) -> int | None:
  for line in output.splitlines()[:MAX_RESOURCE_LINES]:
    match = re.fullmatch(r"\s*Thermal Status:\s*(-?\d+)\s*", line, flags=re.IGNORECASE)
    if match:
      status = int(match.group(1))
      return status if status >= 0 else None
  return None


def _collect_pixel_resources(config: Mapping[str, Any], runner: CommandRunner) -> dict[str, Any]:
  battery_result = _adb(config, runner, "shell", "dumpsys", "battery")
  thermal_result = _adb(config, runner, "shell", "dumpsys", "thermalservice")
  memory_result = _adb(config, runner, "shell", "cat", "/proc/meminfo")
  disk_result = _adb(config, runner, "shell", "df", "-Pk", "/data")

  battery = _parse_battery(battery_result.stdout) if battery_result.returncode == 0 else None
  thermal_status = _parse_thermal_status(thermal_result.stdout) if thermal_result.returncode == 0 else None
  memory = _parse_meminfo(memory_result.stdout) if memory_result.returncode == 0 else None
  data_disk = _parse_disk_usage(disk_result.stdout) if disk_result.returncode == 0 else None
  return {
    "ok": battery is not None and thermal_status is not None and memory is not None and data_disk is not None,
    "battery": battery,
    "thermal_status": thermal_status,
    "memory": memory,
    "data_disk": data_disk,
  }


def collect_pixel(config: Mapping[str, Any], runner: CommandRunner) -> dict[str, Any]:
  state = _adb(config, runner, "get-state")
  adb_state = _enum_or_fallback(state.stdout.strip(), ADB_STATES, fallback="other")
  result: dict[str, Any] = {"ok": False, "adb_state": adb_state}
  if state.returncode != 0 or adb_state != "device":
    result["error"] = "adb_unreachable"
    return result

  curl_path = str(config["curl_path"])
  health_url = str(config["health_url"])
  health_command = f"{shlex.quote(curl_path)} -fsS --max-time 5 {shlex.quote(health_url)}"
  health_result = _adb(config, runner, "shell", "su", "-c", health_command)
  health = _safe_json(health_result.stdout.strip()) if health_result.returncode == 0 else None
  if not health:
    result["error"] = "pixel_health_unavailable"
    return result

  accelerometer = _adb(config, runner, "shell", "settings", "get", "system", "accelerometer_rotation")
  rotation = _adb(config, runner, "shell", "settings", "get", "system", "user_rotation")
  accelerometer_value = _as_int(accelerometer.stdout.strip(), -1)
  rotation_value = _as_int(rotation.stdout.strip(), -1)
  resources = _collect_pixel_resources(config, runner)
  health_contract_ok = _pixel_health_contract_valid(health)
  result.update({
    "ok": health.get("ok") is True and health_contract_ok and accelerometer_value == 0 and rotation_value == 0 and bool(resources["ok"]),
    "health_contract_ok": health_contract_ok,
    "health": _select_pixel_health(health),
    "portrait_lock": {
      "ok": accelerometer_value == 0 and rotation_value == 0,
      "accelerometer_rotation": accelerometer_value,
      "user_rotation": rotation_value,
    },
    "resources": resources,
  })
  return result


def _resource_number(value: Any, *, minimum: float = 0, maximum: float = 10000) -> float | None:
  if isinstance(value, bool) or not isinstance(value, (int, float)):
    return None
  parsed = float(value)
  return parsed if minimum <= parsed <= maximum else None


def _classify_high_resource(
  value: float,
  threshold: Mapping[str, Any],
  failure_name: str,
  warning_message: str,
  failures: list[str],
  warnings: list[str],
) -> None:
  if value >= float(threshold["failure"]):
    failures.append(failure_name)
  elif value >= float(threshold["warning"]):
    warnings.append(warning_message)


def _classify_low_resource(
  value: float,
  threshold: Mapping[str, Any],
  failure_name: str,
  warning_message: str,
  failures: list[str],
  warnings: list[str],
) -> None:
  if value <= float(threshold["failure_below"]):
    failures.append(failure_name)
  elif value <= float(threshold["warning_below"]):
    warnings.append(warning_message)


def _evaluate_resource_thresholds(
  host: Mapping[str, Any],
  pixel: Mapping[str, Any],
  thresholds: Mapping[str, Any],
) -> tuple[list[str], list[str]]:
  failures: list[str] = []
  warnings: list[str] = []
  resources = thresholds["resources"]

  if host.get("ok") is True:
    summary = host.get("resource_summary")
    host_values: dict[str, float | None] = {}
    docker_values: list[tuple[float | None, float | None]] = []
    if isinstance(summary, Mapping):
      memory = summary.get("memory")
      root_disk = summary.get("root_disk")
      docker = summary.get("docker")
      host_values = {
        "memory": _resource_number(memory.get("used_percent"), maximum=100) if isinstance(memory, Mapping) else None,
        "root_disk": _resource_number(root_disk.get("used_percent"), maximum=100) if isinstance(root_disk, Mapping) else None,
      }
      if isinstance(docker, Mapping) and docker:
        for item in docker.values():
          if not isinstance(item, Mapping):
            docker_values.append((None, None))
            continue
          docker_values.append((
            _resource_number(item.get("cpu_percent")),
            _resource_number(item.get("memory_percent"), maximum=100),
          ))
    if any(value is None for value in host_values.values()) or not docker_values or any(
      cpu is None or memory is None for cpu, memory in docker_values
    ):
      failures.append("host_resource_metrics_invalid")
    else:
      host_thresholds = resources["host"]
      _classify_high_resource(
        host_values["memory"], host_thresholds["memory_used_percent"], "host_memory_pressure",
        "Host memory usage is above its warning threshold.", failures, warnings,
      )
      _classify_high_resource(
        host_values["root_disk"], host_thresholds["root_disk_used_percent"], "host_root_disk_pressure",
        "Host root disk usage is above its warning threshold.", failures, warnings,
      )
      for cpu, memory in docker_values:
        _classify_high_resource(
          cpu, host_thresholds["container_cpu_percent"], "host_container_cpu_pressure",
          "A Ticket container is above its CPU warning threshold.", failures, warnings,
        )
        _classify_high_resource(
          memory, host_thresholds["container_memory_percent"], "host_container_memory_pressure",
          "A Ticket container is above its memory warning threshold.", failures, warnings,
        )

  if pixel.get("ok") is True:
    summary = pixel.get("resources")
    pixel_values: dict[str, float | None] = {}
    if isinstance(summary, Mapping):
      battery = summary.get("battery")
      memory = summary.get("memory")
      data_disk = summary.get("data_disk")
      pixel_values = {
        "battery_level": _resource_number(battery.get("level_percent"), maximum=100) if isinstance(battery, Mapping) else None,
        "battery_temperature": _resource_number(battery.get("temperature_c"), maximum=100) if isinstance(battery, Mapping) else None,
        "thermal_status": _resource_number(summary.get("thermal_status"), maximum=6),
        "memory": _resource_number(memory.get("used_percent"), maximum=100) if isinstance(memory, Mapping) else None,
        "data_disk": _resource_number(data_disk.get("used_percent"), maximum=100) if isinstance(data_disk, Mapping) else None,
      }
    if set(pixel_values) != {"battery_level", "battery_temperature", "thermal_status", "memory", "data_disk"} or any(
      value is None for value in pixel_values.values()
    ):
      failures.append("pixel_resource_metrics_invalid")
    else:
      pixel_thresholds = resources["pixel"]
      _classify_low_resource(
        pixel_values["battery_level"], pixel_thresholds["battery_level_percent"], "pixel_battery_critical",
        "Pixel battery level is below its warning threshold.", failures, warnings,
      )
      _classify_high_resource(
        pixel_values["battery_temperature"], pixel_thresholds["battery_temperature_c"], "pixel_battery_temperature_critical",
        "Pixel battery temperature is above its warning threshold.", failures, warnings,
      )
      _classify_high_resource(
        pixel_values["thermal_status"], pixel_thresholds["thermal_status"], "pixel_thermal_critical",
        "Pixel thermal status is above its warning threshold.", failures, warnings,
      )
      _classify_high_resource(
        pixel_values["memory"], pixel_thresholds["memory_used_percent"], "pixel_memory_pressure",
        "Pixel memory usage is above its warning threshold.", failures, warnings,
      )
      _classify_high_resource(
        pixel_values["data_disk"], pixel_thresholds["data_disk_used_percent"], "pixel_data_disk_pressure",
        "Pixel data disk usage is above its warning threshold.", failures, warnings,
      )

  return list(dict.fromkeys(failures)), list(dict.fromkeys(warnings))


def _pixel_recovery_failed(recovery: Mapping[str, Any]) -> bool:
  return (
    recovery.get("desired_stage") == "failed"
    or recovery.get("desired_result") == "failed"
    or bool(recovery.get("desired_failure"))
    or recovery.get("stream_stage") in {"blocked", "failed"}
    or recovery.get("stream_result") == "failed"
  )


def evaluate_snapshot(
  snapshot: Mapping[str, Any],
  thresholds: Mapping[str, Any],
  standby_devices: Sequence[Any],
) -> dict[str, Any]:
  public = snapshot.get("public", {})
  host = snapshot.get("host", {})
  spacetime = snapshot.get("spacetime", {})
  pixel = snapshot.get("pixel", {})
  failures: list[str] = []
  warnings: list[str] = []

  for name, surface in (("public", public), ("host", host), ("spacetime", spacetime), ("pixel", pixel)):
    if not isinstance(surface, Mapping) or surface.get("ok") is not True:
      failures.append(f"{name}_unhealthy")
  if not standby_devices:
    warnings.append("Only one physical Pixel is configured; standby failover cannot be proven without a second device.")

  resource_failures, resource_warnings = _evaluate_resource_thresholds(
    host if isinstance(host, Mapping) else {},
    pixel if isinstance(pixel, Mapping) else {},
    thresholds,
  )
  failures.extend(resource_failures)
  warnings.extend(resource_warnings)

  spacetime_ok = isinstance(spacetime, Mapping) and spacetime.get("ok") is True
  pixel_ok = isinstance(pixel, Mapping) and pixel.get("ok") is True
  active_viewer: bool | None = None
  viewer_mode = "unknown"
  pixel_health = pixel.get("health", {}) if isinstance(pixel.get("health"), Mapping) else {}
  if pixel_ok and not pixel.get("portrait_lock", {}).get("ok"):
    failures.append("portrait_unlocked")

  if spacetime_ok:
    desired_active = bool(spacetime.get("desired_active"))
    viewer_count = _as_int(spacetime.get("viewer_count"))
    active_viewer = desired_active or viewer_count > 0
    viewer_mode = "active_viewer" if active_viewer else "no_active_viewer"
    relay_status = spacetime.get("relay_status", {}) if isinstance(spacetime.get("relay_status"), Mapping) else {}

    if _as_int(spacetime.get("pending_stream_commands")) != 0:
      failures.append("pending_stream_commands")

    if active_viewer:
      if not desired_active or viewer_count < 1:
        failures.append("viewer_desired_state_mismatch")
      if spacetime.get("phone_stream_state") != "streaming" or not spacetime.get("phone_desired_active"):
        failures.append("phone_report_not_streaming")
      if spacetime.get("relay_stream_verdict") != "live" or _as_int(spacetime.get("relay_video_clients")) < 1:
        failures.append("relay_not_live")
      relay_max = _as_int(thresholds.get("relay_frame_age_millis"), 1000)
      relay_age = _as_int(spacetime.get("relay_last_frame_ago_millis"), -1)
      if relay_age < 0 or relay_age > relay_max:
        failures.append("relay_frame_stale")
      if not relay_status.get("phone_connected") or not relay_status.get("phone_desired") or not relay_status.get("live"):
        failures.append("relay_phone_state_mismatch")
      if str(relay_status.get("phone_stream_state", "")).lower() != "streaming":
        failures.append("relay_phone_not_streaming")

      if pixel_ok:
        if pixel_health.get("session_state") != "live" or not pixel_health.get("stream_active") or pixel_health.get("stream_verdict") != "live":
          failures.append("pixel_stream_not_live")
        pixel_max = _as_int(thresholds.get("pixel_frame_age_millis"), 1500)
        pixel_age = _as_int(pixel_health.get("visible_frame_age_millis"), -1)
        if pixel_age < 0 or pixel_age > pixel_max:
          failures.append("pixel_frame_stale")
        hardware = pixel_health.get("hardware_h264", {})
        if not hardware.get("active") or hardware.get("visibility") != "visible":
          failures.append("pixel_hardware_capture_not_visible")
        pipeline = pixel_health.get("stream_pipeline", {})
        if _as_int(pipeline.get("video_clients")) < 1 or not pipeline.get("encoder_running"):
          failures.append("pixel_pipeline_not_live")
        pipeline_age = _as_int(pipeline.get("last_frame_sent_ago_millis"), -1)
        if pipeline_age < 0 or pipeline_age > pixel_max:
          failures.append("pixel_pipeline_frame_stale")
        if pixel_health.get("ticket_state") != "live" or pixel_health.get("vivi_state") != "TICKET_DETAIL":
          failures.append("pixel_ticket_state_not_live")
        recovery = pixel_health.get("recovery", {})
        if isinstance(recovery, Mapping) and _pixel_recovery_failed(recovery):
          failures.append("pixel_recovery_failed")
      warnings.append("Authenticated browser proof was not collected by the standalone monitor; backend live proof remains authoritative for unattended checks.")
    else:
      if desired_active or viewer_count != 0:
        failures.append("idle_desired_state_mismatch")
      if pixel_ok:
        if pixel_health.get("stream_active"):
          failures.append("idle_pixel_stream_still_active")
        if pixel_health.get("stream_verdict") != "idle":
          failures.append("idle_pixel_stream_verdict")
        session_state = pixel_health.get("session_state")
        ticket_state = pixel_health.get("ticket_state")
        if (
          session_state not in HEALTHY_IDLE_SESSION_STATES
          or ticket_state not in HEALTHY_IDLE_SESSION_STATES
          or ticket_state != session_state
        ):
          failures.append("idle_pixel_state_not_settled")
        hardware = pixel_health.get("hardware_h264", {})
        if hardware.get("active") is not False:
          failures.append("idle_pixel_hardware_capture_active")
        if hardware.get("available") is not True:
          failures.append("pixel_hardware_capture_unavailable")
        recovery = pixel_health.get("recovery", {})
        if not isinstance(recovery, Mapping) or _pixel_recovery_failed(recovery):
          failures.append("pixel_recovery_failed")
      if spacetime.get("relay_stream_verdict") not in {"idle", "", None} or _as_int(spacetime.get("relay_video_clients")) != 0:
        failures.append("idle_relay_still_active")

  unique_failures = list(dict.fromkeys(failures))
  status = "degraded" if unique_failures else ("healthy_live" if active_viewer else "healthy_idle")
  return {
    "status": status,
    "viewer_mode": viewer_mode,
    "stream_verdict": "live" if active_viewer is True and not unique_failures else ("idle" if active_viewer is False and not unique_failures else "degraded"),
    "frame_age_millis": pixel_health.get("visible_frame_age_millis") if active_viewer is True and pixel_ok else None,
    "failures": unique_failures,
    "warnings": warnings,
  }


def atomic_write_json(path: Path, value: Mapping[str, Any]) -> None:
  path.parent.mkdir(parents=True, exist_ok=True)
  os.chmod(path.parent, 0o755)
  descriptor, temporary_name = tempfile.mkstemp(prefix=f".{path.name}.", suffix=".tmp", dir=path.parent)
  temporary = Path(temporary_name)
  try:
    with os.fdopen(descriptor, "w", encoding="utf-8") as handle:
      json.dump(value, handle, indent=2, sort_keys=True)
      handle.write("\n")
      handle.flush()
      os.fsync(handle.fileno())
    os.chmod(temporary, 0o644)
    os.replace(temporary, path)
  finally:
    temporary.unlink(missing_ok=True)


def _managed_evidence_directories(evidence_root: Path) -> list[Path]:
  if not evidence_root.exists():
    return []
  managed: list[Path] = []
  for child in evidence_root.iterdir():
    if not child.is_dir() or not MANAGED_EVIDENCE_DIRECTORY.fullmatch(child.name):
      continue
    entries = list(child.iterdir())
    if len(entries) == 1 and entries[0].name == "summary.json" and entries[0].is_file():
      managed.append(child)
  return sorted(managed, key=lambda path: path.name, reverse=True)


def prune_evidence_reports(evidence_root: Path, max_reports: int) -> None:
  if type(max_reports) is not int or not 1 <= max_reports <= MAX_EVIDENCE_REPORTS:
    raise ValueError("evidence retention is outside the validated range")
  for directory in _managed_evidence_directories(evidence_root)[max_reports:]:
    (directory / "summary.json").unlink()
    directory.rmdir()


def build_report(config: Mapping[str, Any], runner: CommandRunner = default_runner) -> dict[str, Any]:
  snapshot = {
    "public": collect_public(config["public"]),
    "host": collect_host(config["ssh"], config["containers"], config["container_endpoints"], runner),
    "spacetime": collect_spacetime(config["spacetime"], runner),
    "pixel": collect_pixel(config["pixel"], runner),
  }
  verdict = evaluate_snapshot(snapshot, config["thresholds"], config.get("standby_devices", []))
  return {
    "timestamp": utc_now(),
    "monitor_version": VERSION,
    **verdict,
    "actions": [],
    "checked_surfaces": snapshot,
    "repair_attempted": False,
    "repair_result": "disabled",
    "no_browser_profile_changes": True,
  }


def write_report(report: dict[str, Any], output: Path, evidence_root: Path, max_evidence_reports: int) -> None:
  if report["status"] in {"degraded", "blocked"}:
    stamp = report["timestamp"].replace("-", "").replace(":", "")
    evidence_root.mkdir(parents=True, exist_ok=True)
    os.chmod(evidence_root, 0o755)
    directory = evidence_root / stamp
    directory.mkdir(parents=True, exist_ok=True)
    os.chmod(directory, 0o755)
    evidence_path = directory / "summary.json"
    report["evidence_directory"] = str(directory)
    atomic_write_json(evidence_path, report)
  prune_evidence_reports(evidence_root, max_evidence_reports)
  atomic_write_json(output, report)


def parse_args(argv: Sequence[str]) -> argparse.Namespace:
  parser = argparse.ArgumentParser(description=__doc__)
  parser.add_argument("--config", type=Path, required=True)
  parser.add_argument("--output", type=Path, default=Path("state/ticket-health-monitor/latest.json"))
  parser.add_argument("--evidence-root", type=Path, default=Path("ops/evidence/ticket-health-monitor"))
  parser.add_argument("--check-config", action="store_true", help="Validate configuration without any network or device checks")
  parser.add_argument("--evaluate-snapshot", type=Path, help="Evaluate an already-collected snapshot without external checks")
  return parser.parse_args(argv)


def main(argv: Sequence[str] | None = None) -> int:
  args = parse_args(argv or sys.argv[1:])
  try:
    config = load_json(args.config)
    validate_config(config)
  except (OSError, ValueError, json.JSONDecodeError) as error:
    print(f"ticket health monitor config error: {error}", file=sys.stderr)
    return 2
  if args.check_config:
    print("Ticket health monitor configuration is valid and remains paused." if not config.get("enabled") else "Ticket health monitor configuration is valid and enabled.")
    return 0
  if args.evaluate_snapshot:
    snapshot = load_json(args.evaluate_snapshot)
    verdict = evaluate_snapshot(snapshot, config["thresholds"], config.get("standby_devices", []))
    print(json.dumps(verdict, indent=2, sort_keys=True))
    return 0 if verdict["status"].startswith("healthy") else 1
  if not config.get("enabled"):
    print("Ticket health monitor is paused in product configuration; no probes or repairs were run.")
    return 3

  started = time.monotonic()
  report = build_report(config)
  report["duration_millis"] = int((time.monotonic() - started) * 1000)
  write_report(
    report,
    args.output,
    args.evidence_root,
    config["reporting"]["max_degraded_evidence_reports"],
  )
  print(f"Ticket health: {report['status']} ({report['viewer_mode']})")
  return 0 if report["status"].startswith("healthy") else 1


if __name__ == "__main__":
  raise SystemExit(main())
