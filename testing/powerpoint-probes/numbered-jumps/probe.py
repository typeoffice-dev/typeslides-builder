"""Pastes the numbered-jumps clip into the target deck and saves a copy, under the PowerPoint
lock, then reads where each pasted slide jump goes.

    python3 -I probe.py <job> <out>

<job> is inside PowerPoint's container and holds what make.py wrote; <out> receives
`tools/pasteboard` (../clipboard/pasteboard.swift), the saved copy `pasted.pptx` and
`readings.json`: per case, the action and relationship target PowerPoint wrote for its run.
The person's clipboard is saved first and restored last, whatever happens.
"""

import json
import os
import re
import shutil
import subprocess
import sys
import time
import zipfile

HERE = os.path.dirname(os.path.abspath(__file__))
PROBES = os.path.dirname(HERE)
sys.path.insert(0, os.path.join(PROBES, "lib"))
import powerpoint  # noqa: E402

GVML = "com.microsoft.Art--GVML-ClipFormat"


def tool(out, *args):
    r = subprocess.run([os.path.join(out, "tools", "pasteboard"), *args], capture_output=True, text=True)
    if r.returncode != 0:
        raise RuntimeError(f"pasteboard {args[0]}: {r.stderr.strip()}")
    return r.stdout


def osa(session, script, timeout=120, output=None):
    r = session.run(["osascript", "-e", script], timeout=timeout, output=output)
    if r.returncode != 0:
        raise RuntimeError(r.stderr.strip())
    return r.stdout.strip()


def settled(path):
    """Waits until `path` exists and its size holds across two reads (a save can return before
    the file is written)."""
    last = -1
    for _ in range(60):
        if os.path.exists(path):
            size = os.path.getsize(path)
            if size > 0 and size == last:
                return
            last = size
        time.sleep(0.5)
    raise RuntimeError(f"{path} never settled")


def paste(job, session):
    name = "target.pptx"
    deck = os.path.join(job, name)
    copy = os.path.join(job, "pasted.pptx")
    session.refuse_if_blocked(name, "pasted.pptx")
    session.watch(name)
    session.watch("pasted.pptx")
    view = f'view of document window 1 of presentation "{name}"'
    answer = osa(session, (
        'tell application "Microsoft PowerPoint"\nwith timeout of 60 seconds\n'
        f'open POSIX file "{deck}"\n'
        f'repeat 40 times\nif "{name}" is in (name of every presentation) then exit repeat\ndelay 0.5\nend repeat\n'
        f"go to slide {view} number 1\n"
        "set failed to \"\"\n"
        f"try\npaste object {view}\non error e\nset failed to e\nend try\n"
        "delay 1\n"
        f'set shapesAfter to count of shapes of slide 1 of presentation "{name}"\n'
        f'save presentation "{name}" in POSIX file "{copy}" as save as Open XML presentation\n'
        "delay 1\n"
        'if "pasted.pptx" is in (name of every presentation) then close presentation "pasted.pptx" saving no\n'
        f'if "{name}" is in (name of every presentation) then close presentation "{name}" saving no\n'
        'return (shapesAfter as text) & "|" & failed\n'
        "end timeout\nend tell"
    ), timeout=180, output=copy)
    settled(copy)
    print("shapes after the paste | paste error:", answer, flush=True)
    return copy


def read(copy, cases):
    z = zipfile.ZipFile(copy)
    slide = z.read("ppt/slides/slide1.xml").decode()
    rels = z.read("ppt/slides/_rels/slide1.xml.rels").decode()
    targets = dict(re.findall(r'<Relationship Id="([^"]+)"[^>]*Target="([^"]+)"', rels))
    targets.update({i: t for t, i in re.findall(r'<Relationship[^>]*Target="([^"]+)"[^>]*Id="([^"]+)"', rels)})
    presentation = z.read("ppt/presentation.xml").decode()
    out = {}
    for run in re.findall(r"<a:r>.*?</a:r>", slide, re.S):
        text = re.search(r"<a:t>([^<]*)</a:t>", run)
        link = re.search(r"<a:hlinkClick\b[^>]*>", run)
        if not text or text.group(1) not in cases:
            continue
        tag = link.group(0) if link else ""
        rid = re.search(r'r:id="([^"]*)"', tag)
        action = re.search(r'action="([^"]*)"', tag)
        rid = rid.group(1) if rid else None
        out[text.group(1)] = {
            "written": cases[text.group(1)],
            "action": action.group(1).replace("&amp;", "&") if action else None,
            "r:id": rid,
            "target": targets.get(rid) if rid else None,
        }
    return {"cases": out, "sldIdLst": re.search(r"<p:sldIdLst>.*?</p:sldIdLst>", presentation, re.S).group(0)}


def main():
    job, out = sys.argv[1], sys.argv[2]
    os.makedirs(os.path.join(out, "tools"), exist_ok=True)
    subprocess.run(["swiftc", "-O", "-o", os.path.join(out, "tools", "pasteboard"),
                    os.path.join(PROBES, "clipboard", "pasteboard.swift")], check=True)
    cases = json.load(open(os.path.join(job, "cases.json")))
    saved = os.path.join(out, "saved-clipboard")
    if os.path.isdir(saved):
        shutil.rmtree(saved)
    os.makedirs(saved)
    tool(out, "save", saved)
    try:
        tool(out, "write", GVML, sys.argv[3] if len(sys.argv) > 3 else os.path.join(job, "clip.zip"))
        with powerpoint.locked(), powerpoint.Session() as session:
            powerpoint.launch()
            copy = paste(job, session)
    finally:
        tool(out, "restore", saved)
    shutil.copyfile(copy, os.path.join(out, "pasted.pptx"))
    readings = read(copy, cases)
    with open(os.path.join(out, "readings.json"), "w") as f:
        json.dump(readings, f, indent=1)
    for case, r in readings["cases"].items():
        print(case, r["written"], "->", r["action"], r["target"])


main()
