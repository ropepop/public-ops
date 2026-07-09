#!/usr/bin/env python3
"""Read-only Ticket health collector and contract evaluator.

This intentionally contains no repair or deployment path. It produces a compact, atomic latest
snapshot and writes timestamped evidence only for degraded or blocked runs.
"""

from __future__ import annotations

import argparse
import json
import os
import re
import shlex
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.request
from dataclasses import dataclass
from datetime import datetime, timezone
from pathlib import Path
from typing import Any, Callable, Iterable, Mapping, Sequence


VERSION = "1"
SAFE_NAME = re.compile(r"^[A-Za-z0-9_.-]+$")
SAFE_TICKET_ID = re.compile(r"^[A-Za-z0-9_.:-]+$")
TERMINAL_COMMAND_STATES = {"succeeded", "failed", "expired", "canceled", "cancelled", "completed"}


@dataclass(frozen=True)
class CommandResult:
  returncode: int
  stdout: str
  stderr: str


CommandRunner = Callable[[Sequence[str], float], CommandResult]


def utc_now() -> str:
  return datetime.now(timezone.utc).replace(microsecond=0).isoformat().replace("+00:00", "Z")


def default_runner(args: Sequence[str], timeout_seconds: float) -> CommandResult:
  try:
    completed = subprocess.run(
      list(args),
      capture_output=True,
      text=True,
      timeout=timeout_seconds,
      check=False,
      env={**os.environ, "LC_ALL": "C"},
    )
    return CommandResult(completed.returncode, completed.stdout, completed.stderr)
  except (OSError, subprocess.TimeoutExpired) as error:
    return CommandResult(124, "", str(error))


def load_json(path: Path) -> dict[str, Any]:
  with path.open("r", encoding="utf-8") as handle:
    value = json.load(handle)
  if not isinstance(value, dict):
    raise ValueError(f"{path} must contain a JSON object")
  return value


def validate_config(config: Mapping[str, Any]) -> None:
  if config.get("version") != 1:
    raise ValueError("config version must be 1")
  if config.get("repair_mode") != "disabled":
    raise ValueError("repair_mode must remain disabled; repairs require an explicit external workflow")
  for key in ("public", "ssh", "containers", "container_endpoints", "spacetime", "pixel", "thresholds"):
    if key not in config:
      raise ValueError(f"missing config section: {key}")
  ssh = config["ssh"]
  if not SAFE_NAME.fullmatch(str(ssh.get("host", ""))):
    raise ValueError("ssh.host contains unsupported characters")
  if not SAFE_NAME.fullmatch(str(ssh.get("user", ""))):
    raise ValueError("ssh.user contains unsupported characters")
  for container in config["containers"]:
    if not SAFE_NAME.fullmatch(str(container.get("name", ""))):
      raise ValueError("container name contains unsupported characters")
  for endpoint in config["container_endpoints"]:
    if not SAFE_NAME.fullmatch(str(endpoint.get("name", ""))):
      raise ValueError("endpoint name contains unsupported characters")
    if not SAFE_NAME.fullmatch(str(endpoint.get("container", ""))):
      raise ValueError("endpoint container contains unsupported characters")
    url = str(endpoint.get("url", ""))
    if not re.fullmatch(r"http://127\.0\.0\.1:\d+/[A-Za-z0-9_./-]*", url):
      raise ValueError(f"container endpoint must use loopback HTTP: {url}")
  spacetime = config["spacetime"]
  if not SAFE_TICKET_ID.fullmatch(str(spacetime.get("ticket_id", ""))):
    raise ValueError("spacetime.ticket_id contains unsupported characters")
  pixel = config["pixel"]
  if not re.fullmatch(r"[A-Za-z0-9_.:-]+", str(pixel.get("serial", ""))):
    raise ValueError("pixel.serial contains unsupported characters")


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

  for item in containers:
    name = str(item["name"])
    command = f"docker inspect --format '{{{{json .State}}}}' {shlex.quote(name)}"
    inspected = ssh_run(ssh_config, command, runner)
    state = _safe_json(inspected.stdout.strip()) if inspected.returncode == 0 else None
    if not state:
      summary = {"ok": False, "status": "missing", "health": None, "failing_streak": None}
    else:
      health = state.get("Health") if isinstance(state.get("Health"), dict) else {}
      health_status = health.get("Status")
      running = bool(state.get("Running")) and str(state.get("Status", "")).lower() == "running"
      health_required = bool(item.get("health_required", False))
      summary = {
        "ok": running and (not health_required or health_status == "healthy"),
        "status": state.get("Status"),
        "health": health_status,
        "failing_streak": health.get("FailingStreak"),
      }
    result["containers"][name] = summary

  for item in endpoints:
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
    endpoint_ok = checked.returncode == 0 and payload is not None and (
      payload.get("ok") is True or str(payload.get("status", "")).lower() in {"ok", "healthy"}
    )
    result["endpoints"][name] = {
      "ok": endpoint_ok,
      "status": payload.get("status") if payload else None,
    }

  resources = ssh_run(
    ssh_config,
    "LC_ALL=C uptime; df -Pk / | tail -n 1",
    runner,
  )
  if resources.returncode == 0:
    lines = [line.strip() for line in resources.stdout.splitlines() if line.strip()]
    result["resource_summary"] = lines[:2]
  result["ok"] = result["ok"] and all(v["ok"] for v in result["containers"].values()) and all(
    v["ok"] for v in result["endpoints"].values()
  )
  return result


