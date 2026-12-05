#!/usr/bin/env python3
"""First-pass leads for VRT pages that moved, from Jev.

Reads a VRT run's report, picks each page whose count left its recorded tolerance (over it, or
under it when --moved is given), and asks Jev about the page with the images in hand: the
reference beside our render, the region that differs most cropped from both, what kind of
difference it is, which recent rendering commit explains it, and whether the row's recorded
reason still describes it. Answers are leads; a page is settled by reverting the named commit
and rerendering, or by a measurement against PowerPoint.

    python3 testing/vrt/jev-triage.py --mode powerpoint [--out target/vrt-powerpoint] [--moved]

The playback mode reads `report-playback.tsv` of `vrt --against playback`: a page is a frame of
PowerPoint's movie of a playback case (`cases/<case>/playback/<frame>.png`) beside our drawing of
the same position (`<out>/<case>/<frame>.raster.png`), and its key is the frame's file name.

Needs Pillow, git, and `jev-decide` on the PATH with a TypeSafe key in ~/.zshenv. Writes each
request and answer under <out>/jev/ and a summary to <out>/jev/leads.tsv.
"""
import argparse
import base64
import concurrent.futures
import io
import json
import re
import subprocess
import sys
from pathlib import Path

from PIL import Image, ImageChops

ROOT = Path(__file__).resolve().parents[2]
TOLERANCES = {
    "powerpoint": "testing/vrt/powerpoint-slides.tsv",
    "svg": "testing/vrt/svg.tsv",
    "playback": "testing/vrt/playback.tsv",
    "snapshot": None,
}
# Crates whose changes can move a rendered page.
RENDER_PATHS = [
    "crates/typeslides-render", "crates/typecore-raster", "crates/typecore-draw",
    "crates/typecore-text", "crates/typeslides-text", "crates/typecore-font", "crates/typecore-layout",
    "crates/typecore-svg", "crates/typeslides-doc", "crates/typecore-image",
    "crates/typeslides-playback",
    "crates/typecore-color", "crates/typecore-model", "crates/typeslides-model", "vendor",
]
MAX_SIDE = 1568
MIN_SIDE = 280
STRONG = 64
KINDS = {
    "edges": "the same content in the same place; only anti-aliasing or sub-pixel edge phases differ",
    "position": "content present in both, shifted, sized or wrapped differently",
    "missing": "something drawn in the reference is absent from ours",
    "extra": "something drawn in ours is absent from the reference",
    "geometry": "a shape, line, arrowhead or outline has a different form",
    "colour": "fill, shading, gradient, transparency or colour differs",
    "text": "glyphs, line breaks, text placement or font differ",
}
# A playback frame is one moment of an animation or a transition: it can also differ in when.
PLAYBACK_KINDS = {
    "timing": "the same effect or transition caught further along or behind the reference's "
              "moment: the shape, colours and edges agree and the progress differs",
}


def read_rows(report):
    lines = [l for l in report.read_text().splitlines() if l and not l.startswith("#")]
    header = lines[0].split("\t")
    rows = (l.split("\t") for l in lines[1:])
    rows = [dict(zip(header, cols)) for cols in rows if len(cols) == len(header)]
    for row in rows:
        # The playback report names a page by its frame file.
        if "key" not in row and "frame" in row:
            row["key"] = row["frame"]
    return rows


def read_reasons(mode):
    path = TOLERANCES[mode]
    if path is None:
        return {}
    reasons = {}
    for line in (ROOT / path).read_text().splitlines():
        if not line or line.startswith("#"):
            continue
        cols = line.split("\t")
        reasons[(cols[0], cols[1])] = cols[-1]
    return reasons


def deck_folders():
    """case -> (deck folder under testing/ without .pptx, {key: slide})"""
    out = {}
    for line in (ROOT / "testing/vrt/cases.tsv").read_text().splitlines():
        if not line or line.startswith("#"):
            continue
        cols = line.split("\t")
        case, deck = cols[0], cols[1]
        folder = deck.removeprefix("testing/").removesuffix(".pptx")
        keys = {}
        slides = ROOT / Path(deck).parent / "slides.tsv"
        if slides.exists():
            for row in slides.read_text().splitlines()[1:]:
                parts = row.split("\t")
                if len(parts) == 3:
                    keys[parts[1]] = parts[2]
        out[case] = (folder, keys)
    return out


