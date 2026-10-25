"""Explicit config/verdict contracts through the current native CLI only."""
import json
import subprocess
import tempfile
import unittest
from pathlib import Path
from datetime import datetime, timedelta, timezone

ROOT=Path(__file__).resolve().parents[2]
CONFIG_PATH=ROOT/'tools/ticket_health_monitor.config.json'
BINARY=ROOT/'tools/go/bin/ticket-health-monitor'

class CurrentMonitorCLI:
  @staticmethod
  def validate_config(config):
    with tempfile.TemporaryDirectory(prefix='monitor-config-') as raw:
      path=Path(raw)/'config.json';path.write_text(json.dumps(config))
      result=subprocess.run([str(BINARY),'--config',str(path),'--check-config'],capture_output=True,text=True,timeout=5)
      if result.returncode!=0:raise ValueError(result.stderr)
      return config

  @staticmethod
  def evaluate_snapshot(snapshot,thresholds,standby):
    with tempfile.TemporaryDirectory(prefix='monitor-verdict-') as raw:
      root=Path(raw);config=json.loads(CONFIG_PATH.read_text())
      config.update(thresholds=thresholds,standby_devices=standby)
      (root/'config.json').write_text(json.dumps(config));(root/'snapshot.json').write_text(json.dumps(snapshot))
      result=subprocess.run([str(BINARY),'--config',str(root/'config.json'),'--evaluate-snapshot',str(root/'snapshot.json')],capture_output=True,text=True,timeout=5)
      assert result.returncode in (0,1) and not result.stderr,(result.returncode,result.stderr)
      return json.loads(result.stdout)

monitor=CurrentMonitorCLI()


def default_thresholds() -> dict:
  return {
    "pixel_frame_age_millis": {"warning": 1500, "failure": 3000},
    "relay_frame_age_millis": {"warning": 1000, "failure": 3000},
    "resources": {
      "host": {
        "memory_used_percent": {"warning": 80, "failure": 92},
        "root_disk_used_percent": {"warning": 80, "failure": 90},
        "container_cpu_percent": {"warning": 100, "failure": 250},
        "container_memory_percent": {"warning": 20, "failure": 40},
      },
      "pixel": {
        "battery_level_percent": {"warning_below": 25, "failure_below": 10},
        "battery_temperature_c": {"warning": 40, "failure": 45},
        "thermal_status": {"warning": 2, "failure": 4},
        "memory_used_percent": {"warning": 85, "failure": 95},
        "data_disk_used_percent": {"warning": 80, "failure": 90},
      },
    },
  }

def raw_pixel_health(active: bool) -> dict:
  health = {
    "ok": True,
    "sessionState": "live" if active else "stopped",
    "streamActive": active,
    "streamVerdict": "live" if active else "idle",
    "hardwareH264": {
      "active": active,
      "available": True,
      "lastVisibilityCheckResult": "visible" if active else "idle",
    },
    "recovery": {
      "streamStage": "healthy",
      "lastStreamRecoveryResult": "none",
      "lastStreamRecoveryFailureReason": None,
    },
    "ticketState": {"state": "live" if active else "stopped"},
    "viviState": {"state": "TICKET_DETAIL"},
  }
  if active:
    health.update({
      "streamPipeline": {"videoClients": 1, "lastFrameSentAgoMillis": 100},
    })
  return health

