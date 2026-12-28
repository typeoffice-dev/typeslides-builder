"""The copies of decks a reading opens in the PowerPoint that runs, one at a time.

Copies(ppt, name) makes a folder of its own for them. open() gives the name of the presentation;
it raises Declined when PowerPoint stopped at a prompt, which is declined, and Stopped when the deck
neither opened nor a prompt came, or PowerPoint is not clear any more: nothing else may be opened
then. The front application is put back when PowerPoint came in front of it. remove() deletes the
folder once PowerPoint has let go of every deck in it, and names it otherwise.
"""

import os
import re
import shutil
import subprocess
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "lib"))

import powerpoint  # noqa: E402

CONTAINER = Path.home() / "Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint"
APP = "Microsoft PowerPoint"


class Declined(Exception):
    """PowerPoint offered to repair the deck, which was declined."""


class Stopped(Exception):
    """PowerPoint cannot take another deck now."""


def front():
    status, name = powerpoint.osascript(
        'tell application "System Events" to return name of first process whose frontmost is true')
    return name if status == 0 else ""


class Copies:
    def __init__(self, ppt, name):
        # Already held where a session or a script called hold_lock() first.
        powerpoint.hold_lock()
        self.ppt = ppt
        self.folder = CONTAINER / f"{name}-{os.getpid()}"
        self.folder.mkdir(parents=True)
        self.front = front()

    def behind(self):
        """Puts the application that was in front back when PowerPoint came in front of it."""
        if self.front and self.front != APP and front() == APP:
            powerpoint.osascript(
                'on run argv\ntell application "System Events"\n'
                f'if frontmost of process "{APP}" then set frontmost of process (item 1 of argv) to true\n'
                "end tell\nend run", self.front)
            print("PowerPoint came in front;", self.front, "put back", flush=True)

    def decline(self, title):
        """Declines what PowerPoint asks and answers whether it is clear again."""
        subprocess.run(["osascript", str(HERE.parent / "cancel-dialog.applescript"), title], capture_output=True,
                       timeout=90, check=False)
        return self.clear()

    def clear(self):
        reason = powerpoint.blocked(self.ppt.decks)
        if reason and not reason.startswith("a presentation named"):
            print("PowerPoint is not clear:", reason, flush=True)
            return False
        return True

    def open(self, deck, name=None):
        copy = self.folder / (name or Path(deck).name)
        shutil.copyfile(deck, copy)
        self.ppt.watch(copy.name)
        self.ppt.osascript(f'on run argv\ntell application "{APP}"\nignoring application responses\n'
                           "open (POSIX file (item 1 of argv))\nend ignoring\nend tell\nend run", str(copy))
        deadline = time.monotonic() + 90
        while time.monotonic() < deadline:
            time.sleep(1)
            for opened in powerpoint.presentations() or []:
                if powerpoint.names_deck(opened, copy.name):
                    self.behind()
                    return opened
            if powerpoint.dialog([copy.name]):
                if not self.decline(copy.stem):
                    raise Stopped(f"the prompt over {copy.name} could not be declined")
                self.behind()
                raise Declined(copy.name)
        # It may still open: it is watched for a minute more and closed when it does.
        powerpoint.close_left(list(self.ppt.decks), quiet=60)
        raise Stopped(f"{copy.name} did not open in 90 s")

    def told(self, name, body, timeout=60, output=None):
        """Runs `body` with `p` the presentation called `name` and `o` its print options."""
        return self.ppt.osascript(
            f'on run argv\ntell application "{APP}"\nwith timeout of {int(timeout) - 5} seconds\n'
            "set p to presentation (item 1 of argv)\nset o to print options of p\n"
            f"{body}\nend timeout\nend tell\nend run", name, timeout=timeout, output=output)

    def close(self):
        """Closes the decks open; raises Stopped when one stays."""
        if not self.ppt.close():
            raise Stopped("a deck did not close")
        self.behind()

    def remove(self):
        pid = powerpoint.powerpoint_pid()
        held = "" if pid is None else subprocess.run(["lsof", "-p", str(pid), "-Fn"], capture_output=True, text=True,
                                                     check=False).stdout
        names = powerpoint.presentations()
        own = [p.name for p in self.folder.iterdir()]
        if str(self.folder) in held or names is None or any(powerpoint.names_any(n, own) for n in names):
            print("kept, PowerPoint may still hold it:", self.folder, flush=True)
            return
        shutil.rmtree(self.folder)


READ = ["output type", "print color type", "fit to page", "frame slides", "print hidden slides", "range type",
        "number of copies", "collate", "print fonts as graphics", "active printer"]


def options(copies, name):
    """The print options PowerPoint holds for the presentation called `name`."""
    listed = "\n".join(f'try\nset r to r & "{key}=" & (({key} of q) as text) & linefeed\n'
                       f'on error e\nset r to r & "{key}=? " & e & linefeed\nend try' for key in READ)
    status, said = copies.told(name, f'set q to properties of o\nset r to ""\n{listed}\nreturn r')
    if status != 0:
        raise Stopped(f"the print options of {name} were not read: {said[:200]}")
    read = dict(line.split("=", 1) for line in said.splitlines() if "=" in line)
    # The record names the printer by a code its own dictionary does not list, so asking for
    # "active printer" fails, and the failure holds the record.
    held = re.search(r'«class POaP»:"([^"]*)"', read.get("active printer", ""))
    if held:
        read["active printer"] = held.group(1)
    return read
