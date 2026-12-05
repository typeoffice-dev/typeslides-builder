"""Write the build-text probe deck over PowerPoint's own one-slide blank deck.

    python3 -I make_deck.py <one-slide.pptx> <out.pptx>

Slide 1 holds one shape per text body form, each named after its case, so the build list
PowerPoint writes once `measure.applescript` adds an effect to every shape says which forms
PowerPoint builds as text (`p:bldP`).
"""
import os
import re
import sys
import zipfile

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
from probe_deck import LAYOUT_REL, Slide, relationships, slide_xml, write_deck, xfrm  # noqa: E402

FILL = '<a:solidFill><a:srgbClr val="4472C4"/></a:solidFill>'
END = '<a:endParaRPr lang="en-US"/>'
RUN = '<a:r><a:rPr lang="en-US"/><a:t>Text</a:t></a:r>'
# (name, has a fill, the paragraphs of its text body or None for no text body)
CASES = [
    ("run", False, f"<a:p>{RUN}</a:p>"),
    ("run-filled", True, f"<a:p>{RUN}</a:p>"),
    ("empty-paragraph", False, f"<a:p>{END}</a:p>"),
    ("empty-paragraph-filled", True, f"<a:p>{END}</a:p>"),
    ("space-run", False, '<a:p><a:r><a:rPr lang="en-US"/><a:t> </a:t></a:r></a:p>'),
    ("empty-run", False, '<a:p><a:r><a:rPr lang="en-US"/><a:t></a:t></a:r></a:p>'),
    ("break-only", False, f'<a:p><a:br><a:rPr lang="en-US"/></a:br>{END}</a:p>'),
    ("field-only", False,
     '<a:p><a:fld id="{B6F15528-21DE-4FAA-801E-634DDDAF4B2B}" type="slidenum"><a:rPr lang="en-US"/>'
     "<a:t>1</a:t></a:fld></a:p>"),
    ("second-paragraph", False, f"<a:p>{END}</a:p><a:p>{RUN}</a:p>"),
    ("no-body", True, None),
]


def shape(i, name, filled, paragraphs):
    x = 20 + (i % 5) * 180
    y = 40 + (i // 5) * 200
    body = (
        f'<p:txBody><a:bodyPr wrap="square"/><a:lstStyle/>{paragraphs}</p:txBody>'
        if paragraphs is not None
        else ""
    )
    return (
        f'<p:sp><p:nvSpPr><p:cNvPr id="{i + 2}" name="{name}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr>'
        f'<p:spPr>{xfrm(x, y, 160, 120)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>'
        f'{FILL if filled else ""}</p:spPr>{body}</p:sp>'
    )


def main():
    base, out = sys.argv[1], sys.argv[2]
    # The slide layout PowerPoint's blank slide uses.
    rels = zipfile.ZipFile(base).read("ppt/slides/_rels/slide1.xml.rels").decode()
    layout = re.search(r'Target="(\.\./slideLayouts/slideLayout\d+\.xml)"', rels).group(1)
    tree = "".join(shape(i, *case) for i, case in enumerate(CASES))
    write_deck(base, out, [Slide(slide_xml(tree), relationships(("rId1", LAYOUT_REL, layout)))])


if __name__ == "__main__":
    main()
