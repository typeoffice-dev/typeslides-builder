#!/usr/bin/env python3
"""Build the feature deck, write slides.tsv, and check that both match their sources.

    python3 testing/feature-deck/build.py build   # write feature-deck.pptx, slides.tsv and the variant decks
    python3 testing/feature-deck/build.py check   # rebuild into a temporary folder; exit 1 on drift

Both run `typeslides export` (`--cli`, default target/release/typeslides) with TYPECORE_FONTS set, since the deck
places text from measured fonts, and with one fixed `--saved-at`. `check` fails when the fresh build differs from the committed
feature-deck.pptx by one byte, or when slides.tsv differs from the one the sources give.

slides.tsv lists every slide as section, key and slide number. The keys come from the sources: the
`sections` list of deck/deck.tsx, the `slides` list of each deck/sections/<section>.tsx, and the
`id="..."` and `title="..."` of each slide file. The built deck must agree: one slide per row, and
each slide's title placeholder holding the title its source gives.

Each folder under variants/ is a deck of its own: a `deck.tsx` that states a presentation-level
setting the feature deck cannot hold beside its own (variants/<name>/<name>.pptx is its built deck,
committed). `typeslides export` resolves modules inside the deck folder only, so a variant is exported from a
temporary folder holding its own files and copies of the deck's theme.ts, check.tsx and masters/;
it imports them as `./theme`, `./check` and `./masters/...`. `build` writes every variant's deck and
its slides.tsv (section the variant's name, key the `id="..."` of each CheckSlide), and `check` fails
when a fresh export differs from it by one byte, when the deck's slide titles are not the
`title="..."` literals of its deck.tsx in order, or when its slides.tsv differs from the sources. The
VRT's PowerPoint mode keys each slide's tolerance by these keys (testing/vrt/README.md).
"""

import argparse
import os
import re
import shutil
import subprocess
import sys
import tempfile
import zipfile
from pathlib import Path
from xml.etree import ElementTree

HERE = Path(__file__).resolve().parent
DECK = HERE / "deck"
PPTX = HERE / "feature-deck.pptx"
TABLE = HERE / "slides.tsv"
# The time the committed decks say they were saved at: `check` compares bytes, so every build states the same one.
SAVED_AT = "2026-01-01T00:00:00Z"
VARIANTS = HERE / "variants"
SHARED = ["theme.ts", "check.tsx", "masters"]
NS = {
    "p": "http://schemas.openxmlformats.org/presentationml/2006/main",
    "a": "http://schemas.openxmlformats.org/drawingml/2006/main",
    "r": "http://schemas.openxmlformats.org/officeDocument/2006/relationships",
    "rel": "http://schemas.openxmlformats.org/package/2006/relationships",
}
IMPORT = re.compile(r'^import (\w+) from "(\./[^"]+)";', re.M)


def fail(message):
    print(f"feature deck: {message}", file=sys.stderr)
    sys.exit(1)


def listed(source, name):
    """The identifiers of the array literal `name: [ ... ]` or `name = [ ... ]` in `source`."""
    match = re.search(rf"\b{name}\s*[:=]\s*\[([^\]]*)\]", source)
    if match is None:
        fail(f"no `{name}` list")
    return [word for word in re.split(r"[\s,]+", match.group(1)) if word]


def resolve(folder, path):
    for suffix in (".tsx", ".ts"):
        candidate = (folder / path).with_suffix(suffix)
        if candidate.exists():
            return candidate
    fail(f"cannot find {path} from {folder}")


def literal(source, prop, where):
    match = re.search(rf'\b{prop}="([^"]*)"', source)
    if match is None:
        fail(f'{where}: no {prop}="..."')
    return match.group(1)


def rows_from_sources():
    deck = (DECK / "deck.tsx").read_text()
    imports = dict(IMPORT.findall(deck))
    rows = []
    for variable in listed(deck, "sections"):
        section_file = resolve(DECK, imports[variable])
        section_source = section_file.read_text()
        slide_imports = dict(IMPORT.findall(section_source))
        for slide in listed(section_source, "slides"):
            slide_file = resolve(section_file.parent, slide_imports[slide])
            source = slide_file.read_text()
            key = literal(source, "id", slide_file)
            title = literal(source, "title", slide_file)
            section = section_file.stem
            if not key.startswith(f"{section}/"):
                fail(f"{slide_file}: key {key} is not in section {section}")
            rows.append((section, key, title))
    keys = [row[1] for row in rows]
    duplicates = sorted({key for key in keys if keys.count(key) > 1})
    if duplicates:
        fail(f"keys used twice: {', '.join(duplicates)}")
    return rows


