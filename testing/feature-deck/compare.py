#!/usr/bin/env python3
"""Compare a feature deck slide with the fixture slide it was lifted from, pixel by pixel.

A lifted slide moves the fixture's shapes into the content area and never scales them, so each
shape must draw the same pixels at its new place. The script pairs the shapes of the two slides
(same element kind and the same size, in order), groups them by how far they moved, renders both
decks with `typeslides render` and compares every group's region of the old render with the same region
of the new render shifted by the group's move. Pixels covered by a shape of another group, by a
shape only one slide has, or by the check slide's title and look-at line are left out of a group's
comparison.

    python3 testing/feature-deck/compare.py OLD.pptx:N NEW.pptx:KEY [--pick I,J] [--old-pick I,J] [--theme-from DECK.pptx]
    python3 testing/feature-deck/compare.py --table testing/feature-deck/section-results/<section>.tsv

KEY is a slide key from slides.tsv next to this script, or a slide number. A slide that gathers
shapes from several fixture slides is compared once per fixture slide: --pick names the new
slide's content shapes (1-based, in order after the title and look-at line) that came from it.
--old-pick names the fixture slide's shapes that may pair, when two of them have one size and only
one was lifted (a dropped title box the size of a lifted text box). An element inside
mc:AlternateContent is paired by the first element of its mc:Choice (an extended chart's frame),
when that element has a frame of its own.

An OLD.pptx missing from the work tree is read from the commit that holds the deleted fixtures
(fixtures.py).

--theme-from renders a copy of OLD.pptx whose every ppt/theme/theme*.xml is replaced by the first
theme of the given deck, so a fixture saved with another colour scheme or other theme line widths
is compared under the deck's theme. Use it only where the theme is the one difference: the result
then shows whether the lifted shapes draw the same pixels under one theme.

The result is one tab-separated line on stdout:

    key  old  pick  old_pick  moves  paired  dropped  added  compared_px  differing_px  above_1_px  max_delta

`moves` lists each group's move in pixels at 96 dpi and its shape count, `dropped` the old shapes
no new shape pairs with, `added` the new shapes no old shape pairs with. `differing_px` counts
pixels whose largest channel difference is above zero and `above_1_px` those above one: a
difference of one is the rasterizer's coverage rounding on an edge pixel, which depends on where
the edge falls. The exit status is 0 when the comparison ran, whatever it found.

--table runs every row of a section result file (header: the columns above and `result`, which is
written by hand and kept) and rewrites the output columns in place; a row whose `old` is `-` is a
slide no fixture slide maps to and is left as it is. A file may hold a `theme_from` column before
`result`: a row naming a deck there runs with --theme-from that deck, a row with `-` without it.
"""

import argparse
import hashlib
import math
import os
import re
import subprocess
import sys
import zipfile
from pathlib import Path
from xml.etree import ElementTree

from PIL import Image, ImageChops

sys.path.insert(0, str(Path(__file__).resolve().parent))

from fixtures import deck_file  # noqa: E402

EMU_PER_PX = 9525
NS = {
    "p": "http://schemas.openxmlformats.org/presentationml/2006/main",
    "a": "http://schemas.openxmlformats.org/drawingml/2006/main",
    "r": "http://schemas.openxmlformats.org/officeDocument/2006/relationships",
    "rel": "http://schemas.openxmlformats.org/package/2006/relationships",
}
KINDS = {"sp", "grpSp", "graphicFrame", "pic", "cxnSp", "contentPart"}
MC = "http://schemas.openxmlformats.org/markup-compatibility/2006"
HERE = Path(__file__).resolve().parent


class Item:
    def __init__(self, kind, name, frame, placeholder):
        self.kind = kind
        self.name = name
        self.frame = frame  # (x, y, cx, cy, rot) in EMU and 60000ths of a degree, or None
        self.placeholder = placeholder  # (type, idx) or None


def local(tag):
    return tag.rsplit("}", 1)[-1]


def read_xml(package, name):
    return ElementTree.fromstring(package.read(name))


def rels(package, part):
    folder, base = part.rsplit("/", 1)
    path = f"{folder}/_rels/{base}.rels"
    out = {}
    if path not in package.namelist():
        return out
    for rel in read_xml(package, path).findall("rel:Relationship", NS):
        target = rel.get("Target")
        if not target.startswith("/"):
            target = os.path.normpath(f"{folder}/{target}")
        out[rel.get("Type").rsplit("/", 1)[-1]] = target.lstrip("/")
    return out


