"""Reads PowerPoint's renders of the 3D probe decks into readings.json and, with --rows <dir>,
writes the fitted rows as Rust text for typecore-render's three_d tables.

PowerPoint embeds each 3D shape in its PDF as a 300 ppi image with a soft mask; the readings
take those images (pdfimages), never a page raster. Identical images share one PDF object, which
is the identity test. A colour is the image over white, as the page shows a translucent
material.

Usage: python3 -I read.py <work-dir> <readings.json> [--rows <dir>] [--jobs N] [--materials <material>,...]
<work-dir> holds <deck>/<deck>-NN.pptx and their renders <deck>/out/<deck>-NN/deck.pdf, and
lit-faces.pptx (make_lit_decks.py) with its render out/lit-faces/deck.pdf. With --materials the
rows of the materials named alone are fitted, from decks that hold no other.
"""

import glob
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import zipfile
from multiprocessing import Pool

import numpy as np
from PIL import Image
from scipy.ndimage import map_coordinates
from scipy.optimize import least_squares

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "../.."))

from typecore_checkout import path as typecore  # noqa: E402  the renderer's tables stand in TypeCORE

TABLE = typecore("crates/typecore-render/src/three_d/table")
FRONT = np.array([0.0, 0.0, 1.0])
GREY, BLUE = [0x80] * 3, [0x44, 0x72, 0xC4]


# -- PowerPoint's images ---------------------------------------------------------------------

def page_images(pdf, cache):
    """{page: (rgb, alpha, object)} of the first image on each page. The images are extracted
    into a folder of their own first and moved into `cache` whole."""
    listing = subprocess.run(["pdfimages", "-list", pdf], capture_output=True, text=True,
                             check=True).stdout.splitlines()[2:]
    if not os.path.isdir(cache):
        partial = cache + ".partial"
        # Inside PowerPoint's container pdfimages now and then cannot open one of its output
        # files; a second run writes it.
        for attempt in range(3):
            shutil.rmtree(partial, ignore_errors=True)
            os.makedirs(partial)
            done = subprocess.run(["pdfimages", "-png", pdf, os.path.join(partial, "i")])
            if done.returncode == 0:
                break
        else:
            raise RuntimeError(f"pdfimages failed three times on {pdf}")
        os.rename(partial, cache)
    out, pending = {}, {}
    for line in listing:
        f = line.split()
        page, num, kind, obj = int(f[0]), int(f[1]), f[2], int(f[10])
        arr = np.asarray(Image.open(os.path.join(cache, f"i-{num:03d}.png")))
        if kind == "image":
            rgb = arr[..., :3] if arr.ndim == 3 else np.repeat(arr[..., None], 3, 2)
            pending[page] = (rgb, obj)
        elif kind == "smask" and page in pending:
            rgb, o = pending.pop(page)
            out.setdefault(page, (rgb, arr, o))
    return out


def deck_cases(work, deck):
    """(case, (rgb, alpha, (part, object))) over a deck's parts, a part at a time: an object
    number names one image within its part's PDF alone. The images are 8-bit."""
    for part in sorted(glob.glob(f"{work}/{deck}/{deck}-[0-9][0-9].pptx")):
        stem = os.path.basename(part)[:-5]
        cases = json.load(open(part[:-5] + ".json"))
        pdf = f"{work}/{deck}/out/{stem}/deck.pdf"
        for page, (rgb, alpha, obj) in page_images(pdf, f"{work}/{deck}/images/{stem}").items():
            yield cases[page - 1], (rgb, alpha, (stem, obj))


def deck_images(work, deck):
    """{case name: (case, image)} over a deck's parts."""
    return {case["name"]: (case, image) for case, image in deck_cases(work, deck)}


def over_white(rgb, alpha):
    a = alpha[..., None] / 255.0
    return rgb.astype(float) * a + 255.0 * (1 - a)


# -- the renderer's light model (three_d/light/mod.rs) ---------------------------------------

def toward(az, el):
    az, el = np.radians(az), np.radians(el)
    return np.array([np.cos(el) * np.cos(az), np.cos(el) * np.sin(az), np.sin(el)])


def rotation(lat, lon, rev):
    """camera.rs rotation: rev about the view axis last, lat, lon first."""
    a, o, r = np.radians([lat, lon, rev])
    ry = np.array([[np.cos(o), 0, -np.sin(o)], [0, 1, 0], [np.sin(o), 0, np.cos(o)]])
    rx = np.array([[1, 0, 0], [0, np.cos(a), np.sin(a)], [0, -np.sin(a), np.cos(a)]])
    rz = np.array([[np.cos(r), np.sin(r), 0], [-np.sin(r), np.cos(r), 0], [0, 0, 1]])
    return rz @ rx @ ry


def about_view(degrees):
    t = np.radians(degrees)
    return np.array([[np.cos(t), -np.sin(t), 0], [np.sin(t), np.cos(t), 0], [0, 0, 1]])


def lobe_peak(frame, az, el):
    """Light/mod.rs `peak`: the lobe's light turned, the peak halved with the front again."""
    peak = toward(az, el)
    reach = 2 * peak @ FRONT
    if reach <= 0:
        return frame @ peak
    half = frame @ (reach * peak - FRONT) + FRONT
    n = np.linalg.norm(half)
    return frame @ peak if n <= 1e-9 else half / n


def half_vector(peak, view):
    reach = 2 * peak @ FRONT
    if reach <= 0:
        return peak
    h = reach * peak - FRONT + view
    n = np.linalg.norm(h)
    return peak if n <= 1e-9 else h / n


def disc_normals(shape, stride, mirror=False):
    """Normals over a disc image `shape` carrying a circle bevel a fifth of its width wide (as
    high as wide), with the 2 px margin PowerPoint leaves; x mirrored for a disc seen from
    behind, whose normals the back rows read reflected through the face."""
    h, w = shape
    radius, bevel = (h - 4) / 2, (h - 4) / 5
    cy, cx = (h - 1) / 2, (w - 1) / 2
    ys, xs = np.mgrid[0:h:stride, 0:w:stride]
    dx, dy = xs - cx, ys - cy
    r = np.hypot(dx, dy)
    keep = r < radius - 1.5
    dx, dy, r, xs, ys = dx[keep], dy[keep], r[keep], xs[keep], ys[keep]
    t = np.clip((radius - r) / bevel, 1e-4, 1.0)
    s = np.where(radius - r < bevel, (1 - t) / np.sqrt(np.maximum(1 - (1 - t) ** 2, 1e-9)), 0.0)
    rr = np.maximum(r, 1e-9)
    lean = 1 / np.hypot(s, 1)
    n = np.stack([dx / rr * s * lean, dy / rr * s * lean, lean], 1)
    if mirror:
        n = n * [-1, 1, 1]
    return n, ys, xs


def predict(p, n, fill, frame=np.eye(3)):
    """A row `p` = [ambient, (az, el, strength) x 3, (az, el, strength, exponent) x 2] lighting
    surfaces `n` seen straight on."""
    gain = np.full(len(n), p[0])
    for k in range(3):
        gain = gain + p[3 + 3 * k] * np.maximum(0, n @ (frame @ toward(p[1 + 3 * k], p[2 + 3 * k])))
    added = np.zeros(len(n))
    for k in range(2):
        v = lobe_peak(frame, p[10 + 4 * k], p[11 + 4 * k])
        added = added + p[12 + 4 * k] * np.maximum(0, n @ v) ** max(p[13 + 4 * k], 0.01)
    return np.clip(np.asarray(fill, float)[None, :] * gain[:, None] + added[:, None], 0, 255)


def shade_by(p, tint, n, view):
    diffuse = [max(0, n @ toward(p[1 + 3 * k], p[2 + 3 * k])) for k in range(3)]
    spec = [max(0, n @ half_vector(toward(p[10 + 4 * k], p[11 + 4 * k]), view)) ** p[13 + 4 * k]
            for k in range(2)]
    strengths = tint if tint is not None else [[p[0], p[3], p[6], p[9], p[12], p[16]]] * 3
    gain = np.array([c[0] + c[1] * diffuse[0] + c[2] * diffuse[1] + c[3] * diffuse[2] for c in strengths])
    added = np.array([c[4] * spec[0] + c[5] * spec[1] for c in strengths])
    return gain, added


def glanced(p, tint, glance, n, view):
    """Light/mod.rs `glanced`; glance = (follow, [lobe, lobe]) with lobe = (az, el, strength,
    exponent, bend, gain)."""
    if glance is None:
        return shade_by(p, tint, n, view)
    follow, lobes = glance
    gain, added = shade_by(p, tint, n, view if follow else FRONT)
    off = max(1 - view[2], 0)
    if off <= 0:
        return gain, added
    for az, el, strength, exponent, bend, lobe_gain in lobes:
        h = toward(az, el) + view
        length = np.linalg.norm(h)
        if length <= 1e-9:
            continue
        shape = off ** bend * max(0, n @ h / length) ** exponent
        added, gain = added + strength * shape, gain + lobe_gain * shape
    return gain, added


# -- the tables as they stand ----------------------------------------------------------------

def table(name):
    return open(os.path.join(TABLE, name)).read()


ROW = re.compile(r"row\(L::(\w+), M::(\w+), ([-\d.]+), \[d\(([^)]*)\), d\(([^)]*)\), d\(([^)]*)\)\], "
                 r"\[s\(([^)]*)\), s\(([^)]*)\)\]\)")
