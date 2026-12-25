"""Makes decks animated the way versions before PowerPoint 2002 animate them.

Usage: python3 -I older_animations.py <entrances.ppt> <dir>

A binary presentation states an animation twice: as a timeline, and for each shape as the one effect
versions before 2002 know (`AnimationInfoAtom`, [MS-PPT] 2.8.2). Of a deck of entrance effects that
PowerPoint saved, one shape on a page, this hides every timeline and gives each shape the next of the
animations below: every effect in every direction, then the ways to start, to build a text, to end and
to stand in the order. The decks are `older-effects.ppt`, `older-moves.ppt` and `older-texts.ppt`.
"""

import struct
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from clean import CompoundFile  # noqa: E402

SLIDE, ANIMATION, STRING = 0x03EE, 0x0FF1, 0x0FBA
TIMELINE = "___PPT10"
DECKS = ("older-effects", "older-moves", "older-texts")

# How many directions the effects have that count them from 0.
DIRECTIONS = {0: 3, 1: 1, 2: 2, 3: 2, 4: 8, 5: 1, 6: 1, 7: 8, 8: 2}
WAYS = [(effect, way) for effect, count in DIRECTIONS.items() for way in range(count)]
WAYS += [(9, way) for way in range(4, 8)] + [(10, way) for way in range(4)] + [(11, 0), (11, 1)]
WAYS += [(12, way) for way in range(29)] + [(13, way) for way in range(4)] + [(14, way) for way in range(3)]
WAYS += [(17, 0), (18, 0), (19, 0)] + [(26, way) for way in (1, 2, 3, 4, 8)] + [(27, 0)]


def flies(**fields):
    return {"effect": 12, "direction": 0, **fields}


WANTED = [{"effect": effect, "direction": way} for effect, way in WAYS]
WANTED += [flies(flags=f) for f in (0x0000, 0x4000, 0x4004, 0x0004, 0x4001, 0x4040, 0x4100, 0x5000)]
WANTED += [flies(flags=0x4004, delay=2500)]
WANTED += [flies(build=b) for b in (0, 1, 2, 3, 4, 5, 6, 0xFE)]
WANTED += [flies(build=2, flags=f, delay=d) for f, d in ((0x0000, 0), (0x4001, 0), (0x4004, 1000))]
WANTED += [flies(after=a) for a in range(4)] + [flies(after=1, build=2)]
WANTED += [flies(by=b) for b in range(3)] + [{"effect": 10, "direction": 0, "by": b} for b in (1, 2)]
WANTED += [flies(by=2, build=2)] + [flies(order=o) for o in (-2, -1, 0, 5)]

# Where the atom states each field, and how.
FIELDS = {
    "flags": ("<H", 4),
    "delay": ("<i", 12),
    "order": ("<h", 16),
    "build": ("<B", 20),
    "effect": ("<B", 21),
    "direction": ("<B", 22),
    "after": ("<B", 23),
    "by": ("<B", 24),
}


def animated(data, wanted):
    """The presentation `data` with the animations `wanted`; those left over after its last shape."""
    file = CompoundFile(data)
    places = file.stream("PowerPoint Document")
    stream = file.read(places)
    atoms, pending = [], [(0, len(stream), False)]
    while pending:
        at, end, on_slide = pending.pop()
        while at + 8 <= end:
            first, kind, length = struct.unpack_from("<HHI", stream, at)
            body, at = at + 8, at + 8 + length
            if first & 0xF == 0xF:
                pending.append((body, min(at, end), on_slide or kind == SLIDE))
            elif on_slide and kind == ANIMATION:
                atoms.append(body)
            elif on_slide and kind == STRING and stream[body:at].decode("utf-16le") == TIMELINE:
                file.write(places[at - 2 : at], "x".encode("utf-16le"))
    for at, fields in zip(sorted(atoms), wanted):
        for name, value in fields.items():
            form, offset = FIELDS[name]
            packed = struct.pack(form, value)
            file.write(places[at + offset : at + offset + len(packed)], packed)
    return bytes(file.data), len(atoms)


def main():
    if len(sys.argv) != 3:
        raise SystemExit(__doc__)
    data, out, wanted = Path(sys.argv[1]).read_bytes(), Path(sys.argv[2]), WANTED
    for name in DECKS:
        deck, count = animated(data, wanted)
        wanted = wanted[count:]
        (out / f"{name}.ppt").write_bytes(deck)


if __name__ == "__main__":
    main()
