#!/usr/bin/env python3
"""Print a fixture slide's elements as JSX for a feature deck slide, moved by whole pixels.

    python3 testing/feature-deck/lift.py FIXTURE.pptx N --dx PX --dy PX [--cli PATH] [--keep-ids]

The script runs `typeslides import` on the fixture into a temporary folder, takes slide N's top-level
elements and prints each one with what the import wrote as raw schema objects rewritten where a
convenience prop says the same: `spPr.xfrm` becomes `frame={moved({...}, dx, dy)}` (the fixture's
own frame and the move, see deck/check.tsx), a preset geometry without adjust values `geometry`, a
solid RGB fill or no fill `fill`, a line of a width and a solid RGB colour (or no line) `line`, and
`cNvPr.name` `name`. A `Chart` or `ExtendedChart`, at the top level or inside `AlternateContent`,
takes its frame and name from `graphicFrame` the same way and keeps its chart space `spPr` raw
(`Chart` takes no fill or line prop). Shape ids are dropped (the build numbers shapes) unless
--keep-ids is given. Everything else stays as the import wrote it. The slide's background, its notes and the files
the import copied (media/) are listed as comments; copy the media the slide names into deck/media/.

The move is in pixels at 96 dpi (9525 EMU each), so the moved shapes draw the same pixels and
compare.py can prove it. A FIXTURE.pptx missing from the work tree is read from the commit that holds
the deleted fixtures (fixtures.py).
"""

import argparse
import re
import subprocess
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from fixtures import deck_file  # noqa: E402

EMU_PER_PX = 9525
ELEMENT = re.compile(r"^    <([A-Za-z]+)")
CHARTS = ("Chart", "ExtendedChart")
NESTED_CHART = re.compile(r"^(\s+)<(?:Chart|ExtendedChart)\b")


def braced(text, start):
    """The `{...}` that starts at `start`, with its braces."""
    depth = 0
    for index in range(start, len(text)):
        if text[index] == "{":
            depth += 1
        elif text[index] == "}":
            depth -= 1
            if depth == 0:
                return text[start : index + 1]
    raise ValueError("unbalanced braces")


def prop_span(line, name):
    """(start, end, inner) of `name={{ ... }}` in the element's opening tag, or None."""
    match = re.search(rf"\s{name}=\{{", line)
    if match is None:
        return None
    body = braced(line, match.end() - 1)
    return match.start(), match.end() - 1 + len(body), body[1:-1].strip()


def parse(literal):
    from json import loads

    quoted = re.sub(r'([{,]\s*)([A-Za-z_][A-Za-z0-9_]*)\s*:', r'\1"\2":', literal)
    return loads(quoted)


def emit(value):
    from json import dumps

    if isinstance(value, dict):
        if not value:
            return "{}"
        parts = []
        for key, item in value.items():
            name = key if re.fullmatch(r"[A-Za-z_][A-Za-z0-9_]*", key) else dumps(key)
            parts.append(f"{name}: {emit(item)}")
        return "{ " + ", ".join(parts) + " }"
    if isinstance(value, list):
        return "[" + ", ".join(emit(item) for item in value) + "]"
    return dumps(value, ensure_ascii=False)


def rgb(fill):
    if set(fill) == {"srgbClr"} and set(fill["srgbClr"]) == {"val"}:
        return "#" + fill["srgbClr"]["val"]
    return None


def convenience(sp_pr, dx, dy):
    """Split spPr into convenience props and what stays raw."""
    props, raw = [], dict(sp_pr)
    xfrm = raw.pop("xfrm", None)
    if xfrm is not None:
        props.append(frame_prop(xfrm, dx, dy))
    geometry = raw.get("prstGeom")
    if isinstance(geometry, dict) and geometry.get("avLst") is True and set(geometry) == {"avLst", "prst"}:
        props.append(f'geometry="{raw.pop("prstGeom")["prst"]}"')
    if raw.get("noFill") is True:
        raw.pop("noFill")
        props.append('fill="none"')
    elif "solidFill" in raw and rgb(raw["solidFill"]):
        props.append(f'fill="{rgb(raw.pop("solidFill"))}"')
    line = raw.get("ln")
    if isinstance(line, dict):
        if set(line) == {"noFill"}:
            raw.pop("ln")
            props.append('line="none"')
        elif set(line) <= {"w", "solidFill"} and "solidFill" in line and rgb(line["solidFill"]):
            spec = {"color": rgb(line["solidFill"])}
            if "w" in line:
                spec = {"width": line["w"], **spec}
            raw.pop("ln")
            props.append(f"line={{{emit(spec)}}}")
    return props, raw


def frame_prop(xfrm, dx, dy):
    frame = {"x": xfrm["off"]["x"], "y": xfrm["off"]["y"], "width": xfrm["ext"]["cx"], "height": xfrm["ext"]["cy"]}
    for key, name in (("rot", "rotation"), ("flipH", "flipH"), ("flipV", "flipV")):
        if key in xfrm:
            frame[name] = xfrm[key]
    return f"frame={{moved({emit(frame)}, {dx * EMU_PER_PX}, {dy * EMU_PER_PX})}}"


