"""Writes the effect sound deck the movie export reads (README.md 「Stopping」): four slides over
latin-bullets.pptx's masters, each with its own flat background so a movie frame names its slide,
and each sound a pure tone of its own frequency so the movie's sound names the file that plays.

- Slide 1 (red): with the slide, box A with sound 440 Hz (4 s) at 0 s, box B with sound 660 Hz
  (4 s) at 1 s, box C with 「이전 소리 중지」 at 2 s; the show moves on after 3 s.
- Slide 2 (green): the transition plays 550 Hz (4 s); box A with 「이전 소리 중지」 at 1.5 s.
- Slide 3 (blue): box A with sound 880 Hz (8 s) at 0 s; the show moves on after 2 s.
- Slide 4 (yellow): nothing; the 880 Hz sound of slide 3 may still sound.

Usage: python3 -I make_deck.py <out.pptx>
"""

import io
import math
import os
import struct
import sys
import wave
import zipfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, ".."))

from probe_deck import LAYOUT_REL, Slide, relationships, write_deck, xfrm  # noqa: E402

BASE = os.path.join(HERE, "..", "..", "corpus", "decks", "generated", "latin-bullets.pptx")
NS = (
    'xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" '
    'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" '
    'xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"'
)
AUDIO_REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/audio"
RATE = 22050
BACKGROUNDS = ["C00000", "00A000", "0000C0", "C0C000"]
TONES = {"a440.wav": (440, 4.0), "b660.wav": (660, 4.0), "t550.wav": (550, 4.0), "c880.wav": (880, 8.0)}


def tone(freq, seconds):
    out = io.BytesIO()
    with wave.open(out, "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(RATE)
        w.writeframes(b"".join(
            struct.pack("<h", int(16384 * math.sin(2 * math.pi * freq * i / RATE)))
            for i in range(int(RATE * seconds))))
    return out.getvalue()


def box(spid, x):
    return (
        f'<p:sp><p:nvSpPr><p:cNvPr id="{spid}" name="Box {spid}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr>'
        f'<p:spPr>{xfrm(x, 200, 150, 150)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>'
        '<a:solidFill><a:srgbClr val="FFFFFF"/></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr></p:sp>'
    )


def sound(node, rel, name):
    return (
        f'<p:audio><p:cMediaNode><p:cTn display="0" masterRel="sameClick"><p:stCondLst>'
        f'<p:cond evt="begin" delay="0"><p:tn val="{node}"/></p:cond></p:stCondLst><p:endCondLst>'
        '<p:cond evt="onStopAudio" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:endCondLst></p:cTn>'
        f'<p:tgtEl><p:sndTgt r:embed="{rel}" name="{name}"/></p:tgtEl></p:cMediaNode></p:audio>'
    )


def stop(node):
    return (
        '<p:cmd type="evt" cmd="onstopaudio"><p:cBhvr><p:cTn display="0" masterRel="sameClick">'
        f'<p:stCondLst><p:cond evt="begin" delay="0"><p:tn val="{node}"/></p:cond></p:stCondLst></p:cTn>'
        '<p:tgtEl><p:sldTgt/></p:tgtEl></p:cBhvr></p:cmd>'
    )


def effect(node, spid, delay, node_type, sub):
    """An appear of `spid` `delay` ms into its group whose subTnLst holds `sub(node)`."""
    return (
        f'<p:par><p:cTn id="{node}" presetID="1" presetClass="entr" presetSubtype="0" '
        f'fill="hold" nodeType="{node_type}"><p:stCondLst><p:cond delay="{delay}"/></p:stCondLst><p:childTnLst>'
        f'<p:set><p:cBhvr><p:cTn id="{node + 1}" dur="1" fill="hold"><p:stCondLst><p:cond delay="0"/>'
        f'</p:stCondLst></p:cTn><p:tgtEl><p:spTgt spid="{spid}"/></p:tgtEl><p:attrNameLst>'
        '<p:attrName>style.visibility</p:attrName></p:attrNameLst></p:cBhvr><p:to><p:strVal val="visible"/>'
        f'</p:to></p:set></p:childTnLst><p:subTnLst>{sub(node)}</p:subTnLst></p:cTn></p:par>'
    )


def timing(effects, with_slide):
    """One group of the main sequence holding `effects` ((spid, delay, sub) each): the first on a
    click, or with the slide's start when `with_slide`, the others with it."""
    start = '<p:cond delay="indefinite"/>'
    if with_slide:
        start += '<p:cond evt="onBegin" delay="0"><p:tn val="2"/></p:cond>'
    first = "afterEffect" if with_slide else "clickEffect"
    body = "".join(
        effect(20 + 10 * i, spid, delay, first if i == 0 else "withEffect", sub)
        for i, (spid, delay, sub) in enumerate(effects))
    builds = "".join(f'<p:bldP spid="{e[0]}" grpId="0" animBg="1"/>' for e in effects)
    return (
        '<p:timing><p:tnLst><p:par><p:cTn id="1" dur="indefinite" restart="never" nodeType="tmRoot">'
        '<p:childTnLst><p:seq concurrent="1" nextAc="seek"><p:cTn id="2" dur="indefinite" nodeType="mainSeq">'
        f'<p:childTnLst><p:par><p:cTn id="10" fill="hold"><p:stCondLst>{start}</p:stCondLst><p:childTnLst>'
        f'<p:par><p:cTn id="11" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst>{body}'
        '</p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn><p:prevCondLst>'
        '<p:cond evt="onPrev" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:prevCondLst><p:nextCondLst>'
        '<p:cond evt="onNext" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:nextCondLst></p:seq>'
        f'</p:childTnLst></p:cTn></p:par></p:tnLst><p:bldLst>{builds}</p:bldLst></p:timing>'
    )


def slide(tree, background, transition="", timing_xml=""):
    return (
        "<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n"
        f'<p:sld {NS}><p:cSld><p:bg><p:bgPr><a:solidFill><a:srgbClr val="{background}"/></a:solidFill>'
        '<a:effectLst/></p:bgPr></p:bg><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/>'
        f'<p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>{tree}</p:spTree></p:cSld>'
        f'<p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr>{transition}{timing_xml}</p:sld>'
    )


def rels(*sounds):
    return relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml"),
                         *[(rel, AUDIO_REL, f"../media/{name}") for rel, name in sounds])


