"""Writes ink-inkxml.pptx, ink-customxml.pptx and manifest.json into <out-dir>.

Both decks are `testing/corpus/decks/first-product/ink-inkxml-rel.pptx`: one slide holding one
`p:contentPart` whose frame is 2162175 x 723900 EMU at (1905000, 1905000), related to the InkML
part `ppt/ink/ink1.xml` (content type `application/inkml+xml`). `ink-inkxml.pptx` keeps the
relationship type the corpus deck uses, `http://schemas.microsoft.com/office/2011/relationships/inkXml`;
`ink-customxml.pptx` changes only that type to the custom XML relationship MS-ODRAWXML 2.1.4
gives an ink part.

Usage: python3 -I make_decks.py <out-dir>
"""

import json
import os
import sys
import zipfile

HERE = os.path.dirname(os.path.abspath(__file__))
SOURCE = os.path.join(HERE, "..", "..", "corpus", "decks", "first-product", "ink-inkxml-rel.pptx")
INK_XML = "http://schemas.microsoft.com/office/2011/relationships/inkXml"
CUSTOM_XML = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/customXml"
RELS = "ppt/slides/_rels/slide1.xml.rels"
FRAME_EMU = [1905000, 1905000, 2162175, 723900]


def write(out, name, kind):
    with zipfile.ZipFile(SOURCE) as src, zipfile.ZipFile(os.path.join(out, name), "w",
                                                         zipfile.ZIP_DEFLATED) as dst:
        for item in src.infolist():
            data = src.read(item.filename)
            if item.filename == RELS:
                text = data.decode("utf-8")
                if INK_XML not in text:
                    sys.exit(f"{RELS} holds no inkXml relationship")
                data = text.replace(INK_XML, kind).encode("utf-8")
            dst.writestr(item, data)


def main():
    out = sys.argv[1]
    cases = [("ink-inkxml", INK_XML), ("ink-customxml", CUSTOM_XML)]
    for case, kind in cases:
        write(out, f"{case}.pptx", kind)
    with open(os.path.join(out, "manifest.json"), "w") as f:
        json.dump([{"case": c, "relationship": k, "frame_emu": FRAME_EMU} for c, k in cases], f, indent=1)


if __name__ == "__main__":
    main()