def stem_of(row, keys):
    if "slide" in row:
        return f"slide-{row['slide']}"
    key = row["key"]
    if "#notes-" in key:
        base, page = key.split("#notes-")
        return f"notes-{keys[base]}-{page}"
    return f"slide-{keys[key]}"


def images_for(mode, out, row, folders):
    if mode == "playback":
        stem = row["key"].removesuffix(".png")
        reference = ROOT / "testing/vrt/cases" / row["case"] / "playback" / row["key"]
        ours = out / row["case"] / f"{stem}.raster.png"
        return Image.open(reference).convert("RGB"), Image.open(ours).convert("RGB")
    folder, keys = folders[row["case"]]
    stem = stem_of(row, keys)
    ours = out / row["case"] / f"{stem}.raster.png"
    if mode == "powerpoint":
        reference = ROOT / "testing/vrt/powerpoint" / folder / f"{stem}.png"
    elif mode == "svg":
        reference = out / row["case"] / f"{stem}.svg.png"
    else:
        reference = ROOT / "testing/vrt/snapshots" / row["case"] / f"{stem}.png"
    return Image.open(reference).convert("RGB"), Image.open(ours).convert("RGB")


def fit(image):
    w, h = image.size
    scale = min(1.0, MAX_SIDE / max(w, h))
    scale = max(scale, MIN_SIDE / min(w, h))
    if scale != 1.0:
        image = image.resize((max(MIN_SIDE, round(w * scale)), max(MIN_SIDE, round(h * scale))),
                             Image.LANCZOS)
    return image


def strongest_region(reference, ours):
    """The box around the pixels differing by more than STRONG levels, padded, or None."""
    delta = ImageChops.difference(reference, ours).convert("L")
    mask = delta.point(lambda v: 255 if v > STRONG else 0)
    box = mask.getbbox() or delta.point(lambda v: 255 if v > 0 else 0).getbbox()
    if box is None:
        return None
    pad = 24
    x0, y0, x1, y1 = box
    return (max(0, x0 - pad), max(0, y0 - pad),
            min(reference.width, x1 + pad), min(reference.height, y1 + pad))


FRAME = re.compile(r"^s(\d+)-(?:k(\d+)|(tr))-t(\d+)\.png$")


def playback_context(row):
    """What a playback frame's name says: the slide (from 1), the step or the transition into
    the slide, the time in ms, and the deck's own description of the slide; None for another
    kind of page."""
    m = FRAME.match(row["key"])
    if m is None:
        return None
    slide, step, transition, t = m.groups()
    context = {"slide": int(slide), "ms": int(t),
               "position": "the transition into the slide" if transition
               else f"step {step} (0 is what plays when the slide starts, k the k-th click)"}
    described = ROOT / "testing/vrt/cases" / row["case"] / "deck.json"
    if described.exists():
        slides = json.loads(described.read_text()).get("slides", [])
        if 0 < int(slide) <= len(slides):
            context["deck_slide"] = slides[int(slide) - 1]
    return context


def png64(image):
    buffer = io.BytesIO()
    fit(image).save(buffer, "PNG")
    return base64.b64encode(buffer.getvalue()).decode()


def candidates(mode, row, since=None):
    """Rendering commits since the row's tolerance last changed (or since `since`), newest
    first, at most 30."""
    path = TOLERANCES[mode]
    if since is None and path is not None:
        since = subprocess.run(
            ["git", "log", "-1", "--format=%H", "-S", f"\t{row['key']}\t", "--", path],
            cwd=ROOT, capture_output=True, text=True, check=True).stdout.strip() or None
    revs = ["git", "log", "--no-merges", "--format=%h%x09%s", "-n", "30"]
    revs += [f"{since}..HEAD"] if since else []
    log = subprocess.run(revs + ["--"] + RENDER_PATHS, cwd=ROOT, capture_output=True,
                         text=True, check=True).stdout
    return [line.split("\t", 1) for line in log.splitlines() if "\t" in line]


