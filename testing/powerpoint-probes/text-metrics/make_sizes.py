"""Writes sizes.pptx and sizes.json into <out-dir>: where PowerPoint stands a line whose runs, or whose ending mark,
differ in size and in face.

Three boxes a slide on a 720 x 405 pt slide, no insets, anchored at the top, each holding one line three times: `Hx`
in Arial at 72 pt beside `Hx` in Meiryo at a size from 24 to 72 pt, in either order, and the other way round; `Hx` in
Arial ended by a paragraph mark or a break in Meiryo at sizes from 12 to 96 pt, alone and with a small run before or
after it; and spaces set larger than the letters beside them, or in the other face, between words and where a line wraps, and
those of runs whose Latin face is Arial and whose East Asian one is Meiryo. Meiryo keeps a far larger share of a line
under its baseline than Arial does, so the line's baseline and the step to the next tell which of the two sets each part.
sizes.json holds what each box states: its slide, its left edge, its runs and its mark.

Usage: python3 -I make_sizes.py <out-dir>
"""

import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))

from probe_deck import LAYOUT_REL, Slide, deck_at, relationships, slide_xml, write_deck, xfrm  # noqa: E402

FIXTURES_COMMIT = "f2cc0b84deaabf1144b6834ca70392c7f9a88b5e"
BASE = "testing/fixtures/writer/05_charts.pptx"
LARGE = 72
SMALLER = (24, 36, 48, 54, 60, 64, 68, 72)
MARKS = (12, 24, 48, 72, 96)
TOP = 40


def props(tag, face, size):
    """Properties in `face`: a name, or the Latin face, the East Asian one and the language."""
    latin, east, lang = (face, face, "en-US") if isinstance(face, str) else face
    return f'<a:{tag} lang="{lang}" sz="{size * 100}"><a:latin typeface="{latin}"/><a:ea typeface="{east}"/><a:cs typeface="{latin}"/></a:{tag}>'


def cases():
    """`(runs, how the line ends, its mark)`: a run is `(text, face, size)`, an end `p`, `br` or `wrap`, a mark `(face, size)`
    or None for the last run's."""
    for small in SMALLER:
        yield [("Hx", "Arial", LARGE), ("Hx", "Meiryo", small)], "p", None
        yield [("Hx", "Meiryo", small), ("Hx", "Arial", LARGE)], "p", None
        yield [("Hx", "Meiryo", LARGE), ("Hx", "Arial", small)], "p", None
    for end in ("p", "br"):
        for size in MARKS:
            yield [("Hx", "Arial", LARGE)], end, ("Meiryo", size)
        for size in (24, LARGE):
            yield [("Hx", "Arial", LARGE), ("Hx", "Arial", 24)], end, ("Meiryo", size)
            yield [("Hx", "Arial", 24), ("Hx", "Arial", LARGE)], end, ("Meiryo", size)
    yield [("Hx", "Arial", 48), (" ", "Arial", LARGE), ("Hx", "Arial", 48)], "p", None
    yield [("Hx", "Arial", 48), (" ", "Arial", LARGE)], "p", ("Arial", 48)
    yield [("Hx", "Arial", 48), (" ", "Meiryo", 48), ("Hx", "Arial", 48)], "p", None
    yield [("Hx", "Arial", 48)], "p", ("Arial", LARGE)
    for lang in ("en-US", "ja-JP"):
        both = ("Arial", "Meiryo", lang)
        for text in ("Hx Hx", "\u6587\u6587", "\u6587 \u6587", "Hx \u6587", "\u6587 Hx"):
            yield [(text, both, 48)], "p", None
        yield [("Hx", "Arial", 48), (" ", both, 48), ("Hx", "Arial", 48)], "p", None
    yield [("Hx", "Arial", 48), (" ", "Meiryo", 48)], "p", ("Arial", 48)
    # Each word fills a line, which wraps after its space.
    for space in (("Meiryo", 48), ("Arial", LARGE)):
        yield [("HxHxHx", "Arial", 48), (" ", *space)], "wrap", None


def box(ident, x, runs, end, mark):
    line = "".join(f'<a:r>{props("rPr", face, size)}<a:t>{text}</a:t></a:r>' for text, face, size in runs)
    if end == "br":
        # The last break ends the third line, and the paragraph's own mark a fourth.
        ended = f"{line}<a:br>{props('rPr', *mark)}</a:br>"
        text = f'<a:p>{ended * 3}{props("endParaRPr", "Arial", 24)}</a:p>'
    elif end == "wrap":
        text = f"<a:p>{line * 3}</a:p>"
    else:
        text = f'<a:p>{line}{props("endParaRPr", *mark) if mark else ""}</a:p>' * 3
    return (
        f'<p:sp><p:nvSpPr><p:cNvPr id="{ident}" name="box {ident}"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr><p:spPr>{xfrm(x, TOP, 235, 340)}'
        '<a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:noFill/></p:spPr><p:txBody>'
        f'<a:bodyPr wrap="{"square" if end == "wrap" else "none"}" lIns="0" tIns="0" rIns="0" bIns="0"><a:noAutofit/></a:bodyPr><a:lstStyle/>{text}</p:txBody></p:sp>'
    )


def main():
    out = sys.argv[1]
    os.makedirs(out, exist_ok=True)
    rels = relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml"))
    slides, held = [], []
    for i, (runs, end, mark) in enumerate(cases()):
        if i % 3 == 0:
            slides.append("")
        x = 5 + 238 * (i % 3)
        slides[-1] += box(i % 3 + 2, x, runs, end, mark)
        held.append({"slide": len(slides), "x": x, "top": TOP, "runs": runs, "end": end, "mark": mark})
    write_deck(deck_at(FIXTURES_COMMIT, BASE), os.path.join(out, "sizes.pptx"), [Slide(slide_xml(tree), rels) for tree in slides])
    with open(os.path.join(out, "sizes.json"), "w") as f:
        json.dump(held, f, indent=1)
    print(len(slides), "slides,", len(held), "boxes")


if __name__ == "__main__":
    main()
