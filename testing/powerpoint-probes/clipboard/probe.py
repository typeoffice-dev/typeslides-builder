"""Reads what PowerPoint writes to the general pasteboard when it copies, and what it takes back
when it pastes. Run by run.sh, which builds the deck and the pasteboard tool; every deck is
opened under the PowerPoint lock, one deck per hold, and closed on every way out
(../lib/powerpoint.py).

    python3 -I probe.py <job> <out> [copy] [paste]

`copy` opens <job>/source.pptx, copies each case through AppleScript (`copy shape` for a shape,
`copy object` for a slide; PowerPoint stays hidden) and dumps the pasteboard into
<out>/copies/<case>/ with `listing.tsv` (item, type, bytes, leading bytes).

`paste` writes one type of one case alone on the pasteboard (`pasteboard write`), opens a fresh
copy of the source deck, pastes into the view on its empty last slide (`paste object`), saves,
closes, and keeps the saved deck as <out>/pastes/<case>--<type>.pptx; `pastes.jsonl` records
how many shapes and slides the paste added.

The person's clipboard is saved before and restored after, whatever happens.
"""

import json
import os
import shutil
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "lib"))
import powerpoint  # noqa: E402

PASTE_SLIDE = 9

# (case, kind, slide, shape): the shapes and slides of make_deck.py's deck, by AppleScript index.
CASES = [
    ("text", "shape", 6, 3),
    ("autoshape", "shape", 6, 4),
    ("placeholder", "shape", 2, 1),
    ("bullets", "shape", 7, 2),
    ("hyperlinks", "shape", 4, 3),
    ("picture", "shape", 4, 2),
    ("video", "shape", 4, 4),
    ("audio", "shape", 4, 5),
    ("group", "shape", 6, 6),
    ("chart", "shape", 3, 2),
    ("smartart", "shape", 5, 2),
    ("table", "shape", 7, 3),
    ("connector", "shape", 8, 4),
    ("group-linked", "shape", 8, 5),
    ("slide-links", "slide", 8, 0),
    ("slide-media", "slide", 4, 0),
    ("slide-chart", "slide", 3, 0),
    ("slide-motion", "slide", 6, 0),
]

# Types holding a pointer into the copying PowerPoint process: written alone from another
# process they name memory that is not there, so they are never pasted alone.
IN_PROCESS = (
    "com.microsoft.PowerPoint-12.0-Internal-",
    "com.microsoft.DataObject",
    "com.microsoft.ole.source.",
)


def tool(*args, check=True):
    r = subprocess.run([os.path.join(OUT_TOOLS, "pasteboard"), *args], capture_output=True, text=True)
    if check and r.returncode != 0:
        raise RuntimeError(f"pasteboard {args[0]}: {r.stderr.strip()}")
    return r.stdout


def osa(session, script, timeout=120, output=None):
    """Runs one AppleScript in `session`, whose caller holds the PowerPoint lock."""
    r = session.run(["osascript", "-e", script], timeout=timeout, output=output)
    if r.returncode != 0:
        raise RuntimeError(r.stderr.strip())
    return r.stdout.strip()


def tell(body):
    return f'tell application "Microsoft PowerPoint"\nwith timeout of 60 seconds\n{body}\nend timeout\nend tell'


def file_name(type_name):
    out = []
    for b in type_name.encode():
        c = chr(b)
        out.append(c if (c.isascii() and (c.isalnum() or c in "._-")) else f"%{b:02X}")
    return "".join(out)


def settled(path):
    """Waits until `path` exists and its size holds across two reads (PowerPoint 16.114 can
    return from a save before the file is written)."""
    last = -1
    for _ in range(60):
        if os.path.exists(path):
            size = os.path.getsize(path)
            if size > 0 and size == last:
                return
            last = size
        time.sleep(0.5)
    raise RuntimeError(f"{path} never settled")


def copy_cases(job, out, session):
    deck = os.path.join(job, "copy-source.pptx")
    shutil.copyfile(os.path.join(job, "source.pptx"), deck)
    name = os.path.basename(deck)
    session.refuse_if_blocked(name)
    session.watch(name)
    for case, kind, slide, shape in CASES:
        target = os.path.join(out, "copies", case)
        if os.path.isdir(target):
            shutil.rmtree(target)
        os.makedirs(target)
        if kind == "shape":
            command = f'copy shape (shape {shape} of slide {slide} of presentation "{name}")'
        else:
            command = f'copy object (slide {slide} of presentation "{name}")'
        before = tool("count").strip()
        osa(session, tell(
            f'if "{name}" is not in (name of every presentation) then open POSIX file "{deck}"\n'
            f'repeat 40 times\nif "{name}" is in (name of every presentation) then exit repeat\ndelay 0.5\nend repeat\n'
            f"{command}"
        ))
        time.sleep(1)
        if tool("count").strip() == before:
            raise RuntimeError(f"{case}: the copy did not change the pasteboard")
        listing = tool("dump", target)
        with open(os.path.join(target, "listing.tsv"), "w") as f:
            f.write(listing)
        print(f"copied {case}: {len(listing.splitlines())} types", flush=True)
    osa(session, tell(f'if "{name}" is in (name of every presentation) then close presentation "{name}" saving no'))


