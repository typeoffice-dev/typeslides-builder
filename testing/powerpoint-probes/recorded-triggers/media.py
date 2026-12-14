"""Writes a deck whose first slide records media events in its event list (`p14:showEvtLst`,
[MS-PPTX] 2.3.3.16): a sound object (spid 4, a 660 Hz tone of 6 s, as narration/make_deck.py
inserts one, with no effect that plays it) played at 1000 ms (`p14:playEvt`), paused at 2000 ms
(`p14:pauseEvt`), resumed at 2500 ms (`p14:resumeEvt`) and stopped at 3500 ms (`p14:stopEvt`).
The slide stays 5 s (`advTm`); a second slide ends the movie.

Usage: python3 -I media.py <out.pptx>
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "narration"))
sys.path.insert(0, os.path.join(HERE, ".."))

from make_deck import BASE, POSTER, add_parts, audio_pic, audio_rels, slide, tone  # noqa: E402
from probe_deck import IMAGE_REL, LAYOUT_REL, Slide, relationships, write_deck  # noqa: E402

NODE = (
    '<p:timing><p:tnLst><p:par><p:cTn id="1" dur="indefinite" restart="never" nodeType="tmRoot"><p:childTnLst>'
    '<p:audio><p:cMediaNode vol="80000"><p:cTn id="2" fill="hold" display="0"><p:stCondLst>'
    '<p:cond delay="indefinite"/></p:stCondLst><p:endCondLst><p:cond evt="onStopAudio" delay="0"><p:tgtEl>'
    '<p:sldTgt/></p:tgtEl></p:cond></p:endCondLst></p:cTn><p:tgtEl><p:spTgt spid="4"/></p:tgtEl></p:cMediaNode>'
    '</p:audio></p:childTnLst></p:cTn></p:par></p:tnLst></p:timing>'
)
EVENTS = (
    '<p:extLst><p:ext uri="{E180D4A7-C9FB-4DFB-919C-405C955672EB}"><p14:showEvtLst>'
    '<p14:playEvt time="1000" objId="4"/><p14:pauseEvt time="2000" objId="4"/>'
    '<p14:resumeEvt time="2500" objId="4"/><p14:stopEvt time="3500" objId="4"/>'
    '</p14:showEvtLst></p:ext></p:extLst>'
)


def main(path):
    xml = slide(audio_pic(4, "Tone", (400, 220, 64, 64)), "808080",
                '<p:transition advClick="0" advTm="5000"/>', NODE)
    xml = xml.replace("</p:sld>", EVENTS + "</p:sld>")
    rels = relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml"),
                         *audio_rels(4, "tone.wav"), ("rIdPoster", IMAGE_REL, "../media/poster.png"))
    end = slide("", "404040", '<p:transition advClick="0" advTm="1000"/>')
    write_deck(BASE, path, [
        Slide(xml, rels, {"tone.wav": tone(660, 6.0), "poster.png": POSTER}),
        Slide(end, relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml"))),
    ])
    add_parts(path, "1")


if __name__ == "__main__":
    main(sys.argv[1])