def request_for(mode, row, reason, reference, ours, commits):
    assets = {
        "ref-full": {"type": "image", "format": "png", "data_base64": png64(reference)},
        "ours-full": {"type": "image", "format": "png", "data_base64": png64(ours)},
    }
    region = strongest_region(reference, ours)
    if region is not None:
        assets["ref-crop"] = {"type": "image", "format": "png",
                              "data_base64": png64(reference.crop(region))}
        assets["ours-crop"] = {"type": "image", "format": "png",
                               "data_base64": png64(ours.crop(region))}
    reference_name = {"powerpoint": "PowerPoint's render", "svg": "our SVG through rsvg-convert",
                      "playback": "a frame of PowerPoint's movie of the deck, decoded by ffmpeg",
                      "snapshot": "the committed snapshot"}[mode]
    state = {
        "page": f"{row['case']} {row['key']}",
        "reference": {"what": reference_name, "image": "ref-full"},
        "ours": {"what": "typecore-raster's render of the same page", "image": "ours-full"},
        "counts": {k: row.get(k) for k in ("differing", "strong", "tolerance", "strong_tolerance",
                                           "verdict")},
        "recorded_reason": reason or "(none recorded)",
        "recent_rendering_commits": {h: s for h, s in commits},
    }
    context = playback_context(row) if mode == "playback" else None
    if context is not None:
        state["playback_position"] = context
    if region is not None:
        state["region"] = {"box_px": list(region), "reference": "ref-crop", "ours": "ours-crop"}
    cause = {h: f"commit {h}: {s}" for h, s in commits}
    cause["none-listed"] = "no listed commit explains the difference"
    if len(cause) < 2:
        cause["unknown"] = "the evidence does not show a cause"
    questions = {
        "kind": {"type": "choice",
                 "instructions": "Comparing `reference` and `ours` (and the cropped `region` when "
                                 "given), what kind of difference dominates?",
                 "criteria": {**KINDS, **(PLAYBACK_KINDS if mode == "playback" else {})}},
        "cause": {"type": "choice",
                  "instructions": "Which of `recent_rendering_commits` most plausibly produced "
                                  "this difference between `reference` and `ours`, judged from "
                                  "the commit subjects and what the images show?",
                  "criteria": cause},
        "reason_holds": {"type": "noul",
                         "instructions": "Does `recorded_reason` describe the difference the "
                                         "images show between `reference` and `ours`?"},
    }
    return {"model": "typesafe-ai/jev", "state": state, "assets": assets, "questions": questions}


def difference_image(reference, ours):
    """The reference faded, a pixel differing by up to STRONG levels orange, by more red."""
    delta = ImageChops.difference(reference, ours).convert("L")
    faded = Image.blend(reference, Image.new("RGB", reference.size, "white"), 0.7)
    orange = Image.new("RGB", reference.size, (255, 150, 0))
    red = Image.new("RGB", reference.size, (220, 0, 0))
    faded.paste(orange, mask=delta.point(lambda v: 255 if 0 < v <= STRONG else 0))
    faded.paste(red, mask=delta.point(lambda v: 255 if v > STRONG else 0))
    return faded


def commit_detail(sha):
    """A commit's full message and the files it touched."""
    return subprocess.run(["git", "show", "--stat=120", "--format=%B", sha], cwd=ROOT,
                          capture_output=True, text=True, check=True).stdout.strip()


def slide_source(row):
    source = ROOT / "testing/feature-deck/deck/sections" / f"{row['key'].split('#')[0]}.tsx"
    return source.read_text() if source.exists() else None


def enrich(request, row, reference, ours, commits):
    """The same questions with more evidence: full commit messages and file lists, the
    difference image, native-size crops and the slide's source (for a playback frame, the script
    that writes the deck)."""
    request = json.loads(json.dumps(request))
    state, assets = request["state"], request["assets"]
    state["recent_rendering_commits"] = {h: commit_detail(h) for h, _ in commits}
    assets["diff-full"] = {"type": "image", "format": "png",
                           "data_base64": png64(difference_image(reference, ours))}
    state["difference_image"] = {
        "image": "diff-full",
        "legend": "reference faded; orange pixels differ by up to 64 levels, red by more"}
    region = strongest_region(reference, ours)
    if region is not None:
        diff_crop = difference_image(reference, ours).crop(region)
        assets["diff-crop"] = {"type": "image", "format": "png", "data_base64": png64(diff_crop)}
        state["region"]["difference"] = "diff-crop"
    source = slide_source(row)
    if source is not None:
        state["slide_source_tsx"] = source
    if "playback_position" in state:
        generator = ROOT / "testing/vrt/playback" / "make_deck.py"
        state["deck_generator_py"] = generator.read_text()
    return request