def parse_sql_table(output: str) -> list[dict[str, str]]:
  rows: list[list[str]] = []
  for raw_line in output.replace("│", "|").splitlines():
    line = raw_line.strip().strip("|").strip()
    if "|" not in line:
      continue
    if not line or all(char in "-+=: ─┼┬┴╭╮╰╯" for char in line):
      continue
    cells = [cell.strip() for cell in line.split("|")]
    if any(cells):
      rows.append(cells)
  if len(rows) < 2:
    return []
  header = rows[0]
  return [dict(zip(header, row)) for row in rows[1:] if len(row) == len(header)]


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


def spacetime_sql(config: Mapping[str, Any], sql: str, runner: CommandRunner) -> list[dict[str, str]]:
  args = [
    str(config.get("binary", "spacetime")), "sql", "--anonymous", "--yes",
    "-s", str(config["server"]), str(config["database"]), sql,
  ]
  result = runner(args, float(config.get("timeout_seconds", 12)))
  if result.returncode != 0:
    raise RuntimeError("spacetime_query_failed")
  return parse_sql_table(result.stdout)


def collect_spacetime(config: Mapping[str, Any], runner: CommandRunner) -> dict[str, Any]:
  ticket = str(config["ticket_id"])
  ticket_sql = ticket.replace("'", "''")
  try:
    desired_rows = spacetime_sql(
      config,
      f"SELECT desiredActive, viewerCount, reason FROM ticketremote_stream_desired_state WHERE ticketId = '{ticket_sql}';",
      runner,
    )
    phone_rows = spacetime_sql(
      config,
      f"SELECT streamState, desiredActive, statusJson FROM ticketremote_phone_current_report WHERE ticketId = '{ticket_sql}';",
      runner,
    )
    relay_rows = spacetime_sql(
      config,
      f"SELECT videoClients, streamVerdict, lastFrameAgoMillis, statusJson FROM ticketremote_relay_current_report WHERE ticketId = '{ticket_sql}';",
      runner,
    )
    command_rows = spacetime_sql(
      config,
      f"SELECT status FROM ticketremote_stream_command WHERE ticketId = '{ticket_sql}';",
      runner,
    )
  except RuntimeError as error:
    return {"ok": False, "error": str(error)}
  if not desired_rows or not phone_rows or not relay_rows:
    return {"ok": False, "error": "spacetime_current_state_missing"}

  desired_active = any(_as_bool(_row_value(row, "desiredActive")) for row in desired_rows)
  viewer_count = max((_as_int(_row_value(row, "viewerCount")) for row in desired_rows), default=0)
  phone = phone_rows[0]
  relay = relay_rows[0]
  phone_status = _safe_json(_row_value(phone, "statusJson")) or {}
  relay_status = _safe_json(_row_value(relay, "statusJson")) or {}
  pending = sum(
    1 for row in command_rows
    if _row_value(row, "status").strip().lower() not in TERMINAL_COMMAND_STATES
  )
  return {
    "ok": True,
    "desired_active": desired_active,
    "viewer_count": viewer_count,
    "desired_reason": _row_value(desired_rows[0], "reason"),
    "phone_stream_state": _row_value(phone, "streamState").strip().lower(),
    "phone_desired_active": _as_bool(_row_value(phone, "desiredActive")),
    "phone_status": _select_phone_status(phone_status),
    "relay_video_clients": _as_int(_row_value(relay, "videoClients")),
    "relay_stream_verdict": _row_value(relay, "streamVerdict").strip().lower(),
    "relay_last_frame_ago_millis": _as_int(_row_value(relay, "lastFrameAgoMillis"), -1),
    "relay_status": _select_relay_status(relay_status),
    "pending_stream_commands": pending,
  }


