"""Writes the probe decks for a hyperlink whose `r:id` names no relationship: the form the
builder writes for a slide-show action (`<a:hlinkClick r:id="" action="ppaction://hlinkshowjump?jump=nextslide"/>`),
one property per deck.

Usage: python3 -I make_decks.py <out dir>
Writes <out dir>/<deck>.pptx for each deck named below: two slides, the first holding one text box
whose one run carries the click, the second a plain text box.

- `showjump`: `r:id=""` with `action="ppaction://hlinkshowjump?jump=nextslide"` (what the feature
  deck's `text/hyperlinks` slide writes);
- `showjump-no-id`: the same action with no `r:id` attribute;
- `empty-no-action`: `r:id=""` and no action.

What readings.json shows (PowerPoint 16.114 for Mac): all three decks open under their own name (no
repair) and PowerPoint writes `<a:hlinkClick r:id="" action="ppaction://hlinkshowjump?jump=nextslide"/>`
for the first two, so `r:id=""` is the form PowerPoint itself writes for an action that names no target
and the attribute may be left out; for `empty-no-action` it writes `r:id="" action="ppaction://noaction"`.
No deck gained a relationship.

run.sh opens one deck, records the presentations' names after the open (a repaired deck opens under
a name of its own), saves it as PDF and as a presentation, and `read.py` reads what PowerPoint
wrote for the click.
"""

import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))

from probe_deck import Slide, deck_at, relationships, slide_xml, write_deck, xfrm  # noqa: E402

FIXTURES_COMMIT = "f2cc0b84deaabf1144b6834ca70392c7f9a88b5e"
BASE = "testing/fixtures/writer/05_charts.pptx"
LAYOUT_REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout"
OUT = sys.argv[1]
os.makedirs(OUT, exist_ok=True)

DECKS = {
    "showjump": '<a:hlinkClick r:id="" action="ppaction://hlinkshowjump?jump=nextslide"/>',
    "showjump-no-id": '<a:hlinkClick action="ppaction://hlinkshowjump?jump=nextslide"/>',
    "empty-no-action": '<a:hlinkClick r:id=""/>',
}


def box(text, click=""):
    return ('<p:sp><p:nvSpPr><p:cNvPr id="2" name="T"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr><p:spPr>'
            f'{xfrm(60, 60, 400, 80)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr>'
            '<p:txBody><a:bodyPr wrap="square"/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US" sz="2400">'
            f'{click}</a:rPr><a:t>{text}</a:t></a:r></a:p></p:txBody></p:sp>')


rels = relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml"))
for name, click in DECKS.items():
    write_deck(deck_at(FIXTURES_COMMIT, BASE), os.path.join(OUT, f"{name}.pptx"),
               [Slide(slide_xml(box("go on", click)), rels), Slide(slide_xml(box("the next slide")), rels)])
