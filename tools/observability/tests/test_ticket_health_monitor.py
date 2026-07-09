import importlib.util
import json
import sys
import tempfile
import unittest
from pathlib import Path


MODULE_PATH = Path(__file__).resolve().parents[1] / "ticket_health_monitor.py"
SPEC = importlib.util.spec_from_file_location("ticket_health_monitor", MODULE_PATH)
monitor = importlib.util.module_from_spec(SPEC)
assert SPEC and SPEC.loader
sys.modules[SPEC.name] = monitor
SPEC.loader.exec_module(monitor)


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
    "host": {"ok": True},
    "spacetime": {
      "ok": True,
      "desired_active": active,
      "viewer_count": 1 if active else 0,
      "phone_stream_state": "streaming" if active else "idle",
      "phone_desired_active": active,
      "relay_video_clients": 1 if active else 0,
      "relay_stream_verdict": "live" if active else "idle",
      "relay_last_frame_ago_millis": 100 if active else -1,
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
    },
  }


class TicketHealthMonitorTest(unittest.TestCase):
  def test_idle_contract_does_not_require_a_running_stream(self):
    verdict = monitor.evaluate_snapshot(
      healthy_snapshot(active=False),
      {"pixel_frame_age_millis": 1500, "relay_frame_age_millis": 1000},
      [],
    )

    self.assertEqual("healthy_idle", verdict["status"])
    self.assertEqual("no_active_viewer", verdict["viewer_mode"])
    self.assertEqual([], verdict["failures"])
    self.assertTrue(any("standby" in warning for warning in verdict["warnings"]))

  def test_live_contract_requires_fresh_pixel_and_relay_frames(self):
    snapshot = healthy_snapshot(active=True)

    healthy = monitor.evaluate_snapshot(snapshot, {"pixel_frame_age_millis": 1500, "relay_frame_age_millis": 1000}, [])
    snapshot["pixel"]["health"]["visible_frame_age_millis"] = 1501
    degraded = monitor.evaluate_snapshot(snapshot, {"pixel_frame_age_millis": 1500, "relay_frame_age_millis": 1000}, [])

    self.assertEqual("healthy_live", healthy["status"])
    self.assertEqual("degraded", degraded["status"])
    self.assertIn("pixel_frame_stale", degraded["failures"])

  def test_no_viewer_with_running_pixel_stream_is_degraded(self):
    snapshot = healthy_snapshot(active=False)
    snapshot["pixel"]["health"]["stream_active"] = True
    snapshot["pixel"]["health"]["stream_verdict"] = "waiting_keyframe"

    verdict = monitor.evaluate_snapshot(snapshot, {"pixel_frame_age_millis": 1500, "relay_frame_age_millis": 1000}, [])

    self.assertEqual("degraded", verdict["status"])
    self.assertIn("idle_pixel_stream_still_active", verdict["failures"])

  def test_sql_table_parser_handles_ascii_and_box_drawing_tables(self):
    ascii_rows = monitor.parse_sql_table("desiredActive | viewerCount\n--------------+------------\nfalse         | 0\n")
    box_rows = monitor.parse_sql_table("│ streamVerdict │ videoClients │\n├───────────────┼──────────────┤\n│ live          │ 1            │\n")

    self.assertEqual("false", ascii_rows[0]["desiredActive"])
    self.assertEqual("1", box_rows[0]["videoClients"])

  def test_atomic_writer_replaces_output_and_keeps_user_readable_mode(self):
    with tempfile.TemporaryDirectory() as directory:
      output = Path(directory) / "latest.json"
      monitor.atomic_write_json(output, {"status": "healthy_idle"})
      first = json.loads(output.read_text(encoding="utf-8"))
      monitor.atomic_write_json(output, {"status": "degraded"})
      second = json.loads(output.read_text(encoding="utf-8"))

      self.assertEqual("healthy_idle", first["status"])
      self.assertEqual("degraded", second["status"])
      self.assertEqual(0o644, output.stat().st_mode & 0o777)


if __name__ == "__main__":
  unittest.main()
