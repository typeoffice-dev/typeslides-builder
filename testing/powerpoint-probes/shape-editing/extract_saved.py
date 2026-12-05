"""Writes the shapes of a deck PowerPoint saved during the on-screen readings, the markers left
out, one slide after another, into <out.xml>: what each reading's result is read from.

Usage: python3 -I extract_saved.py <saved.pptx> <out.xml>
"""
import re
import sys
import zipfile

deck, out = sys.argv[1:3]
parts = []
with zipfile.ZipFile(deck) as z:
    slides = sorted(
        (n for n in z.namelist() if re.fullmatch(r"ppt/slides/slide\d+\.xml", n)),
        key=lambda n: int(re.search(r"\d+", n.rsplit("/", 1)[1]).group()),
    )
    for name in slides:
        xml = z.read(name).decode()
        shapes = [
            s for s in re.findall(r"<p:(?:sp|pic)>.*?</p:(?:sp|pic)>", xml, re.S)
            if not re.search(r'name="Mark(TL|BR)"', s)
        ]
        parts.append(f"<!-- {name} -->\n" + "\n".join(shapes))
with open(out, "w") as f:
    f.write("\n".join(parts) + "\n")
