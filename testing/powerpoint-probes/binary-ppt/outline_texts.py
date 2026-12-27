"""Moves the texts of the placeholders into the outline, where versions before PowerPoint 2007 keep them.

Usage: python3 -I outline_texts.py <in.ppt> <out.ppt>

PowerPoint 16 saves the text of a placeholder in its shape. Earlier versions save it in the slide list
of the document (`SlideListWithTextContainer`, [MS-PPT] 2.4.14.3), the shape naming it by number
(`OutlineTextRefAtom`, 2.9.78), and what PowerPoint 2000 and 2002 add to its runs in the document's
own tags (`OutlineTextProps9Container` and `OutlineTextProps10Container`, 2.9.60 and 2.9.63).
"""

import struct
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from rewriting import BLOB, STRING, TAG, child, every, rewrite, tag  # noqa: E402

DOCUMENT, SLIDE, SLIDE_PERSIST, SLIDE_LIST = 0x03E8, 0x03EE, 0x03F3, 0x0FF0
DOCUMENT_LIST, TAGS = 0x07D0, 0x1388
SHAPE, TEXTBOX, CLIENT_DATA, PLACEHOLDER = 0xF004, 0xF00D, 0xF011, 0x0BC3
TEXT_HEADER, TEXT_RULER, OUTLINE_REFERENCE, ENTRY_HEADER = 0x0F9F, 0x0FA6, 0x0F9E, 0x0FAF
SLIDE_ATOM = 0x03EF
# The placeholders of a title and of a text, as which one for any content counts, and the layouts of a title with and
# without a text.
TITLE, BODY, CONTENT = 13, 14, 19
TITLE_AND_BODY, TITLE_ONLY = 1, 7
# The tag of each version, what it adds to a shape's text, and the container of the document it moves to.
ADDED = (("___PPT9", 0x0FAC, 0x0FAE), ("___PPT10", 0x0FB1, 0x0FB3))
# What stands behind the texts of the outline in the document's tag of PowerPoint 2002.
BEHIND = {0x36B1, 0x2EEE, 0x2EED, 0x36B2, 0x36B3}


def moved(slide, slide_id):
    """Takes the texts out of the placeholders of `slide`; what stands in the outline, how many texts, and what each
    version adds to them."""
    outline, count, kinds, added = [], 0, [], {name: [] for name, _, _ in ADDED}
    for shape in every(slide, SHAPE):
        data, box = child(shape, CLIENT_DATA), child(shape, TEXTBOX)
        header = child(box, TEXT_HEADER) if box else None
        placeholder = child(data, PLACEHOLDER) if data else None
        if not header or not placeholder or placeholder[2][4] not in (TITLE, BODY, CONTENT):
            continue
        # The slide lists its placeholders, and each says which of them it is.
        kinds.append(TITLE if placeholder[2][4] == TITLE else BODY)
        placeholder[2] = struct.pack("<iB", count, kinds[-1]) + placeholder[2][5:]
        # The header of a text in the outline has its number.
        outline += [[count << 4, *r[1:]] if r is header else r for r in box[2] if r[1] != TEXT_RULER]
        box[2] = [[0, OUTLINE_REFERENCE, struct.pack("<I", count)]] + [r for r in box[2] if r[1] == TEXT_RULER]
        tags = child(data, TAGS)
        for name, kind, _ in ADDED if tags else ():
            blob = tag(tags, name)
            held = child(blob, kind) if blob else None
            if held:
                blob[2].remove(held)
                added[name] += [[count << 4, ENTRY_HEADER, struct.pack("<I", slide_id) + header[2]], held]
                if not blob[2]:
                    tags[2] = [t for t in tags[2] if child(t, BLOB) is not blob]
        if tags and not tags[2]:
            data[2].remove(tags)
        count += 1
    atom = child(slide, SLIDE_ATOM)
    atom[2] = struct.pack("<I8B", TITLE_AND_BODY if BODY in kinds else TITLE_ONLY, *kinds, *bytes(8 - count)) + atom[2][12:]
    return outline, count, added


def rewritten(objects):
    """Moves the texts within the persist objects of a presentation, by their numbers."""
    document = next(o for o in objects.values() if o[1] == DOCUMENT)
    listed = next(r for r in document[2] if r[1] == SLIDE_LIST and r[0] >> 4 == 0)
    pages, additions = [], {name: [] for name, _, _ in ADDED}
    for page in [r for r in listed[2] if r[1] == SLIDE_PERSIST]:
        number, flags, _, slide_id, rest = struct.unpack("<IIiII", page[2])
        outline, count, added = moved(objects[number], slide_id)
        page[2] = struct.pack("<IIiII", number, flags, count, slide_id, rest)
        pages += [page, *outline]
        for name, entries in added.items():
            additions[name] += entries
    listed[2] = pages
    further = child(document, DOCUMENT_LIST)
    tags = child(further, TAGS)
    if not tags:
        tags = [0xF, TAGS, []]
        further[2].append(tags)
    for name, _, container in ADDED:
        if not additions[name]:
            continue
        blob = tag(tags, name)
        if not blob:
            blob = [0, BLOB, []]
            tags[2].append([0xF, TAG, [[0, STRING, name.encode("utf-16le")], blob]])
        at = next((i for i, r in enumerate(blob[2]) if r[1] in BEHIND), len(blob[2]))
        blob[2].insert(at, [0xF, container, additions[name]])


def main():
    if len(sys.argv) != 3:
        raise SystemExit(__doc__)
    rewrite(sys.argv[1], sys.argv[2], rewritten)


if __name__ == "__main__":
    main()
