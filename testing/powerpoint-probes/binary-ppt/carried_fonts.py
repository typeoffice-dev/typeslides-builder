"""Puts the fonts a package carries into a binary presentation, as versions for Windows save them.

Usage: python3 -I carried_fonts.py <in.ppt> <out.ppt> <package.pptx>...

PowerPoint for Mac saves no font into a `.ppt`. A version that does states each face behind the font it
belongs to (`FontEmbedDataBlob`, [MS-PPT] 2.11.5), regular, bold, italic and bold italic by number, in
the form a package has as `ppt/fonts/font1.fntdata`.
"""

import re
import struct
import sys
import zipfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from rewriting import child, rewrite  # noqa: E402

DOCUMENT, ENVIRONMENT, FONTS, FONT, FACE = 0x03E8, 0x03F2, 0x07D5, 0x0FB7, 0x0FB8
SLOTS = ("regular", "bold", "italic", "boldItalic")


def carried(package):
    """The faces of each font the package holds, by their slots."""
    with zipfile.ZipFile(package) as z:
        rels = dict(re.findall(r'Id="([^"]+)"[^>]*Target="([^"]+)"', re.sub(r'(Target="[^"]+")([^>]*)(Id="[^"]+")', r"\3\2\1", z.read("ppt/_rels/presentation.xml.rels").decode())))
        for font in re.findall(r"<p:embeddedFont>.*?</p:embeddedFont>", z.read("ppt/presentation.xml").decode(), re.S):
            charset = re.search(r'charset="(-?\d+)"', font)
            faces = {slot: z.read("ppt/" + rels[found[1]]) for slot in SLOTS if (found := re.search(rf'<p:{slot} r:id="([^"]+)"', font))}
            yield re.search(r'typeface="([^"]+)"', font)[1], int(charset[1]) & 0xFF if charset else 0, faces


def main():
    if len(sys.argv) < 4:
        raise SystemExit(__doc__)
    fonts = [font for package in sys.argv[3:] for font in carried(package)]

    def change(objects):
        listed = child(child(next(o for o in objects.values() if o[1] == DOCUMENT), ENVIRONMENT), FONTS)
        for typeface, charset, faces in fonts:
            name = typeface.encode("utf-16le")
            at = next((i for i, r in enumerate(listed[2]) if r[1] == FONT and r[2][:64].rstrip(b"\0") == name.rstrip(b"\0")), None)
            if at is None:
                number = max(r[0] >> 4 for r in listed[2] if r[1] == FONT) + 1
                at = len(listed[2])
                listed[2].append([number << 4, FONT, name.ljust(64, b"\0") + struct.pack("<4B", charset, 1, 4, 0)])
            listed[2][at + 1 : at + 1] = [[slot << 4, FACE, faces[face]] for slot, face in enumerate(SLOTS) if face in faces]

    rewrite(sys.argv[1], sys.argv[2], change)


if __name__ == "__main__":
    main()
