"""Reads the print settings PowerPoint holds for a deck, which says what it takes from the deck's own
`p:prnPr`, and what it writes there for the settings its scripting offers. Nothing is printed.

Usage: python3 -I print_options.py <out dir> <most minutes> <deck.pptx>...
Writes into <out dir> after every step:
- options.json: for each deck, the `print options` PowerPoint reads, or PROMPT when it offered to repair
  the deck (which is declined);
- written.json: the presentation properties of the first deck as PowerPoint saves it after each setting of
  WRITTEN was made in a copy of it, with the saved copies beside it.
What stands in the two files already is not read again, so a run that ended after <most minutes> goes on.
Runs under the PowerPoint lock, on copies in PowerPoint's own folder.
"""

import json
import re
import shutil
import sys
import time
import zipfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from own_decks import Copies, Declined, Stopped, options, powerpoint  # noqa: E402

# What is set, one after another, in a fresh copy each.
WRITTEN = {
    "nothing set": "",
    "print color": "set print color type of o to print color",
    "print black and white": "set print color type of o to print black and white",
    "fit to page": "set fit to page of o to true",
    "frame slides": "set frame slides of o to true",
    "no hidden slides": "set print hidden slides of o to false",
    "hidden slides": "set print hidden slides of o to true",
    "notes pages": "set output type of o to print notes pages",
    "nine slides": "set output type of o to print nine slide handouts",
    "outline": "set output type of o to print outline",
}


def kept(path):
    return json.loads(path.read_text()) if path.exists() else {}


def write(path, value):
    path.write_text(json.dumps(value, indent=1, ensure_ascii=False) + "\n")


def main():
    out, most = Path(sys.argv[1]).resolve(), float(sys.argv[2]) * 60
    decks = [Path(d).resolve() for d in sys.argv[3:]]
    begun = time.monotonic()
    out.mkdir(parents=True, exist_ok=True)
    read, written = kept(out / "options.json"), kept(out / "written.json")
    left = [d for d in decks if d.stem not in read]
    settings = [s for s in WRITTEN if s not in written]
    if not left and not settings:
        print("everything is read")
        return 0
    powerpoint.hold_lock()
    if not powerpoint.launch():
        print("not run: PowerPoint did not start")
        return 5
    with powerpoint.Session() as ppt:
        reason = powerpoint.blocked([d.name for d in decks])
        if reason:
            print("not run:", reason)
            return 3
        copies = Copies(ppt, "print-options")
        try:
            while (left or settings) and time.monotonic() - begun < most:
                if left:
                    deck = left[0]
                    try:
                        read[deck.stem] = options(copies, copies.open(deck))
                    except Declined:
                        read[deck.stem] = "PROMPT"
                    print(deck.stem, read[deck.stem], flush=True)
                    write(out / "options.json", read)
                    left.pop(0)
                else:
                    label = settings[0]
                    number = list(WRITTEN).index(label)
                    saved = copies.folder / f"saved-{number}.pptx"
                    name = copies.open(decks[0], f"set-{number}.pptx")
                    ppt.watch(saved.name)
                    status, said = copies.told(
                        name, f"{WRITTEN[label]}\nsave p in (POSIX file \"{saved}\") as save as Open XML presentation\n"
                        "return \"saved\"", timeout=120, output=str(saved))
                    if status != 0 or not saved.exists():
                        raise Stopped(f"{label} was not saved: {said[:200]}")
                    with zipfile.ZipFile(saved) as z:
                        written[label] = re.sub(r"<\?xml[^>]*>\s*", "", z.read("ppt/presProps.xml").decode())
                    shutil.copyfile(saved, out / saved.name)
                    print(label, written[label][:400], flush=True)
                    write(out / "written.json", written)
                    settings.pop(0)
                copies.close()
        except (Declined, Stopped) as stop:
            print("not run:", len(left), "decks and", len(settings), "settings left:", stop, flush=True)
            return 4
        finally:
            closed = ppt.close()
            if closed:
                copies.remove()
    if left or settings:
        print(f"not finished: {len(left)} decks and {len(settings)} settings left")
        return 6
    return 0


if __name__ == "__main__":
    sys.exit(main())
