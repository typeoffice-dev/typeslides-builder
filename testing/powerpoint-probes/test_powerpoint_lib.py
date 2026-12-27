"""lib/powerpoint.py without PowerPoint: deck names, the lock and its marker. The lock tests use
a lock file of their own, so they never touch the machine-wide one."""

import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

LIB = Path(__file__).resolve().parent / "lib"
SCRATCH = tempfile.TemporaryDirectory()
os.environ["TYPESLIDES_POWERPOINT_LOCK"] = os.path.join(SCRATCH.name, "test.lock")
os.environ.pop("TYPESLIDES_POWERPOINT_LOCK_HOLDER", None)
sys.path.insert(0, str(LIB))
import powerpoint  # noqa: E402


# lockf(1) is the macOS tool the scripts take the lock with.
NEEDS_LOCKF = unittest.skipUnless(shutil.which("lockf"), "lockf(1) is not installed")


def held_in_child(env=None) -> bool:
    r = subprocess.run([sys.executable, "-I", str(LIB / "powerpoint.py"), "held"],
                       env=env or os.environ.copy(), check=False)
    return r.returncode == 0


class Names(unittest.TestCase):
    def test_a_deck_names_itself_and_its_repaired_copy(self):
        for name in ("case.pptx", "case", "case.pptx  -  복구됨", "case  -  복구됨"):
            self.assertTrue(powerpoint.names_deck(name, "case.pptx"), name)

    def test_another_deck_that_starts_the_same_does_not_match(self):
        for name in ("case-2.pptx", "case2.pptx", "playback-graphics-deck-4242.pptx", "cases.pptx"):
            self.assertFalse(powerpoint.names_deck(name, "case.pptx"), name)
        self.assertFalse(powerpoint.names_deck("playback-graphics-deck-42421.pptx",
                                               "playback-graphics-deck-4242.pptx"))


class Lock(unittest.TestCase):
    def test_a_lockf_on_the_lock_file_is_a_holder(self):
        lock = powerpoint.LOCK
        self.assertTrue(powerpoint.locks_file(f"lockf -k -t 1800 {lock} /bin/bash run.sh", lock))
        self.assertTrue(powerpoint.locks_file(f"/usr/bin/lockf {lock} osascript x", lock))
        self.assertFalse(powerpoint.locks_file(f"lockf /tmp/other.lock {lock}x", lock))
        self.assertFalse(powerpoint.locks_file(f"bash -c 'lockf {lock} x'", lock))

    def test_the_marker_names_a_process_of_the_chain(self):
        chain = [(300, "bash run.sh"), (200, "lockf"), (100, "zsh")]
        self.assertTrue(powerpoint.marker_holds("200:run.sh", chain))
        self.assertFalse(powerpoint.marker_holds("999:run.sh", chain))
        self.assertFalse(powerpoint.marker_holds("", chain))
        self.assertFalse(powerpoint.marker_holds("x:run.sh", chain))

    def test_a_stale_marker_does_not_count(self):
        env = os.environ.copy()
        env["TYPESLIDES_POWERPOINT_LOCK_HOLDER"] = "999999:gone.sh"
        self.assertFalse(held_in_child(env))

    @NEEDS_LOCKF
    def test_a_block_holds_the_lock_for_itself_and_its_children(self):
        self.assertFalse(powerpoint.lock_held())
        with powerpoint.locked():
            self.assertTrue(powerpoint.lock_held())
            self.assertTrue(held_in_child())
            # Anyone else waits: lockf with no wait gives up at once.
            r = subprocess.run(["lockf", "-k", "-t", "0", powerpoint.LOCK, "true"],
                               capture_output=True, check=False)
            self.assertNotEqual(r.returncode, 0)
            # A nested hold does not take the lock again (it would wait forever).
            with powerpoint.locked(wait=1):
                self.assertTrue(powerpoint.lock_held())
        self.assertFalse(powerpoint.lock_held())
        self.assertFalse(held_in_child())
        r = subprocess.run(["lockf", "-k", "-t", "0", powerpoint.LOCK, "true"], check=False)
        self.assertEqual(r.returncode, 0)

    def test_run_locked_runs_the_command_under_the_lock(self):
        r = powerpoint.run_locked([sys.executable, "-I", str(LIB / "powerpoint.py"), "held"])
        self.assertEqual(r.returncode, 0)

    def test_a_session_with_no_deck_closes_without_asking_powerpoint(self):
        with powerpoint.Session() as session:
            self.assertEqual(session.decks, [])
        self.assertTrue(session.close())

    def test_a_deck_at_a_path_no_file_stands_at_is_refused_before_powerpoint_is_asked(self):
        with tempfile.TemporaryDirectory() as d:
            deck = os.path.join(d, "deck.pptx")
            self.assertEqual(powerpoint.blocked([deck]), f"no file at {deck}")
            r = subprocess.run(
                ["/bin/bash", "-c", f'. "{LIB}/powerpoint.sh"; typeslides_ppt_refuse_if_blocked "$1"', "_", deck],
                capture_output=True, text=True, timeout=60, check=False)
            self.assertEqual((r.returncode, r.stdout.strip()), (3, f"BLOCKED: no file at {deck}"))


