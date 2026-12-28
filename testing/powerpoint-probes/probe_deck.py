"""A probe deck written over a fixture's masters: the fixture's slides and media are dropped and
the probe's own slides take their place.

    from probe_deck import write_deck
    write_deck(base_pptx, out_pptx, [Slide(xml, rels, media), ...])

`xml` is the slide part, `rels` its relationships part, and `media` maps a part name under
`ppt/media/` to its bytes; an extension the base deck's content types miss is added for
PNG, JPEG, GIF and SVG.
`parts` maps any other part's full name (`ppt/charts/chart1.xml`) to `(content type, bytes)`,
each given its own override; the base deck's parts under the folders those names use are
dropped (with a chart part, the base deck's embedded workbooks too, and with an embedded part the base
deck's charts). `replace` maps a base deck's part name to the bytes written in its place, and
`extra` maps a further file's name (a relationships part of one of `parts`) to its bytes, written
as they are with no content type of its own.

A base deck no longer in the work tree is read from a commit that holds it:

    from probe_deck import deck_at
    write_deck(deck_at(commit, "testing/fixtures/<deck>.pptx"), out_pptx, slides)
"""

import io
import os
import re
import struct
import subprocess
import zipfile
import zlib
from dataclasses import dataclass, field

SLIDE_TYPE = "application/vnd.openxmlformats-officedocument.presentationml.slide+xml"
LAYOUT_TYPE = "application/vnd.openxmlformats-officedocument.presentationml.slideLayout+xml"
MASTER = "ppt/slideMasters/slideMaster1.xml"
MASTER_RELS = "ppt/slideMasters/_rels/slideMaster1.xml.rels"
MASTER_REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideMaster"
SLIDE_REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide"
LAYOUT_REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout"
IMAGE_REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image"
PML_NS = (
    'xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" '
    'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" '
    'xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"'
)
EMU_PER_PT = 12700
# Content types given to a media extension the base deck does not list.
MEDIA_TYPES = {
    "png": "image/png",
    "jpeg": "image/jpeg",
    "jpg": "image/jpeg",
    "gif": "image/gif",
    "svg": "image/svg+xml",
}


@dataclass
class Slide:
    xml: str
    rels: str
    media: dict = field(default_factory=dict)
    parts: dict = field(default_factory=dict)


def relationships(*rels):
    """A relationships part of `(id, type, target)` entries."""
    body = "".join(f'<Relationship Id="{i}" Type="{t}" Target="{target}"/>' for i, t, target in rels)
    return (
        "<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n"
        '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">'
        f"{body}</Relationships>"
    )


def slide_xml(tree, bg="", ns=PML_NS):
    """A slide part whose shape tree holds `tree`, with the background `bg` (a `p:bg`)."""
    return (
        "<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n"
        f"<p:sld {ns}><p:cSld>{bg}<p:spTree><p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/><p:cNvGrpSpPr/><p:nvPr/>"
        f"</p:nvGrpSpPr><p:grpSpPr/>{tree}</p:spTree></p:cSld>"
        "<p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sld>"
    )


def xfrm(x, y, w, h, tag="a:xfrm"):
    """A transform of the box `(x, y, w, h)` in points."""
    e = EMU_PER_PT
    return f'<{tag}><a:off x="{round(x * e)}" y="{round(y * e)}"/><a:ext cx="{round(w * e)}" cy="{round(h * e)}"/></{tag}>'


def png(w, h, pixel, clear=False):
    """A PNG of `w` by `h` pixels, `pixel(x, y)` giving each pixel's `(r, g, b)`, or with `clear`
    its `(r, g, b, alpha)`."""
    raw = b"".join(b"\x00" + b"".join(bytes(pixel(x, y)) for x in range(w)) for y in range(h))

    def chunk(tag, data):
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)

    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 6 if clear else 2, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(raw)) + chunk(b"IEND", b""))


def deck_at(commit, path):
    """The deck at `path` (from the repository root) as `commit` holds it, as a file zipfile reads,
    so a probe built over a fixture since deleted writes the decks its findings were read from."""
    here = os.path.dirname(os.path.abspath(__file__))
    data = subprocess.run(
        ["git", "-C", here, "show", f"{commit}:{path}"], check=True, capture_output=True
    ).stdout
    return io.BytesIO(data)