def healthy_snapshot(active: bool) -> dict:
  pixel_health = {
    "ok": True,
    "session_state": "live" if active else "stopped",
    "stream_active": active,
    "stream_verdict": "live" if active else "idle",
    "visible_frame_age_millis": 200 if active else None,
    "hardware_h264": {"active": active, "available": True, "visibility": "visible" if active else "idle"},
    "stream_pipeline": {
      "video_clients": 1 if active else 0,
      "encoder_running": active,
      "last_frame_sent_ago_millis": 200 if active else None,
    },
    "ticket_state": "live" if active else "stopped",
    "vivi_state": "TICKET_DETAIL",
    "recovery": {
      "desired_stage": "idle",
      "desired_result": "succeeded",
      "desired_failure": "",
      "stream_stage": "idle",
      "stream_result": "succeeded",
    },
  }
  return {
    "public": {"ok": True},
    "host": {
      "ok": True,
      "resource_summary": {
        "memory": {"used_percent": 30},
        "root_disk": {"used_percent": 20},
        "docker": {"ticket": {"cpu_percent": 1, "memory_percent": 2}},
      },
    },
    "spacetime": {
      "ok": True,
      "desired_active": active,
      "viewer_count": 1 if active else 0,
      "phone_stream_state": "streaming" if active else "idle",
      "phone_desired_active": active,
      "relay_video_clients": 1 if active else 0,
      "relay_stream_verdict": "live" if active else "idle",
      "relay_last_frame_ago_millis": 100 if active else -1,
      "relay_report_age_millis": 100,
      "page_open_warm": {"retained_sessions": 0, "remaining_millis": 0},
      "relay_status": {
        "phone_connected": True,
        "phone_desired": active,
        "phone_stream_state": "streaming" if active else "idle",
        "live": active,
        "last_frame_ago_millis": 100 if active else None,
      },
      "pending_stream_commands": 0,
    },
    "pixel": {
      "ok": True,
      "adb_state": "device",
      "health": pixel_health,
      "portrait_lock": {"ok": True, "accelerometer_rotation": 0, "user_rotation": 0},
      "resources": {
        "battery": {"level_percent": 80, "temperature_c": 32},
        "thermal_status": 0,
        "memory": {"used_percent": 70},
        "data_disk": {"used_percent": 20},
      },
      "ticket_lifecycle": {
        "ok": True,
        "stuck_helper_count": 0,
        "stuck_start_stop_count": 0,
        "oldest_age_seconds": None,
      },
    },
  }

