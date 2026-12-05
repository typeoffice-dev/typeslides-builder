"""The slide-show driver's pure parts: finding the slide in a capture and taking a capture to sRGB."""

import io
import os
import sys
import unittest

from PIL import Image, ImageCms

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import drive  # noqa: E402


class SlideBox(unittest.TestCase):
    def test_the_slide_is_what_the_letterbox_leaves(self):
        img = Image.new("RGB", (200, 140), (0, 0, 0))
        img.paste((48, 128, 208), (0, 14, 200, 126))
        self.assertEqual(drive.slide_box(img), (0, 14, 200, 126))

    def test_a_black_screen_stops_the_run(self):
        with self.assertRaises(drive.Stop):
            drive.slide_box(Image.new("RGB", (40, 30), (0, 0, 0)))


class ShowsSlide(unittest.TestCase):
    def test_the_slides_background_is_found_in_its_corner(self):
        picture = Image.new("RGB", (40, 30), (49, 128, 208))
        self.assertTrue(drive.shows_slide(picture, "3080D0"))

    def test_a_capture_of_something_else_is_refused(self):
        desktop = Image.new("RGB", (40, 30), (54, 136, 194))
        self.assertFalse(drive.shows_slide(desktop, "3080D0"))


class ControlBar(unittest.TestCase):
    def test_the_bar_is_what_the_empty_corner_holds_grown_by_its_margin(self):
        picture = Image.new("RGB", (1000, 500), (49, 128, 208))
        picture.paste((30, 30, 30), (10, 480, 110, 495))
        bar = drive.control_bar(picture, "3080D0")
        m = drive.CONTROL_MARGIN
        self.assertEqual(bar, [10 - m, 480 - m, 110 + m, 495 + m])

    def test_a_flat_corner_has_no_bar_and_a_shape_elsewhere_is_not_one(self):
        picture = Image.new("RGB", (1000, 500), (49, 128, 208))
        picture.paste((0, 0, 0), (600, 400, 700, 480))
        self.assertIsNone(drive.control_bar(picture, "3080D0"))


class Srgb(unittest.TestCase):
    def test_a_capture_tagged_srgb_keeps_its_pixels(self):
        profile = ImageCms.ImageCmsProfile(ImageCms.createProfile("sRGB")).tobytes()
        buf = io.BytesIO()
        Image.new("RGB", (4, 4), (48, 128, 208)).save(buf, "PNG", icc_profile=profile)
        img = Image.open(io.BytesIO(buf.getvalue()))
        r, g, b = drive.in_srgb(img).getpixel((1, 1))
        self.assertTrue(abs(r - 48) <= 1 and abs(g - 128) <= 1 and abs(b - 208) <= 1, (r, g, b))

    def test_a_capture_without_a_profile_stops_the_run(self):
        with self.assertRaises(drive.Stop):
            drive.in_srgb(Image.new("RGB", (2, 2)))


if __name__ == "__main__":
    unittest.main()