def unsure(answer, floor):
    decisions = answer.get("decisions") or {}
    if not decisions:
        return True
    for d in decisions.values():
        p = d.get("probability")
        if d.get("status") != "selected" or p is None:
            return True
        # A yes/no answer reports the probability of yes; a choice, that of its pick.
        sureness = max(p, 1 - p) if isinstance(d.get("value"), bool) else p
        if sureness < floor:
            return True
    return False


def ask(path):
    run = subprocess.run(["zsh", "-c", f"source ~/.zshenv; jev-decide decide '{path}'"],
                         capture_output=True, text=True)
    try:
        return run.returncode, json.loads(run.stdout)
    except json.JSONDecodeError:
        return 1, {"error": (run.stdout + run.stderr).strip()[:400]}


def lead(answer, name):
    d = (answer.get("decisions") or {}).get(name)
    if not d:
        return "error", ""
    value = d.get("value")
    p = d.get("probability")
    return f"{value}", f"{p if p is not None else ''}{'' if d.get('status') == 'selected' else ' review'}"


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--mode", choices=sorted(TOLERANCES), required=True)
    parser.add_argument("--out", type=Path)
    parser.add_argument("--moved", action="store_true",
                        help="also ask about pages under their tolerance, not only over it")
    parser.add_argument("--jobs", type=int, default=3)
    parser.add_argument("--floor", type=float, default=0.82,
                        help="an answer below this probability is asked again with more evidence")
    parser.add_argument("--keys", nargs="+", help="ask about these page keys whatever their counts")
    parser.add_argument("--since", help="candidate commits after this revision instead of after "
                                        "the row's tolerance last changed")
    args = parser.parse_args()
    out = (args.out or ROOT / f"target/vrt-{args.mode}").resolve()
    rows = read_rows(out / f"report-{args.mode}.tsv")
    reasons = read_reasons(args.mode)
    folders = deck_folders()

    def moved(row):
        if args.keys:
            return row["key"] in args.keys
        if row.get("verdict", "pass") != "pass":
            return True
        if not args.moved or "tolerance" not in row:
            return False
        return (row["differing"], row["strong"]) != (row["tolerance"], row["strong_tolerance"])

    picked = [r for r in rows if moved(r)]
    if not picked:
        print(f"no page left its tolerance in {out / f'report-{args.mode}.tsv'}")
        return 0
    jev_dir = out / "jev"
    jev_dir.mkdir(exist_ok=True)

    def one(row):
        name = f"{row['case']}--{row['key'].replace('/', '_').replace('#', '_')}"
        reference, ours = images_for(args.mode, out, row, folders)
        commits = candidates(args.mode, row, args.since)
        request = request_for(args.mode, row, reasons.get((row["case"], row["key"])),
                              reference, ours, commits)
        path = jev_dir / f"{name}.request.json"
        path.write_text(json.dumps(request))
        code, answer = ask(path)
        (jev_dir / f"{name}.answer.json").write_text(json.dumps(answer, indent=1))
        # An unsure or failed answer is asked again with more evidence, not accepted.
        if code != 0 or unsure(answer, args.floor):
            richer = jev_dir / f"{name}.request-2.json"
            richer.write_text(json.dumps(enrich(request, row, reference, ours, commits)))
            code, answer = ask(richer)
            answer["escalated"] = True
            (jev_dir / f"{name}.answer-2.json").write_text(json.dumps(answer, indent=1))
        return row, code, answer

    lines = ["case\tkey\tdiffering\tstrong\ttolerance\tverdict\tkind\tp\tcause\tp\treason_holds\tp"
             "\tescalated"]
    with concurrent.futures.ThreadPoolExecutor(max_workers=args.jobs) as pool:
        for row, code, answer in pool.map(one, picked):
            if code == 1:
                print(f"{row['case']} {row['key']}: {answer.get('error', 'error')}", file=sys.stderr)
            cells = [row["case"], row["key"], row["differing"], row["strong"],
                     f"{row.get('tolerance', '')}/{row.get('strong_tolerance', '')}",
                     row.get("verdict", "")]
            for q in ("kind", "cause", "reason_holds"):
                cells += list(lead(answer, q))
            cells.append("yes" if answer.get("escalated") else "")
            lines.append("\t".join(cells))
            print("\t".join(cells))
    (jev_dir / "leads.tsv").write_text("\n".join(lines) + "\n")
    return 0


if __name__ == "__main__":
    sys.exit(main())
