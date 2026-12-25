"""Writes copies of a clean package, each without a part it names, or cut off at a place, as the readings
of what PowerPoint's repair keeps need them.

Usage: python3 -I make_decks.py <base.pptx> <out-dir>

`base.pptx` holds two masters with two slide layouts each and five slides (`base/`, exported with
`typeslides export`): slides 1 and 4 on the first master's first layout, slide 2 on its second one,
slide 3 on the second master's first layout and slide 5 on its second one, notes on slides 2 and 4.
"""

import re
import sys
import zipfile
from pathlib import Path

REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/"
PRESENTATION = "ppt/presentation.xml"
PRESENTATION_RELS = "ppt/_rels/presentation.xml.rels"


def rels_name(part):
    folder, _, name = part.rpartition("/")
    return f"{folder}/_rels/{name}.rels"


def without(*parts):
    """The package without `parts`; their relationships parts go with them."""

    def edit(files):
        for part in parts:
            del files[part]
            files.pop(rels_name(part), None)

    return edit


def replaced(part, pattern, with_):
    def edit(files):
        text, count = re.subn(pattern, with_, files[part].decode("utf8"), count=1)
        if count != 1:
            raise SystemExit(f"{part} does not hold {pattern}")
        files[part] = text.encode("utf8")

    return edit


def unlisted_layout(files):
    """Slide 2 follows a slide layout that names the first master, which does not list it."""
    layout = "ppt/slideLayouts/slideLayout9.xml"
    files[layout] = files["ppt/slideLayouts/slideLayout2.xml"].replace(b"Title Only A", b"Unlisted")
    files[rels_name(layout)] = files["ppt/slideLayouts/_rels/slideLayout2.xml.rels"]
    replaced("ppt/slides/_rels/slide2.xml.rels", "slideLayout2.xml", "slideLayout9.xml")(files)
    replaced(
        "[Content_Types].xml",
        "</Types>",
        f'<Override PartName="/{layout}" ContentType="application/vnd.openxmlformats-officedocument.'
        'presentationml.slideLayout+xml"/></Types>',
    )(files)


def halved(name):
    """The part `name` with the first half of its text."""
    def edit(files):
        files[name] = files[name][: len(files[name]) // 2]
    return edit


def master_gone_on_4_by_3(files):
    replaced(PRESENTATION, "<p:sldSz [^>]*/>", '<p:sldSz cx="9144000" cy="6858000" type="screen4x3"/>')(files)
    without("ppt/slideMasters/slideMaster1.xml")(files)


# Each case: what it takes away.
CASES = {
    "clean": lambda files: None,
    # The layout a slide follows.
    "layout-unnamed": replaced("ppt/slides/_rels/slide2.xml.rels", "slideLayout2.xml", "slideLayout7.xml"),
    "layout-gone": without("ppt/slideLayouts/slideLayout2.xml"),
    "layout-no-rel": replaced(
        "ppt/slides/_rels/slide2.xml.rels", '<Relationship [^>]*relationships/slideLayout"[^>]*/>', ""
    ),
    # Slide 4 follows the first master, and the slide before it the second one.
    "layout-no-rel4": replaced(
        "ppt/slides/_rels/slide4.xml.rels", '<Relationship [^>]*relationships/slideLayout"[^>]*/>', ""
    ),
    "layout-unlisted": unlisted_layout,
    "layouts-gone": without("ppt/slideLayouts/slideLayout1.xml", "ppt/slideLayouts/slideLayout2.xml"),
    # The layout a slide of the second master follows.
    "layout3-gone": without("ppt/slideLayouts/slideLayout3.xml"),
    # A slide.
    "slide-gone": without("ppt/slides/slide3.xml"),
    "slide4-gone": without("ppt/slides/slide4.xml"),
    "slide-no-rel": replaced(PRESENTATION_RELS, '<Relationship [^>]*Target="slides/slide3.xml"/>', ""),
    "slide-broken": halved("ppt/slides/slide4.xml"),
    "slides-gone": without(*(f"ppt/slides/slide{n}.xml" for n in range(1, 6))),
    # A master.
    "master-gone": without("ppt/slideMasters/slideMaster1.xml"),
    # The same on slides of 4 by 3.
    "master-gone-43": master_gone_on_4_by_3,
    "master2-gone": without("ppt/slideMasters/slideMaster2.xml"),
    "master-no-rel": replaced(
        PRESENTATION_RELS, '<Relationship [^>]*Target="slideMasters/slideMaster1.xml"/>', ""
    ),
    "masters-gone": without("ppt/slideMasters/slideMaster1.xml", "ppt/slideMasters/slideMaster2.xml"),
    "master2-broken": halved("ppt/slideMasters/slideMaster2.xml"),
    "theme-no-rel": without("ppt/slideMasters/_rels/slideMaster2.xml.rels"),
    "theme-gone": without("ppt/theme/theme1.xml"),
    # Notes.
    "notes-master-gone": without("ppt/notesMasters/notesMaster1.xml"),
    "notes-gone": without("ppt/notesSlides/notesSlide1.xml"),
    # The presentation part.
    "presentation-gone": without(PRESENTATION),
}

# Each cut: the order the parts are written in (the ones not matched last), the part it falls in and how
# much of that part's data stays.
OURS = []
OFFICE = [
    r"\[Content_Types\]\.xml",
    r"_rels/\.rels",
    r"ppt/presentation\.xml",
    r"ppt/slides/",
    r"ppt/_rels/presentation",
    r"ppt/notesMasters/notes",
    r"ppt/slideMasters/slide",
    r"ppt/notesSlides/",
    r"ppt/slideLayouts/",
    r"ppt/slideMasters/_rels",
    r"ppt/theme",
]
CUTS = {
    "cut-in-slide4": (OURS, "ppt/slides/slide4.xml", 0.5),
    "cut-before-slide4": (OURS, "ppt/slides/slide4.xml", None),
    "cut-before-slides": (OURS, "ppt/slides/slide1.xml", None),
    "cut-in-layouts": (OFFICE, "ppt/slideLayouts/slideLayout3.xml", 0.5),
    "cut-before-masters": (OFFICE, "ppt/slideMasters/slideMaster1.xml", None),
}


def ordered(names, order):
    def place(name):
        return next((i for i, p in enumerate(order) if re.match(p, name)), len(order))

    return sorted(names, key=place) if order else list(names)


def write(path, files, order=()):
    with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as out:
        for name in ordered(files, order):
            out.writestr(name, files[name])


def cut(path, files, order, part, share):
    """The package cut off before `part`'s entry, or after `share` of its data."""
    write(path, files, order)
    with zipfile.ZipFile(path) as z:
        entry = z.getinfo(part)
    data = path.read_bytes()
    at = entry.header_offset
    if share is not None:
        name, extra = (int.from_bytes(data[at + i : at + i + 2], "little") for i in (26, 28))
        at += 30 + name + extra + int(entry.compress_size * share)
    path.write_bytes(data[:at])


def main():
    if len(sys.argv) != 3:
        raise SystemExit(__doc__)
    base, out = Path(sys.argv[1]), Path(sys.argv[2])
    out.mkdir(parents=True, exist_ok=True)
    with zipfile.ZipFile(base) as z:
        parts = {name: z.read(name) for name in z.namelist()}
    for name, edit in CASES.items():
        files = dict(parts)
        edit(files)
        write(out / f"mp-{name}.pptx", files)
    for name, (order, part, share) in CUTS.items():
        cut(out / f"mp-{name}.pptx", dict(parts), order, part, share)


if __name__ == "__main__":
    main()