def main(path):
    three = box(2, 100) + box(3, 300) + box(4, 500)
    advance = '<p:transition advTm="3000"/>'
    # Slide 1: with the slide, A at 0 s, B 1 s later, the stop 2 s after the start.
    s1 = slide(three, BACKGROUNDS[0], advance, timing(
        [(2, 0, lambda n: sound(n, "rIdA", "a440.wav")), (3, 1000, lambda n: sound(n, "rIdB", "b660.wav")),
         (4, 2000, stop)], True))
    # Slide 2: the transition's sound, and a stop 1.5 s after the slide's start.
    transition = ('<p:transition advTm="3000"><p:sndAc><p:stSnd><p:snd r:embed="rIdT" name="t550.wav"/>'
                  '</p:stSnd></p:sndAc></p:transition>')
    s2 = slide(box(2, 100), BACKGROUNDS[1], transition, timing([(2, 1500, stop)], True))
    # Slide 3: C with the slide, and the show moving on after 2 s.
    s3 = slide(box(2, 100), BACKGROUNDS[2], '<p:transition advTm="2000"/>', timing(
        [(2, 0, lambda n: sound(n, "rIdC", "c880.wav"))], True))
    s4 = slide("", BACKGROUNDS[3], '<p:transition advTm="3000"/>')
    media = {name: tone(*TONES[name]) for name in TONES}
    slides = [
        Slide(s1, rels(("rIdA", "a440.wav"), ("rIdB", "b660.wav")), {n: media[n] for n in ("a440.wav", "b660.wav")}),
        Slide(s2, rels(("rIdT", "t550.wav")), {"t550.wav": media["t550.wav"]}),
        Slide(s3, rels(("rIdC", "c880.wav")), {"c880.wav": media["c880.wav"]}),
        Slide(s4, rels(), {}),
    ]
    write_deck(BASE, path, slides)
    src = zipfile.ZipFile(path)
    items = [(i, src.read(i.filename)) for i in src.infolist()]
    src.close()
    with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as out:
        for item, data in items:
            if item.filename == "[Content_Types].xml" and b'Extension="wav"' not in data:
                data = data.replace(b"</Types>", b'<Default Extension="wav" ContentType="audio/x-wav"/></Types>')
            out.writestr(item, data)


if __name__ == "__main__":
    main(sys.argv[1])
