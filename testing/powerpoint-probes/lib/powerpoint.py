"""The PowerPoint lock and the cleanup shared by every script under testing/ that drives
PowerPoint (testing/powerpoint-probes/check_lock.py fails on one that does not use it).

Agents share one PowerPoint, so every script that drives it holds the machine-wide lock
`/tmp/typeoffice-powerpoint.lock` (`$TYPESLIDES_POWERPOINT_LOCK` overrides it) for as long as it has a
deck open, and leaves no deck of its own behind on any way out. The lock is a flock(2) lock, the
one lockf(1) takes; it is not reentrant, so a script started under a holder must not take it
again. A holder therefore names itself in `$TYPESLIDES_POWERPOINT_LOCK_HOLDER` ("<pid>:<label>"), and
the lock counts as held when that pid is this process or one of its ancestors and alive, or when
an ancestor process is a `lockf` on the lock file.

Python scripts import this module (`hold_lock()` at the start re-runs the script under lockf;
`locked()` holds the lock for a block; `Session` closes the decks it watched on every way out).
Shell scripts source `powerpoint.sh`, which calls this file's command line:

    python3 -I powerpoint.py held | pid | launch
    python3 -I powerpoint.py blocked [DECK...]       # prints BLOCKED: <reason>, exits 3
    python3 -I powerpoint.py dialog [--exclude DECK]...
    python3 -I powerpoint.py close [--closed-log FILE] [--quiet S] DECK...   # exits 4 when stuck
    python3 -I powerpoint.py wait-pending [--output FILE] [--limit S] DECK...
    python3 -I powerpoint.py escape | screen
    python3 -I powerpoint.py tool SOURCE OUT         # an input tool built with events.swift
    python3 -I powerpoint.py keep-awake              # until it is ended or somebody is at the machine

A DECK is a presentation's file name (`case.pptx`); it also names PowerPoint's repaired copy,
titled `<deck>  -  복구됨`. A tool that posts pointer or key events is built by `tool`, run by
`post()` and posts nothing while PowerPoint is not in front (events.swift); a reading ended by that is
read again (`undisturbed()`). PowerPoint's pid is looked up whenever it is needed and never kept,
since PowerPoint is relaunched now and then. Nothing here sends PowerPoint an AppleEvent while it
is not running: an AppleEvent launches it in front of the person's work.
"""

import argparse
import fcntl
import json
import os
import re
import shutil
import signal
import subprocess
import sys
import tempfile
import time
from pathlib import Path

APP = "Microsoft PowerPoint"
LOCK = os.environ.get("TYPESLIDES_POWERPOINT_LOCK") or "/tmp/typeoffice-powerpoint.lock"
MARKER = "TYPESLIDES_POWERPOINT_LOCK_HOLDER"
# How long a script waits for the lock before it gives up, in seconds.
WAIT = int(os.environ.get("TYPESLIDES_POWERPOINT_LOCK_WAIT") or "1800")
HERE = Path(__file__).resolve().parent
PROBES = HERE.parent
REPO = PROBES.parents[1]
SCREEN = REPO / "target" / "probes" / "screen-windows"
HIDDEN_MODAL = PROBES / "hidden-modal.applescript"
# Escape's key code; the only key posted to a prompt (Return would pick its default button).
KEY_ESCAPE = 53


# ---- the lock ---------------------------------------------------------------------------------


def _process(pid: int) -> tuple[int, str] | None:
    """The parent pid and command line of `pid`, or None when it is gone."""
    r = subprocess.run(["ps", "-o", "ppid=,command=", "-p", str(pid)],
                       capture_output=True, text=True, check=False)
    line = r.stdout.strip()
    if r.returncode != 0 or not line:
        return None
    ppid, _, command = line.partition(" ")
    try:
        return int(ppid), command.strip()
    except ValueError:
        return None


def ancestry(pid: int | None = None) -> list[tuple[int, str]]:
    """`pid` (this process by default) and its ancestors, nearest first, with their command lines."""
    out = []
    current = os.getpid() if pid is None else pid
    while current > 1 and len(out) < 64:
        found = _process(current)
        if found is None:
            break
        out.append((current, found[1]))
        current = found[0]
    return out