TINT = re.compile(r"tint\(L::(\w+), M::(\w+), \[c\(([^)]*)\), c\(([^)]*)\), c\(([^)]*)\)\]\)")
GLANCE = re.compile(r"glance_row\(L::(\w+), M::(\w+), (true|false), \[g\(([^)]*)\), g\(([^)]*)\)\]\)")


def rows(text):
    out = {}
    for m in ROW.finditer(text):
        nums = [float(m.group(3))] + [float(x) for g in m.groups()[3:] for x in g.split(",")]
        out.setdefault((m.group(1), m.group(2)), nums)
    return out


def tints(text):
    return {(m.group(1), m.group(2)): [[float(x) for x in m.group(k).split(",")] for k in (3, 4, 5)]
            for m in TINT.finditer(text)}


def glance_rows(text):
    out = {}
    for m in GLANCE.finditer(text):
        lobes = [[float(x) for x in m.group(k).split(",")] for k in (4, 5)]
        out.setdefault((m.group(1), m.group(2)), (m.group(3) == "true", lobes))
    return out


def ename(s):
    """The schema token's Rust variant name."""
    special = {"dkEdge": "DkEdge", "softEdge": "SoftEdge", "translucentPowder": "TranslucentPowder",
               "warmMatte": "WarmMatte", "threePt": "ThreePt", "twoPt": "TwoPt",
               "brightRoom": "BrightRoom", "legacyPlastic": "LegacyPlastic",
               "legacyMetal": "LegacyMetal"}
    return special.get(s, s[0].upper() + s[1:])


TINTED = ("morning", "sunrise", "sunset", "chilly", "freezing")


# -- fits ------------------------------------------------------------------------------------

LO = [-3] + [-720, -10, 0] * 3 + [-720, -10, 0, 1] * 2
HI = [3] + [720, 90, 6] * 3 + [720, 90, 800, 300] * 2


def disc_samples(discs, stride, mirror=False):
    out = []
    for fill, (rgb, alpha) in discs:
        n, ys, xs = disc_normals(alpha.shape, stride, mirror)
        ok = alpha[ys, xs] > 0
        out.append((np.array(fill, float), n[ok], over_white(rgb, alpha)[ys, xs][ok]))
    return out


def residual(p, data):
    return np.concatenate([(predict(p, n, f) - seen).ravel() for f, n, seen in data])


def rms(r):
    return float(np.sqrt((r ** 2).mean()))


def fit_row(job):
    """A light row for a grey and a blue disc, from the six starts that fit best already."""
    key, discs, starts, mirror = job
    coarse, fine = disc_samples(discs, 8, mirror), disc_samples(discs, 3, mirror)
    ranked = sorted(starts, key=lambda p: rms(residual(np.clip(p, LO, HI), coarse)))[:6]
    best = None
    for p0 in ranked:
        p0 = np.clip(np.array(p0, float), np.array(LO) + 1e-6, np.array(HI) - 1e-6)
        res = least_squares(residual, p0, args=(coarse,), bounds=(LO, HI), x_scale="jac", max_nfev=400)
        res = least_squares(residual, res.x, args=(fine,), bounds=(LO, HI), x_scale="jac", max_nfev=200)
        score = rms(residual(res.x, fine))
        if best is None or score < best[1]:
            best = (res.x, score)
    p = list(best[0])
    for k in range(3):
        p[1 + 3 * k] %= 360
    for k in range(2):
        p[10 + 4 * k] %= 360
    return dict(rig=key[0], material=key[1], row=p, rms=best[1])


def fit_tint(row, discs, mirror=False):
    """Per-channel strengths with the row's directions and exponents held."""
    data = disc_samples(discs, 3, mirror)
    channels, errors = [], []
    for c in range(3):
        a_rows, b_rows = [], []
        for fill, n, seen in data:
            d = [np.maximum(0, n @ toward(row[1 + 3 * k], row[2 + 3 * k])) for k in range(3)]
            s = [np.maximum(0, n @ toward(row[10 + 4 * k], row[11 + 4 * k])) ** row[13 + 4 * k] for k in range(2)]
            f = fill[c]
            a_rows.append(np.stack([np.full(len(n), f), f * d[0], f * d[1], f * d[2], s[0], s[1]], 1))
            b_rows.append(seen[:, c])
        a, b = np.concatenate(a_rows), np.concatenate(b_rows)
        start = [row[0], row[3], row[6], row[9], row[12], row[16]]
        best = min((least_squares(lambda q: np.clip(a @ q, 0, 255) - b, x0) for x0 in
                    (np.linalg.lstsq(a, b, rcond=None)[0], np.array(start))), key=lambda r: r.cost)
        channels.append(best.x.tolist())
        errors.append(np.clip(a @ best.x, 0, 255) - b)
    return channels, rms(np.concatenate(errors))


GLO = [-720, -90, -6000, 1, 0.5, -5] * 2
GHI = [720, 90, 6000, 200, 8, 5] * 2


def back_colours(row, tint, glance, views):
    out = []
    for lat, lon in views:
        view = rotation(lat, lon, 0)[2]
        mirrored = np.array([view[0], view[1], -view[2]])
        gain, added = glanced(row, tint, glance, FRONT, mirrored)
        out.append(np.clip(np.array(BLUE, float) * gain + added, 0, 255))
    return np.array(out)


def fit_glance(job):
    """The back glance row bringing a pair's back views nearest PowerPoint's, from the starts
    that fit best already; kept when it is at least half a level closer on average."""
    key, row, tint, observed, starts = job
    views = [(o[0], o[1]) for o in observed]
    target = np.array([o[2] for o in observed])
    base = float(np.abs(back_colours(row, tint, None, views) - target).mean())
    scored = sorted(((float(np.abs(back_colours(row, tint, (f, [s[:6], s[6:]]), views) - target).mean()), tuple(s))
                     for s in starts for f in (False, True)))
    ranked = []
    for _, s in scored:
        if s not in ranked:
            ranked.append(s)
    best = (base, None)
    for follow, s in [(f, s) for s in ranked[:5] for f in (False, True)]:
        res = least_squares(lambda q: (back_colours(row, tint, (follow, [q[:6], q[6:]]), views) - target).ravel(),
                            np.clip(s, np.array(GLO) + 1e-6, np.array(GHI) - 1e-6), bounds=(GLO, GHI),
                            x_scale="jac", max_nfev=300)
        err = float(np.abs(back_colours(row, tint, (follow, [res.x[:6], res.x[6:]]), views) - target).mean())
        if err < best[0]:
            best = (err, (follow, res.x.tolist()))
    keep = best[1] is not None and base - best[0] >= 0.5
    return dict(rig=key[0], material=key[1], base=base, fitted=best[0],
                glance=best[1] if keep else None)


# -- readings ---------------------------------------------------------------------------------

def identities(work):
    """The cases of `ident` drawn pixel for pixel alike (one PDF object within a part, the
    same pixels across parts)."""
    by = deck_images(work, "ident")
    groups = {}
    for name, (_, (rgb, alpha, _)) in by.items():
        key = hashlib.sha256(rgb.tobytes() + alpha.tobytes() + str(alpha.shape).encode()).hexdigest()
        groups.setdefault(key, []).append(name)
    return sorted(sorted(g) for g in groups.values() if len(g) > 1)


def directions(work):
    """A legacy rig under r and b against its t disc turned, mean level difference."""
    lights = deck_images(work, "lights")
    out = {}
    for name, (case, (rgb, alpha, _)) in lights.items():
        if not name.startswith("dir/") or case["direction"] == "tl":
            continue
        _, (trgb, talpha, _) = lights[f"{case['rig']}/warmMatte/808080"]
        k = {"r": -1, "b": 2}[case["direction"]]
        mask = (alpha > 250) & (np.rot90(talpha, k) > 250)
        diff = np.abs(rgb.astype(float) - np.rot90(trgb, k).astype(float))
        out[name] = round(float(diff[mask].mean()), 3)
    return out


