"""Writes the media-length decks (README.md 「Short media sounds」): one deck per length, each with a
media sound of that length started with slide 1 (400 Hz) and with slide 2 (600 Hz), slides of 3 s
that cut to the next, and a third empty slide.

Usage: python3 -I make_length_decks.py <out-dir>; writes len-<ms>.pptx and len-<ms>.json.
"""

import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(HERE, ".."))

from make_deck import (BACKGROUNDS, BASE, ICON, IMAGE_REL, LAYOUT_REL, POSTER, add_parts,  # noqa: E402
                       audio_pic, audio_rels, autoplay_timing, slide, tone)
from probe_deck import Slide, relationships, write_deck  # noqa: E402

LENGTHS = (300, 500, 700, 1000, 1500)
LAYOUT = ("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml")
ADVANCE = '<p:transition advClick="0" advTm="3000"/>'


def media_slide(name, freq, ms, background):
    xml = slide(audio_pic(4, f"Sound {freq}", ICON), background, ADVANCE, autoplay_timing(4, ms))
    return Slide(xml, relationships(LAYOUT, *audio_rels(4, name), ("rIdPoster", IMAGE_REL, "../media/poster.png")),
                 {name: tone(freq, ms / 1000), "poster.png": POSTER})


def main(out_dir):
    for ms in LENGTHS:
        path = os.path.join(out_dir, f"len-{ms}.pptx")
        write_deck(BASE, path, [media_slide("tone400.wav", 400, ms, BACKGROUNDS[0]),
                                media_slide("tone600.wav", 600, ms, BACKGROUNDS[1]),
                                Slide(slide("", BACKGROUNDS[2], ADVANCE), relationships(LAYOUT), {})])
        add_parts(path, "1")
        with open(os.path.splitext(path)[0] + ".json", "w") as f:
            json.dump({"tones": {"400": "slide1", "600": "slide2"}, "length_ms": ms}, f)


if __name__ == "__main__":
    main(sys.argv[1])
