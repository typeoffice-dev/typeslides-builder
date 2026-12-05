"""A minimal sfnt reader for the advances probe: `hmtx` advances by character (cmap formats 4
and 12) and the `kern` table's pairs, from a TrueType file or one face of a collection."""

import struct


class Font:
    def __init__(self, path, index=0):
        data = open(path, "rb").read()
        base = 0
        if data[:4] == b"ttcf":
            base = struct.unpack(">I", data[12 + 4 * index:16 + 4 * index])[0]
        count = struct.unpack(">H", data[base + 4:base + 6])[0]
        self.d = data
        self.tables = {}
        for i in range(count):
            tag, _, off, length = struct.unpack(">4sIII", data[base + 12 + 16 * i:base + 28 + 16 * i])
            self.tables[tag.decode()] = (off, length)
        o = self.tables["head"][0]
        self.upem = struct.unpack(">H", data[o + 18:o + 20])[0]
        o = self.tables["hhea"][0]
        self.n_h = struct.unpack(">H", data[o + 34:o + 36])[0]
        o = self.tables["OS/2"][0]
        self.avg = struct.unpack(">h", data[o + 2:o + 4])[0]
        self.cmap = self._cmap()

    def _cmap(self):
        d = self.d
        o = self.tables["cmap"][0]
        subtables = []
        for i in range(struct.unpack(">H", d[o + 2:o + 4])[0]):
            pid, eid, off = struct.unpack(">HHI", d[o + 4 + 8 * i:o + 12 + 8 * i])
            subtables.append((pid, eid, o + off))
        chosen = None
        for pid, eid, off in subtables:
            if (pid, eid) in ((3, 10), (0, 4)):
                chosen = off
        for pid, eid, off in subtables:
            if chosen is None and (pid, eid) in ((3, 1), (0, 3)):
                chosen = off
        fmt = struct.unpack(">H", d[chosen:chosen + 2])[0]
        out = {}
        if fmt == 12:
            n = struct.unpack(">I", d[chosen + 12:chosen + 16])[0]
            for i in range(n):
                s, e, g = struct.unpack(">III", d[chosen + 16 + 12 * i:chosen + 28 + 12 * i])
                for c in range(s, e + 1):
                    out[c] = g + c - s
        elif fmt == 4:
            sc = struct.unpack(">H", d[chosen + 6:chosen + 8])[0] // 2
            ends = struct.unpack(">%dH" % sc, d[chosen + 14:chosen + 14 + 2 * sc])
            st = chosen + 16 + 2 * sc
            starts = struct.unpack(">%dH" % sc, d[st:st + 2 * sc])
            deltas = struct.unpack(">%dh" % sc, d[st + 2 * sc:st + 4 * sc])
            ro = st + 4 * sc
            offsets = struct.unpack(">%dH" % sc, d[ro:ro + 2 * sc])
            for i in range(sc):
                for c in range(starts[i], min(ends[i], 0xFFFE) + 1):
                    if offsets[i] == 0:
                        g = (c + deltas[i]) & 0xFFFF
                    else:
                        p = ro + 2 * i + offsets[i] + 2 * (c - starts[i])
                        g = struct.unpack(">H", d[p:p + 2])[0]
                        g = (g + deltas[i]) & 0xFFFF if g else 0
                    if g:
                        out[c] = g
        else:
            raise ValueError(f"cmap format {fmt}")
        return out

    def advance(self, char):
        """The advance of `char` in font units."""
        g = self.cmap[ord(char)]
        o = self.tables["hmtx"][0] + 4 * min(g, self.n_h - 1)
        return struct.unpack(">H", self.d[o:o + 2])[0]

    def width(self, text):
        """The advance of `text` in ems, unkerned."""
        return sum(self.advance(c) for c in text) / self.upem
