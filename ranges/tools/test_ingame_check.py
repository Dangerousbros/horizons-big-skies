import unittest
from unittest.mock import Mock, patch

from ingame_check import check_height, preview_heights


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


if __name__ == "__main__":
    unittest.main()