def chart_frame(head, dx, dy, keep_ids):
    """Move a chart's `graphicFrame.xfrm` into `frame` and its `cNvPr.name` into `name`."""
    span = prop_span(head, "graphicFrame")
    if span is None:
        return head, []
    start, end, inner = span
    frame = parse(inner)
    props = []
    xfrm = frame.pop("xfrm", None)
    if xfrm is not None:
        props.append(frame_prop(xfrm, dx, dy))
    nv = frame.get("nvGraphicFramePr", {})
    c_nv_pr = nv.get("cNvPr", {})
    name = c_nv_pr.pop("name", "")
    if not keep_ids:
        c_nv_pr.pop("id", None)
    if name:
        props.insert(0, f'name="{name}"')
    if not c_nv_pr:
        nv.pop("cNvPr", None)
    for key in ("cNvGraphicFramePr", "nvPr"):
        if nv.get(key) is True:
            nv.pop(key)
    if not nv:
        frame.pop("nvGraphicFramePr", None)
    replacement = f" graphicFrame={{{emit(frame)}}}" if frame else ""
    return head[:start] + replacement + head[end:], props


def lift(line, dx, dy, keep_ids):
    kind = re.match(r"^\s*<([A-Za-z]+)", line).group(1)
    head = line
    out_props = []
    if kind in CHARTS:
        head, out_props = chart_frame(head, dx, dy, keep_ids)
    for prop in ("spPr", "grpSpPr"):
        if kind in CHARTS:
            break
        span = prop_span(head, prop)
        if span is None or span[2] in ("true", "{}"):
            continue
        start, end, inner = span
        props, raw = convenience(parse(inner), dx, dy)
        out_props += props
        replacement = f" {prop}={{{emit(raw)}}}" if raw else ""
        head = head[:start] + replacement + head[end:]
    span = prop_span(head, "xfrm")
    if span is not None and kind == "GraphicFrame":
        start, end, inner = span
        xfrm = parse(inner)
        xfrm["off"] = {"x": xfrm["off"]["x"] + dx * EMU_PER_PX, "y": xfrm["off"]["y"] + dy * EMU_PER_PX}
        head = head[:start] + f" xfrm={{{emit(xfrm)}}}" + head[end:]
    for prop in ("nvSpPr", "nvPicPr", "nvGrpSpPr", "nvCxnSpPr", "nvGraphicFramePr"):
        span = prop_span(head, prop)
        if span is None:
            continue
        start, end, inner = span
        nv = parse(inner)
        c_nv_pr = nv.get("cNvPr")
        if isinstance(c_nv_pr, dict):
            name = c_nv_pr.pop("name", "")
            if not keep_ids:
                c_nv_pr.pop("id", None)
            if name:
                out_props.insert(0, f'name="{name}"')
            if not c_nv_pr:
                nv.pop("cNvPr")
        if nv.get("nvPr") is True:
            nv.pop("nvPr")
        if nv.get("cNvSpPr") is True:
            nv.pop("cNvSpPr")
        replacement = f" {prop}={{{emit(nv)}}}" if nv else ""
        head = head[:start] + replacement + head[end:]
    tag = f"<{kind}"
    rest = head.strip()[len(tag) :].lstrip()
    return " ".join([tag, *out_props, rest])


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("fixture")
    parser.add_argument("slide", type=int)
    parser.add_argument("--dx", type=int, default=0, help="move right, in pixels")
    parser.add_argument("--dy", type=int, default=0, help="move down, in pixels")
    parser.add_argument("--cli", default="target/release/typeslides")
    parser.add_argument("--keep-ids", action="store_true")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as folder, tempfile.TemporaryDirectory() as decks:
        fixture = deck_file(args.fixture, decks)
        subprocess.run([args.cli, "import", fixture, folder], check=True, stdout=subprocess.DEVNULL)
        root = Path(folder)
        deck = (root / "deck.tsx").read_text()
        slides = re.findall(r'import (\w+) from "\./(slides/[^"]+)";', deck)
        order = re.findall(r"\{(slide_\w+)\}", deck)
        files = dict(slides)
        source = (root / (files[order[args.slide - 1]] + ".tsx")).read_text()
        lines = source.splitlines()
        slide_line = next(line for line in lines if line.lstrip().startswith("<Slide "))
        cslide = prop_span(slide_line, "cSld")
        if cslide and "bg: {" in cslide[2]:
            print(f"// background: {braced(cslide[2], cslide[2].index('bg: {') + 4)}")
        media = sorted(p.relative_to(root).as_posix() for p in root.rglob("*") if p.is_file() and p.parts[len(root.parts)] == "media")
        for path in media:
            print(f"// media: {path}")
        depth_open = None
        for line in lines:
            if ELEMENT.match(line) and not line.startswith("    </"):
                kind = ELEMENT.match(line).group(1)
                if kind == "Notes":
                    print("// notes: the slide has a Notes element; lift it by hand")
                    depth_open = "Notes"
                    continue
                print(lift(line, args.dx, args.dy, args.keep_ids))
                depth_open = None if line.rstrip().endswith("/>") else kind
            elif depth_open:
                nested = NESTED_CHART.match(line)
                if nested and depth_open != "Notes":
                    print(nested.group(1)[4:] + lift(line, args.dx, args.dy, args.keep_ids))
                elif depth_open != "Notes":
                    print(line[4:])
                if line.startswith(f"    </{depth_open}>"):
                    depth_open = None


if __name__ == "__main__":
    main()
