"""Writes the transition-sound deck (README.md 「Transition sounds in the show」): five slides that
advance by themselves, a 400 Hz marker sound started with slide 1 to give the show's time zero, and
transition sounds of their own tones.

Usage: python3 -I make_transition_deck.py <out.pptx>; also writes <out>.json with the slide times
the reader compares the sound with.
"""

import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(HERE, ".."))

from make_deck import (AUDIO_REL, BACKGROUNDS, BASE, ICON, IMAGE_REL, LAYOUT_REL, POSTER,  # noqa: E402
                       add_parts, audio_pic, audio_rels, autoplay_timing, slide, tone)
from probe_deck import Slide, relationships, write_deck  # noqa: E402

P14 = 'xmlns:p14="http://schemas.microsoft.com/office/powerpoint/2010/main"'


def transition(adv, sound="", body="<p:fade/>"):
    return f'<p:transition spd="slow" advClick="0" advTm="{adv}" p14:dur="1000">{body}{sound}</p:transition>'


def start_sound(rid, name, loop=False):
    attr = ' loop="1"' if loop else ""
    return f'<p:sndAc><p:stSnd{attr}><p:snd r:embed="{rid}" name="{name}"/></p:stSnd></p:sndAc>'


def main(path):
    layout = ("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml")
    slides = []
    # 1. The marker: a 0.3 s 400 Hz sound with the slide start; 2 s on the slide.
    xml = slide(audio_pic(4, "Marker 400", ICON), BACKGROUNDS[0], '<p:transition advClick="0" advTm="2000"/>',
                autoplay_timing(4, 300))
    slides.append(Slide(xml, relationships(layout, *audio_rels(4, "tone400.wav"),
                                           ("rIdPoster", IMAGE_REL, "../media/poster.png")),
                        {"tone400.wav": tone(400, 0.3), "poster.png": POSTER}))
    # 2. A 1 s fade into the slide with a 0.5 s 1500 Hz sound; 3 s on the slide.
    slides.append(Slide(slide("", BACKGROUNDS[1], transition(3000, start_sound("rIdS", "tone1500.wav"))),
                        relationships(layout, ("rIdS", AUDIO_REL, "../media/tone1500.wav")),
                        {"tone1500.wav": tone(1500, 0.5)}))
    # 3. A 1 s fade with a 0.4 s 1000 Hz sound looped until the next sound; 2 s on the slide.
    slides.append(Slide(slide("", BACKGROUNDS[2], transition(2000, start_sound("rIdS", "tone1000.wav", loop=True))),
                        relationships(layout, ("rIdS", AUDIO_REL, "../media/tone1000.wav")),
                        {"tone1000.wav": tone(1000, 0.4)}))
    # 4. A 1 s fade with no sound: the loop goes on.
    slides.append(Slide(slide("", BACKGROUNDS[3], transition(2000)), relationships(layout), {}))
    # 5. A 1 s fade that stops the previous sound; 2 s on the slide.
    slides.append(Slide(slide("", BACKGROUNDS[4], transition(2000, "<p:sndAc><p:endSnd/></p:sndAc>")),
                        relationships(layout), {}))
    write_deck(BASE, path, slides)
    add_parts(path, "1")
    # Slide starts in ms after slide 1 starts: each transition starts when the slide's time is up
    # and the next slide's time counts from the transition's end (testing/powerpoint-probes/playback).
    times = {"slide1": 0, "transition2": 2000, "slide2": 3000, "transition3": 6000, "slide3": 7000,
             "transition4": 9000, "slide4": 10000, "transition5": 12000, "slide5": 13000, "end": 15000}
    with open(os.path.splitext(path)[0] + ".json", "w") as f:
        json.dump({"times": times, "tones": {"400": "marker", "1500": "transition-2",
                                             "1000": "transition-3-loop"}}, f, indent=1)


if __name__ == "__main__":
    main(sys.argv[1])