def locks_file(command: str, lock: str = LOCK) -> bool:
    """Whether `command` is a lockf(1) run on `lock`."""
    words = command.split()
    return bool(words) and os.path.basename(words[0]) == "lockf" and lock in words


def marker_holds(value: str, chain: list[tuple[int, str]]) -> bool:
    """Whether the marker `value` ("<pid>:<label>") names a process of `chain`."""
    pid, _, _ = value.partition(":")
    return pid.isdigit() and any(int(pid) == p for p, _ in chain)


def lock_held() -> bool:
    """Whether this process runs under a holder of the lock."""
    chain = ancestry()
    if marker_holds(os.environ.get(MARKER, ""), chain):
        return True
    return any(locks_file(command) for _, command in chain[1:])


def _label() -> str:
    return os.path.abspath(sys.argv[0]) if sys.argv and sys.argv[0] else "python"


def hold_lock() -> None:
    """Re-runs this script under lockf on the lock unless the lock is already held: call it first
    thing, before anything is written or opened. Gives up after `WAIT` seconds (lockf exits 75)."""
    if lock_held():
        return
    os.environ[MARKER] = f"{os.getpid()}:{_label()}"
    argv = ["lockf", "-k", "-t", str(WAIT), LOCK, sys.executable, *sys.orig_argv[1:]]
    sys.stdout.flush()
    sys.stderr.flush()
    os.execvp("lockf", argv)


class locked:
    """Holds the lock for a block (`with locked():`), unless it is already held. Processes started
    inside the block see the marker and do not take the lock again."""

    def __init__(self, wait: int = WAIT):
        self.wait = wait
        self.fd: int | None = None
        self.saved: str | None = None

    def __enter__(self):
        if lock_held():
            return self
        fd = os.open(LOCK, os.O_RDWR | os.O_CREAT, 0o666)
        deadline = time.monotonic() + self.wait
        while True:
            try:
                fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
                break
            except BlockingIOError:
                if time.monotonic() > deadline:
                    os.close(fd)
                    raise TimeoutError(f"{LOCK} was not free within {self.wait} s") from None
                time.sleep(1)
        self.fd = fd
        self.saved = os.environ.get(MARKER)
        os.environ[MARKER] = f"{os.getpid()}:{_label()}"
        return self

    def __exit__(self, *exc):
        if self.fd is None:
            return False
        if self.saved is None:
            os.environ.pop(MARKER, None)
        else:
            os.environ[MARKER] = self.saved
        fcntl.flock(self.fd, fcntl.LOCK_UN)
        os.close(self.fd)
        self.fd = None
        return False


def run_locked(argv: list[str], timeout: float | None = None, **kwargs) -> subprocess.CompletedProcess:
    """Runs `argv` under the lock (taken for this one command unless already held)."""
    with locked():
        return subprocess.run(argv, timeout=timeout, check=False, **kwargs)


# ---- PowerPoint -------------------------------------------------------------------------------


def powerpoint_pid() -> int | None:
    """PowerPoint's pid now, or None when it is not running."""
    r = subprocess.run(["pgrep", "-x", APP], capture_output=True, text=True, check=False)
    pids = [int(p) for p in r.stdout.split() if p.isdigit()]
    return max(pids) if pids else None


def running() -> bool:
    return powerpoint_pid() is not None


def osascript(script: str, *args: str, timeout: float = 30, language: str | None = None) -> tuple[int, str]:
    """Runs one AppleScript (`-e`); returns its status and its output, stderr included. A run
    still going after `timeout` seconds is killed and reads as status 124."""
    argv = ["osascript", *(["-l", language] if language else []), "-e", script, *args]
    try:
        r = subprocess.run(argv, capture_output=True, text=True, timeout=timeout, check=False)
    except subprocess.TimeoutExpired:
        return 124, ""
    return r.returncode, (r.stdout + r.stderr).strip()


def timed_out(output: str) -> bool:
    """Whether an osascript run's output reports an AppleEvent timeout."""
    return "-1712" in output


def names_deck(name: str, deck: str) -> bool:
    """Whether a presentation or window called `name` is `deck` (a file name) or PowerPoint's
    repaired copy of it (`<deck>  -  복구됨`): the name itself, without its extension, or either
    followed by white space. Another deck whose name only starts the same way does not match."""
    name = name.strip()
    stem = os.path.splitext(deck)[0]
    for own in (deck, stem):
        if name == own or (name.startswith(own) and name[len(own):len(own) + 1].isspace()):
            return True
    return False


