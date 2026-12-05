"""One slide per spLocks attribute alone (slide 1 unlocked), each holding one right triangle named
"Locked", then three slides of two shapes ("Locked" and "Plain") for a selection of both, for
reading whether PowerPoint offers Flip Horizontal and Flip Vertical and what a flip changes."""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, ".."))
from probe_deck import LAYOUT_REL, Slide, relationships, slide_xml, write_deck, xfrm

LOCKS = [None, "noGrp", "noSelect", "noRot", "noChangeAspect", "noMove", "noResize",
         "noEditPoints", "noAdjustHandles", "noChangeArrowheads", "noChangeShapeType", "noTextEdit"]
slides = []
for i, lock in enumerate(LOCKS):
    locks = f'<a:spLocks {lock}="1"/>' if lock else ""
    sp = (f'<p:sp><p:nvSpPr><p:cNvPr id="2" name="Locked"/><p:cNvSpPr>{locks}</p:cNvSpPr><p:nvPr/></p:nvSpPr>'
          f'<p:spPr>{xfrm(100, 100, 200, 120)}<a:prstGeom prst="rtTriangle"><a:avLst/></a:prstGeom>'
          '<a:solidFill><a:srgbClr val="4472C4"/></a:solidFill></p:spPr></p:sp>')
    slides.append(Slide(slide_xml(sp), relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml"))))
def two(first_lock, second_lock=None):
    out = ""
    for k, (name, lock, x) in enumerate([("Locked", first_lock, 100), ("Plain", second_lock, 400)]):
        locks = f'<a:spLocks {lock}="1"/>' if lock else ""
        out += (f'<p:sp><p:nvSpPr><p:cNvPr id="{k + 2}" name="{name}"/><p:cNvSpPr>{locks}</p:cNvSpPr><p:nvPr/></p:nvSpPr>'
                f'<p:spPr>{xfrm(x, 100, 200, 120)}<a:prstGeom prst="rtTriangle"><a:avLst/></a:prstGeom>'
                '<a:solidFill><a:srgbClr val="4472C4"/></a:solidFill></p:spPr></p:sp>')
    return Slide(slide_xml(out), relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml")))


# Slides 13 to 15: a noRot shape beside a plain one, two plain shapes and two noRot shapes,
# selected together.
slides += [two("noRot"), two(None), two("noRot", "noRot")]
LOCKS += ["noRot+plain", "plain+plain", "noRot+noRot"]
OUT = os.path.join(HERE, "../../../target/probes/flip-locks")
os.makedirs(OUT, exist_ok=True)
write_deck(os.path.join(HERE, "../../fixtures/notes/notes.pptx"), os.path.join(OUT, "flip-locks.pptx"), slides)
print("\n".join(f"{i + 1} {l}" for i, l in enumerate(LOCKS)))
