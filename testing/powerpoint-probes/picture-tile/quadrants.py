"""The probe picture: 40 x 20 pixels in four quadrants, red top left, green top right, blue
bottom left and yellow bottom right, written as PNG with its resolution in a pHYs chunk, as JPEG with a JFIF density, or as TIFF
with its resolution tags.
`testing/powerpoint-probes/blip-fill-effects` uses it too."""

import io
import struct
import zlib

from PIL import Image

QUADRANTS = {"red": (255, 0, 0), "green": (0, 176, 80), "blue": (0, 0, 255), "yellow": (255, 255, 0)}
WIDTH, HEIGHT = 40, 20


def png(dpi):
    """The picture as PNG at `dpi`, which PIL writes as the nearest whole pixels per metre."""
    out = io.BytesIO()
    image().save(out, format="PNG", dpi=(dpi, dpi))
    return out.getvalue()


def image():
    picture = Image.new("RGB", (WIDTH, HEIGHT))
    for x in range(WIDTH):
        for y in range(HEIGHT):
            key = ("red", "green", "blue", "yellow")[(x >= WIDTH // 2) + 2 * (y >= HEIGHT // 2)]
            picture.putpixel((x, y), QUADRANTS[key])
    return picture


def png_per_metre(ppm):
    """The picture as PNG whose pHYs chunk states `ppm` pixels per metre on both axes."""
    out = io.BytesIO()
    image().save(out, format="PNG")
    data = out.getvalue()
    body = b"pHYs" + struct.pack(">IIB", ppm, ppm, 1)
    chunk = struct.pack(">I", 9) + body + struct.pack(">I", zlib.crc32(body))
    at = 8 + 25  # the signature, then IHDR (length, type, 13 bytes, CRC)
    return data[:at] + chunk + data[at:]


def jpeg(units, density):
    """The picture as JPEG whose JFIF header states `density` dots per inch (units 1) or per
    centimetre (units 2)."""
    out = io.BytesIO()
    image().save(out, format="JPEG", quality=100, subsampling=0, dpi=(96, 96))
    data = bytearray(out.getvalue())
    at = data.index(b"JFIF\0") + 7
    data[at] = units
    data[at + 1:at + 5] = struct.pack(">HH", density, density)
    return bytes(data)


def tiff(x_res, y_res, unit):
    """The picture as an uncompressed RGB TIFF. `x_res` and `y_res` are `XResolution` and
    `YResolution` as (numerator, denominator), or None to leave the tag out; `unit` is
    `ResolutionUnit` (1 none, 2 inch, 3 centimetre), or None to leave it out."""
    pixels = image().tobytes()
    tags = [
        (256, 3, 1, WIDTH),  # ImageWidth
        (257, 3, 1, HEIGHT),  # ImageLength
        (258, 3, 3, None),  # BitsPerSample, 8 8 8 at an offset
        (259, 3, 1, 1),  # Compression: none
        (262, 3, 1, 2),  # PhotometricInterpretation: RGB
        (273, 4, 1, None),  # StripOffsets
        (277, 3, 1, 3),  # SamplesPerPixel
        (278, 3, 1, HEIGHT),  # RowsPerStrip
        (279, 4, 1, len(pixels)),  # StripByteCounts
    ]
    if x_res is not None:
        tags.append((282, 5, 1, x_res))
    if y_res is not None:
        tags.append((283, 5, 1, y_res))
    if unit is not None:
        tags.append((296, 3, 1, unit))
    ifd_at = 8
    extra_at = ifd_at + 2 + 12 * len(tags) + 4
    extra = b""
    entries = b""
    for tag, kind, count, value in tags:
        if tag == 258:
            field = struct.pack("<I", extra_at + len(extra))
            extra += struct.pack("<HHH", 8, 8, 8) + b"\0\0"
        elif kind == 5:
            field = struct.pack("<I", extra_at + len(extra))
            extra += struct.pack("<II", *value)
        elif tag == 273:
            field = b"\0\0\0\0"  # patched below, once the pixels' offset is known
        elif kind == 3:
            field = struct.pack("<HH", value, 0)
        else:
            field = struct.pack("<I", value)
        entries += struct.pack("<HHI", tag, kind, count) + field
    pixels_at = extra_at + len(extra)
    entries = entries.replace(
        struct.pack("<HHI", 273, 4, 1) + b"\0\0\0\0",
        struct.pack("<HHI", 273, 4, 1) + struct.pack("<I", pixels_at),
    )
    head = b"II*\0" + struct.pack("<I", ifd_at)
    return head + struct.pack("<H", len(tags)) + entries + b"\0\0\0\0" + extra + pixels


def colour_name(rgb, tolerance=40):
    """The quadrant colour `rgb` is, white, or None."""
    names = dict(QUADRANTS, white=(255, 255, 255))
    for name, ref in names.items():
        if all(abs(a - b) <= tolerance for a, b in zip(rgb, ref)):
            return name
    return None