def names_any(name: str, decks: list[str]) -> bool:
    return any(names_deck(name, d) for d in decks)


def presentations(timeout: float = 15) -> list[str] | None:
    """The names of PowerPoint's presentations; [] when it is not running, None when it does not
    answer within `timeout` seconds."""
    if not running():
        return []
    status, out = osascript(
        f'tell application "{APP}"\nwith timeout of {int(timeout)} seconds\n'
        # With none open PowerPoint answers a missing value for the names, whose text reads as a name.
        'if (count of presentations) is 0 then return ""\n'
        "set AppleScript's text item delimiters to linefeed\n"
        "return (name of every presentation) as text\nend timeout\nend tell",
        timeout=timeout + 5,
    )
    if status != 0:
        return None
    return [n for n in out.splitlines() if n.strip()]


def windows() -> list[str] | None:
    """The titles of PowerPoint's windows as accessibility lists them; None when System Events
    does not answer."""
    if not running():
        return []
    status, out = osascript(
        f'tell application "System Events" to tell process "{APP}"\n'
        'set r to ""\nrepeat with w in windows\ntry\nset r to r & (name of w as text) & linefeed\n'
        "end try\nend repeat\nreturn r\nend tell",
        timeout=20,
    )
    if status != 0:
        return None
    return [n for n in out.splitlines() if n.strip()]


def screen_windows() -> str:
    """PowerPoint's on-screen windows (../screen-windows.swift), which still hold a prompt
    accessibility does not list; built on first use."""
    if not SCREEN.exists():
        SCREEN.parent.mkdir(parents=True, exist_ok=True)
        subprocess.run(["swiftc", "-O", "-o", str(SCREEN), str(PROBES / "screen-windows.swift")],
                       capture_output=True, check=False)
    if not SCREEN.exists():
        return ""
    r = subprocess.run([str(SCREEN)], capture_output=True, text=True, check=False)
    return r.stdout.strip()


class Disturbed(Exception):
    """A tool posted nothing more because PowerPoint was not in front, or not on top at the point
    (events.swift): what is being read has been disturbed and is read again, never carried on."""


def tool(source: str, out: str) -> str:
    """The input tool `source` built into `out` together with events.swift, unless `out` is newer
    than both; answers `out`."""
    parts = [Path(source), Path(__file__).resolve().parent / "events.swift"]
    if os.path.exists(out) and all(os.path.getmtime(out) > part.stat().st_mtime for part in parts):
        return out
    os.makedirs(os.path.dirname(os.path.abspath(out)), exist_ok=True)
    with tempfile.TemporaryDirectory() as work:
        # Statements outside a function are taken only from a file of this name.
        entry = os.path.join(work, "main.swift")
        shutil.copy(source, entry)
        subprocess.run(["swiftc", "-O", "-o", os.path.abspath(out), entry, str(parts[1])], check=True)
    return out


def post(command: list[str], timeout: float = 60) -> str:
    """Runs an input tool and answers what it printed; raises Disturbed where it refused to post."""
    r = subprocess.run([str(word) for word in command], capture_output=True, text=True, timeout=timeout, check=False)
    if r.returncode == 3:
        raise Disturbed(r.stderr.strip())
    if r.returncode != 0:
        raise RuntimeError(f"{' '.join(map(str, command[1:]))}: {r.stderr.strip()}")
    return r.stdout


def undisturbed(reading, times: int = 3, rest: float = 20, within: float = 600):
    """Runs `reading`, which leaves nothing open on its way out, from its start again when it was
    disturbed: `times` times at most, and not once `within` s have passed since the first start.
    Answers what it answered."""
    begun = time.monotonic()
    for left in reversed(range(times)):
        try:
            return reading()
        except Disturbed as error:
            again = left > 0 and time.monotonic() - begun < within
            print(json.dumps({"disturbed": str(error), "read_again": again}, ensure_ascii=False), flush=True)
            if not again:
                raise
        time.sleep(rest)


