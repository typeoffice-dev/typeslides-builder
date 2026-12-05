"""A picture's pixels without an image library: macOS `sips` turns the PNG into a BMP, read here.

    from pixels import open_rgb
    im = open_rgb("group-1.png")
    px = im.load()
    r, g, b = px[x, y]
"""

import os
import struct
import subprocess
import tempfile


class Picture:
    def __init__(self, width, height, data, offset, stride, channels, top_down):
        self.size = (width, height)
        self._data, self._offset, self._stride = data, offset, stride
        self._channels, self._top_down = channels, top_down

    def load(self):
        return self

    def __getitem__(self, xy):
        x, y = xy
        row = y if self._top_down else self.size[1] - 1 - y
        i = self._offset + row * self._stride + x * self._channels
        b, g, r = self._data[i], self._data[i + 1], self._data[i + 2]
        return (r, g, b)


def open_rgb(path):
    """The picture at `path` (any format `sips` reads) as RGB pixels."""
    with tempfile.TemporaryDirectory() as tmp:
        bmp = os.path.join(tmp, "picture.bmp")
        subprocess.run(["sips", "-s", "format", "bmp", path, "--out", bmp], check=True,
                       stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        with open(bmp, "rb") as f:
            data = f.read()
    if data[:2] != b"BM":
        raise ValueError(f"{path}: sips wrote no BMP")
    offset = struct.unpack_from("<I", data, 10)[0]
    width, height = struct.unpack_from("<ii", data, 18)
    bits = struct.unpack_from("<H", data, 28)[0]
    if bits not in (24, 32):
        raise ValueError(f"{path}: {bits} bits a pixel")
    channels = bits // 8
    stride = (width * channels + 3) // 4 * 4
    return Picture(width, abs(height), data, offset, stride, channels, height < 0)