def xfrm_of(element):
    kind = local(element.tag)
    if kind == "graphicFrame":
        xfrm = element.find("p:xfrm", NS)
    elif kind == "grpSp":
        xfrm = element.find("p:grpSpPr/a:xfrm", NS)
    else:
        xfrm = element.find("p:spPr/a:xfrm", NS)
    if xfrm is None:
        return None
    off, ext = xfrm.find("a:off", NS), xfrm.find("a:ext", NS)
    if off is None or ext is None:
        return None
    return (int(off.get("x")), int(off.get("y")), int(ext.get("cx")), int(ext.get("cy")), int(xfrm.get("rot", "0")))


def placeholder_of(element):
    for ph in element.iter(f"{{{NS['p']}}}ph"):
        return (ph.get("type", "body"), ph.get("idx", "0"))
    return None


def items_of(root):
    tree = root.find("p:cSld/p:spTree", NS)
    out = []
    for child in tree:
        if child.tag == f"{{{MC}}}AlternateContent":
            # PowerPoint draws the first choice it understands; the deck and the fixture write one. A
            # choice without a frame of its own (a p14:contentPart) is not paired.
            child = next((c for choice in child.findall(f"{{{MC}}}Choice") for c in choice if local(c.tag) in KINDS), None)
            if child is None or xfrm_of(child) is None:
                continue
        kind = local(child.tag)
        if kind not in KINDS:
            continue
        name = ""
        for c_nv_pr in child.iter(f"{{{NS['p']}}}cNvPr"):
            name = c_nv_pr.get("name", "")
            break
        out.append(Item(kind, name, xfrm_of(child), placeholder_of(child)))
    return out


def same_placeholder(a, b):
    if a[0] != b[0]:
        return False
    return a[0] in ("title", "ctrTitle") or a[1] == b[1]


def inherited_frame(package, part, placeholder):
    """The frame a placeholder without its own takes from its layout, else from its master."""
    for kind in ("slideLayout", "slideMaster"):
        part = rels(package, part).get(kind)
        if part is None:
            return None
        for item in items_of(read_xml(package, part)):
            if item.placeholder and item.frame and same_placeholder(item.placeholder, placeholder):
                return item.frame
    return None


def slide_parts(package):
    root = read_xml(package, "ppt/presentation.xml")
    by_id = {}
    for rel in read_xml(package, "ppt/_rels/presentation.xml.rels").findall("rel:Relationship", NS):
        by_id[rel.get("Id")] = os.path.normpath("ppt/" + rel.get("Target")).lstrip("/")
    return [by_id[s.get(f"{{{NS['r']}}}id")] for s in root.findall("p:sldIdLst/p:sldId", NS)]


def slide_items(pptx, number):
    with zipfile.ZipFile(pptx) as package:
        part = slide_parts(package)[number - 1]
        items = items_of(read_xml(package, part))
        for item in items:
            if item.frame is None and item.placeholder is not None:
                frame = inherited_frame(package, part, item.placeholder)
                item.frame = frame
                item.inherited = True
        size = read_xml(package, "ppt/presentation.xml").find("p:sldSz", NS)
        return items, (int(size.get("cx")), int(size.get("cy")))


def slide_number(spec):
    deck, _, which = spec.rpartition(":")
    if which.isdigit():
        return deck, int(which), which
    table = HERE / "slides.tsv"
    for line in table.read_text().splitlines()[1:]:
        section, key, number = line.split("\t")
        if key == which:
            return deck, int(number), key
    sys.exit(f"compare: no slide {which!r} in {table}")


def render(cli, pptx, work):
    digest = hashlib.sha256(Path(pptx).read_bytes()).hexdigest()[:16]
    out = Path(work) / f"{Path(pptx).stem}-{digest}"
    if not (out / "slide-1.png").exists():
        out.mkdir(parents=True, exist_ok=True)
        subprocess.run([cli, "render", pptx, "--out", str(out), "--format", "png"], check=True)
    return out