def titles_in(pptx):
    """The title placeholder text of every slide, in slide order."""
    with zipfile.ZipFile(pptx) as package:
        presentation = ElementTree.fromstring(package.read("ppt/presentation.xml"))
        rels = ElementTree.fromstring(package.read("ppt/_rels/presentation.xml.rels"))
        targets = {r.get("Id"): r.get("Target") for r in rels.findall("rel:Relationship", NS)}
        titles = []
        for slide in presentation.findall("p:sldIdLst/p:sldId", NS):
            root = ElementTree.fromstring(package.read("ppt/" + targets[slide.get(f"{{{NS['r']}}}id")]))
            title = None
            for shape in root.iter(f"{{{NS['p']}}}sp"):
                ph = shape.find("p:nvSpPr/p:nvPr/p:ph", NS)
                if ph is not None and ph.get("type") == "title":
                    title = "".join(t.text or "" for t in shape.iter(f"{{{NS['a']}}}t"))
                    break
            titles.append(title)
        return titles


def table(rows, pptx):
    titles = titles_in(pptx)
    if len(titles) != len(rows):
        fail(f"the sources list {len(rows)} slides and the deck has {len(titles)}")
    for number, ((_, key, title), built) in enumerate(zip(rows, titles), start=1):
        if built != title:
            fail(f"slide {number} ({key}): the deck's title is {built!r}, the source's {title!r}")
    lines = ["section\tkey\tslide"]
    lines += [f"{section}\t{key}\t{number}" for number, (section, key, _) in enumerate(rows, start=1)]
    return "\n".join(lines) + "\n"


def export(cli, out, deck=DECK):
    if not os.environ.get("TYPECORE_FONTS"):
        fail("set TYPECORE_FONTS to the app font set (TypeCORE's scripts/fetch-fonts.py fetches it)")
    subprocess.run([cli, "export", str(deck), str(out), "--saved-at", SAVED_AT], check=True)


def variants():
    """Every variant folder, by name."""
    if not VARIANTS.is_dir():
        return []
    return sorted(folder for folder in VARIANTS.iterdir() if (folder / "deck.tsx").is_file())


def export_variant(cli, folder, out):
    """Export a variant from a staging folder: its own files and the deck's shared modules."""
    with tempfile.TemporaryDirectory() as staging:
        stage = Path(staging) / folder.name
        shutil.copytree(folder, stage, ignore=shutil.ignore_patterns("*.pptx"))
        for name in SHARED:
            source = DECK / name
            if source.is_dir():
                shutil.copytree(source, stage / name)
            else:
                shutil.copy(source, stage / name)
        export(cli, out, stage)
    titles = re.findall(r'\btitle="([^"]*)"', (folder / "deck.tsx").read_text())
    if titles_in(out) != titles:
        fail(f"variant {folder.name}: the deck's titles are {titles_in(out)!r}, deck.tsx gives {titles!r}")


def variant_rows(folder):
    """A variant's slides as section, key and title: the section is the variant's name."""
    source = (folder / "deck.tsx").read_text()
    slides = re.findall(r'<CheckSlide\b[^>]*?\bid="([^"]*)"[^>]*?\btitle="([^"]*)"', source, re.S)
    return [(folder.name, key, title) for key, title in slides]


def variant_pptx(folder):
    return folder / f"{folder.name}.pptx"


def variant_table(folder):
    return folder / TABLE.name


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("command", choices=["build", "check"])
    parser.add_argument("--cli", default="target/release/typeslides")
    args = parser.parse_args()
    rows = rows_from_sources()
    if args.command == "build":
        export(args.cli, PPTX)
        TABLE.write_text(table(rows, PPTX))
        print(f"wrote {PPTX.name} ({len(rows)} slides) and {TABLE.name}")
        for folder in variants():
            export_variant(args.cli, folder, variant_pptx(folder))
            variant_table(folder).write_text(table(variant_rows(folder), variant_pptx(folder)))
            print(f"wrote {variant_pptx(folder).relative_to(HERE)} and {variant_table(folder).relative_to(HERE)}")
        return
    with tempfile.TemporaryDirectory() as work:
        fresh = Path(work) / "feature-deck.pptx"
        export(args.cli, fresh)
        if fresh.read_bytes() != PPTX.read_bytes():
            fail(f"{PPTX.name} differs from a fresh build of deck/; run `build.py build` and commit both")
        if table(rows, fresh) != TABLE.read_text():
            fail(f"{TABLE.name} differs from the sources; run `build.py build` and commit both")
        for folder in variants():
            built = variant_pptx(folder)
            if not built.is_file():
                fail(f"no {built.relative_to(HERE)}; run `build.py build` and commit it")
            fresh = Path(work) / built.name
            export_variant(args.cli, folder, fresh)
            if fresh.read_bytes() != built.read_bytes():
                fail(f"{built.relative_to(HERE)} differs from a fresh build of {folder.relative_to(HERE)}; run `build.py build` and commit it")
            listed = variant_table(folder)
            if not listed.is_file() or table(variant_rows(folder), fresh) != listed.read_text():
                fail(f"{listed.relative_to(HERE)} differs from {folder.relative_to(HERE)}/deck.tsx; run `build.py build` and commit both")
    print(f"{PPTX.name} and {TABLE.name} match a fresh build ({len(rows)} slides)")
    for folder in variants():
        print(f"{variant_pptx(folder).relative_to(HERE)} and its {TABLE.name} match a fresh build")


if __name__ == "__main__":
    main()