def camera_geometry(work):
    """Legacy oblique shear per unit depth; legacy perspective eye distance and offset (300 ppi
    pixels) from the back's inset and its offset past the face's top edge."""
    by = deck_images(work, "cams")
    oblique, eye = {}, []
    for name, (case, (rgb, alpha, _)) in by.items():
        cam, depth, box = case["camera"], case["depth"], case["box"]
        if box != [3, 2.5, 3, 2] and not cam.startswith("legacyPerspectiveTop"):
            continue
        if cam.startswith("legacyOblique") and cam != "legacyObliqueFront":
            h, w = alpha.shape
            oblique.setdefault(cam, []).append(round(((w - 4) - box[2] * 300) / (depth * 300), 4)
                                               if "Left" in cam or "Right" in cam else
                                               round(((h - 4) - box[3] * 300) / (depth * 300), 4))
        if cam == "legacyPerspectiveTop":
            h, w = alpha.shape
            al = alpha / 255
            top = 60 - al[:60, w // 2].sum()
            g = rgb[:, w // 2, 1]
            seg = g[12:80] / float(g[h // 2])
            face_top = 12 + (len(seg) - np.clip(seg, 0, 1).sum())
            edge = [(y, (w // 2) - al[y, :w // 2].sum()) for y in range(int(top) + 1, int(top) + 10)]
            ys, xs = np.array(edge).T
            k, b = np.polyfit(ys, xs, 1)
            inset = k * top + b - 12.5
            s = 1 - 2 * inset / (w - 25)
            d = depth * 300
            eye.append(dict(case=name, distance=round(d * s / (1 - s), 1),
                            offset=round((face_top - top) / (1 - s), 1)))
    return dict(oblique_shear=oblique, perspective_eye=eye)


def rotated_directions(work):
    """For each rig and rotation of `rigrot` drawn under `t` and `r`: whether the two drew the
    same pixels."""
    by = deck_images(work, "rigrot")
    same = lambda a, b: bool(np.array_equal(a[0], b[0]) and np.array_equal(a[1], b[1]))
    out = {}
    for name, (case, image) in by.items():
        if case["direction"] == "r":
            twin = by[name[:-1] + "t"][1]
            out[name[:-2]] = same(image, twin)
    return out


def wire_ink(work):
    by = deck_images(work, "wire")
    _, (rgb, alpha, _) = by["rect-plain"]
    return round(float((alpha / 255).sum() / (2 * (900 + 600))), 3)


def rust_light_row(rig, material, p):
    d = ", ".join(f"d({p[1 + 3 * k]:.1f}, {p[2 + 3 * k]:.1f}, {p[3 + 3 * k]:.4f})" for k in range(3))
    s = ", ".join(f"s({p[10 + 4 * k]:.1f}, {p[11 + 4 * k]:.1f}, {p[12 + 4 * k]:.2f}, {p[13 + 4 * k]:.2f})" for k in range(2))
    return f"    row(L::{ename(rig)}, M::{ename(material)}, {p[0]:.4f}, [{d}], [{s}]),".replace("-0.0000,", "0.0000,")


def rust_tint(rig, material, channels):
    c = ", ".join("c(" + ", ".join([f"{v:.4f}" for v in x[:4]] + [f"{v:.2f}" for v in x[4:]]) + ")" for x in channels)
    return f"    tint(L::{ename(rig)}, M::{ename(material)}, [{c}]),"


def rust_glance(rig, material, glance):
    follow, q = glance
    g = ", ".join("g(" + ", ".join([f"{q[6 * k] % 360:.3f}", f"{q[6 * k + 1]:.3f}", f"{q[6 * k + 2]:.3f}",
                                    f"{q[6 * k + 3]:.3f}", f"{q[6 * k + 4]:.3f}", f"{q[6 * k + 5]:.4f}"]) + ")"
                  for k in range(2))
    return f"    glance_row(L::{ename(rig)}, M::{ename(material)}, {'true' if follow else 'false'}, [{g}]),"


def staged(work, name, compute):
    """`compute()`, kept in <work>/stage-<name>.json so a run cut short resumes there."""
    path = f"{work}/stage-{name}.json"
    if os.path.exists(path):
        return json.load(open(path))
    value = compute()
    with open(path, "w") as f:
        json.dump(value, f)
    return value

# -- the T14g decks ---------------------------------------------------------------------------

def hatch_steps(rgb, alpha, a, b, shift):
    """The parametric angles, in degrees, where the edges of an extruded ellipse's wireframe
    cross the ring halfway between face and back, drawn through `obliqueTopRight` (back
    moved `shift` px right and up), and their step where they run evenly."""
    img = over_white(rgb, alpha).mean(2)
    cx, cy = 2 + a + shift / 2, 2 + shift + b - shift / 2
    t = np.linspace(0, 2 * np.pi, 400000, endpoint=False)
    seen = map_coordinates(img, [cy + b * np.sin(t), cx + a * np.cos(t)], order=1)
    dark = (seen < 200).astype(int)
    starts, ends = np.flatnonzero(np.diff(dark) == 1), np.flatnonzero(np.diff(dark) == -1)
    if len(ends) and ends[0] < starts[0]:
        ends = np.roll(ends, -1)
    mids = np.sort((t[starts] + ((t[ends] - t[starts]) % (2 * np.pi)) / 2) % (2 * np.pi))
    steps = np.diff(np.degrees(mids))
    even = steps[(steps > np.median(steps) * 0.8) & (steps < np.median(steps) * 1.2)]
    return float(even.mean())


def wire_hatch(work):
    """Even step between the edges of the ellipses of `wire3` under `obliqueTopRight`, and the
    edges that step gives with each quarter's last two halved."""
    out = {}
    for name, (case, (rgb, alpha, _)) in deck_images(work, "wire3").items():
        if not (name.startswith("curve/ellipse/(") and name.endswith("obliqueTopRight")):
            continue
        box = [float(v) for v in name.split("(")[1].split(")")[0].split(",")]
        a, b = box[2] * 150, box[3] * 150
        step = hatch_steps(rgb, alpha, a, b, 0.2157 * 0.25 * 300)
        entry = dict(step=round(step, 3))
        if a == b:
            whole = int(90 // step)
            entry["edges"] = 4 * (whole + (1 if 90 - whole * step >= step else 0) + 1)
        out[name] = entry
    return out


def square_centres(work, deck, prefix):
    """The centre colour of each square of `deck` named from `prefix`, over white: the face, or
    the back when the camera stands behind it."""
    out = {}
    for case, (rgb, alpha, _) in deck_cases(work, deck):
        if not case["name"].startswith(prefix):
            continue
        lat, lon = case["view"]
        r = rotation(lat, lon, 0)
        d = 76200 / 914400 * 300
        corners = np.array([[r[0] @ p, r[1] @ p] for p in
                            (np.array([x, y, z]) for x in (-300, 300) for y in (-300, 300) for z in (0, -d))])
        front = r[2][2] > 0
        centre = np.array([r[0][2], r[1][2]]) * (0 if front else -d)
        ys, xs = np.nonzero(alpha > 10)
        x, y = centre + np.array([xs.min(), ys.min()]) - corners.min(0)
        patch = over_white(rgb, alpha)[int(y) - 8:int(y) + 8, int(x) - 8:int(x) + 8].reshape(-1, 3)
        out[case["name"]] = np.median(patch, 0).tolist()
    return out


OBLIQUE_SHEAR = {}
for _prefix, (_diag, _axis) in (("oblique", (0.2157, 0.305)), ("legacyOblique", (0.5 / np.sqrt(2), 0.5))):
    OBLIQUE_SHEAR.update({
        _prefix + "TopLeft": (-_diag, -_diag), _prefix + "Top": (0, -_axis), _prefix + "TopRight": (_diag, -_diag),
        _prefix + "Left": (-_axis, 0), _prefix + "Right": (_axis, 0), _prefix + "BottomLeft": (-_diag, _diag),
        _prefix + "Bottom": (0, _axis), _prefix + "BottomRight": (_diag, _diag)})


def camera_of(case):
    """(project, view, facing) for a case's camera: where a point of the shape's space lands
    (px relative to the centre), the unit direction toward the eye in the shape's space, and
    how squarely a side of normal n faces the viewer."""
    shear = OBLIQUE_SHEAR.get(case["camera"]) if not case.get("cam_rot") else None
    if shear:
        dx, dy = shear
        view = np.array([dx, dy, 1.0]) / np.hypot(np.hypot(dx, dy), 1)
        return ((lambda p: np.array([p[0] - dx * p[2], p[1] - dy * p[2]])), view,
                (lambda n: (n[0] * dx + n[1] * dy) / np.hypot(dx, dy)))
    r = rotation(*case["cam_rot"]) if case.get("cam_rot") else np.eye(3)
    return (lambda p: np.array([r[0] @ p, r[1] @ p])), r[2], (lambda n: (r @ n)[2])


def cylinder_samples(case, rgb, alpha, step=5, facing_at_least=0.35):
    """[phi in degrees, r, g, b] at mid depth on the side of an extruded disc of the
    `cylinder` deck, every `step` degrees the side faces the viewer squarely enough."""
    radius, depth = case["box"][2] * 150, case["depth"] * 300
    project, _, facing = camera_of(case)
    ring = np.radians(np.arange(0, 360, 0.5))
    pts = np.array([project([radius * np.cos(t), radius * np.sin(t), z]) for t in ring for z in (0, -depth)])
    ys, xs = np.nonzero(alpha > 127)
    offset = np.array([xs.min(), ys.min()]) - pts.min(0)
    img = over_white(rgb, alpha)
    out = []
    for deg in range(0, 360, step):
        t = np.radians(deg)
        if facing(np.array([np.cos(t), np.sin(t), 0.0])) < facing_at_least:
            continue
        x, y = project([radius * np.cos(t), radius * np.sin(t), -depth / 2]) + offset
        xi, yi = int(round(x - 0.5)), int(round(y - 0.5))
        out.append([deg] + np.median(img[yi - 1:yi + 2, xi - 1:xi + 2].reshape(-1, 3), 0).tolist())
    return out


def side_data(work, deck="cylinder"):
    """{(rig, material): [(phi radians, view, fill, seen)]} from the `cylinder` deck."""
    out = {}
    for case, (rgb, alpha, _) in deck_cases(work, deck):
        arr = np.array(cylinder_samples(case, rgb, alpha))
        fill = np.array([int(case["fill"][i:i + 2], 16) for i in (0, 2, 4)], float)
        out.setdefault((case["rig"], case["material"]), []).append(
            (np.radians(arr[:, 0]), camera_of(case)[1], fill, arr[:, 1:]))
    return out


# -- the legacyHarsh1 / metal back ------------------------------------------------------------

def harsh1_back(work):
    """The legacyHarsh1 / metal back row and glance row fitted together on its bottom-bevelled
    disc and the 50 back views of `harsh1`, the view on the axis weighted twice."""
    hexrgb = lambda h: [int(h[i:i + 2], 16) for i in (0, 2, 4)]
    discs, views = [], []
    for case, (rgb, alpha, _) in deck_cases(work, "harsh1"):
        if case["name"].startswith("backdisc/legacyHarsh1/metal/"):
            discs.append((hexrgb(case["fill"]), (rgb, alpha)))
        elif case["name"].startswith("legacyHarsh1/"):
            lat, lon = case["view"]
            v = rotation(lat, lon, 0)[2]
            h, w = alpha.shape
            seen = np.median(over_white(rgb, alpha)[h // 2 - 8:h // 2 + 8, w // 2 - 8:w // 2 + 8].reshape(-1, 3), 0)
            views.append((np.array(hexrgb(case["fill"]), float), np.array([v[0], v[1], -v[2]]), seen))
    data = disc_samples(discs, 4, True)
    axis = [x for x in views if abs(x[1][2] - 1) < 1e-9]

    def squares(q, follow, which):
        g = (follow, [q[18:24], q[24:30]])
        return np.concatenate([np.clip(f * gg + a, 0, 255) - seen for f, mv, seen in which
                               for gg, a in [glanced(q[:18], None, g, FRONT, mv)]])
    lo = np.array(LO + GLO, float)
    lo[18 + 4] = lo[24 + 4] = 1.0
    hi = np.array(HI + GHI, float)
    back_now = rows(table("legacy_back.rs"))
    starts = sorted(back_now.values(), key=lambda p: rms(residual(np.clip(p, LO, HI), data)))[:6]
    gstarts = [[0, 90, 100, 2, 2, 0.5, 180, 45, -50, 2, 2, 0.1], [0, 0, 200, 1, 1.5, 1, 90, 60, 100, 5, 3, 0]]
    best = None
    for p in starts:
        for g in gstarts:
            for follow in (False, True):
                r = least_squares(lambda q: np.concatenate([residual(q[:18], data), 40 * squares(q, follow, views)]),
                                  np.clip(np.array(list(p) + g, float), lo + 1e-6, hi - 1e-6), bounds=(lo, hi),
                                  x_scale="jac", max_nfev=300)
                disc = rms(residual(r.x[:18], data))
                sq = float(np.abs(squares(r.x, follow, views)).mean())
                ax = float(np.abs(squares(r.x, follow, axis)).mean())
                if best is None or disc + 2 * sq + 2 * ax < best[0]:
                    best = (disc + 2 * sq + 2 * ax, dict(row=r.x[:18].tolist(), glance=(follow, r.x[18:].tolist()),
                                                         disc=disc, views=sq, axis=ax))
    return best[1]


# -- Office's rig table and the material rows (table/rigs.rs, table/materials.rs) ----------------

RIG = re.compile(r"rig\(L::(\w+), (grey\([-\d.]+\)|\[[^\]]*\]), \[(.*?)\]\),", re.S)
LIGHT = re.compile(r"(light|soft)\((grey\([-\d.]+\)|WHITE|\[[^\]]*\]), \[([^\]]*)\], (true|false)(?:, (true|false))?\)|OFF")
FAMILY = re.compile(r"const (\w+): Family = Family \{\s*ambient: ([-\d.]+),\s*key: ([-\d.]+),\s*fill: ([-\d.]+),\s*soft_fill: (true|false),?\s*\};")
LEGACY = re.compile(r"legacy\(L::(\w+), (\w+), \[([^\]]*)\], \[([^\]]*)\]\)")
MATERIAL = re.compile(r"(?:material|translucent)\(M::(\w+), ([-\d.]+), ([-\d.]+), \[l\(([^)]*)\), l\(([^)]*)\)\], "
                      r"(true|false), edge\(([^)]*)\)[^()]*\)(?:, ([\d.]+)\),)?")


def _colour(text):
    if text == "WHITE":
        return [1.0] * 3
    if text.startswith("grey"):
        return [float(text[5:-1])] * 3
    return [float(v) for v in text.strip("[]").split(",")]


def rig_table():
    """{Rig: (ambient rgb, [(rgb, printed direction, scale, offset, specular, diffuse)])} as
    table/rigs.rs holds it."""
    text = table("rigs.rs")
    out = {}
    for m in RIG.finditer(text):
        lights = []
        for l in LIGHT.finditer(m.group(3)):
            if l.group(0) == "OFF":
                continue
            direction = [float(v) for v in l.group(3).split(",")]
            if l.group(1) == "light":
                lights.append((_colour(l.group(2)), direction, 1.0, 0.0, l.group(4) == "true", l.group(5) == "true"))
            else:
                lights.append((_colour(l.group(2)), direction, 0.5, 0.5, l.group(4) == "true", True))
        out[m.group(1)] = (_colour(m.group(2)), lights)
    families = {m.group(1): (float(m.group(2)), float(m.group(3)), float(m.group(4)), m.group(5) == "true")
                for m in FAMILY.finditer(text)}
    for m in LEGACY.finditer(text):
        ambient, key, fill, soft = families[m.group(2)]
        k, f = ([float(v) for v in g.split(",")] for g in (m.group(3), m.group(4)))
        out[m.group(1)] = ([ambient] * 3, [([key] * 3, k, 1.0, 0.0, True, True),
                                           ([fill] * 3, f, 0.5 if soft else 1.0, 0.5 if soft else 0.0, False, True)])
    return out


def material_table():
    """{Material: (half vector, [kd, ka, s1, e1, s2, e2, base, rise, power, toward, white])}."""
    out = {}
    for m in MATERIAL.finditer(table("materials.rs").split("static SHEETS")[0]):
        l1, l2, e = ([float(v) for v in m.group(k).split(",")] for k in (4, 5, 7))
        out[m.group(1)] = (m.group(6) == "true",
                           [float(m.group(2)), float(m.group(3))] + l1 + l2 + e + [float(m.group(8) or 0)])
    return out


def toward_light(d):
    """table/mod.rs `toward_light`: (dy, dx, -dz) of the printed direction, normalised."""
    d = np.asarray(d, float) / np.linalg.norm(d)
    return np.array([d[1], d[0], -d[2]])


class Surfaces:
    """A rig's terms for surfaces facing `n` (N x 3) seen from `view`, the rig turned by `frame`
    (light/mod.rs `shade_seen`)."""

    def __init__(self, rig, n, view, rigs, frame=np.eye(3)):
        ambient, lights = rigs[rig]
        view = np.broadcast_to(view, n.shape)
        self.diffuse = np.tile(np.array(ambient, float), (len(n), 1))
        self.specular = []
        for colour, d, scale, offset, specular, diffuse in lights:
            l = frame @ toward_light(d)
            along = n @ l
            if diffuse:
                self.diffuse = self.diffuse + np.array(colour)[None, :] * np.maximum(0, scale * along + offset)[:, None]
            if specular:
                phong = np.maximum(0, ((2 * along[:, None] * n - l[None, :]) * view).sum(1))
                h = l[None, :] + view
                blinn = np.maximum(0, (n * h).sum(1) / np.maximum(np.linalg.norm(h, axis=1), 1e-9))
                self.specular.append((np.array(colour), phong, blinn))
        self.facing = np.clip((n * view).sum(1), 0, 1)


def surface_colour(q, half, s, fill):
    kd, ka, s1, e1, s2, e2, base, rise, power, toward, white = q
    lit = (np.asarray(fill, float) * (1 - white) + 255 * white)[None, :] * (kd * s.diffuse + ka)
    for colour, phong, blinn in s.specular:
        t = blinn if half else phong
        lit = lit + colour[None, :] * (s1 * t ** e1 + s2 * t ** e2)[:, None]
    mix = np.clip(base + rise * (1 - s.facing) ** power, 0, 1)[:, None]
    return np.clip((1 - mix) * lit + mix * toward, 0, 255)


# Each material's form: whether its lobes take the half vector, and the edge terms and the share
# of white it holds (base, rise, power, toward and white by index into the row).
PLAIN = {6: 0.0, 7: 0.0, 8: 1.0, 9: 0.0, 10: 0.0}
EDGE_FROM_GRAZING = {6: 0.0, 10: 0.0}
MATERIAL_FORMS = {
    "matte": (False, PLAIN), "warmMatte": (False, PLAIN), "plastic": (False, PLAIN),
    "softmetal": (False, PLAIN), "legacyPlastic": (True, PLAIN), "legacyMetal": (True, PLAIN),
    "metal": (False, EDGE_FROM_GRAZING), "flat": (False, EDGE_FROM_GRAZING),
    "dkEdge": (False, EDGE_FROM_GRAZING), "softEdge": (False, EDGE_FROM_GRAZING),
    "clear": (False, {10: 0.0}), "powder": (True, {4: 0.0, 5: 500.0, 6: 0.0}), "translucentPowder": (False, {10: 0.0}),
}
MAT_LO = [0, -1, 0, 0.5, 0, 0.5, -1, -2, 0.2, -50, 0]
MAT_HI = [3, 2, 3000, 500, 3000, 500, 1, 3, 20, 300, 1]


def material_instruments(mat, sides, discs, fronts, faces, rigs):
    """(instrument, rig, surfaces, fill, seen, weight) for one material: the cylinder sides,
    the discs seen straight on (every third sample), the fronts squares and the lit faces with a
    depth."""
    out = []
    for rig in rigs:
        for phi, view, fill, seen in sides.get((rig, mat), []):
            n = np.stack([np.cos(phi), np.sin(phi), 0 * phi], 1)
            out.append(("sides", rig, Surfaces(rig, n, view, rigs), fill, seen, 1.0))
        for fill, n, seen in discs.get((rig, mat), []):
            out.append(("discs", rig, Surfaces(rig, n[::3], FRONT, rigs), fill, seen[::3], 0.25))
    for name, colour in fronts.items():
        rig, m, view = name.split("/")
        if m != mat:
            continue
        lat, lon = map(float, view.split(","))
        out.append(("fronts", rig, Surfaces(rig, FRONT[None, :], rotation(lat, lon, 0)[2], rigs),
                    np.array(BLUE, float), np.array([colour], float), 3.0))
    for rig, m, fill, form, colour in lit_cases(faces):
        if m == mat and form != "flat":
            frame = rotation(0, 0, LIT_TURN).T if form.endswith("turned rig") else np.eye(3)
            out.append(("faces", rig, Surfaces(rig, FRONT[None, :], FRONT, rigs, frame), fill, colour[None, :], 3.0))
    return out


# How far the `lit-faces` deck turns the rig of its last column.
LIT_TURN = 25


def lit_faces(work):
    """{rig/shape: [r, g, b]}: the mean over the middle of every square of the `lit-faces` deck, from
    its pages at 96 dpi; the squares of the last slide stand under `one at a time`."""
    deck = f"{work}/lit-faces"
    pages = f"{deck}/pages"
    os.makedirs(pages, exist_ok=True)
    subprocess.run(["pdftoppm", "-r", "96", "-png", f"{deck}/out/lit-faces/deck.pdf", f"{pages}/p"], check=True)
    drawn = sorted(glob.glob(f"{pages}/p-*.png"))
    out = {}
    with zipfile.ZipFile(f"{deck}/lit-faces.pptx") as parts:
        for number, page in enumerate(drawn, 1):
            slide = parts.read(f"ppt/slides/slide{number}.xml").decode()
            picture = np.asarray(Image.open(page).convert("RGB"), float)
            rig = "one at a time" if number == len(drawn) else re.search(r'rig="(\w+)"', slide).group(1)
            for name, *box in LIT_SHAPE.findall(slide):
                x, y, w, h = (float(v) / 9525 for v in box)
                cx, cy = int(x + w / 2), int(y + h / 2)
                out[f"{rig}/{name}"] = [round(float(v), 2) for v in picture[cy - 6:cy + 7, cx - 6:cx + 7].reshape(-1, 3).mean(0)]
    return out


LIT_SHAPE = re.compile(r'<p:cNvPr id="\d+" name="([^"]+)"/><p:cNvSpPr/>.*?<a:off x="(\d+)" y="(\d+)"/><a:ext cx="(\d+)" cy="(\d+)"/>', re.S)


def lit_cases(faces):
    """(rig, material, fill, form, colour) of the squares of the `lit-faces` slides of one rig each."""
    for name, colour in faces.items():
        rig, shape = name.split("/")
        if rig == "one at a time":
            continue
        material, fill, form = shape.split(" ", 2)
        yield (rig, material, np.array([int(fill[i:i + 2], 16) for i in (0, 2, 4)], float), form, np.array(colour))


def fit_material(job):
    """A material's row fitted on every rig at once, from the row the table holds and six
    random starts; per instrument and rig the root mean square per channel, and on the held-out
    turned discs."""
    mat, sides, discs, fronts, faces, turned, rigs, start = job
    half, fixed = MATERIAL_FORMS[mat]
    data = material_instruments(mat, sides, discs, fronts, faces, rigs)
    free = [i for i in range(11) if i not in fixed]

    def full(x):
        q = np.zeros(11)
        q[free] = x
        for i, v in fixed.items():
            q[i] = v
        return q
    res = lambda x: np.concatenate([w * (surface_colour(full(x), half, s, f) - seen).ravel() for _, _, s, f, seen, w in data])
    lo, hi = np.array(MAT_LO)[free], np.array(MAT_HI)[free]
    rng = np.random.default_rng(4)
    starts = [np.array(start)[free]] + [np.array([rng.uniform(0.6, 1.2), rng.uniform(-0.05, 0.1), rng.uniform(0, 300), rng.uniform(1, 60),
                                                  rng.uniform(0, 300), rng.uniform(1, 60), 0, rng.uniform(0, 1.5), rng.uniform(0.5, 6),
                                                  rng.uniform(0, 255), rng.uniform(0, 1)])[free] for _ in range(6)]
    best = None
    for x0 in starts:
        r = least_squares(res, np.clip(x0, lo + 1e-6, hi - 1e-6), bounds=(lo, hi), x_scale="jac", max_nfev=400)
        score = rms(r.fun)
        if best is None or score < best[1]:
            best = (r.x, score)
    q = full(best[0])
    scores = {}
    for instrument, rig, s, f, seen, _ in data:
        scores.setdefault(instrument, {}).setdefault(rig, []).append(surface_colour(q, half, s, f) - seen)
    for rig, f, n, seen, frame in turned.get(mat, []):
        scores.setdefault("rigrot3", {}).setdefault(rig, []).append(
            surface_colour(q, half, Surfaces(rig, n, FRONT, rigs, frame), f) - seen)
    per = {k: {r: round(rms(np.concatenate([x.ravel() for x in v])), 2) for r, v in d.items()} for k, d in scores.items()}
    return mat, half, q.tolist(), per


def rust_material(mat, half, q):
    kd, ka, s1, e1, s2, e2, base, rise, power, toward, white = q
    row = (f"material(M::{ename(mat)}, {kd:.4f}, {ka:.4f}, [l({s1:.2f}, {e1:.2f}), l({s2:.2f}, {e2:.2f})], "
           f"{'true' if half else 'false'}, edge({base:.4f}, {rise:.4f}, {power:.3f}, {toward:.1f}))")
    return f"    whitened({row}, {white:.4f})," if white else f"    {row},"


def table_matte(sides, discs, rigs):
    """Matte sides and discs against the rig table's diffuse light alone: mean level
    difference per rig."""
    out = {}
    for rig in rigs:
        e = {"sides": [], "discs": []}
        for phi, view, fill, seen in sides.get((rig, "matte"), []):
            n = np.stack([np.cos(phi), np.sin(phi), 0 * phi], 1)
            e["sides"].append(np.abs(np.clip(fill * Surfaces(rig, n, view, rigs).diffuse, 0, 255) - seen).ravel())
        for fill, n, seen in discs.get((rig, "matte"), []):
            e["discs"].append(np.abs(np.clip(fill * Surfaces(rig, n, FRONT, rigs).diffuse, 0, 255) - seen).ravel())
        out[rig] = {k: round(float(np.concatenate(v).mean()), 2) for k, v in e.items() if v}
    return out


def turned_fronts(squares, rigs, materials):
    """The `turned` squares seen from in front against the rig table and `warmMatte`'s row:
    mean level difference per rig and turn."""
    half, q = materials["WarmMatte"]
    out = {}
    for name, colour in squares.items():
        _, rig, turn, view = name.split("/")
        r = rotation(*map(float, view.split(",")), 0)
        if r[2][2] <= 0:
            continue
        t = [float(v) for v in turn.split(",")]
        frame = rotation(*t).T if any(t) else np.eye(3)
        drawn = surface_colour(q, half, Surfaces(rig, FRONT[None, :], r[2], rigs, frame), BLUE)[0]
        out.setdefault(f"{rig}/{turn}", []).append(float(np.abs(drawn - np.array(colour)).mean()))
    return {k: round(float(np.mean(v)), 2) for k, v in out.items()}


def disc_cases(work, deck, stride):
    """{(rig, material): [(fill, normals, seen, frame)]} of a deck of discs seen straight on."""
    out = {}
    for case, (rgb, alpha, _) in deck_cases(work, deck):
        fill = np.array([int(case["fill"][i:i + 2], 16) for i in (0, 2, 4)], float)
        (_, n, seen), = disc_samples([(fill, (rgb, alpha))], stride)
        turn = case.get("rig_rot")
        out.setdefault((case["rig"], case["material"]), []).append(
            (fill, n, seen, rotation(*turn).T if turn else np.eye(3)))
    return out


def main_t14h(work, readings, rows_dir, jobs, chosen):
    """The rig table checked on the matte sides and discs, and the row of every material (or of
    those `chosen`) fitted on the `cylinder` sides, the `discs` deck, the `fronts` squares and the
    `lit-faces` squares (both from readings.json), the `rigrot3` discs held out."""
    rigs = {k[0].lower() + k[1:]: v for k, v in rig_table().items()}
    materials = material_table()
    sides = side_data(work)
    discs = {k: [(f, n, seen) for f, n, seen, _ in v] for k, v in disc_cases(work, "discs", 12).items()}
    turned = {}
    for (r, m), v in disc_cases(work, "rigrot3", 12).items():
        turned.setdefault(m, []).extend((r, f, n, seen, frame) for f, n, seen, frame in v if not np.allclose(frame, np.eye(3)))
    if chosen is None or "matte" in chosen:
        readings["rig_table_matte"] = table_matte(sides, discs, rigs)
    with Pool(jobs) as pool:
        fitted = staged(work, "materials", lambda: pool.map(fit_material, [
            (m, sides, discs, readings["front_squares"], readings.get("lit_faces", {}), turned, rigs, materials[ename(m)][1])
            for m in chosen or MATERIAL_FORMS]))
    readings.setdefault("material_rows", {}).update({
        mat: {k: dict(median=float(np.median(list(v.values()))), worst=max(v.values())) for k, v in per.items()}
        for mat, half, q, per in fitted})
    readings["turned_squares_front"] = turned_fronts(readings["turned_squares"], rigs, materials)
    if rows_dir:
        os.makedirs(rows_dir, exist_ok=True)
        with open(f"{rows_dir}/materials.txt", "w") as f:
            f.write("\n".join(rust_material(mat, half, q) for mat, half, q, per in fitted) + "\n")


# -- T14i: translucent materials ----------------------------------------------------------------

TRANSLUCENT = ("clear", "translucentPowder")


def coverage_law(work):
    """{material: (base, slope, rms)}: the opacity of each translucent material's `tdiscs` discs
    against |n . v| (the disc's normal straight on), base + slope * |n . v| in 0..1, fitted over
    every rig at once; rms in levels of 255."""
    out = {}
    for m in TRANSLUCENT + ("powder",):
        a_rows, b_rows = [], []
        for case, (rgb, alpha, _) in deck_cases(work, "tdiscs"):
            if case["material"] != m:
                continue
            n, ys, xs = disc_normals(alpha.shape, 4)
            a_rows.append(np.stack([np.ones(len(n)), n[:, 2]], 1))
            b_rows.append(alpha[ys, xs] / 255.0)
        a, b = np.concatenate(a_rows), np.concatenate(b_rows)
        p = np.linalg.lstsq(a, b, rcond=None)[0]
        out[m] = [round(float(p[0]), 4), round(float(p[1]), 4), round(float(rms(a @ p - b) * 255), 2)]
    return out


def through(work):
    """What a 1 in cylinder of each translucent material shows from `lat` 40 down its middle
    column (deck `translucent`): the opacity and colour where the face lies over the back face,
    over the far inner wall, and where the near wall lies over nothing; and whether the
    extrusion colour (#FF0000 against #0000FF) changes any pixel of the first."""
    by = deck_images(work, "translucent")
    out = {}
    for r in ("threePt", "flat", "sunset"):
        for m in TRANSLUCENT:
            name = f"cyl/{r}/{m}/orthographicFront/40,0,0"
            _, (rgb, alpha, _) = by[name + "/FF0000"]
            _, (rgb2, _, _) = by[name + "/0000FF"]
            h, w = alpha.shape
            x = w // 2
            spots = {"near wall": h // 8, "face over back face": h // 2, "face over far wall": h - h // 12}
            out[f"{r}/{m}"] = {k: [int(alpha[y, x])] + rgb[y, x].tolist() for k, y in spots.items()}
            out[f"{r}/{m}"]["extrusion colour moves the face over the back face"] = bool(
                np.abs(rgb[h // 2, x].astype(int) - rgb2[h // 2, x].astype(int)).max() > 1)
    return out


def depth_switch(work):
    """{material/depth pt/view: [alpha, r, g, b]} at the centre of the `depths` squares."""
    out = {}
    for case, (rgb, alpha, _) in deck_cases(work, "depths"):
        ys, xs = np.nonzero(alpha > 10)
        y, x = int(ys.mean()), int(xs.mean())
        out[case["name"]] = [round(float(alpha[y - 5:y + 5, x - 5:x + 5].mean()), 1)] + \
            np.median(rgb[y - 5:y + 5, x - 5:x + 5].reshape(-1, 3), 0).tolist()
    return out


def dome_rim(work):
    """{dome: [[r, red, green, blue]]}: each `domes` dome over white along its lower-left
    diagonal, from 0.8 of its radius to its edge."""
    out = {}
    for case, (rgb, alpha, _) in deck_cases(work, "domes"):
        img = over_white(rgb, alpha)
        h, w = alpha.shape
        row = []
        for t in np.linspace(0.8, 1.0, 11):
            y = int(h / 2 + t * (h / 2 - 3) * 0.7071)
            x = int(w / 2 - t * (w / 2 - 3) * 0.7071)
            row.append([round(float(t), 2)] + [round(float(v), 1) for v in img[y, x]])
        out[case["name"]] = row
    return out


def translucent_instruments(work, m, law, front_squares, rigs):
    """(instrument, rig, surfaces, colour under the opacity, opacity) for a translucent
    material: every fourth sample of its `tdiscs` discs and the `fronts` squares, whose colour
    over white is taken back through the opacity the law gives."""
    base, slope = law[m][:2]
    out = []
    for case, (rgb, alpha, _) in deck_cases(work, "tdiscs"):
        if case["material"] != m:
            continue
        n, ys, xs = disc_normals(alpha.shape, 4)
        ok = alpha[ys, xs] > 20
        out.append(("discs", case["rig"], Surfaces(ename(case["rig"]), n[ok], FRONT, rigs),
                    rgb[ys, xs][ok].astype(float), alpha[ys, xs][ok] / 255.0))
    for name, seen in front_squares.items():
        rig, mm, view = name.split("/")
        if mm != m:
            continue
        lat, lon = map(float, view.split(","))
        v = rotation(lat, lon, 0)[2]
        a = base + slope * v[2]
        under = np.where(np.array(seen) >= 254.5, 255.0, (np.array(seen) - 255 * (1 - a)) / a)
        out.append(("fronts", rig, Surfaces(ename(rig), FRONT[None, :], v, rigs), under[None, :], np.array([a])))
    return out


def translucent_colour(q, half, s, opacity):
    """The colour under the opacity: the lit colour mixed toward the edge's grey, the lobes
    added over the opacity (divided by it here)."""
    kd, ka, s1, e1, s2, e2, rise, power, toward = q
    body = np.asarray(BLUE, float)[None, :] * (kd * s.diffuse + ka)
    spec = 0
    for colour, phong, blinn in s.specular:
        t = blinn if half else phong
        spec = spec + colour[None, :] * (s1 * t ** e1 + s2 * t ** e2)[:, None]
    mix = np.clip(rise * (1 - s.facing) ** power, 0, 1)[:, None]
    return np.clip((1 - mix) * body + mix * toward + spec / np.maximum(opacity[:, None], 1e-3), 0, 255)


def fit_translucent(job):
    """A translucent material's row, fitted on what it shows over a slide (the colour under the
    opacity times the opacity), a channel at 255 counting only when the row falls short of it."""
    work, m, half, law, front_squares, rigs = job
    data = translucent_instruments(work, m, law, front_squares, rigs)
    def res(q):
        out = []
        for _, _, s, seen, a in data:
            e = translucent_colour(q, half, s, a) - seen
            out.append((np.where(seen >= 254, np.minimum(e, 0), e) * a[:, None]).ravel())
        return np.concatenate(out)
    lo = [0, -1, 0, 0.5, 0, 0.5, 0, 0.2, -50]
    hi = [3, 2, 3000, 500, 3000, 500, 3, 20, 300]
    best = None
    for x0 in ([1, 0, 30, 10, 30, 60, 0.5, 2, 255], [1, 0, 140, 19, 6, 19, 0.01, 2, 255],
               [0.9, 0.1, 60, 3, 10, 0.5, 0.8, 1.8, 255]):
        r = least_squares(res, x0, bounds=(lo, hi), x_scale="jac", max_nfev=400)
        if best is None or rms(r.fun) < rms(best.fun):
            best = r
    per = {}
    for inst, rig, s, seen, a in data:
        e = translucent_colour(best.x, half, s, a) - seen
        per.setdefault(inst, []).append(rms(np.where(seen >= 254, np.minimum(e, 0), e) * a[:, None]))
    return m, half, best.x.tolist(), {k: dict(median=float(np.median(v)), worst=float(max(v))) for k, v in per.items()}


def main_t14i(work, readings, rows_dir, jobs):
    """The T14i decks: the translucent materials' opacity, what shows through them, the depth
    switch, and their rows."""
    rigs = rig_table()
    readings["coverage"] = law = coverage_law(work)
    readings["through"] = through(work)
    readings["depths"] = depth_switch(work)
    if os.path.isdir(f"{work}/domes"):
        readings["dome_rim"] = dome_rim(work)
    with Pool(jobs) as pool:
        fitted = pool.map(fit_translucent, [(work, m, m == "translucentPowder", law, readings["front_squares"], rigs)
                                            for m in TRANSLUCENT])
    readings["translucent_rows"] = {m: dict(half_vector=half, row=[round(v, 4) for v in q], scores=per)
                                    for m, half, q, per in fitted}
    if rows_dir:
        with open(f"{rows_dir}/translucent.txt", "w") as f:
            for m, half, q, _ in fitted:
                kd, ka, s1, e1, s2, e2, rise, power, toward = q
                f.write(f"    translucent(M::{ename(m)}, {kd:.4f}, {ka:.4f}, [l({s1:.2f}, {e1:.2f}), l({s2:.2f}, {e2:.2f})], "
                        f"{'true' if half else 'false'}, edge(0.0000, {rise:.4f}, {power:.3f}, {toward:.1f}), "
                        f"{law[m][0]:.3f}, {law[m][1]:.3f}),\n")


# -- T14l: faces with no depth, translucent backs --------------------------------------------

def centres(work, deck):
    """{case name: (case, [opacity 0..255, r, g, b])}: the median straight colour and opacity
    over the central fifth of each case's picture, where its opacity is above 2."""
    out = {}
    for case, (rgb, alpha, _) in deck_cases(work, deck):
        ys, xs = np.nonzero(alpha > 2)
        cy, cx = (ys.min() + ys.max()) / 2, (xs.min() + xs.max()) / 2
        ry, rx = (ys.max() - ys.min()) / 10, (xs.max() - xs.min()) / 10
        win = (slice(int(cy - ry), int(cy + ry) + 1), slice(int(cx - rx), int(cx + rx) + 1))
        a = alpha[win].astype(float)
        keep = a > 2
        out[case["name"]] = (case, [float(np.median(a[keep]))] + np.median(rgb[win][keep], 0).tolist())
    return out


SHEET_MATERIALS = ("powder", "translucentPowder", "metal", "softEdge", "legacyMetal")


def depth_pairs(work):
    """{material: largest level difference between no depth and a 6 pt extrusion over the
    zdepth and zdepth2 cases, premultiplied}: which materials a depth switches."""
    out = {}
    for deck in ("zdepth", "zdepth2"):
        seen = centres(work, deck)
        for name, (case, flat) in seen.items():
            twin = seen.get(name.replace("/0/", "/6/"))
            if case["depth_pt"] or twin is None:
                continue
            deep = twin[1]
            d = max(abs(a - b) for a, b in zip(flat[1:], deep[1:])) * flat[0] / 255
            out[case["material"]] = round(max(out.get(case["material"], 0.0), d), 1)
    return out


def back_coverage(work):
    """{material: [mean, largest] difference in levels of 255}: the tback squares' opacity
    against the front's law at the back face's |n . v|."""
    law = {"clear": (1.001, -0.903), "translucentPowder": (-0.004, 0.703)}
    out = {}
    for name, (case, seen) in centres(work, "tback").items():
        if not name.startswith("sq/"):
            continue
        lat, lon = case["view"]
        nv = abs(rotation(lat, lon, 0)[2][2])
        base, slope = law[case["material"]]
        out.setdefault(case["material"], []).append(seen[0] - 255 * (base + slope * nv))
    return {m: [round(float(np.mean(e)), 2), round(float(np.max(np.abs(e))), 2)] for m, e in out.items()}


def sheet_colour(q, half, s, fill, law):
    """A face of no depth: the material row with no edge mix; a translucent one takes its lobes
    over its opacity."""
    kd, ka, s1, e1, s2, e2 = q
    body = np.asarray(fill, float)[None, :] * (kd * s.diffuse + ka)
    spec = 0
    for colour, phong, blinn in s.specular:
        t = blinn if half else phong
        spec = spec + colour[None, :] * (s1 * t ** e1 + s2 * t ** e2)[:, None]
    if law:
        return np.clip(body + spec / (law[0] + law[1] * s.facing)[:, None], 0, 255)
    return np.clip(body + spec, 0, 255)


def fit_sheet(job):
    """A material's row for a face of no depth, on the zdepth, zdepth2 and (translucent) sheets
    squares, premultiplied, and an opaque one's flat `lit-faces` squares; per deck the mean and
    largest level difference per case."""
    work, m, rigs, faces = job
    law = {"clear": (1.001, -0.903), "translucentPowder": (-0.004, 0.703)}.get(m)
    data = []
    decks = ("zdepth", "zdepth2") + (("sheets",) if m in TRANSLUCENT + ("powder",) and os.path.isdir(f"{work}/sheets") else ())
    for deck in decks:
        for name, (case, seen) in centres(work, deck).items():
            if case["material"] != m or case.get("depth_pt", 0):
                continue
            v = rotation(case["view"][0], case["view"][1], 0)[2]
            fill = [int(case["fill"][i:i + 2], 16) for i in (0, 2, 4)]
            data.append((deck, Surfaces(ename(case["rig"]), FRONT[None, :], v, rigs), fill,
                         np.array(seen[1:]), seen[0] / 255))
    if law is None:
        data += [("lit-faces", Surfaces(ename(rig), FRONT[None, :], FRONT, rigs), fill, colour, 1.0)
                 for rig, material, fill, form, colour in lit_cases(faces) if material == m and form == "flat"]
    lo, hi = [0, -1, 0, 0.5, 0, 0.5], [3, 2, 3000, 500, 3000, 500]
    best = None
    for half in (False, True):
        res = lambda q: np.concatenate([((sheet_colour(q, half, s, f, law) - seen) * a).ravel()
                                        for _, s, f, seen, a in data])
        for x0 in ([1, 0, 50, 5, 5, 50], [1, 0, 150, 12, 2, 500], [1, 0, 30, 2, 100, 30]):
            r = least_squares(res, x0, bounds=(lo, hi), x_scale="jac", max_nfev=300)
            if best is None or rms(r.fun) < best[0]:
                best = (rms(r.fun), half, r.x.tolist())
    _, half, q = best
    per = {}
    for deck, s, f, seen, a in data:
        per.setdefault(deck, []).append(float(np.abs((sheet_colour(q, half, s, f, law) - seen) * a).max()))
    return m, half, q, {k: [round(float(np.mean(v)), 2), round(max(v), 2)] for k, v in per.items()}


def fit_back_translucent(job):
    """A clear or translucentPowder pair's back row, tint and glance row refitted on the tbackall
    disc and 25 views (over white); the table's row is kept where the refit does not bring the
    disc closer."""
    key, discs, views, old, old_tint, old_glance, starts, gstarts = job
    fine = disc_samples(discs, 3, True)
    old_disc = rms(residual(old, fine))
    fitted = fit_row((key, discs, starts, True))
    row = fitted["row"] if fitted["rms"] < old_disc else old
    tint = fit_tint(row, discs, mirror=True)[0] if key[0] in TINTED else None
    target = np.array([v[2] for v in views])
    at = [(v[0], v[1]) for v in views]
    old_views = float(np.abs(back_colours(old, old_tint, old_glance, at) - target).mean())
    g = fit_glance((key, row, tint, views, gstarts))
    glance = (g["glance"][0], [g["glance"][1][:6], g["glance"][1][6:]]) if g["glance"] else None
    new_views = float(np.abs(back_colours(row, tint, glance, at) - target).mean())
    return dict(rig=key[0], material=key[1], disc=[round(old_disc, 2), round(fitted["rms"], 2)],
                views=[round(old_views, 2), round(new_views, 2)], kept_row=row is old,
                row=[float(v) for v in row], tint=tint, glance=g["glance"])


def fit_sheets(work, readings, rows_dir, jobs, chosen):
    """Which materials a depth switches, and the rows of those (or of the ones `chosen` among them)
    with none."""
    readings.setdefault("depth_pairs", {}).update(depth_pairs(work))
    with Pool(jobs) as pool:
        sheets = pool.map(fit_sheet, [(work, m, rig_table(), readings.get("lit_faces", {}))
                                      for m in SHEET_MATERIALS if chosen is None or m in chosen])
    readings.setdefault("sheet_rows", {}).update({m: dict(half_vector=half, row=[round(v, 4) for v in q], scores=per)
                                                  for m, half, q, per in sheets})
    if rows_dir:
        with open(f"{rows_dir}/sheets.txt", "w") as f:
            for m, half, q, _ in sheets:
                f.write(rust_material(m, half, [*q, 0, 0, 1, 0, 0]) + "\n")


def main_t14l(work, readings, rows_dir, jobs):
    """The `tback` and `tbackall` decks: the opacity of a translucent back, and the translucent back
    rows refitted under it."""
    readings["back_coverage"] = back_coverage(work)
    back = {**rows(table("back_lights.rs")), **rows(table("legacy_back.rs"))}
    tint = {**tints(table("tints.rs")), **tints(table("legacy_back.rs"))}
    glance = {**glance_rows(table("glances.rs")), **glance_rows(table("back_glances.rs"))}
    hexrgb = lambda h: [int(h[i:i + 2], 16) for i in (0, 2, 4)]
    discs, views = {}, {}
    for case, (rgb, alpha, _) in deck_cases(work, "tbackall"):
        key = (case["rig"], case["material"])
        if case["name"].startswith("disc/"):
            discs.setdefault(key, []).append((hexrgb(case["fill"]), (rgb, alpha)))
        else:
            h, w = alpha.shape
            patch = over_white(rgb, alpha)[h // 2 - 10:h // 2 + 10, w // 2 - 10:w // 2 + 10].reshape(-1, 3)
            views.setdefault(key, []).append([case["view"][0], case["view"][1], np.median(patch, 0).tolist()])
    gstarts = [np.array(g[1][0] + g[1][1]) for g in glance.values()]
    work_list = [(k, discs[k], views[k], back[(ename(k[0]), ename(k[1]))], tint.get((ename(k[0]), ename(k[1]))),
                  glance.get((ename(k[0]), ename(k[1]))), list(back.values()), gstarts) for k in sorted(views)]
    refit = staged(work, "tbackall", lambda: Pool(jobs).map(fit_back_translucent, work_list))
    readings["translucent_back_rows"] = [{k: v for k, v in r.items() if k in ("rig", "material", "disc", "views", "kept_row")}
                                         for r in refit]
    if rows_dir:
        with open(f"{rows_dir}/translucent_back.txt", "w") as f:
            for r in refit:
                if r["views"][0] - r["views"][1] < 0.5 and r["disc"][0] - r["disc"][1] < 1:
                    continue
                if not r["kept_row"]:
                    f.write(rust_light_row(r["rig"], r["material"], r["row"]) + "\n")
                if r["tint"]:
                    f.write(rust_tint(r["rig"], r["material"], r["tint"]) + "\n")
                if r["glance"]:
                    f.write(rust_glance(r["rig"], r["material"], r["glance"]) + "\n")


def main_t14g(work, out_path, decks, rows_dir, jobs, chosen):
    """Readings of the T14g and T14h decks, merged into readings.json beside the earlier ones."""
    readings = json.load(open(out_path)) if os.path.exists(out_path) else {}
    if "wire3" in decks:
        readings["wire_hatch"] = wire_hatch(work)
    if "turned" in decks:
        readings["turned_squares"] = square_centres(work, "turned", "square/")
    if "harsh1" in decks:
        readings["harsh1_squares"] = square_centres(work, "harsh1", "legacyHarsh1/")
    if "fronts" in decks:
        readings.setdefault("front_squares", {}).update(square_centres(work, "fronts", ""))
    if "lit-faces" in decks:
        readings["lit_faces"] = lit_faces(work)
    if rows_dir:
        os.makedirs(rows_dir, exist_ok=True)
    if "harsh1" in decks:
        fitted = staged(work, "harsh1-back", lambda: harsh1_back(work))
        readings["harsh1_back"] = {k: fitted[k] for k in ("disc", "views", "axis")}
        if rows_dir:
            with open(f"{rows_dir}/harsh1.txt", "w") as f:
                f.write(rust_light_row("legacyHarsh1", "metal", fitted["row"]) + "\n"
                        + rust_glance("legacyHarsh1", "metal", fitted["glance"]) + "\n")
    if {"cylinder", "discs", "rigrot3"} <= set(decks):
        main_t14h(work, readings, rows_dir, jobs, chosen)
    if {"translucent", "tdiscs", "depths"} <= set(decks):
        main_t14i(work, readings, rows_dir, jobs)
    if {"zdepth", "zdepth2"} <= set(decks):
        fit_sheets(work, readings, rows_dir, jobs, chosen)
    if {"tback", "tbackall"} <= set(decks):
        main_t14l(work, readings, rows_dir, jobs)
    with open(out_path, "w") as f:
        json.dump(readings, f, indent=1)


def main():
    work, out_path = sys.argv[1], sys.argv[2]
    rows_dir = sys.argv[sys.argv.index("--rows") + 1] if "--rows" in sys.argv else None
    jobs = int(sys.argv[sys.argv.index("--jobs") + 1]) if "--jobs" in sys.argv else 3
    chosen = sys.argv[sys.argv.index("--materials") + 1].split(",") if "--materials" in sys.argv else None
    if "--decks" in sys.argv:
        main_t14g(work, out_path, sys.argv[sys.argv.index("--decks") + 1].split(","), rows_dir, jobs, chosen)
        return
    back_rows = rows(table("back_lights.rs"))
    tint_text = table("tints.rs")
    back_tints = tints(tint_text.split("BACK_TINTS")[1])
    back_glances = glance_rows(table("glances.rs").split("pub(crate) static BACK_GLANCES")[1])
    hexrgb = lambda h: [int(h[i:i + 2], 16) for i in (0, 2, 4)]

    sys.path.insert(0, HERE)
    from make_decks import light_pairs  # noqa: E402  the deck list is the pair list

    discs = lambda deck, r, m: [(hexrgb(f), deck[f"{r}/{m}/{f}"][1][:2]) for f in ("808080", "4472C4")]
    def fit_all(fn, jobs_list):
        with Pool(jobs) as pool:
            return pool.map(fn, jobs_list)

    backdisc = deck_images(work, "backdisc")
    back_starts = list(back_rows.values())
    back = staged(work, "back", lambda: fit_all(
        fit_row, [((r, m), discs(backdisc, r, m), back_starts, True) for r, m in light_pairs()]))
    back_by = {(f["rig"], f["material"]): f for f in back}
    back_check = {f"{r}/{m}": round(rms(np.concatenate([residual(back_rows[(ename(r), ename(m))], d) for d in
                                                        [disc_samples(discs(backdisc, r, m), 3, True)]])), 2)
                  for r, m in (("threePt", "warmMatte"), ("soft", "matte"), ("harsh", "metal"),
                               ("flat", "plastic"), ("balanced", "clear"))}
    back_new_tints = []
    for r, m in light_pairs():
        if r in TINTED:
            channels, err = fit_tint(back_by[(r, m)]["row"], discs(backdisc, r, m), mirror=True)
            back_new_tints.append(dict(rig=r, material=m, channels=channels, rms=err,
                                       row_rms=back_by[(r, m)]["rms"]))
    back_tint_by = {(t["rig"], t["material"]): t["channels"] for t in back_new_tints}
    del backdisc

    observed = {}
    for deck in ("back-cur", "back-leg"):
        for case, (rgb, alpha, _) in deck_cases(work, deck):
            h, w = alpha.shape
            patch = over_white(rgb, alpha)[h // 2 - 10:h // 2 + 10, w // 2 - 10:w // 2 + 10].reshape(-1, 3)
            observed.setdefault((case["rig"], case["material"]), []).append(
                [case["view"][0], case["view"][1], np.median(patch, 0).tolist()])
    glance_starts = [np.array(g[1][0] + g[1][1]) for g in back_glances.values()] + [
        np.array([0, 90, 100, 2, 2, 0.5, 180, 45, -50, 2, 2, 0.1]),
        np.array([0, 0, 200, 1, 1.5, 1, 90, 60, 100, 5, 3, 0])]
    glance_jobs = []
    for (r, m), views in observed.items():
        key = (ename(r), ename(m))
        if key in back_glances:
            continue
        if (r, m) in back_by:
            row, tint = back_by[(r, m)]["row"], back_tint_by.get((r, m))
        else:
            row, tint = back_rows[key], back_tints.get(key)
        glance_jobs.append(((r, m), row, tint, views, glance_starts))
    def glance_passes():
        # A second pass starts the pairs left more than two levels off from every row the
        # first pass found.
        first = fit_all(fit_glance, glance_jobs)
        found = [np.array(g["glance"][1]) for g in first if g["glance"]]
        again = [(key, row, tint, views, list(starts) + found)
                 for (key, row, tint, views, starts), g in zip(glance_jobs, first)
                 if (g["fitted"] if g["glance"] else g["base"]) > 2.0]
        better = {(g["rig"], g["material"]): g for g in fit_all(fit_glance, again)}
        return [min((g, better.get((g["rig"], g["material"]), g)),
                    key=lambda x: x["fitted"] if x["glance"] else x["base"]) for g in first]

    glances_fitted = staged(work, "glances", glance_passes)
    sg1_back = {}
    for (r, m), views in observed.items():
        key = (ename(r), ename(m))
        if key in back_glances:
            colours = back_colours(back_rows[key], back_tints.get(key), back_glances[key],
                                   [(v[0], v[1]) for v in views])
            sg1_back[f"{r}/{m}"] = round(float(np.abs(colours - np.array([v[2] for v in views])).mean()), 2)

    readings = dict(
        identical=identities(work),
        legacy_rig_directions=directions(work),
        cameras=camera_geometry(work),
        back_rows=back, back_row_check=back_check, back_tints=back_new_tints,
        back_glances=glances_fitted, back_glances_kept=sg1_back,
        rotated_rig_ignores_direction=rotated_directions(work),
        wire_ink_per_outline_pixel=wire_ink(work),
    )
    readings = {**(json.load(open(out_path)) if os.path.exists(out_path) else {}), **readings}
    with open(out_path, "w") as f:
        json.dump(readings, f, indent=1)
    if rows_dir:
        os.makedirs(rows_dir, exist_ok=True)
        with open(f"{rows_dir}/back_lights.txt", "w") as f:
            f.write("\n".join(rust_light_row(r, m, back_by[(r, m)]["row"]) for r, m in light_pairs()) + "\n")
        with open(f"{rows_dir}/back_tints.txt", "w") as f:
            f.write("\n".join(rust_tint(t["rig"], t["material"], t["channels"]) for t in back_new_tints) + "\n")
        kept = sorted((g for g in glances_fitted if g["glance"]), key=lambda g: (g["rig"], g["material"]))
        with open(f"{rows_dir}/back_glances.txt", "w") as f:
            f.write("\n".join(rust_glance(g["rig"], g["material"], g["glance"]) for g in kept) + "\n")


if __name__ == "__main__":
    main()