# The types a paste reads the same whatever was copied: read once, from the first case that
# holds each (a shape case and a slide case each, for the pictures).
ONCE = (
    "public.", "com.adobe.pdf", "com.compuserve.gif", "com.microsoft.image-svg-xml",
    "com.microsoft.Object-Descriptor", "com.microsoft.appbundleid", "com.apple.",
    "org.chromium.", "org.mozilla.",
)


def paste_plan(out):
    """(case, type) pairs to paste alone: every drawing and slide package type of every case,
    and every other type once per kind of case; never an in-process or empty type."""
    plan = []
    seen = set()
    for case, kind, _, _ in CASES:
        listing = os.path.join(out, "copies", case, "listing.tsv")
        if not os.path.exists(listing):
            continue
        for line in open(listing):
            item, type_name, size, *_ = line.rstrip("\n").split("\t")
            if item != "0" or int(size) == 0 or type_name.startswith(IN_PROCESS):
                continue
            if type_name.startswith(ONCE):
                if (kind, type_name) in seen:
                    continue
                seen.add((kind, type_name))
            plan.append((case, type_name))
    return plan


def paste_one(job, out, case, type_name, index, session):
    data = os.path.join(out, "copies", case, "0", file_name(type_name))
    tool("write", type_name, data)
    name = f"paste-{index}.pptx"
    deck = os.path.join(job, name)
    session.refuse_if_blocked(name)
    session.watch(name)
    shutil.copyfile(os.path.join(job, "source.pptx"), deck)
    view = f'view of document window 1 of presentation "{name}"'
    counts = (
        f'set n to count of slides of presentation "{name}"\n'
        f'set s to count of shapes of slide {PASTE_SLIDE} of presentation "{name}"\n'
    )
    result = osa(session, tell(
        f'open POSIX file "{deck}"\n'
        f'repeat 40 times\nif "{name}" is in (name of every presentation) then exit repeat\ndelay 0.5\nend repeat\n'
        f"go to slide {view} number {PASTE_SLIDE}\n"
        f"{counts}set countsBefore to (n as text) & \" \" & (s as text)\n"
        f"set failed to \"\"\n"
        f"try\npaste object {view}\non error e\nset failed to e\nend try\n"
        "delay 1\n"
        f"{counts}set countsAfter to (n as text) & \" \" & (s as text)\n"
        f'save presentation "{name}"\n'
        "delay 1\n"
        f'close presentation "{name}" saving no\n'
        'return countsBefore & "|" & countsAfter & "|" & failed'
    ), timeout=180, output=deck)
    settled(deck)
    before, after, failed = (result.split("|") + ["", ""])[:3]
    (n0, s0), (n1, s1) = before.split(), after.split()
    kept = os.path.join(out, "pastes", f"{case}--{file_name(type_name)}.pptx")
    shutil.move(deck, kept)
    record = {
        "case": case,
        "type": type_name,
        "slides_added": int(n1) - int(n0),
        "shapes_added": int(s1) - int(s0),
        "error": failed,
        "deck": os.path.relpath(kept, out),
    }
    with open(os.path.join(out, "pastes.jsonl"), "a") as f:
        f.write(json.dumps(record, ensure_ascii=False) + "\n")
    print(json.dumps(record, ensure_ascii=False), flush=True)


def paste_cases(job, out):
    os.makedirs(os.path.join(out, "pastes"), exist_ok=True)
    done = set()
    path = os.path.join(out, "pastes.jsonl")
    if os.path.exists(path):
        for line in open(path):
            r = json.loads(line)
            done.add((r["case"], r["type"]))
    for index, (case, type_name) in enumerate(paste_plan(out)):
        if (case, type_name) in done:
            continue
        with powerpoint.locked(), powerpoint.Session() as session:
            powerpoint.launch()
            paste_one(job, out, case, type_name, index, session)


def main():
    global OUT_TOOLS
    job, out = sys.argv[1], sys.argv[2]
    steps = sys.argv[3:] or ["copy", "paste"]
    OUT_TOOLS = os.path.join(out, "tools")
    saved = os.path.join(out, "saved-clipboard")
    if os.path.isdir(saved):
        shutil.rmtree(saved)
    os.makedirs(saved)
    tool("save", saved)
    try:
        if "copy" in steps:
            with powerpoint.locked(), powerpoint.Session() as session:
                powerpoint.launch()
                copy_cases(job, out, session)
        if "paste" in steps:
            paste_cases(job, out)
    finally:
        tool("restore", saved)


OUT_TOOLS = ""

if __name__ == "__main__":
    main()