class TicketHealthMonitorTest(unittest.TestCase):
  def warm_snapshot(self):
    snapshot = healthy_snapshot(active=True)
    snapshot["spacetime"].update({
      "relay_video_clients": 0, "relay_stream_verdict": "waiting_keyframe",
      "relay_last_frame_ago_millis": 60000,
      "page_open_warm": {"retained_sessions": 1, "remaining_millis": 60000},
    })
    snapshot["spacetime"]["relay_status"]["live"] = False
    snapshot["pixel"]["health"]["stream_verdict"] = "waiting_keyframe"
    snapshot["pixel"]["health"]["visible_frame_age_millis"] = 60000
    snapshot["pixel"]["health"]["stream_pipeline"]["last_frame_sent_ago_millis"] = 60000
    return snapshot
  def test_config_requires_public_operator_identity_and_forbids_tokens(self):
    config_path = CONFIG_PATH
    config = json.loads(config_path.read_text(encoding="utf-8"))
    monitor.validate_config(config)

    missing_identity = json.loads(json.dumps(config))
    del missing_identity["spacetime"]["expected_operator_identity"]
    with self.assertRaises(ValueError):
      monitor.validate_config(missing_identity)

    token_config = json.loads(json.dumps(config))
    token_config["spacetime"]["token"] = "must-not-be-accepted"
    with self.assertRaises(ValueError):
      monitor.validate_config(token_config)

  def test_config_strictly_validates_resource_thresholds(self):
    config_path = CONFIG_PATH
    config = json.loads(config_path.read_text(encoding="utf-8"))
    broken_configs = []

    missing_resources = json.loads(json.dumps(config))
    del missing_resources["thresholds"]["resources"]
    broken_configs.append(missing_resources)

    boolean_threshold = json.loads(json.dumps(config))
    boolean_threshold["thresholds"]["resources"]["host"]["memory_used_percent"]["warning"] = True
    broken_configs.append(boolean_threshold)

    reversed_high = json.loads(json.dumps(config))
    reversed_high["thresholds"]["resources"]["pixel"]["memory_used_percent"] = {"warning": 96, "failure": 95}
    broken_configs.append(reversed_high)

    reversed_low = json.loads(json.dumps(config))
    reversed_low["thresholds"]["resources"]["pixel"]["battery_level_percent"] = {
      "warning_below": 10,
      "failure_below": 25,
    }
    broken_configs.append(reversed_low)

    extra_field = json.loads(json.dumps(config))
    extra_field["thresholds"]["resources"]["host"]["unexpected"] = {"warning": 1, "failure": 2}
    broken_configs.append(extra_field)

    for broken in broken_configs:
      with self.subTest(config=broken):
        with self.assertRaises(ValueError):
          monitor.validate_config(broken)

  def test_config_rejects_unknown_missing_mistyped_and_nonfinite_values(self):
    config_path = CONFIG_PATH
    config = json.loads(config_path.read_text(encoding="utf-8"))
    broken_configs = []

    extra_top_level = json.loads(json.dumps(config))
    extra_top_level["unexpected"] = "not-allowed"
    broken_configs.append(extra_top_level)

    string_enabled = json.loads(json.dumps(config))
    string_enabled["enabled"] = "false"
    broken_configs.append(string_enabled)

    missing_public_url = json.loads(json.dumps(config))
    del missing_public_url["public"]["page_url"]
    broken_configs.append(missing_public_url)

    mistyped_containers = json.loads(json.dumps(config))
    mistyped_containers["containers"] = "not-an-array"
    broken_configs.append(mistyped_containers)

    nonfinite_threshold = json.loads(json.dumps(config))
    nonfinite_threshold["thresholds"]["resources"]["host"]["memory_used_percent"]["warning"] = float("nan")
    broken_configs.append(nonfinite_threshold)

    boolean_retention = json.loads(json.dumps(config))
    boolean_retention["reporting"]["max_degraded_evidence_reports"] = True
    broken_configs.append(boolean_retention)

    unknown_endpoint_container = json.loads(json.dumps(config))
    unknown_endpoint_container["container_endpoints"][0]["container"] = "not-configured"
    broken_configs.append(unknown_endpoint_container)

    invalid_loopback_port = json.loads(json.dumps(config))
    invalid_loopback_port["pixel"]["health_url"] = "http://127.0.0.1:99999/api/v1/health"
    broken_configs.append(invalid_loopback_port)

    duplicate_container = json.loads(json.dumps(config))
    duplicate_container["containers"].append(json.loads(json.dumps(duplicate_container["containers"][0])))
    broken_configs.append(duplicate_container)

    for broken in broken_configs:
      with self.subTest(config=broken):
        with self.assertRaises(ValueError):
          monitor.validate_config(broken)

  def test_idle_contract_does_not_require_a_running_stream(self):
    verdict = monitor.evaluate_snapshot(
      healthy_snapshot(active=False),
      default_thresholds(),
      [],
    )

    self.assertEqual("healthy_idle", verdict["status"])
    self.assertEqual("no_active_viewer", verdict["viewer_mode"])
    self.assertEqual([], verdict["failures"])
    self.assertTrue(any("standby" in warning for warning in verdict["warnings"]))

  def test_resource_warning_thresholds_do_not_degrade_an_otherwise_healthy_snapshot(self):
    snapshot = healthy_snapshot(active=False)
    snapshot["host"]["resource_summary"]["memory"]["used_percent"] = 85
    snapshot["pixel"]["resources"]["battery"]["level_percent"] = 20
    snapshot["pixel"]["resources"]["memory"]["used_percent"] = 90

    verdict = monitor.evaluate_snapshot(snapshot, default_thresholds(), ["standby-present"])

    self.assertEqual("healthy_idle", verdict["status"])
    self.assertEqual([], verdict["failures"])
    self.assertTrue(any("Host memory" in warning for warning in verdict["warnings"]))
    self.assertTrue(any("battery level" in warning for warning in verdict["warnings"]))
    self.assertTrue(any("Pixel memory" in warning for warning in verdict["warnings"]))

  def test_resource_failure_thresholds_degrade_with_specific_findings(self):
    snapshot = healthy_snapshot(active=False)
    snapshot["host"]["resource_summary"]["root_disk"]["used_percent"] = 95
    snapshot["host"]["resource_summary"]["docker"]["ticket"] = {"cpu_percent": 300, "memory_percent": 45}
    snapshot["pixel"]["resources"] = {
      "battery": {"level_percent": 5, "temperature_c": 46},
      "thermal_status": 4,
      "memory": {"used_percent": 96},
      "data_disk": {"used_percent": 91},
    }

    verdict = monitor.evaluate_snapshot(snapshot, default_thresholds(), ["standby-present"])

    self.assertEqual("degraded", verdict["status"])
    self.assertEqual({
      "host_root_disk_pressure",
      "host_container_cpu_pressure",
      "host_container_memory_pressure",
      "pixel_battery_critical",
      "pixel_battery_temperature_critical",
      "pixel_thermal_critical",
      "pixel_memory_pressure",
      "pixel_data_disk_pressure",
    }, set(verdict["failures"]))

  def test_ticket_lifecycle_stuck_degrades_an_otherwise_healthy_snapshot(self):
    snapshot = healthy_snapshot(active=False)
    snapshot["pixel"]["ticket_lifecycle"] = {
      "ok": True,
      "stuck_helper_count": 2,
      "stuck_start_stop_count": 2,
      "oldest_age_seconds": 44908,
    }

    verdict = monitor.evaluate_snapshot(snapshot, default_thresholds(), ["standby-present"])

    self.assertEqual("degraded", verdict["status"])
    self.assertIn("pixel_ticket_lifecycle_stuck", verdict["failures"])

  def test_ticket_lifecycle_summary_rejects_mistyped_negative_and_inconsistent_values(self):
    malformed = [
      {"ok": True, "stuck_helper_count": "1", "stuck_start_stop_count": 0, "oldest_age_seconds": 61},
      {"ok": True, "stuck_helper_count": 0, "stuck_start_stop_count": -1, "oldest_age_seconds": None},
      {"ok": True, "stuck_helper_count": 0, "stuck_start_stop_count": 0, "oldest_age_seconds": "none"},
      {"ok": True, "stuck_helper_count": 1, "stuck_start_stop_count": 0, "oldest_age_seconds": None},
    ]

    for lifecycle in malformed:
      with self.subTest(lifecycle=lifecycle):
        snapshot = healthy_snapshot(active=False)
        snapshot["pixel"]["ticket_lifecycle"] = lifecycle
        verdict = monitor.evaluate_snapshot(snapshot, default_thresholds(), ["standby-present"])
        self.assertEqual("degraded", verdict["status"])
        self.assertIn("pixel_ticket_lifecycle_metrics_invalid", verdict["failures"])

  def test_unknown_host_or_pixel_does_not_add_resource_secondary_failures(self):
    snapshot = healthy_snapshot(active=False)
    snapshot["host"] = {"ok": False, "error": "ssh_unreachable"}
    snapshot["pixel"] = {"ok": False, "error": "adb_unreachable"}

    verdict = monitor.evaluate_snapshot(snapshot, default_thresholds(), ["standby-present"])

    self.assertEqual(["host_unhealthy", "pixel_unhealthy"], verdict["failures"])

  def test_truthy_non_boolean_surface_health_fails_closed(self):
    snapshot = healthy_snapshot(active=False)
    snapshot["public"]["ok"] = "true"
    snapshot["host"]["ok"] = 1
    snapshot["spacetime"]["ok"] = "true"
    snapshot["pixel"]["ok"] = 1

    verdict = monitor.evaluate_snapshot(snapshot, default_thresholds(), ["standby-present"])

    self.assertEqual("degraded", verdict["status"])
    self.assertEqual("unknown", verdict["viewer_mode"])
    self.assertEqual(
      ["public_unhealthy", "host_unhealthy", "spacetime_unhealthy", "pixel_unhealthy"],
      verdict["failures"],
    )

  def test_missing_resource_metrics_fail_closed_when_primary_surface_claims_healthy(self):
    snapshot = healthy_snapshot(active=False)
    del snapshot["host"]["resource_summary"]["memory"]["used_percent"]
    snapshot["pixel"]["resources"] = {}

    verdict = monitor.evaluate_snapshot(snapshot, default_thresholds(), ["standby-present"])

    self.assertIn("host_resource_metrics_invalid", verdict["failures"])
    self.assertIn("pixel_resource_metrics_invalid", verdict["failures"])

  def test_live_contract_requires_fresh_pixel_and_relay_frames(self):
    snapshot = healthy_snapshot(active=True)

    healthy = monitor.evaluate_snapshot(snapshot, default_thresholds(), [])
    snapshot["pixel"]["health"]["visible_frame_age_millis"] = 3001
    degraded = monitor.evaluate_snapshot(snapshot, default_thresholds(), [])

    self.assertEqual("healthy_live", healthy["status"])
    self.assertEqual("degraded", degraded["status"])
    self.assertIn("pixel_frame_stale", degraded["failures"])

  def test_live_contract_rejects_client_disconnected_states(self):
    snapshot = healthy_snapshot(active=True)
    snapshot["spacetime"]["phone_stream_state"] = "client_disconnected"
    snapshot["spacetime"]["relay_status"]["phone_stream_state"] = "client_disconnected"
    snapshot["pixel"]["health"]["session_state"] = "client_disconnected"
    snapshot["pixel"]["health"]["ticket_state"] = "client_disconnected"

    verdict = monitor.evaluate_snapshot(snapshot, default_thresholds(), ["standby-present"])

    self.assertEqual("degraded", verdict["status"])
    self.assertIn("phone_report_not_streaming", verdict["failures"])
    self.assertIn("relay_phone_not_streaming", verdict["failures"])
    self.assertIn("pixel_stream_not_live", verdict["failures"])
    self.assertIn("pixel_ticket_state_not_live", verdict["failures"])

  def test_no_viewer_with_running_pixel_stream_is_degraded(self):
    snapshot = healthy_snapshot(active=False)
    snapshot["pixel"]["health"]["stream_active"] = True
    snapshot["pixel"]["health"]["stream_verdict"] = "waiting_keyframe"

    verdict = monitor.evaluate_snapshot(snapshot, default_thresholds(), [])

    self.assertEqual("degraded", verdict["status"])
    self.assertIn("idle_pixel_stream_still_active", verdict["failures"])

  def test_idle_contract_rejects_unsettled_state_active_capture_and_failed_recovery(self):
    cases = []
    live_session = healthy_snapshot(active=False)
    live_session["pixel"]["health"]["session_state"] = "live"
    live_session["pixel"]["health"]["ticket_state"] = "live"
    cases.append((live_session, "idle_pixel_state_not_settled"))

    attention_session = healthy_snapshot(active=False)
    attention_session["pixel"]["health"]["session_state"] = "needs_attention"
    attention_session["pixel"]["health"]["ticket_state"] = "needs_attention"
    cases.append((attention_session, "idle_pixel_state_not_settled"))

    active_capture = healthy_snapshot(active=False)
    active_capture["pixel"]["health"]["hardware_h264"]["active"] = True
    cases.append((active_capture, "idle_pixel_hardware_capture_active"))

    blocked_recovery = healthy_snapshot(active=False)
    blocked_recovery["pixel"]["health"]["recovery"]["stream_stage"] = "blocked"
    cases.append((blocked_recovery, "pixel_recovery_failed"))

    reported_failure = healthy_snapshot(active=False)
    reported_failure["pixel"]["health"]["recovery"]["desired_failure"] = "reported"
    cases.append((reported_failure, "pixel_recovery_failed"))

    for snapshot, expected_failure in cases:
      with self.subTest(expected_failure=expected_failure):
        verdict = monitor.evaluate_snapshot(snapshot, default_thresholds(), ["standby-present"])
        self.assertEqual("degraded", verdict["status"])
        self.assertIn(expected_failure, verdict["failures"])

  def test_intentional_warmth_does_not_require_browser_frames(self):
    for verdict in ("idle", "waiting_keyframe"):
      snapshot = self.warm_snapshot()
      snapshot["spacetime"]["relay_stream_verdict"] = verdict
      result = monitor.evaluate_snapshot(snapshot, default_thresholds(), [])
      self.assertEqual("healthy_warm", result["status"], result)
      self.assertEqual("warm_no_viewer", result["viewer_mode"])
      self.assertIsNone(result["frame_age_millis"])

  def test_warmth_never_hides_expiry_missing_evidence_or_device_failure(self):
    for case in ("expired", "missing", "stale_report", "missing_report", "future_report",
                 "phone_disconnected", "capture_stopped", "failed_recovery", "no_demand"):
      with self.subTest(case=case):
        snapshot = self.warm_snapshot()
        state, health = snapshot["spacetime"], snapshot["pixel"]["health"]
        if case == "expired":
          state["page_open_warm"]["remaining_millis"] = 0
        elif case == "missing":
          state["page_open_warm"] = None
        elif case == "stale_report":
          state["relay_report_age_millis"] = 5001
        elif case == "missing_report":
          del state["relay_report_age_millis"]
        elif case == "future_report":
          state["relay_report_age_millis"] = -1
        elif case == "phone_disconnected":
          state["relay_status"]["phone_connected"] = False
        elif case == "capture_stopped":
          health["stream_pipeline"]["encoder_running"] = False
        elif case == "failed_recovery":
          health["recovery"]["stream_stage"] = "failed"
        elif case == "no_demand":
          state["desired_active"] = False
          state["viewer_count"] = 0
        self.assertEqual("degraded", monitor.evaluate_snapshot(snapshot, default_thresholds(), [])["status"])

  def test_active_viewer_cannot_borrow_warm_freshness_exemption(self):
    snapshot = self.warm_snapshot()
    snapshot["spacetime"]["relay_video_clients"] = 1
    result = monitor.evaluate_snapshot(snapshot, default_thresholds(), [])
    self.assertEqual("degraded", result["status"])
    self.assertIn("relay_frame_stale", result["failures"])

  def test_frame_warning_and_exact_failure_boundaries(self):
    for age in (1000, 1500, 1501, 2000, 3000, 3001):
      with self.subTest(age=age):
        snapshot = healthy_snapshot(active=True)
        snapshot["spacetime"]["relay_last_frame_ago_millis"] = age
        snapshot["pixel"]["health"]["visible_frame_age_millis"] = age
        snapshot["pixel"]["health"]["stream_pipeline"]["last_frame_sent_ago_millis"] = age
        result = monitor.evaluate_snapshot(snapshot, default_thresholds(), [])
        self.assertEqual("degraded" if age > 3000 else "healthy_live", result["status"], result)
        if 1500 < age <= 3000:
          self.assertTrue(any("early-warning" in value for value in result["warnings"]))

  def test_frame_limits_cannot_weaken_product_contract(self):
    config = json.loads((CONFIG_PATH).read_text())
    for value in (3000, {"warning": 3000, "failure": 3000}, {"warning": 1000, "failure": 3001},
                  {"warning": True, "failure": 3000}, {"warning": 1000, "failure": float("inf")}):
      with self.subTest(value=value):
        config["thresholds"]["relay_frame_age_millis"] = value
        with self.assertRaises(ValueError):
          monitor.validate_config(config)

  def test_unknown_spacetime_state_does_not_invent_live_or_idle_failures(self):
    snapshot = healthy_snapshot(active=False)
    snapshot["spacetime"] = {"ok": False, "error": "spacetime_query_failed"}
    snapshot["pixel"]["health"]["stream_active"] = True
    snapshot["pixel"]["health"]["stream_verdict"] = "live"

    verdict = monitor.evaluate_snapshot(
      snapshot,
      default_thresholds(),
      ["standby-present"],
    )

    self.assertEqual("degraded", verdict["status"])
    self.assertEqual("unknown", verdict["viewer_mode"])
    self.assertEqual(["spacetime_unhealthy"], verdict["failures"])

  def test_unknown_pixel_state_does_not_invent_pixel_secondary_failures(self):
    snapshot = healthy_snapshot(active=True)
    snapshot["pixel"] = {"ok": False, "error": "pixel_health_unavailable"}

    verdict = monitor.evaluate_snapshot(
      snapshot,
      default_thresholds(),
      ["standby-present"],
    )

    self.assertEqual("degraded", verdict["status"])
    self.assertEqual(["pixel_unhealthy"], verdict["failures"])
    self.assertIsNone(verdict["frame_age_millis"])

if __name__=="__main__":unittest.main()
