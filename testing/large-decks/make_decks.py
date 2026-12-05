"""Writes the large decks the round trip and the import measurement read (README.md): corpus decks
grown past 2 MB with slides of large pictures, keeping the features they carry (SmartArt, OLE
objects, video, embedded fonts), and decks of about 10, 30 and 100 MB made of picture slides.

Usage: python3 -I make_decks.py <out-dir>
Writes the decks and decks.txt, one path per line. The pictures are noise, so they do not
compress; the same seed writes the same bytes.
"""

import os
import random
import re
import struct
import sys
import zipfile
import zlib

HERE = os.path.dirname(os.path.abspath(__file__))
CORPUS = os.path.join(HERE, "..", "corpus", "decks")

SLIDE_TYPE = "application/vnd.openxmlformats-officedocument.presentationml.slide+xml"
SLIDE_REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide"
LAYOUT_REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout"
IMAGE_REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image"
RELS_NS = "http://schemas.openxmlformats.org/package/2006/relationships"
NS = ('xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" '
      'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" '
      'xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"')

# Each grown deck: the corpus deck, what it carries, and how many picture slides it gains.
GROWN = [
    ("tika/testPPT_various2.pptx", "smartart-ole", 3),
    ("shapecrawler/040_video.pptx", "video-ole", 2),
    ("zenodo/8181282-Copyright-in-the-scientific-publishing-process.pptx", "smartart-fonts", 3),
    ("shapecrawler/autoshape-case008_text-frame.pptx", "fonts", 2),
]
# Each picture deck: its name and how many picture slides of about 1 MB it holds.
SIZED = [("pictures-10mb", 10), ("pictures-30mb", 30), ("pictures-100mb", 100)]
PICTURE_SIDE = 600  # 600 × 600 RGB noise: about 1.08 MB of PNG


def noise_png(side, seed):
    rng = random.Random(seed)
    rows = b"".join(b"\x00" + rng.randbytes(side * 3) for _ in range(side))

    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))

    header = struct.pack(">IIBBBBB", side, side, 8, 2, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header) + chunk(b"IDAT", zlib.compress(rows, 1)) + chunk(b"IEND", b"")


def picture_slide(cx, cy):
    side = min(cx, cy) * 3 // 4
    x, y = (cx - side) // 2, (cy - side) // 2
    return (
        "<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n"
        f'<p:sld {NS}><p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/>'
        '</p:nvGrpSpPr><p:grpSpPr/><p:pic><p:nvPicPr><p:cNvPr id="2" name="Picture 1"/><p:cNvPicPr>'
        '<a:picLocks noChangeAspect="1"/></p:cNvPicPr><p:nvPr/></p:nvPicPr><p:blipFill>'
        '<a:blip r:embed="rId2"/><a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr><a:xfrm>'
        f'<a:off x="{x}" y="{y}"/><a:ext cx="{side}" cy="{side}"/></a:xfrm><a:prstGeom prst="rect">'
        '<a:avLst/></a:prstGeom></p:spPr></p:pic></p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/>'
        '</p:clrMapOvr></p:sld>'
    )


def resolve(base_dir, target):
    parts = [p for p in base_dir.split("/") if p]
    for seg in target.split("/"):
        if seg == "..":
            parts.pop()
        elif seg not in ("", "."):
            parts.append(seg)
    return "/".join(parts)