def with_theme(pptx, theme_from, work):
    """A copy of `pptx` under `work` whose every theme part is the first theme of `theme_from`."""
    with zipfile.ZipFile(theme_from) as deck:
        theme = deck.read("ppt/theme/theme1.xml")
    digest = hashlib.sha256(Path(pptx).read_bytes() + theme).hexdigest()[:16]
    out = Path(work) / f"{Path(pptx).stem}-theme-{digest}.pptx"
    if not out.exists():
        out.parent.mkdir(parents=True, exist_ok=True)
        with zipfile.ZipFile(pptx) as source, zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as copy:
            for item in source.infolist():
                data = source.read(item.filename)
                if re.fullmatch(r"ppt/theme/theme\d+\.xml", item.filename):
                    data = theme
                copy.writestr(item, data)
    return str(out)


def box(frame, margin):
    """The pixel box a frame covers, turned by its rotation, grown by `margin` pixels."""
    x, y, cx, cy, rot = frame
    a = math.radians(rot / 60000)
    w = abs(cx * math.cos(a)) + abs(cy * math.sin(a))
    h = abs(cx * math.sin(a)) + abs(cy * math.cos(a))
    mx, my = x + cx / 2, y + cy / 2
    return (
        math.floor((mx - w / 2) / EMU_PER_PX) - margin,
        math.floor((my - h / 2) / EMU_PER_PX) - margin,
        math.ceil((mx + w / 2) / EMU_PER_PX) + margin,
        math.ceil((my + h / 2) / EMU_PER_PX) + margin,
    )


def paint(mask, rect, value, shift=(0, 0)):
    x0, y0, x1, y1 = rect
    mask.paste(value, (x0 - shift[0], y0 - shift[1], x1 - shift[0], y1 - shift[1]))


COLUMNS = ["key", "old", "pick", "old_pick", "moves", "paired", "dropped", "added",
           "compared_px", "differing_px", "above_1_px", "max_delta", "result"]


