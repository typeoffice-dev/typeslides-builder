"""Writes what PowerPoint saved for the quarterly deck's media timing and its DataTable
(README.md): expected-media.xml, the timing of the slide that plays media, with shape IDs
written as the shape's place in its tree (`#1`, `#2`, ...), and expected-table.xml, the
table of the slide that holds one, without the namespace declarations PowerPoint makes on
its elements.

Usage: python3 -I extract.py <saved.pptx> <out-dir>
"""
import os
import re
import sys
import zipfile


def slides(deck):
    names = [n for n in deck.namelist() if re.fullmatch(r"ppt/slides/slide\d+\.xml", n)]
    return [deck.read(n).decode() for n in sorted(names, key=lambda n: int(re.search(r"\d+", n.rsplit("/", 1)[1]).group()))]


def main(saved, out):
    deck = zipfile.ZipFile(saved)
    found = {}
    for xml in slides(deck):
        if "<p:video>" in xml and "media" not in found:
            ids = re.findall(r'<p:cNvPr id="(\d+)"', xml)[1:]
            timing = re.search(r"<p:timing>.*</p:timing>", xml, re.S).group()
            for i, sid in enumerate(ids, 1):
                timing = timing.replace(f'spid="{sid}"', f'spid="#{i}"')
            found["media"] = timing
        if "<a:tbl>" in xml and "table" not in found:
            table = re.search(r"<a:tbl>.*</a:tbl>", xml, re.S).group()
            found["table"] = re.sub(r' xmlns:\w+="[^"]*"', "", table)
    for name in ("media", "table"):
        with open(os.path.join(out, f"expected-{name}.xml"), "w") as f:
            f.write(found[name] + "\n")


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])