def launch() -> bool:
    """Starts PowerPoint hidden and without activating it when it is not running, and waits up to
    90 s for it to answer about its presentations, which it does later than about its version."""
    if running():
        return True
    subprocess.run(["open", "-g", "-j", "-a", APP], check=False)
    for _ in range(90):
        status, _ = osascript(
            f'if application "{APP}" is running then\n'
            f'tell application "{APP}" to return count of presentations\n'
            'end if\nerror "not running" number 1',
            timeout=20,
        )
        if status == 0:
            return True
        time.sleep(1)
    return False


def dialog(exclude: list[str] = ()) -> str:
    """A dialog PowerPoint shows: its text; EMBEDDED for a text-less dialog (the repair prompt
    drawn inside a document window) or a prompt only the on-screen window list holds;
    UNREADABLE when System Events does not answer; "" for none. A PowerPoint started hidden lists
    each document window as a text-less dialog titled with its deck, so one titled with a deck of
    `exclude` is not taken for a prompt."""
    if not running():
        return ""
    status, out = osascript(
        f'tell application "System Events" to tell process "{APP}"\n'
        'set r to ""\nrepeat with w in windows\ntry\nif subrole of w is "AXDialog" then\n'
        "set t to (value of every static text of w) as text\n"
        'set r to r & (name of w as text) & tab & t & linefeed\nend if\nend try\nend repeat\n'
        "return r\nend tell",
        timeout=20,
    )
    if status != 0:
        return "UNREADABLE"
    for line in out.splitlines():
        title, _, text = line.partition("\t")
        if text.strip():
            return text.strip()
        if not names_any(title, list(exclude)):
            return "EMBEDDED"
    if screen_windows() and windows() == []:
        return "EMBEDDED"
    return ""


def blocked(decks: list[str] = ()) -> str:
    """Why PowerPoint cannot take `decks` (file names or paths) now: a path no file stands at
    (PowerPoint answers such an open with an alert that holds back every later open), a dialog
    already up, modal with no dialog listed (../hidden-modal.applescript), or a presentation of
    one of `decks` already open (it would be taken for the deck about to open, and it is not this
    script's to close); "" when it can."""
    absent = [deck for deck in decks if os.path.dirname(deck) and not os.path.isfile(deck)]
    if absent:
        return f"no file at {', '.join(absent)}"
    decks = [os.path.basename(deck) for deck in decks]
    seen = dialog(decks)
    if seen == "UNREADABLE":
        return "System Events did not answer about PowerPoint's windows"
    if seen == "EMBEDDED":
        return "a dialog without text (a prompt inside a document window) was already up"
    if seen:
        return f"a dialog was already up: {seen}"
    if running():
        try:
            r = subprocess.run(["osascript", str(HIDDEN_MODAL)], capture_output=True, text=True,
                               timeout=60, check=False)
            modal = r.stdout.strip()
        except subprocess.TimeoutExpired:
            modal = "the modal check did not answer"
        if modal:
            return f"PowerPoint is modal with no dialog listed ({modal})"
        names = presentations()
        if names is None:
            return "PowerPoint does not answer about its presentations"
        for name in names:
            if names_any(name, decks):
                return f"a presentation named {name} is already open"
    return ""


def close_presentation(name: str) -> bool:
    status, _ = osascript(
        f'on run argv\ntell application "{APP}"\nwith timeout of 15 seconds\n'
        "close (every presentation whose name is (item 1 of argv)) saving no\n"
        "end timeout\nend tell\nend run",
        name,
        timeout=25,
    )
    return status == 0


def close_left(decks: list[str], quiet: int = 10, limit: float = 300, closed_log: str | None = None) -> bool:
    """Closes every presentation of `decks` without saving, the repaired copies among them, and
    watches PowerPoint's presentations and windows until none has named a deck for `quiet`
    looks in a row, a second apart (a repaired copy can open seconds after its prompt is gone).
    A look PowerPoint does not answer (it was busy for minutes after a movie export) neither
    counts nor starts the count again. Returns False when one is still there after `limit`
    seconds. Each name closed is appended to `closed_log`."""
    decks = [d for d in decks if d]
    if not decks:
        return True
    calm = 0
    deadline = time.monotonic() + limit
    while time.monotonic() < deadline:
        found = 0
        names = presentations()
        if names is not None:
            for name in names:
                if names_any(name, decks):
                    found += 1
                    if close_presentation(name) and closed_log:
                        with open(closed_log, "a", encoding="utf-8") as f:
                            f.write(name + "\n")
        titles = windows()
        found += sum(1 for t in titles or [] if names_any(t, decks))
        if found > 0:
            calm = 0
        elif names is not None and titles is not None:
            calm += 1
            if calm >= quiet:
                return True
        time.sleep(1)
    return False


