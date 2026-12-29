"""Writes copies of decks of this repository, each without one part an element of a slide, a chart, a slide
layout, a slide master or the presentation cannot do without, as the readings of what PowerPoint keeps of
such an element need them.

Usage: python3 -I make_decks.py <out-dir> [<case>...]

`cases.tsv` lists the cases, each with its deck under `testing` and the part it takes away. Each gives two
files: `mt-<case>.pptx` lacks the part, `mr-<case>.pptx` holds it and lacks the relationship that leads to
it. `mc-<deck>.pptx` is the deck as it was, for each deck a case takes.
"""

import posixpath
import re
import sys
import zipfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
TESTING = HERE.parents[1]
AUDIO = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/audio"

CASES = {}
for row in (HERE / "cases.tsv").read_text().splitlines()[1:]:
    name, deck, part = row.split("\t")
    CASES[name] = (deck, part)
SOUNDS = CASES["effect-sound"][0]


def with_effect_sound(files):
    """Gives slide 4 of `SOUNDS` the timing of `effect-sound.xml`, whose title appears on a click with a sound as
    PowerPoint 16.114 writes an effect with one (`../effect-sound/README.md`), with a sound part of its own."""
    slide, rels = "ppt/slides/slide4.xml", "ppt/slides/_rels/slide4.xml.rels"
    timing = (HERE / "effect-sound.xml").read_bytes().strip()
    files["ppt/media/effect.wav"] = files["ppt/media/audio3.wav"]
    files[slide] = files[slide].replace(b"</p:sld>", timing + b"</p:sld>")
    relationship = f'<Relationship Id="rId9" Type="{AUDIO}" Target="../media/effect.wav"/></Relationships>'
    files[rels] = files[rels].replace(b"</Relationships>", relationship.encode())


def without_relationships(files, part):
    """Takes away every relationship that leads to `part`."""
    for name in [n for n in files if n.endswith(".rels")]:
        folder = posixpath.dirname(posixpath.dirname(name))

        def kept(match):
            target = re.search(r'Target="([^"]+)"', match.group(0)).group(1)
            leads = target[1:] if target.startswith("/") else posixpath.normpath(posixpath.join(folder, target))
            return "" if leads == part else match.group(0)

        files[name] = re.sub(r"<Relationship\b[^>]*?/>", kept, files[name].decode("utf8")).encode("utf8")


def write(path, files):
    with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as out:
        for name, data in files.items():
            out.writestr(name, data)


def main():
    if len(sys.argv) < 2:
        raise SystemExit(__doc__)
    out = Path(sys.argv[1])
    out.mkdir(parents=True, exist_ok=True)
    for case in sys.argv[2:] or CASES:
        deck, part = CASES[case]
        with zipfile.ZipFile(TESTING / deck) as z:
            files = {name: z.read(name) for name in z.namelist()}
        if deck == SOUNDS:
            with_effect_sound(files)
        write(out / f"mc-{Path(deck).stem}.pptx", files)
        if part not in files:
            raise SystemExit(f"{deck} holds no {part}")
        write(out / f"mt-{case}.pptx", {name: data for name, data in files.items() if name != part})
        without_relationships(files, part)
        write(out / f"mr-{case}.pptx", files)


if __name__ == "__main__":
    main()