def _dig(value: Mapping[str, Any], *keys: str, default: Any = None) -> Any:
  current: Any = value
  for key in keys:
    if not isinstance(current, Mapping) or key not in current:
      return default
    current = current[key]
  return current


def _select_phone_status(status: Mapping[str, Any]) -> dict[str, Any]:
  return {
    "stream_active": status.get("streamActive"),
    "stream_verdict": status.get("streamVerdict"),
    "session_state": status.get("sessionState"),
  }


def _select_relay_status(status: Mapping[str, Any]) -> dict[str, Any]:
  return {
    "phone_connected": status.get("phoneConnected"),
    "phone_desired": status.get("phoneDesired"),
    "phone_stream_state": status.get("phoneStreamState"),
    "live": status.get("live"),
    "last_frame_ago_millis": status.get("lastFrameAgoMillis"),
  }


def _adb(pixel: Mapping[str, Any], runner: CommandRunner, *args: str, timeout: float | None = None) -> CommandResult:
  return runner(
    [str(pixel.get("adb_binary", "adb")), "-s", str(pixel["serial"]), *args],
    timeout or float(pixel.get("timeout_seconds", 10)),
  )


def _select_pixel_health(health: Mapping[str, Any]) -> dict[str, Any]:
  return {
    "ok": health.get("ok"),
    "session_state": health.get("sessionState"),
    "stream_active": health.get("streamActive"),
    "stream_verdict": health.get("streamVerdict"),
    "visible_frame_age_millis": _dig(health, "visibleFrame", "lastFrameAgoMillis"),
    "hardware_h264": {
      "active": _dig(health, "hardwareH264", "active"),
      "available": _dig(health, "hardwareH264", "available"),
      "visibility": _dig(health, "hardwareH264", "lastVisibilityCheckResult"),
    },
    "stream_pipeline": {
      "video_clients": _dig(health, "streamPipeline", "videoClients"),
      "encoder_running": _dig(health, "streamPipeline", "encoderRunning"),
      "last_frame_sent_ago_millis": _dig(health, "streamPipeline", "lastFrameSentAgoMillis"),
    },
    "ticket_state": _dig(health, "ticketState", "state"),
    "vivi_state": _dig(health, "viviState", "state"),
    "recovery": {
      "desired_stage": _dig(health, "recovery", "desiredRecoveryStage"),
      "desired_result": _dig(health, "recovery", "lastDesiredRecoveryResult"),
      "desired_failure": _dig(health, "recovery", "lastDesiredRecoveryFailureReason"),
      "stream_stage": _dig(health, "recovery", "streamStage"),
      "stream_result": _dig(health, "recovery", "lastStreamRecoveryResult"),
    },
  }


