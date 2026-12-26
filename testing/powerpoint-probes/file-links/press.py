"""Presses each file link of files.pptx (make_deck.py) in PowerPoint's slide show and prints one
JSON line per kind: the dialogs PowerPoint shows right after the press, and the windows of other
applications that opened the probe's file.

Usage: python3 -I press.py <job-dir> <mouse-tool> [<kind>...] (every kind when none is named). Run by run.sh under the PowerPoint lock. Brings
PowerPoint to the front for the presses and hides it after. Every PowerPoint dialog the press
brings up is answered with the button that opens and runs nothing (아니요, 취소, 사용 안 함),
never with Return; a dialog of another application about the file (no application to open it) is
answered with its 취소. A window another application opened for a probe file is closed by its
close button.
"""

import json
import os
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "lib"))
sys.path.insert(0, os.path.join(HERE, "..", "show-links"))

import drive  # noqa: E402  (../show-links/drive.py: the show and its dialogs)
import powerpoint  # noqa: E402
from drive import Show, dialogs, osa, ppt  # noqa: E402

DECK = "files.pptx"
# The show helpers address the deck by this name.
drive.DECK = DECK
# Applications a probe file may open in, by the process name System Events gives them.
VIEWERS = ["Preview", "TextEdit", "Safari", "Google Chrome", "Microsoft Word", "Pages", "QuickTime Player"]


def emit(item, **values):
    print(json.dumps({"item": item, **values}, ensure_ascii=False), flush=True)


def answer(seen):
    """Presses the button of PowerPoint's dialog that opens and runs nothing; never 예 or 열기."""
    if not any("AXDialog" in line for line in seen):
        return ""
    return osa(
        'tell application "System Events" to tell process "Microsoft PowerPoint"\n'
        "repeat with w in windows\nif subrole of w is \"AXDialog\" then\n"
        "repeat with b in buttons of w\n"
        "set n to name of b as text\n"
        'if n starts with "아니요" or n starts with "취소" or n starts with "사용 안 함" or n is "Cancel" or n is "No" then\n'
        "click b\nreturn n\nend if\nend repeat\nend if\nend repeat\nend tell\nreturn \"\""
    )


def opened():
    """Each running viewer's windows whose title names a probe file."""
    out = {}
    for app in VIEWERS:
        if subprocess.run(["pgrep", "-x", app], capture_output=True).returncode != 0:
            continue
        try:
            names = osa(f'tell application "System Events" to tell process "{app}" to return name of every window')
        except RuntimeError:
            continue
        hits = [n.strip() for n in names.split(",") if "typeslides-probe" in n]
        if hits:
            out[app] = hits
    return out


def foreign_prompts():
    """Dialogs of the system's launch agent (no application to open a file), with their buttons."""
    try:
        return osa(
            'set r to ""\ntell application "System Events"\n'
            'repeat with p in (every process whose name is "CoreServicesUIAgent")\n'
            "repeat with w in windows of p\n"
            "set r to r & ((value of every static text of w) as text) & \" | \" & ((name of every button of w) as text) & linefeed\n"
            "end repeat\nend repeat\nend tell\nreturn r"
        )
    except RuntimeError:
        return ""


def close_opened(found):
    """Closes each window a viewer opened for a probe file by its close button (a browser window
    the probe's page opened in holds that page alone)."""
    for app, names in found.items():
        for name in names:
            osa(f'tell application "System Events" to tell process "{app}"\n'
                f'if exists window "{name}" then click (first button of window "{name}" whose subrole is '
                '"AXCloseButton")\nend tell', timeout=30)


def main():
    job, mouse = sys.argv[1], sys.argv[2]
    boxes = json.load(open(os.path.join(job, "buttons.json")))
    if len(sys.argv) > 3:
        boxes = {k: v for k, v in boxes.items() if k in sys.argv[3:]}
    ppt(f'open POSIX file "{os.path.join(job, DECK)}"')
    for _ in range(60):
        if DECK in ppt("return name of every presentation"):
            break
        time.sleep(1)
    show = Show(mouse)
    try:
        osa('tell application "Microsoft PowerPoint" to activate')
        for kind, (x, y, w, h) in boxes.items():
            before = opened()
            show.start()
            show.click_pt(x + w / 2, y + h / 2)
            time.sleep(1.5)
            seen = dialogs()
            time.sleep(1.5)
            agent = foreign_prompts()
            answered = answer(seen)
            time.sleep(1.5)
            if agent.strip():
                osa('tell application "System Events" to tell process "CoreServicesUIAgent"\n'
                    'repeat with w in windows\nrepeat with b in buttons of w\n'
                    'if (name of b as text) starts with "취소" or (name of b as text) is "Cancel" then click b\n'
                    'end repeat\nend repeat\nend tell', timeout=30)
            now = opened()
            new = {app: [n for n in names if n not in before.get(app, [])] for app, names in now.items()}
            new = {app: names for app, names in new.items() if names}
            emit(kind, dialogs=[d for d in seen if "AXDialog" in d], answered=answered, agent=agent.strip(),
                 opened=new, after=dialogs())
            show.end()
            close_opened(new)
            osa('tell application "Microsoft PowerPoint" to activate')
            time.sleep(1)
    finally:
        show.end()
        try:
            ppt(f'close presentation "{DECK}" saving no')
        except RuntimeError as e:
            emit("close failed", error=str(e))
        osa('tell application "System Events" to set visible of process "Microsoft PowerPoint" to false')


if __name__ == "__main__":
    powerpoint.hold_lock()

    def reading():
        with powerpoint.Session() as session:
            session.watch(DECK)
            main()

    powerpoint.undisturbed(reading)