def idle_seconds() -> float:
    """How long nobody has used the machine's keyboard or pointer; 0 when it does not say."""
    r = subprocess.run(["ioreg", "-c", "IOHIDSystem", "-r", "-d", "4"], capture_output=True, text=True, check=False)
    found = re.search(r'"HIDIdleTime" = (\d+)', r.stdout)
    return int(found.group(1)) / 1e9 if found else 0.0


def _visible(on: bool) -> bool:
    if not running():
        return False
    status, _ = osascript(
        f'tell application "System Events" to set visible of process "{APP}" to {"true" if on else "false"}',
        timeout=20,
    )
    return status == 0


def keep_awake(idle: float = 20, every: float = 2.5) -> None:
    """Keeps PowerPoint at its usual speed until this process is ended or somebody is at the machine.

    macOS runs PowerPoint in the background at the lowest scheduling priority (4), and on a machine
    whose processors are all busy a movie export then stands still. Asking for its process to be
    visible, visible already or not, raises it for about 4 s (macOS 26.6), so it is asked again every
    `every` seconds while the keyboard and the pointer have rested for `idle` seconds. PowerPoint is
    never activated. Its windows appear on the screen, so the caller holds the screen lock; they are
    hidden at the end."""
    def stop(signum, _frame):
        raise SystemExit(128 + signum)

    signal.signal(signal.SIGTERM, stop)
    try:
        while idle_seconds() >= idle and _visible(True):
            time.sleep(every)
    finally:
        _visible(False)


def _size(path: str) -> int:
    try:
        return os.path.getsize(path)
    except OSError:
        return 0


def wait_pending(decks: list[str], output: str | None = None, limit: float = 600) -> bool:
    """After an AppleEvent that timed out (-1712) or a run that was stopped, waits for the
    operation PowerPoint is still running on `decks`: until the decks' presentations are closed,
    or `output` (the file the operation writes) is not empty and holds its size across two looks
    3 s apart, or, without `output`, PowerPoint answers again. An operation that writes its
    output only at its end (a movie export took up to 263 s) is waited for while its deck is
    open, however long the output stays empty. Returns False when `limit` seconds pass first;
    the caller closes the decks either way."""
    deadline = time.monotonic() + limit
    last = -1
    while time.monotonic() < deadline:
        if not running():
            return True
        names = presentations(timeout=5)
        if output:
            size = _size(output)
            if size > 0 and size == last:
                return True
            last = size
        if names is not None:
            if not any(names_any(n, decks) for n in names):
                return True
            if not output:
                return True
        time.sleep(3)
    return False


def escape() -> bool:
    """Posts Escape to PowerPoint's process alone (it is not brought to the front); the pid is the
    one PowerPoint has now."""
    pid = powerpoint_pid()
    if pid is None:
        return False
    status, _ = osascript(
        'ObjC.import("CoreGraphics"); function run(argv) { var pid = parseInt(argv[0]); '
        f"[true, false].forEach(function (down) {{ $.CGEventPostToPid(pid, $.CGEventCreateKeyboardEvent(null, {KEY_ESCAPE}, down)); delay(0.03); }}); }}",
        str(pid),
        language="JavaScript",
        timeout=20,
    )
    return status == 0


# ---- a session --------------------------------------------------------------------------------