def collect_pixel(config: Mapping[str, Any], runner: CommandRunner) -> dict[str, Any]:
  state = _adb(config, runner, "get-state")
  result: dict[str, Any] = {"ok": False, "adb_state": state.stdout.strip()}
  if state.returncode != 0 or state.stdout.strip() != "device":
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
  result.update({
    "ok": bool(health.get("ok")) and accelerometer_value == 0 and rotation_value == 0,
    "health": _select_pixel_health(health),
    "portrait_lock": {
      "ok": accelerometer_value == 0 and rotation_value == 0,
      "accelerometer_rotation": accelerometer_value,
      "user_rotation": rotation_value,
    },
  })
  return result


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
    if not isinstance(surface, Mapping) or not surface.get("ok"):
      failures.append(f"{name}_unhealthy")
  if not standby_devices:
    warnings.append("Only one physical Pixel is configured; standby failover cannot be proven without a second device.")

  desired_active = bool(spacetime.get("desired_active"))
  viewer_count = _as_int(spacetime.get("viewer_count"))
  active_viewer = desired_active or viewer_count > 0
  viewer_mode = "active_viewer" if active_viewer else "no_active_viewer"
  pixel_health = pixel.get("health", {}) if isinstance(pixel.get("health"), Mapping) else {}
  relay_status = spacetime.get("relay_status", {}) if isinstance(spacetime.get("relay_status"), Mapping) else {}

  if _as_int(spacetime.get("pending_stream_commands")) != 0:
    failures.append("pending_stream_commands")
  if not pixel.get("portrait_lock", {}).get("ok"):
    failures.append("portrait_unlocked")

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
    if recovery.get("desired_stage") == "failed" or recovery.get("desired_result") == "failed" or recovery.get("desired_failure") or recovery.get("stream_stage") == "blocked" or recovery.get("stream_result") == "failed":
      failures.append("pixel_recovery_failed")
    warnings.append("Authenticated browser proof was not collected by the standalone monitor; backend live proof remains authoritative for unattended checks.")
  else:
    if desired_active or viewer_count != 0:
      failures.append("idle_desired_state_mismatch")
    if pixel_health.get("stream_active"):
      failures.append("idle_pixel_stream_still_active")
    if pixel_health.get("stream_verdict") not in {"idle", None}:
      failures.append("idle_pixel_stream_verdict")
    if spacetime.get("relay_stream_verdict") not in {"idle", "", None} or _as_int(spacetime.get("relay_video_clients")) != 0:
      failures.append("idle_relay_still_active")
    if pixel_health.get("hardware_h264", {}).get("available") is False:
      failures.append("pixel_hardware_capture_unavailable")

  unique_failures = list(dict.fromkeys(failures))
  status = "degraded" if unique_failures else ("healthy_live" if active_viewer else "healthy_idle")
  return {
    "status": status,
    "viewer_mode": viewer_mode,
    "stream_verdict": "live" if active_viewer and not unique_failures else ("idle" if not active_viewer and not unique_failures else "degraded"),
    "frame_age_millis": pixel_health.get("visible_frame_age_millis") if active_viewer else None,
    "failures": unique_failures,
    "warnings": warnings,
  }


def atomic_write_json(path: Path, value: Mapping[str, Any]) -> None:
  path.parent.mkdir(parents=True, exist_ok=True)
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


def write_report(report: dict[str, Any], output: Path, evidence_root: Path) -> None:
  if report["status"] in {"degraded", "blocked"}:
    stamp = report["timestamp"].replace("-", "").replace(":", "")
    directory = evidence_root / stamp
    directory.mkdir(parents=True, exist_ok=True)
    evidence_path = directory / "summary.json"
    report["evidence_directory"] = str(directory)
    atomic_write_json(evidence_path, report)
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
  write_report(report, args.output, args.evidence_root)
  print(f"Ticket health: {report['status']} ({report['viewer_mode']})")
  return 0 if report["status"].startswith("healthy") else 1


if __name__ == "__main__":
  raise SystemExit(main())
