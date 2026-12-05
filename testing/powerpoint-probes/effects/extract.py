"""Prints the timing XML of every slide of a deck, with shape IDs replaced by the shape's
position in its slide's shape tree (`#1`, `#2`, ...) so effects on different decks
compare as text.

Usage: python3 -I extract.py <deck.pptx>
"""
import re
import sys
import zipfile

deck = zipfile.ZipFile(sys.argv[1])
slides = sorted(
    (n for n in deck.namelist() if re.fullmatch(r"ppt/slides/slide\d+\.xml", n)),
    key=lambda n: int(re.search(r"\d+", n.rsplit("/", 1)[1]).group()),
)
for name in slides:
    xml = deck.read(name).decode()
    ids = re.findall(r'<p:cNvPr id="(\d+)"', xml)[1:]
    timing = re.search(r"<p:timing>.*</p:timing>", xml, re.S)
    if not timing:
        continue
    text = timing.group()
    for i, sid in enumerate(ids, 1):
        text = text.replace(f'spid="{sid}"', f'spid="#{i}"')
    print(f"== {name}\n{text}\n")
