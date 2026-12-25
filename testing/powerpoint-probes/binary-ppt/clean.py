"""Readies files PowerPoint saved to be kept as test files, in place.

Usage: python3 -I clean.py [--without-copies] <file.ppt | file.pptx>...

Takes out the name of the person who saved the file (`docProps/core.xml` of a package, the author and
the last author of a binary presentation's `SummaryInformation` stream, written over with letters of
the same length). With `--without-copies` a binary presentation also loses the copies PowerPoint 2007
and later put beside its shapes (the property 0x03A9, `metroBlob` of [MS-ODRAW] 2.3.4.41), written over
with zeros, so that only the shapes earlier versions draw are left to read.
"""

import io
import re
import struct
import sys
import zipfile
from pathlib import Path

FREE = 0xFFFFFFF0
PROPERTY_TABLES = (0xF00B, 0xF121, 0xF122)
COPY = 0x03A9
AUTHORS = (4, 8)


class CompoundFile:
    """The streams of a compound file ([MS-CFB]), read and written at the bytes they stand on."""

    def __init__(self, data):
        self.data = bytearray(data)
        self.sector = 1 << struct.unpack_from("<H", data, 30)[0]
        directory, self.cutoff, mini_fat = (struct.unpack_from("<I", data, at)[0] for at in (48, 56, 60))
        self.fat = []
        for n in struct.unpack_from("<109I", data, 76):
            if n < FREE:
                self.fat += struct.unpack_from(f"<{self.sector // 4}I", data, (n + 1) * self.sector)
        listed = self.read(self.places(directory))
        self.entries = {}
        for at in range(0, len(listed), 128):
            length = struct.unpack_from("<H", listed, at + 64)[0]
            if length:
                name = listed[at : at + length - 2].decode("utf-16le")
                self.entries[name] = struct.unpack_from("<II", listed, at + 116)
        table = self.read(self.places(mini_fat))
        self.mini_fat = struct.unpack(f"<{len(table) // 4}I", table)
        self.mini = self.places(self.entries["Root Entry"][0])

    def places(self, first):
        """Where the bytes of the chain of sectors from `first` stand."""
        out = []
        while first < FREE:
            at = (first + 1) * self.sector
            out += range(at, at + self.sector)
            first = self.fat[first]
        return out

    def read(self, places):
        return bytes(self.data[p] for p in places)

    def stream(self, name):
        first, size = self.entries[name]
        if size >= self.cutoff:
            return self.places(first)[:size]
        out = []
        while first < FREE:
            out += self.mini[first * 64 : first * 64 + 64]
            first = self.mini_fat[first]
        return out[:size]

    def write(self, places, data):
        for place, byte in zip(places, data, strict=True):
            self.data[place] = byte


def without_authors(file):
    places = file.stream("\x05SummaryInformation")
    stream = file.read(places)
    section = struct.unpack_from("<I", stream, 44)[0]
    count = struct.unpack_from("<I", stream, section + 4)[0]
    for i in range(count):
        property_id, offset = struct.unpack_from("<II", stream, section + 8 + 8 * i)
        if property_id in AUTHORS:
            length = struct.unpack_from("<I", stream, section + offset + 4)[0]
            at = section + offset + 8
            text = stream[at : at + length]
            file.write(places[at : at + length], bytes(b and ord("a") for b in text))


def without_copies(file):
    places = file.stream("PowerPoint Document")
    stream = file.read(places)
    pending = [(0, len(stream))]
    while pending:
        at, end = pending.pop()
        while at + 8 <= end:
            first, kind, length = struct.unpack_from("<HHI", stream, at)
            body, at = at + 8, min(at + 8 + length, end)
            if kind in PROPERTY_TABLES:
                count = first >> 4
                data = body + count * 6
                for i in range(count):
                    property_id, value = struct.unpack_from("<HI", stream, body + i * 6)
                    if property_id & 0x8000:
                        if property_id & 0x3FFF == COPY:
                            file.write(places[data : data + value], bytes(value))
                        data += value
            elif first & 0xF == 0xF:
                pending.append((body, at))


def clean_package(data):
    out = io.BytesIO()
    with zipfile.ZipFile(io.BytesIO(data)) as package, zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as clean:
        for name in package.namelist():
            part = package.read(name)
            if name == "docProps/core.xml":
                part = re.sub(rb"(<(dc:creator|cp:lastModifiedBy)>)[^<]*(</\2>)", rb"\1\3", part)
            clean.writestr(zipfile.ZipInfo(name), part, zipfile.ZIP_DEFLATED)
    return out.getvalue()


def main():
    names = [a for a in sys.argv[1:] if a != "--without-copies"]
    if not names:
        raise SystemExit(__doc__)
    for path in map(Path, names):
        data = path.read_bytes()
        if data.startswith(b"PK"):
            path.write_bytes(clean_package(data))
            continue
        file = CompoundFile(data)
        without_authors(file)
        if "--without-copies" in sys.argv:
            without_copies(file)
        path.write_bytes(file.data)


if __name__ == "__main__":
    main()
