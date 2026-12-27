"""Reads the records of a binary presentation as lists and writes a changed presentation as a new file."""

import struct
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from clean import CompoundFile  # noqa: E402

DIRECTORY = 0x1772
TAG, BLOB, STRING = 0x138A, 0x138B, 0x0FBA


def read(data, at=0, end=None):
    """The records from `at` as lists: what stands before the kind, the kind, and the records or the bytes held."""
    out, end = [], len(data) if end is None else end
    while at + 8 <= end:
        first, kind, length = struct.unpack_from("<HHI", data, at)
        body, at = at + 8, at + 8 + length
        out.append([first, kind, read(data, body, at) if first & 0xF == 0xF or kind == BLOB else data[body:at]])
    return out


def write(records):
    out = b""
    for first, kind, held in records:
        body = held if isinstance(held, bytes) else write(held)
        out += struct.pack("<HHI", first, kind, len(body)) + body
    return out


def child(record, kind):
    return next((r for r in record[2] if r[1] == kind), None)


def every(record, kind):
    """The records of the kind `kind` below `record`, at any depth."""
    for r in record[2] if not isinstance(record[2], bytes) else ():
        if r[1] == kind:
            yield r
        yield from every(r, kind)


def tag(tags, name):
    """The records of the version's tag `name` among `tags`; nothing where there is none."""
    for t in tags[2]:
        text = child(t, STRING) if t[1] == TAG else None
        if text and text[2].decode("utf-16le") == name:
            return child(t, BLOB)
    return None


def presentation(stream, user, change):
    """The stream of a presentation whose persist objects, by their numbers, `change` has changed, and the stream of
    its user naming its one edit."""
    edit = struct.unpack_from("<I", user, 16)[0]
    if struct.unpack_from("<I", stream, edit + 16)[0]:
        raise SystemExit("the presentation was saved more than once in place")
    at, places = struct.unpack_from("<I", stream, edit + 20)[0], {}
    end = at + 8 + struct.unpack_from("<I", stream, at + 4)[0]
    at += 8
    while at < end:
        first = struct.unpack_from("<I", stream, at)[0]
        for i in range(first >> 20):
            places[(first & 0xFFFFF) + i] = struct.unpack_from("<I", stream, at + 4 + 4 * i)[0]
        at += 4 + 4 * (first >> 20)
    whole = lambda at: at + 8 + struct.unpack_from("<I", stream, at + 4)[0]
    objects = {n: read(stream, at, whole(at))[0] for n, at in places.items()}
    change(objects)
    out, directory = b"", b""
    for number, record in sorted(objects.items()):
        directory += struct.pack("<II", 1 << 20 | number, len(out))
        out += write([record])
    last = bytearray(stream[edit : whole(edit)])
    struct.pack_into("<I", last, 20, len(out))
    out += write([[0, DIRECTORY, directory]])
    user = bytearray(user)
    struct.pack_into("<I", user, 16, len(out))
    return out + bytes(last), bytes(user)


def compound(streams, root):
    """A compound file ([MS-CFB]) of `streams`, by name; `root` is the class of the object it holds."""
    sector, small, cutoff, end, free = 512, 64, 4096, 0xFFFFFFFE, 0xFFFFFFFF
    fat, body, mini_fat, mini = [], b"", [], b""

    def stored(data):
        nonlocal body
        if not data:
            return end
        first, count = len(fat), -(-len(data) // sector)
        fat.extend([*range(first + 1, first + count), end])
        body += data.ljust(count * sector, b"\0")
        return first

    # The names in the order of the directory: the shorter first, then by their letters.
    names = sorted(streams, key=lambda n: (len(n), n.upper()))
    entries = []
    for name in names:
        data = streams[name]
        if len(data) < cutoff:
            first, count = len(mini_fat), -(-len(data) // small)
            mini_fat += [*range(first + 1, first + count), end] if count else []
            mini += data.ljust(count * small, b"\0")
            entries.append((name, 2, first if count else end, len(data)))
        else:
            entries.append((name, 2, stored(data), len(data)))
    entries.insert(0, ("Root Entry", 5, stored(mini), len(mini)))
    table = stored(struct.pack(f"<{len(mini_fat)}I", *mini_fat).ljust(-(-len(mini_fat) * 4 // sector) * sector, b"\xff"))
    # The tree of the directory: the middle name is its root, and so on in each half.
    near = {}

    def tree(low, high):
        if low > high:
            return free
        middle = (low + high) // 2
        near[middle] = (tree(low, middle - 1), tree(middle + 1, high))
        return middle

    top = tree(1, len(names))
    listed = b""
    for i, (name, kind, first, size) in enumerate(entries):
        text = name.encode("utf-16le")
        left, right = near.get(i, (free, free))
        listed += text.ljust(64, b"\0") + struct.pack("<HBBIII", len(text) + 2, kind, 1, left, right, top if i == 0 else free)
        listed += (root if i == 0 else bytes(16)) + bytes(20) + struct.pack("<IQ", first, size)
    empty = bytes(66) + b"\0\1" + struct.pack("<III", free, free, free) + bytes(48)
    listed += empty * (-len(entries) % 4)
    directory = stored(listed)
    count = 0
    while (len(fat) + count) * 4 > count * sector:
        count += 1
    first = len(fat)
    fat += [0xFFFFFFFD] * count
    places = [first + i for i in range(count)]
    body += struct.pack(f"<{len(fat)}I", *fat).ljust(count * sector, b"\xff")
    head = b"\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1" + bytes(16) + struct.pack("<HHHHH6x", 0x3E, 3, 0xFFFE, 9, 6)
    head += struct.pack("<IIIIIIIII", 0, count, directory, 0, cutoff, table, -(-len(mini_fat) * 4 // sector), end, 0)
    return head + struct.pack("<109I", *places, *[free] * (109 - count)) + body


def rewrite(source, target, change):
    """Writes the presentation `source` to `target` as `change` leaves its persist objects."""
    data = Path(source).read_bytes()
    file = CompoundFile(data)
    streams = {name: file.read(file.stream(name)) for name in file.entries if name != "Root Entry"}
    stream, user = presentation(streams["PowerPoint Document"], streams["Current User"], change)
    streams |= {"PowerPoint Document": stream, "Current User": user}
    # The class of the root tells which program the file belongs to.
    at = file.places(struct.unpack_from("<I", data, 48)[0])[80:96]
    Path(target).write_bytes(compound(streams, file.read(at)))
