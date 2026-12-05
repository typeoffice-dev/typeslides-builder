"""Tests jev-triage.py's playback mode: how a playback report's rows are read, which images a
frame is judged from, what its name says, and what its Jev request carries. Run with
`python3 -m unittest discover -s testing/vrt -p 'test_*.py'`; it needs Pillow."""
import importlib.util
import tempfile
import unittest
from pathlib import Path

from PIL import Image

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("jev_triage", HERE / "jev-triage.py")
triage = importlib.util.module_from_spec(spec)
spec.loader.exec_module(triage)

REPORT = """\
# reference: PowerPoint's movie through testing/reference playback
# differing: a channel past 5; strong: past 64
case\tframe\tdrawn_t\tdiffering\tstrong\tmax_delta\ttotal\ttolerance\tstrong_tolerance\tverdict
playback-authoring\ts3-tr-t236.png\t236\t120\t4\t90\t921600\t100\t4\tOVER
playback-authoring\ts1-k0-t198.png\t198\t0\t0\t3\t921600\t0\t0\tpass
"""


class PlaybackMode(unittest.TestCase):
    def test_a_playback_row_is_keyed_by_its_frame_file(self):
        with tempfile.TemporaryDirectory() as folder:
            report = Path(folder) / "report-playback.tsv"
            report.write_text(REPORT)
            rows = triage.read_rows(report)
        self.assertEqual([r["key"] for r in rows], ["s3-tr-t236.png", "s1-k0-t198.png"])
        self.assertEqual(rows[0]["verdict"], "OVER")

    def test_the_recorded_reason_of_a_frame_is_found_by_case_and_frame(self):
        reasons = triage.read_reasons("playback")
        self.assertIn("compression error", reasons[("playback-authoring", "s1-k0-t198.png")])

    def test_a_frame_is_judged_from_the_movie_frame_and_our_drawing(self):
        with tempfile.TemporaryDirectory() as folder:
            out = Path(folder)
            (out / "playback-filters").mkdir()
            ours = Image.new("RGB", (8, 8), (10, 20, 30))
            ours.save(out / "playback-filters" / "s1-k0-t495.raster.png")
            row = {"case": "playback-filters", "key": "s1-k0-t495.png"}
            reference, drawn = triage.images_for("playback", out, row, {})
        movie = Image.open(
            HERE / "cases/playback-filters/playback/s1-k0-t495.png").convert("RGB")
        self.assertEqual(reference.tobytes(), movie.tobytes())
        self.assertEqual(drawn.size, (8, 8))

    def test_a_frame_name_says_its_slide_step_or_transition_and_time(self):
        change = triage.playback_context({"case": "playback-authoring", "key": "s3-tr-t236.png"})
        self.assertEqual(change["slide"], 3)
        self.assertEqual(change["ms"], 236)
        self.assertEqual(change["position"], "the transition into the slide")
        self.assertEqual(change["deck_slide"]["name"], "wipe-split")
        step = triage.playback_context({"case": "playback-authoring", "key": "s1-k1-t214.png"})
        self.assertTrue(step["position"].startswith("step 1"))
        self.assertEqual(step["deck_slide"]["name"], "appear-fade")
        self.assertIsNone(triage.playback_context({"case": "x", "key": "slide-1"}))

    def test_the_request_names_the_movie_and_offers_a_timing_difference(self):
        row = {"case": "playback-authoring", "key": "s3-tr-t236.png", "differing": "120",
               "strong": "4", "tolerance": "100", "strong_tolerance": "4", "verdict": "OVER"}
        image = Image.new("RGB", (320, 180), "white")
        request = triage.request_for("playback", row, "a reason", image, image,
                                     [("abc1234", "fix(playback): a curve")])
        self.assertIn("movie", request["state"]["reference"]["what"])
        self.assertEqual(request["state"]["playback_position"]["slide"], 3)
        self.assertIn("timing", request["questions"]["kind"]["criteria"])
        other = triage.request_for("powerpoint", row, "a reason", image, image, [])
        self.assertNotIn("timing", other["questions"]["kind"]["criteria"])
        self.assertNotIn("playback_position", other["state"])


if __name__ == "__main__":
    unittest.main()
