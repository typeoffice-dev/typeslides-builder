"""Gives the numbers of a presentation each of three bullet fonts in turn, in place.

Usage: python3 -I number_fonts.py <in.ppt> <out.ppt>

The first level of the body texts leaves its bullets in the text's font and still names one (`bulletHasFont` and
`bulletFontRef` of [MS-PPT] 2.9.20 `TextPFException`). The paragraphs of the slides whose bullet takes a font of its own
take the fonts 0, 1 and 2 of the presentation: that of the text, that the level names, and neither.
"""

import struct
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from clean import CompoundFile  # noqa: E402

SLIDE, MASTER, STYLES = 0x03EE, 0x03F8, 0x0FA3
CHARACTERS, BYTES, PROPERTIES = 0x0FA0, 0x0FA8, 0x0FA1
BODY, HAS_BULLET, HAS_FONT = 1, 1, 2
# The bits of a paragraph's mask behind the font of its bullet, with the bytes each property takes.
BEHIND = ((0x40, 2), (0x20, 4), (0x800, 2), (0x1000, 2), (0x2000, 2), (0x4000, 2), (0x100, 2), (0x400, 2), (0x8000, 2))
LAST = (0x10000, 0xE0000, 0x200000)


def records(doc, at, end, inside=0):
    """Every record between `at` and `end` with the kind of the one it stands in."""
    while at + 8 <= end:
        head, kind, length = struct.unpack_from("<HHI", doc, at)
        body, at = at + 8, min(at + 8 + length, end)
        yield inside, head >> 4, kind, body, at
        if head & 15 == 15:
            yield from records(doc, body, at, kind)


def paragraphs(doc, at, end, length):
    """Where each run of paragraphs keeps the flags and the font of its bullet, where it states both."""
    seen = 0
    while seen < length + 1 and at < end:
        count, _, mask = struct.unpack_from("<IHI", doc, at)
        seen, at = seen + count, at + 10
        flags = at
        at += 2 * bool(mask & 0xF) + 2 * bool(mask & 0x80)
        if mask & 0x10:
            if mask & 0xF:
                yield flags, at
            at += 2
        at += sum(size for bit, size in BEHIND if mask & bit)
        if mask & 0x100000:
            at += 2 + 4 * struct.unpack_from("<H", doc, at)[0]
        at += sum(2 for bits in LAST if mask & bits)


def altered(doc):
    given, slide, length = 0, False, 0
    for inside, instance, kind, body, end in records(doc, 0, len(doc)):
        if kind == STYLES and inside == MASTER and instance == BODY:
            mask, flags = struct.unpack_from("<IH", doc, body + 2)
            if mask & HAS_FONT:
                struct.pack_into("<H", doc, body + 6, flags & ~HAS_FONT)
        slide = slide or kind == SLIDE
        if kind in (CHARACTERS, BYTES):
            length = (end - body) // (2 if kind == CHARACTERS else 1)
        if kind == PROPERTIES and slide:
            for flags, font in paragraphs(doc, body, end, length):
                if struct.unpack_from("<H", doc, flags)[0] & 3 == HAS_BULLET | HAS_FONT:
                    struct.pack_into("<H", doc, font, given % 3)
                    given += 1


file = CompoundFile(Path(sys.argv[1]).read_bytes())
places = file.stream("PowerPoint Document")
document = bytearray(file.read(places))
altered(document)
file.write(places, bytes(document))
Path(sys.argv[2]).write_bytes(bytes(file.data))
