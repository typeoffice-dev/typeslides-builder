"""Writes the numbered-jumps probe's deck and clip.

The deck holds six slides, slide k with `p:sldId@id` 255 + k and the `p14:creationId` of
`CREATION_IDS`, where slides 2 and 4 share one creation id; custom show 0 holds slides 5 and 6,
custom show 1 slide 4. The clip is the GVML clipboard package of `../clipboard/clips/drawing/
hyperlinks.zip` (what PowerPoint itself writes when it copies a text box) with its text box
holding one paragraph per case of `CASES`, each a run whose `a:hlinkClick` has an empty `r:id`
and the case's slide jump: the form PowerPoint writes for a slide jump copied out of a deck,
with the query each case adds.

Usage: python3 -I make.py <out dir>
Writes <out dir>/target.pptx, <out dir>/clip.zip and <out dir>/cases.json (case to action).
"""

import json
import os
import re
import sys
import zipfile

HERE = os.path.dirname(os.path.abspath(__file__))
PROBES = os.path.dirname(HERE)
sys.path.insert(0, PROBES)

from probe_deck import LAYOUT_REL, Slide, deck_at, relationships, slide_xml, write_deck, xfrm  # noqa: E402

FIXTURES_COMMIT = "f2cc0b84deaabf1144b6834ca70392c7f9a88b5e"
BASE = "testing/fixtures/writer/05_charts.pptx"
CLIP = os.path.join(PROBES, "clipboard", "clips", "drawing", "hyperlinks.zip")
P14 = "http://schemas.microsoft.com/office/powerpoint/2010/main"
CREATION_IDS = [1001, 2002, 3003, 2002, 5005, 6006]

# Each case's query after `ppaction://hlinksldjump`, and the slide (1-based) or "noaction" each
# reading of the query predicts: `sid` is `p:sldId@id`, `cid` the slide's `p14:creationId`.
CASES = [
    ("num", "?num=3"),
    ("num-sid", "?num=3&amp;sid=261"),
    ("num-cid", "?num=3&amp;cid=6006"),
    ("cid-wins-over-sid", "?num=3&amp;sid=260&amp;cid=6006"),
    ("both-match-later", "?num=3&amp;sid=259&amp;cid=2002"),
    ("first-cid", "?num=3&amp;sid=260&amp;cid=2002"),
    ("nothing-num", "?num=3&amp;sid=399&amp;cid=9999"),
    ("nothing-at-all", "?num=9&amp;sid=399"),
    ("sid-custom-show-1", "?num=3&amp;sid=260&amp;cid=1"),
    ("sid-custom-show-0", "?num=3&amp;sid=260&amp;cid=0"),
    ("sid-only", "?sid=258"),
    ("cid-only", "?cid=5005"),
]


def target_slide(k):
    label = (f'<p:sp><p:nvSpPr><p:cNvPr id="2" name="Label"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr>'
             f'<p:spPr>{xfrm(40, 300, 300, 60)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr>'
             f'<p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US" sz="2800"/><a:t>Slide {k}</a:t>'
             '</a:r></a:p></p:txBody></p:sp>')
    xml = slide_xml(label).replace(
        "</p:sld>",
        f'<p:extLst><p:ext uri="{{BB962C8B-B14F-4D97-AF65-F5344CB8AC3E}}"><p14:creationId xmlns:p14="{P14}" '
        f'val="{CREATION_IDS[k - 1]}"/></p:ext></p:extLst></p:sld>')
    return Slide(xml, relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml")))


def write_target(path):
    write_deck(deck_at(FIXTURES_COMMIT, BASE), path, [target_slide(k) for k in range(1, 7)])
    shows = ('<p:custShowLst><p:custShow name="CS" id="0"><p:sldLst><p:sld r:id="rIdProbe5"/><p:sld r:id="rIdProbe6"/>'
             '</p:sldLst></p:custShow><p:custShow name="CS2" id="1"><p:sldLst><p:sld r:id="rIdProbe4"/></p:sldLst>'
             '</p:custShow></p:custShowLst>')
    tmp = path + ".tmp"
    with zipfile.ZipFile(path) as zin, zipfile.ZipFile(tmp, "w", zipfile.ZIP_DEFLATED) as zout:
        for item in zin.infolist():
            data = zin.read(item.filename)
            if item.filename == "ppt/presentation.xml":
                text = data.decode()
                at = text.index("<p:notesSz")
                end = text.index("/>", at) + 2
                data = (text[:end] + shows + text[end:]).encode()
            zout.writestr(item, data)
    os.replace(tmp, path)


def write_clip(path):
    with zipfile.ZipFile(CLIP) as zin:
        drawing = zin.read("clipboard/drawings/drawing1.xml").decode()
        start = drawing.index("<a:p>")
        end = drawing.rindex("</a:p>") + len("</a:p>")
        paragraphs = "".join(
            '<a:p><a:r><a:rPr sz="1400"><a:hlinkClick xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/'
            f'relationships" r:id="" action="ppaction://hlinksldjump{query}"/></a:rPr><a:t>{case}</a:t></a:r></a:p>'
            for case, query in CASES)
        drawing = drawing[:start] + paragraphs + drawing[end:]
        rels = zin.read("clipboard/drawings/_rels/drawing1.xml.rels").decode()
        rels = re.sub(r'<Relationship Id="rId1"[^>]*/>', "", rels)
        with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as zout:
            for item in zin.infolist():
                data = zin.read(item.filename)
                if item.filename == "clipboard/drawings/drawing1.xml":
                    data = drawing.encode()
                elif item.filename == "clipboard/drawings/_rels/drawing1.xml.rels":
                    data = rels.encode()
                zout.writestr(item, data)


def main():
    out = sys.argv[1]
    os.makedirs(out, exist_ok=True)
    write_target(os.path.join(out, "target.pptx"))
    write_clip(os.path.join(out, "clip.zip"))
    with open(os.path.join(out, "cases.json"), "w") as f:
        json.dump({case: "ppaction://hlinksldjump" + query.replace("&amp;", "&") for case, query in CASES}, f, indent=1)


main()