def compare(old_spec, new_spec, pick, old_pick, cli, work, margin, theme_from=None):
    """The output columns of one comparison, from `moves` to `max_delta`."""
    old_deck, old_number, _ = slide_number(old_spec)
    old_deck = deck_file(old_deck, work)
    if theme_from:
        old_deck = with_theme(old_deck, theme_from, work)
    new_deck, new_number, key = slide_number(new_spec)
    old_items, _ = slide_items(old_deck, old_number)
    new_items, _ = slide_items(new_deck, new_number)

    # The check slide's own title and look-at placeholders are not lifted content.
    check = [i for i in new_items if getattr(i, "inherited", False) and i.placeholder in (("title", "0"), ("body", "1"))]
    content = [i for i in new_items if i not in check]

    unmatched = [i for i in old_items if i.frame is not None]
    if old_pick:
        chosen = {int(n) for n in old_pick.split(",")}
        unmatched = [i for n, i in enumerate(old_items, start=1) if n in chosen and i.frame is not None]
    pairs, added = [], []
    picked = content
    if pick:
        chosen = {int(n) for n in pick.split(",")}
        picked = [item for n, item in enumerate(content, start=1) if n in chosen]
        added = [item for item in content if item not in picked]
    for item in picked:
        partner = next(
            (o for o in unmatched if item.frame and o.kind == item.kind and o.frame[2:] == item.frame[2:]),
            None,
        )
        if partner is None:
            added.append(item)
            continue
        unmatched.remove(partner)
        pairs.append((partner, item))
    dropped = [i for i in old_items if i not in [p[0] for p in pairs]]

    groups = {}
    for old, new in pairs:
        move = (new.frame[0] - old.frame[0], new.frame[1] - old.frame[1])
        groups.setdefault(move, []).append((old, new))

    old_png = Image.open(render(cli, old_deck, work) / f"slide-{old_number}.png").convert("RGB")
    new_png = Image.open(render(cli, new_deck, work) / f"slide-{new_number}.png").convert("RGB")

    compared = differing = above_1 = max_delta = 0
    moves = []
    for move, members in groups.items():
        if move[0] % EMU_PER_PX or move[1] % EMU_PER_PX:
            moves.append(f"({move[0]}emu,{move[1]}emu):not-whole-pixels")
            continue
        shift = (move[0] // EMU_PER_PX, move[1] // EMU_PER_PX)
        moves.append(f"({shift[0]},{shift[1]})x{len(members)}")
        mask = Image.new("L", old_png.size, 0)
        for old, _ in members:
            paint(mask, box(old.frame, margin), 255)
        for old in [o for m, ms in groups.items() if m != move for o, _ in ms] + [d for d in dropped if d.frame]:
            paint(mask, box(old.frame, margin), 0)
        for new in [n for m, ms in groups.items() if m != move for _, n in ms] + [a for a in added + check if a.frame]:
            paint(mask, box(new.frame, margin), 0, shift)
        # Pixels whose shifted place falls off the new slide are not compared.
        inside = Image.new("L", old_png.size, 0)
        inside.paste(255, (-shift[0], -shift[1], new_png.width - shift[0], new_png.height - shift[1]))
        mask = ImageChops.multiply(mask, inside)
        moved = Image.new("RGB", old_png.size, (255, 255, 255))
        moved.paste(new_png, (-shift[0], -shift[1]))
        r, g, b = ImageChops.difference(old_png, moved).split()
        delta = ImageChops.lighter(ImageChops.lighter(r, g), b)
        # multiply scales by b / 255, so a 255 mask keeps the difference and a 0 mask clears it.
        histogram = ImageChops.multiply(delta, mask).histogram()
        compared += mask.histogram()[255]
        differing += sum(histogram[1:])
        above_1 += sum(histogram[2:])
        max_delta = max(max_delta, max((v for v in range(256) if histogram[v]), default=0))

    def names(items):
        return ",".join(i.name or i.kind for i in items) or "-"

    return key, [" ".join(moves) or "-", str(len(pairs)), names(dropped), names(added),
                 str(compared), str(differing), str(above_1), str(max_delta)]


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("old", nargs="?")
    parser.add_argument("new", nargs="?")
    parser.add_argument("--table", help="a section result file to run again in place")
    parser.add_argument("--deck", default=str(HERE / "feature-deck.pptx"), help="the deck --table compares")
    parser.add_argument("--cli", default="target/release/typeslides")
    parser.add_argument("--work", default="target/feature-deck-compare")
    parser.add_argument("--pick", help="new content shapes to pair, 1-based and comma separated (the rest count as added)")
    parser.add_argument("--old-pick", help="old shapes that may pair, 1-based and comma separated (the rest count as dropped)")
    parser.add_argument("--margin", type=int, default=6, help="pixels added around each shape's box")
    parser.add_argument("--theme-from", help="render OLD with every theme part replaced by this deck's first theme")
    args = parser.parse_args()
    if not os.environ.get("TYPECORE_FONTS"):
        sys.exit("compare: set TYPECORE_FONTS to the app font set; typeslides render draws no text without it")

    if args.table is None:
        if not (args.old and args.new):
            parser.error("give OLD and NEW, or --table")
        key, fields = compare(args.old, args.new, args.pick, args.old_pick, args.cli, args.work, args.margin, args.theme_from)
        print("\t".join([key, args.old, args.pick or "-", args.old_pick or "-", *fields]))
        return

    table = Path(args.table)
    lines = table.read_text().splitlines()
    header = lines[0].split("\t")
    themed = header == [*COLUMNS[:-1], "theme_from", COLUMNS[-1]]
    if header != COLUMNS and not themed:
        sys.exit(f"compare: {table} does not start with the header {' '.join(COLUMNS)} (theme_from may stand before result)")
    out = [lines[0]]
    for line in lines[1:]:
        row = line.split("\t")
        key, old, pick, old_pick = row[:4]
        if old == "-":
            out.append(line)  # a slide no fixture slide maps to: nothing to compare
            continue
        kept = (row[12:14] + ["-", ""][len(row[12:14]):]) if themed else (row[12:13] or [""])
        theme_from = kept[0] if themed and kept and kept[0] != "-" else None
        _, fields = compare(old, f"{args.deck}:{key}", None if pick == "-" else pick,
                            None if old_pick == "-" else old_pick, args.cli, args.work, args.margin, theme_from)
        out.append("\t".join([key, old, pick, old_pick, *fields, *kept]))
    table.write_text("\n".join(out) + "\n")
    print(f"ran {len(out) - 1} rows of {table}")


if __name__ == "__main__":
    main()