def grow(src, out, count, seed):
    """`src` with `count` slides of noise pictures added after its own, each on its first slide's
    layout."""
    zin = zipfile.ZipFile(src)
    names = zin.namelist()
    data = {n: zin.read(n) for n in names}
    root_rels = data["_rels/.rels"].decode("utf-8-sig")
    pres = re.search(r'Target="/?([^"]*presentation[^"]*\.xml)"', root_rels).group(1)
    pres_dir = pres.rsplit("/", 1)[0]
    pres_rels_name = f"{pres_dir}/_rels/{pres.rsplit('/', 1)[1]}.rels"
    pres_rels = data[pres_rels_name].decode("utf-8-sig")
    slide_targets = re.findall(rf'Type="{re.escape(SLIDE_REL)}"[^>]*Target="([^"]+)"', pres_rels) + \
        re.findall(rf'Target="([^"]+)"[^>]*Type="{re.escape(SLIDE_REL)}"', pres_rels)
    first = resolve(pres_dir, slide_targets[0])
    first_rels = data[f"{first.rsplit('/', 1)[0]}/_rels/{first.rsplit('/', 1)[1]}.rels"].decode("utf-8-sig")
    layout = re.search(rf'<Relationship[^>]*Type="{re.escape(LAYOUT_REL)}"[^>]*/>', first_rels).group(0)
    layout = resolve(first.rsplit("/", 1)[0], re.search(r'Target="([^"]+)"', layout).group(1))
    presentation = data[pres].decode("utf-8")
    size = re.search(r'<p:sldSz[^>]*cx="(\d+)"[^>]*cy="(\d+)"', presentation)
    cx, cy = (int(size.group(1)), int(size.group(2))) if size else (12192000, 6858000)
    ids = [int(i) for i in re.findall(r'<p:sldId [^>]*id="(\d+)"', presentation)]
    next_id = max(ids + [255]) + 1
    types = data["[Content_Types].xml"].decode("utf-8")
    added = {}
    new_ids, new_rels, overrides = "", "", ""
    for k in range(count):
        n = 1
        while f"ppt/slides/slide{n}.xml" in data or f"ppt/slides/slide{n}.xml" in added:
            n += 1
        name = f"ppt/slides/slide{n}.xml"
        media = f"ppt/media/large{seed}_{k}.png"
        added[name] = picture_slide(cx, cy).encode()
        added[f"ppt/slides/_rels/slide{n}.xml.rels"] = (
            "<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n"
            f'<Relationships xmlns="{RELS_NS}"><Relationship Id="rId1" Type="{LAYOUT_REL}" '
            f'Target="/{layout}"/><Relationship Id="rId2" Type="{IMAGE_REL}" Target="/{media}"/>'
            '</Relationships>').encode()
        added[media] = noise_png(PICTURE_SIDE, seed * 1000 + k)
        rid = f"rIdLarge{k}"
        new_ids += f'<p:sldId id="{next_id + k}" r:id="{rid}"/>'
        new_rels += f'<Relationship Id="{rid}" Type="{SLIDE_REL}" Target="/{name}"/>'
        overrides += f'<Override PartName="/{name}" ContentType="{SLIDE_TYPE}"/>'
    if "<p:sldIdLst>" in presentation or "<p:sldIdLst " in presentation:
        presentation = presentation.replace("</p:sldIdLst>", new_ids + "</p:sldIdLst>", 1)
    else:
        presentation = re.sub(r"(</p:sldMasterIdLst>(?:<p:notesMasterIdLst>.*?</p:notesMasterIdLst>)?"
                              r"(?:<p:handoutMasterIdLst>.*?</p:handoutMasterIdLst>)?)",
                              lambda m: m.group(1) + f"<p:sldIdLst>{new_ids}</p:sldIdLst>", presentation, 1)
    data[pres] = presentation.encode()
    data[pres_rels_name] = pres_rels.replace("</Relationships>", new_rels + "</Relationships>").encode()
    if 'Extension="png"' not in types:
        overrides += '<Default Extension="png" ContentType="image/png"/>'
    data["[Content_Types].xml"] = types.replace("</Types>", overrides + "</Types>").encode()
    with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as zout:
        for name in names:
            zout.writestr(zin.getinfo(name), data[name])
        for name, body in added.items():
            zout.writestr(name, body)


def main(out_dir):
    os.makedirs(out_dir, exist_ok=True)
    written = []
    for i, (src, features, count) in enumerate(GROWN):
        out = os.path.join(out_dir, f"grown-{features}.pptx")
        grow(os.path.join(CORPUS, src), out, count, i + 1)
        written.append(out)
    for i, (name, count) in enumerate(SIZED):
        out = os.path.join(out_dir, f"{name}.pptx")
        grow(os.path.join(CORPUS, "generated", "latin-bullets.pptx"), out, count, 100 + i)
        written.append(out)
    with open(os.path.join(out_dir, "decks.txt"), "w") as f:
        f.write("".join(p + "\n" for p in written))
    for p in written:
        print(f"{os.path.getsize(p) / 1e6:8.2f} MB  {os.path.basename(p)}")


if __name__ == "__main__":
    main(sys.argv[1])