def write_deck(base, path, slides, replace=None, extra=None):
    replace = replace or {}
    extra = extra or {}
    parts = {name: part for slide in slides for name, part in slide.parts.items()}
    folders = {name.rsplit("/", 1)[0] + "/" for name in parts}
    if "ppt/charts/" in folders:
        # The base deck's charts go, and with them the workbooks they embed.
        folders |= {"ppt/charts/_rels/", "ppt/embeddings/"}
    if "ppt/embeddings/" in folders:
        # The base deck's embeddings go, and with them the charts that embed them.
        folders |= {"ppt/charts/", "ppt/charts/_rels/"}
    folders = tuple(sorted(folders))
    zin = zipfile.ZipFile(base)
    zout = zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED)
    for item in zin.infolist():
        name = item.filename
        if name.startswith(("ppt/slides/", "ppt/media/") + folders):
            continue
        data = replace.get(name) or zin.read(name)
        if name == "[Content_Types].xml":
            text = re.sub(r'<Override PartName="/ppt/slides/slide\d+\.xml"[^>]*/>', "", data.decode())
            for folder in folders:
                text = re.sub(rf'<Override PartName="/{re.escape(folder)}[^"]*"[^>]*/>', "", text)
            overrides = "".join(
                f'<Override PartName="/ppt/slides/slide{i + 1}.xml" ContentType="{SLIDE_TYPE}"/>'
                for i in range(len(slides))
            ) + "".join(
                f'<Override PartName="/{name}" ContentType="{kind}"/>' for name, (kind, _) in parts.items()
            )
            for ext in sorted({m.rsplit(".", 1)[-1].lower() for slide in slides for m in slide.media}):
                if f'Extension="{ext}"' not in text and ext in MEDIA_TYPES:
                    overrides += f'<Default Extension="{ext}" ContentType="{MEDIA_TYPES[ext]}"/>'
            data = text.replace("</Types>", overrides + "</Types>").encode()
        elif name == "ppt/_rels/presentation.xml.rels":
            text = re.sub(rf'<Relationship Id="[^"]+" Type="{re.escape(SLIDE_REL)}"[^>]*/>', "", data.decode())
            rels = "".join(
                f'<Relationship Id="rIdProbe{i + 1}" Type="{SLIDE_REL}" Target="slides/slide{i + 1}.xml"/>'
                for i in range(len(slides))
            )
            data = text.replace("</Relationships>", rels + "</Relationships>").encode()
        elif name == "ppt/presentation.xml":
            ids = "".join(f'<p:sldId id="{256 + i}" r:id="rIdProbe{i + 1}"/>' for i in range(len(slides)))
            text, n = re.subn(r"<p:sldIdLst>.*?</p:sldIdLst>", f"<p:sldIdLst>{ids}</p:sldIdLst>", data.decode(), flags=re.S)
            assert n == 1
            data = text.encode()
        zout.writestr(item, data)
    written = set()
    for i, slide in enumerate(slides):
        zout.writestr(f"ppt/slides/slide{i + 1}.xml", slide.xml)
        zout.writestr(f"ppt/slides/_rels/slide{i + 1}.xml.rels", slide.rels)
        for media, payload in slide.media.items():
            # Slides may share a picture: each part is written once.
            if media not in written:
                zout.writestr(f"ppt/media/{media}", payload)
                written.add(media)
    for name, (_, payload) in parts.items():
        zout.writestr(name, payload)
    for name, payload in extra.items():
        zout.writestr(name, payload)
    zout.close()


def with_layouts(base, layouts, on_master="", rels=None):
    """The parts that put `layouts` (`{number: xml}`, the base deck's own being 1) beside each other
    under the base deck's master, which states `on_master` after its list of layouts; `rels` holds the
    further relationships of a layout by its number. Returns `(replace, parts, extra)`: the first and
    the last for write_deck, the parts for one of the slides."""
    zin = zipfile.ZipFile(base)
    added = [number for number in layouts if number != 1]
    ids = "".join(f'<p:sldLayoutId id="{2147483648 + n}" r:id="rIdLayout{n}"/>' for n in added)
    listed = "".join(
        f'<Relationship Id="rIdLayout{n}" Type="{LAYOUT_REL}" Target="../slideLayouts/slideLayout{n}.xml"/>' for n in added
    )
    replace = {}
    for name, end, new in (
        (MASTER, "</p:sldLayoutIdLst>", f"{ids}</p:sldLayoutIdLst>{on_master}"),
        (MASTER_RELS, "</Relationships>", f"{listed}</Relationships>"),
    ):
        text = zin.read(name).decode()
        if text.count(end) != 1:
            raise SystemExit(f"{name} of the base deck holds {end} {text.count(end)} times")
        replace[name] = text.replace(end, new).encode()
    first = "ppt/slideLayouts/slideLayout1.xml"
    bodies = {1: zin.read(first).decode(), **layouts}
    parts = {f"ppt/slideLayouts/slideLayout{n}.xml": (LAYOUT_TYPE, xml.encode()) for n, xml in bodies.items()}
    to_master = ("rId1", MASTER_REL, "../slideMasters/slideMaster1.xml")
    extra = {
        f"ppt/slideLayouts/_rels/slideLayout{n}.xml.rels": relationships(to_master, *(rels or {}).get(n, ())) for n in bodies
    }
    return replace, parts, extra
