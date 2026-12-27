"""Writes the decks of the sections probe: python3 -I make_decks.py <dir>

Each deck holds slides that state their number (S1, S2, ...), whose identifiers are 256 and up in the order of the
numbers, and differs from the others in the slide list and the section list of its presentation part alone.
"""

import random
import re
import sys
import zipfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
from probe_deck import LAYOUT_REL, Slide, relationships, slide_xml, write_deck, xfrm  # noqa: E402

BASE = HERE.parents[1] / "consistency/decks/auto-numbering.pptx"
P14 = "http://schemas.microsoft.com/office/powerpoint/2010/main"
URI = "{521415D9-36F7-43E2-AB2F-B90AF26B5E84}"
IN_ORDER = [1, 2, 3, 4, 5, 6, 7, 8]
A, B, C = ("A", [1, 2, 3]), ("B", [4, 5, 6]), ("C", [7, 8])

# Each case: the slide list by the slides' numbers, and the sections with the numbers they list. A number above
# the last slide's is an identifier no slide has.
CASES = {
    "clean": (IN_ORDER, [A, B, C]),
    # A slide no section lists.
    "stray-first": (IN_ORDER, [("A", [2, 3]), B, C]),
    "stray-middle": (IN_ORDER, [A, ("B", [4, 6]), C]),
    "stray-section-start": (IN_ORDER, [A, ("B", [5, 6]), C]),
    "stray-section-end": (IN_ORDER, [("A", [1, 2]), B, C]),
    "stray-last": (IN_ORDER, [A, B, ("C", [7])]),
    "stray-several": (IN_ORDER, [("A", [1, 3]), ("B", [6]), ("C", [7])]),
    "stray-all-of-one": (IN_ORDER, [A, ("B", []), C]),
    "stray-first-two": (IN_ORDER, [("A", [3]), B, C]),
    # Another order in the sections than in the slide list.
    "order-one-moved": ([5, 1, 2, 3, 4, 6, 7, 8], [A, B, C]),
    "order-within": (IN_ORDER, [A, ("B", [6, 4, 5]), C]),
    "order-sections": (IN_ORDER, [C, A, B]),
    "order-mixed": (IN_ORDER, [("A", [1, 3, 5]), ("B", [2, 4, 6]), C]),
    "order-reversed": (IN_ORDER, [("A", [8, 7, 6]), ("B", [5, 4, 3]), ("C", [2, 1])]),
    "order-and-stray": ([5, 1, 2, 3, 4, 6, 7, 8], [A, ("B", [4, 5]), C]),
    # A slide listed more than once.
    "twice-later": (IN_ORDER, [A, ("B", [3, 4, 5, 6]), C]),
    "twice-earlier": (IN_ORDER, [("A", [1, 2, 3, 5]), B, C]),
    "twice-far": (IN_ORDER, [A, B, ("C", [2, 7, 8])]),
    "twice-in-one": (IN_ORDER, [("A", [1, 2, 3, 2]), B, C]),
    # An entry no slide answers to.
    "unknown-entry": (IN_ORDER, [A, ("B", [4, 99, 5, 6]), C]),
    "unknown-alone": (IN_ORDER, [A, ("B", [99]), ("D", [4, 5, 6]), C]),
    # Sections without a slide.
    "empty-first": (IN_ORDER, [("E", []), A, B, C]),
    "empty-middle": (IN_ORDER, [A, ("E", []), B, C]),
    "empty-last": (IN_ORDER, [A, B, C, ("E", [])]),
    "empty-between-turned": (IN_ORDER, [C, ("E", []), A, ("F", []), B, ("G", [])]),
    "empty-all": (IN_ORDER, [("A", []), ("B", [])]),
    "empty-one": (IN_ORDER, [("A", [])]),
    "empty-list": (IN_ORDER, []),
    "no-slide": ([], [("A", []), ("B", [])]),
    # A slide part, or an identifier, that stands twice in the slide list: (identifier's number, slide).
    "part-twice": ([1, 2, 3, (9, 2), 4, 5, 6, 7, 8], [A, B, C]),
    "id-twice": ([1, 2, 3, 4, (2, 5), 6, 7, 8], [A, ("B", [4, 6]), C]),
}


def mixed(seed):
    """A slide list and sections put together by chance: slides in no section, unknown entries, empty sections and an
    order of the sections' own."""
    chance = random.Random(seed)
    order = IN_ORDER[:]
    if chance.random() < 0.5:
        chance.shuffle(order)
    listed = order[:]
    if chance.random() < 0.6:
        chance.shuffle(listed)
    sections = [(name, []) for name in "ABCDEF"[: chance.randint(3, 6)]]
    for at, number in enumerate(listed):
        if chance.random() < 0.25:
            continue
        own = at * len(sections) // len(listed) if seed % 2 else chance.randrange(len(sections))
        sections[own][1].append(number)
        if chance.random() < 0.1:
            chance.choice(sections)[1].append(90 + number)
    return order, sections


CASES |= {f"mixed-{seed}": mixed(seed) for seed in range(12)}


def slide(number):
    return Slide(
        slide_xml(
            f'<p:sp><p:nvSpPr><p:cNvPr id="2" name="Number"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr>'
            f"<p:spPr>{xfrm(60, 60, 300, 90)}<a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></p:spPr>"
            f'<p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US" sz="4800"/><a:t>S{number}</a:t></a:r></a:p></p:txBody></p:sp>'
        ),
        relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml")),
    )


def section_list(sections):
    body = "".join(
        f'<p14:section name="{name}" id="{{00000000-0000-4000-8000-{at + 1:012X}}}"><p14:sldIdLst>'
        + "".join(f'<p14:sldId id="{255 + number}"/>' for number in numbers)
        + "</p14:sldIdLst></p14:section>"
        for at, (name, numbers) in enumerate(sections)
    )
    return f'<p:ext uri="{URI}"><p14:sectionLst xmlns:p14="{P14}">{body}</p14:sectionLst></p:ext>'


def presentation(text, order, sections):
    """The presentation part `text` with the slides in `order` and `sections`."""
    pairs = [entry if isinstance(entry, tuple) else (entry, entry) for entry in order]
    ids = "".join(f'<p:sldId id="{255 + number}" r:id="rIdProbe{part}"/>' for number, part in pairs)
    text, found = re.subn(r"<p:sldIdLst>.*?</p:sldIdLst>", f"<p:sldIdLst>{ids}</p:sldIdLst>" if ids else "", text, flags=re.S)
    assert found == 1
    text = re.sub(r"<p:extLst>.*?</p:extLst>(?=\s*</p:presentation>)", "", text, flags=re.S)
    return text.replace("</p:presentation>", f"<p:extLst>{section_list(sections)}</p:extLst></p:presentation>")


def main():
    out = Path(sys.argv[1])
    out.mkdir(parents=True, exist_ok=True)
    for case, (order, sections) in CASES.items():
        path = out / f"sections-{case}.pptx"
        whole = path.with_suffix(".whole")
        write_deck(BASE, whole, [slide(number) for number in IN_ORDER if order])
        with zipfile.ZipFile(whole) as deck, zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as written:
            for item in deck.infolist():
                data = deck.read(item)
                if item.filename == "ppt/presentation.xml":
                    data = presentation(data.decode(), order, sections).encode()
                written.writestr(item, data)
        whole.unlink()


if __name__ == "__main__":
    main()
