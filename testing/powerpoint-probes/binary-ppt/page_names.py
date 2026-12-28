"""page_names.py <in.pptx> <out.pptx>: names every slide, notes page and master of a deck by its part, with a character
XML has to escape."""
import re
import sys
import zipfile

PAGE = re.compile(r"ppt/(?:slides|slideMasters|notesSlides|notesMasters)/(\w+)\.xml")

with zipfile.ZipFile(sys.argv[1]) as deck, zipfile.ZipFile(sys.argv[2], "w", zipfile.ZIP_DEFLATED) as out:
    for part in deck.namelist():
        data = deck.read(part)
        if page := PAGE.fullmatch(part):
            named = f'<p:cSld name="Of &amp; {page[1]}">'
            data = re.sub(r'<p:cSld(?: name="[^"]*")?>', named, data.decode(), count=1).encode()
        out.writestr(part, data)