class Session:
    """The decks a script opens, closed on every way out (`with Session() as ppt:`): at the end of
    the block, on an exception and on SIGTERM. A run that timed out first waits for PowerPoint's
    pending operation. A deck still there at the end prints STUCK and ends the script with
    status 4."""

    def __init__(self):
        self.decks: list[str] = []
        self.pending = False
        self.pending_output: str | None = None
        self._old_term = None

    def watch(self, deck: str) -> None:
        name = os.path.basename(deck)
        if name not in self.decks:
            self.decks.append(name)

    def refuse_if_blocked(self, *decks: str) -> None:
        """Ends the script with BLOCKED (status 3) when PowerPoint cannot take `decks` now; call
        it before opening them, with the path of a deck to open and the name alone of one that is
        still to be written."""
        reason = blocked([*self.decks, *decks])
        if reason:
            print(f"BLOCKED: {reason}", flush=True)
            raise SystemExit(3)

    def mark_pending(self, output: str | None = None) -> None:
        self.pending = True
        self.pending_output = output or self.pending_output

    def osascript(self, script: str, *args: str, timeout: float = 120, output: str | None = None,
                  language: str | None = None) -> tuple[int, str]:
        """Runs one AppleScript; a run killed after `timeout` (status 124) or answered with
        -1712 marks the session pending on `output`."""
        status, out = osascript(script, *args, timeout=timeout, language=language)
        if status == 124 or timed_out(out):
            self.mark_pending(output)
        return status, out

    def run(self, argv: list[str], timeout: float = 120, output: str | None = None) -> subprocess.CompletedProcess:
        """Runs `argv` (osascript with a script file, say), its output captured as text. A run
        killed after `timeout` (status 124) or answered with -1712 marks the session pending on
        `output`."""
        try:
            r = subprocess.run(argv, capture_output=True, text=True, timeout=timeout, check=False)
        except subprocess.TimeoutExpired:
            r = subprocess.CompletedProcess(argv, 124, "", f"stopped after {timeout} s")
        if r.returncode == 124 or timed_out(r.stderr):
            self.mark_pending(output)
        return r

    def close(self) -> bool:
        """Waits for a pending operation, closes the watched decks and forgets them."""
        if self.pending:
            wait_pending(self.decks, self.pending_output)
        ok = close_left(self.decks)
        if ok:
            self.decks.clear()
            self.pending = False
            self.pending_output = None
        return ok

    def __enter__(self):
        def stop(signum, _frame):
            raise SystemExit(128 + signum)

        self._old_term = signal.signal(signal.SIGTERM, stop)
        return self

    def __exit__(self, exc_type, exc, tb):
        try:
            ok = self.close()
        finally:
            signal.signal(signal.SIGTERM, self._old_term or signal.SIG_DFL)
        if not ok:
            print(f"STUCK: a window of {', '.join(self.decks)} is still open in PowerPoint", flush=True)
            if exc_type is None:
                raise SystemExit(4)
        return False


# ---- the command line -------------------------------------------------------------------------


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    sub = parser.add_subparsers(dest="command", required=True)
    sub.add_parser("held")
    sub.add_parser("pid")
    sub.add_parser("launch")
    sub.add_parser("escape")
    sub.add_parser("screen")
    sub.add_parser("keep-awake")
    p = sub.add_parser("tool")
    p.add_argument("source")
    p.add_argument("out")
    p = sub.add_parser("blocked")
    p.add_argument("decks", nargs="*")
    p = sub.add_parser("dialog")
    p.add_argument("--exclude", action="append", default=[])
    p = sub.add_parser("close")
    p.add_argument("--closed-log")
    p.add_argument("--quiet", type=int, default=10)
    p.add_argument("decks", nargs="*")
    p = sub.add_parser("wait-pending")
    p.add_argument("--output")
    p.add_argument("--limit", type=float, default=600)
    p.add_argument("decks", nargs="*")
    args = parser.parse_args(argv)
    if args.command == "held":
        return 0 if lock_held() else 1
    if args.command == "pid":
        pid = powerpoint_pid()
        if pid is None:
            return 1
        print(pid)
        return 0
    if args.command == "launch":
        return 0 if launch() else 1
    if args.command == "escape":
        return 0 if escape() else 1
    if args.command == "screen":
        shown = screen_windows()
        if shown:
            print(shown)
        return 0
    if args.command == "tool":
        try:
            tool(args.source, args.out)
        except subprocess.CalledProcessError as error:
            return error.returncode or 1
        return 0
    if args.command == "keep-awake":
        keep_awake()
        return 0
    if args.command == "blocked":
        reason = blocked(args.decks)
        if reason:
            print(f"BLOCKED: {reason}")
            return 3
        return 0
    if args.command == "dialog":
        print(dialog(args.exclude))
        return 0
    if args.command == "close":
        return 0 if close_left(args.decks, quiet=args.quiet, closed_log=args.closed_log) else 4
    if args.command == "wait-pending":
        return 0 if wait_pending(args.decks, args.output, args.limit) else 1
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
