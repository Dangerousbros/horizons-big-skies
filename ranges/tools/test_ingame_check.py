import math
import unittest
from unittest.mock import Mock, patch

from ingame_check import capture_pose, check_height, move_camera, preview_heights, shot_pose


class PreviewHeightsTest(unittest.TestCase):
    def test_rejects_invalid_rows(self):
        for output, error in (
            ("1 2 ground nan", "invalid preview ground"),
            ("1 2 ground inf", "invalid preview ground"),
            ("1 2 ground", "malformed preview column"),
            ("1 2 water 1", "invalid preview ground"),
            ("1 2 ground 10\n1 2 ground 11", "duplicate preview column"),
            ("1 3 ground 10", "unexpected preview column"),
            ("", "preview omitted 1 requested columns"),
        ):
            with self.subTest(output=output):
                with patch("ingame_check.HEIGHT_OFFSETS", ((0, 0),)), patch("ingame_check.run", return_value=output):
                    with self.assertRaisesRegex(RuntimeError, error):
                        preview_heights("preview", 1, [{"target": {"x": 1, "z": 2}}])

    def test_deduplicates_overlapping_stops(self):
        run = Mock(return_value="1 2 ground 105.0 water 108.0 t 0.24 h 0.97")
        spot = {"target": {"x": 1, "z": 2}}
        with patch("ingame_check.HEIGHT_OFFSETS", ((0, 0),)), patch("ingame_check.run", run):
            self.assertEqual(preview_heights("preview", 1, [spot, spot]), {(1, 2): 105.0})
        run.assert_called_once_with("preview", "col", "1", "--surface", "1", "2", timeout=90)


class HeightCheckTest(unittest.TestCase):
    def test_reports_unloaded_chunk_without_scanning_blocks(self):
        ctl = Mock(return_value={"loaded": False})
        result = check_height(ctl, 1, 2, 105.0)
        ctl.assert_called_once_with("block", 1, -64, 2)
        self.assertFalse(result["chunk_loaded"])
        self.assertIsNone(result["delta"])
        self.assertTrue(result["outside_tolerance"])

    def test_reports_solid_height_under_water(self):
        ctl = Mock(side_effect=[{"loaded": True}, {"blocks": [
            [1, 104, 2, "minecraft:stone"], [1, 107, 2, "minecraft:water[level=0]"],
        ]}])
        result = check_height(ctl, 1, 2, 105.0)
        self.assertTrue(result["chunk_loaded"])
        self.assertEqual(result["top_solid"], 104)
        self.assertEqual(result["delta"], -1.0)
        self.assertFalse(result["outside_tolerance"])


class CameraTest(unittest.TestCase):
    def test_cardinal_directions_and_clearance(self):
        for direction, yaw in [((0, -2), 0), ((2, 0), 90), ((0, 2), 180), ((-2, 0), -90)]:
            with self.subTest(direction=direction):
                (x, y, z), (actual_yaw, pitch) = shot_pose((10, 80, 20), direction, 30, 96)
                self.assertAlmostEqual(math.hypot(x - 10, z - 20), 30)
                self.assertEqual(y, 114)
                self.assertAlmostEqual(math.remainder(actual_yaw - yaw, 360), 0)
                self.assertAlmostEqual(pitch, math.degrees(math.atan2(115.62 - 80, 30)))

    def test_reaims_and_reads_pose_before_screenshot(self):
        image = Mock()
        image.is_file.return_value = True
        pose = {"position": [1.0, 90, 2.0], "yaw": -10.0, "pitch": 12.0}
        ctl = Mock(side_effect=lambda command, *_, **__: {"player": pose} if command == "state" else {})
        with patch("ingame_check.time.sleep") as sleep:
            result = capture_pose(ctl, (1.0, 90, 2.0), (-10, 12), image, 0)
        commands = [call.args[0] for call in ctl.call_args_list]
        self.assertEqual(commands, ["command", "wait-ready", "state", "command", "state", "screenshot"])
        self.assertEqual(ctl.call_args_list[0], ctl.call_args_list[3])
        sleep.assert_called_once_with(1.0)
        self.assertEqual(result, pose)

    def test_retries_one_corrected_teleport(self):
        commands = []
        states = iter([{"position": [0, 0, 0]}, {"position": [1.25, 90, 2.5], "yaw": 360, "pitch": 10}])

        def ctl(command, *args, **kwargs):
            commands.append(command)
            return {"player": next(states)} if command == "state" else {}

        move_camera(ctl, (1.25, 90, 2.5), (0, 10))
        self.assertEqual(commands, ["command", "wait-ready", "state"] * 2)


if __name__ == "__main__":
    unittest.main()