class Disturbed(unittest.TestCase):
    def refusing(self, folder, times):
        """A tool that refuses its first `times` runs as events.swift does and then answers."""
        tool = os.path.join(folder, "tool")
        with open(tool, "w") as f:
            f.write(f"""#!/bin/bash
n=$(cat "$0.runs" 2>/dev/null || echo 0); echo $((n + 1)) > "$0.runs"
[ "$n" -ge {times} ] || {{ echo "not posted: Finder is in front" >&2; exit 3; }}
echo "$n $*"
""")
        os.chmod(tool, 0o755)
        return tool

    def test_a_refused_event_ends_the_reading_which_is_read_again(self):
        with tempfile.TemporaryDirectory() as folder:
            tool, carried_on = self.refusing(folder, 1), []

            def reading():
                answer = powerpoint.post([tool, "click", 1.5, 2])
                carried_on.append(answer)
                return answer

            self.assertEqual(powerpoint.undisturbed(reading, rest=0), "1 click 1.5 2\n")
            self.assertEqual(len(carried_on), 1)

    def test_a_reading_disturbed_each_time_or_for_too_long_ends(self):
        for times, within, runs in ((3, 600, 3), (3, 0, 1)):
            with tempfile.TemporaryDirectory() as folder:
                tool = self.refusing(folder, 9)
                with self.assertRaises(powerpoint.Disturbed):
                    powerpoint.undisturbed(lambda: powerpoint.post([tool]), times=times, rest=0, within=within)
                with open(tool + ".runs") as f:
                    self.assertEqual(int(f.read()), runs)

    def test_another_failure_of_a_tool_is_no_disturbance(self):
        with self.assertRaises(RuntimeError):
            powerpoint.post(["/usr/bin/false"])


class Shell(unittest.TestCase):
    @NEEDS_LOCKF
    def test_a_shell_script_reruns_itself_under_the_lock_once(self):
        with tempfile.TemporaryDirectory() as d:
            inner = Path(d) / "inner.sh"
            outer = Path(d) / "outer.sh"
            inner.write_text(f'. "{LIB}/powerpoint.sh"\ntypeslides_ppt_lock "$@"\necho inner-held\n')
            outer.write_text(
                f'. "{LIB}/powerpoint.sh"\ntypeslides_ppt_lock "$@"\n'
                f'lockf -k -t 0 "$TYPESLIDES_PPT_LOCK" true 2>/dev/null && echo free || echo taken\n'
                f'/bin/bash "{inner}"\ntypeslides_ppt_locked /bin/bash "{inner}"\nexit 7\n'
            )
            r = subprocess.run(["/bin/bash", str(outer)], capture_output=True, text=True,
                               timeout=60, check=False)
            self.assertEqual(r.returncode, 7, r.stderr)
            self.assertEqual(r.stdout.split(), ["taken", "inner-held", "inner-held"])


if __name__ == "__main__":
    unittest.main()
