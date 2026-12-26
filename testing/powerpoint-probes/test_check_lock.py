"""check_lock.py: what counts as driving PowerPoint, what counts as the helper, and the tree as
it stands. Run with `python3 -m unittest discover -s testing/powerpoint-probes -p "test_*.py"`."""

import tempfile
import unittest
from pathlib import Path

import check_lock

LOCKED_SH = '''#!/bin/bash
here="$(cd "$(dirname "$0")" && pwd)"
. "$here/../lib/powerpoint.sh"
typeslides_ppt_lock "$@"
osascript -e 'tell application "Microsoft PowerPoint" to return version'
'''


class Check(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.root = Path(self.dir.name)
        self.probes = self.root / "testing" / "powerpoint-probes"
        self.probes.mkdir(parents=True)

    def tearDown(self):
        self.dir.cleanup()

    def write(self, rel, text):
        path = self.probes / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text)

    def found(self):
        return [line.split(":")[0].removeprefix("testing/powerpoint-probes/")
                for line in check_lock.offenders(self.root)]

    def test_a_script_naming_powerpoint_needs_the_helper(self):
        self.write("a/run.sh", "osascript -e 'tell application \"Microsoft PowerPoint\" to activate'\n")
        self.write("b/run.sh", LOCKED_SH)
        self.assertEqual(self.found(), ["a/run.sh"])

    def test_sourcing_without_taking_the_lock_is_not_enough(self):
        self.write("a/run.sh", LOCKED_SH.replace('typeslides_ppt_lock "$@"\n', ""))
        self.assertEqual(self.found(), ["a/run.sh"])

    def test_a_per_part_hold_counts(self):
        self.write("a/run.sh", LOCKED_SH.replace('typeslides_ppt_lock "$@"', "typeslides_ppt_locked /bin/bash -c 'true'"))
        self.assertEqual(self.found(), [])

    def test_an_applescript_file_is_followed_to_what_it_names(self):
        self.write("a/save.applescript", 'tell application "Microsoft PowerPoint"\nend tell\n')
        self.write("a/excel.applescript", 'tell application "Microsoft Excel"\nend tell\n')
        self.write("a/run.sh", 'osascript "$here/save.applescript" deck.pptx\n')
        self.write("b/run.sh", 'osascript "$here/../a/excel.applescript" book.xlsx\n')
        self.assertEqual(self.found(), ["a/run.sh"])

    def test_the_applescript_beside_the_script_is_the_one_read(self):
        self.write("cancel.applescript", 'tell application "Microsoft PowerPoint"\nend tell\n')
        self.write("excel/cancel.applescript", 'tell application "Microsoft Excel"\nend tell\n')
        self.write("excel/run.sh", 'osascript "$here/cancel.applescript"\n')
        self.write("word/run.sh", 'osascript "$here/../cancel.applescript"\n')
        self.assertEqual(self.found(), ["word/run.sh"])

    def test_launching_and_posting_events_drive_it_too(self):
        self.write("a/run.sh", 'open -g -j -a "Microsoft PowerPoint"\n')
        self.write("b/run.sh", "osascript -l JavaScript -e '$.CGEventPostToPid(pid, e)' \"$pid\"\n")
        self.assertEqual(self.found(), ["a/run.sh", "b/run.sh"])

    def test_events_are_posted_by_the_shared_source_alone(self):
        self.write("a/click.swift", "event.post(tap: .cghidEventTap)\n")
        self.write("b/click.swift", "// event.post(tap:) is events.swift's\nEvents.pointer(.mouseMoved, p)\n")
        self.write("lib/events.swift", "event.post(tap: .cghidEventTap)\n")
        self.write("c/drive.py", "osa('tell application \"System Events\" to key code 53')\n")
        self.assertEqual(self.found(), ["c/drive.py", "a/click.swift"])

    def test_comments_and_readers_do_not_drive_it(self):
        self.write("a/run.sh", "# osascript tells Microsoft PowerPoint through ../reference\ncargo run\n")
        self.write("a/read.py", 'FONTS = "/Applications/Microsoft PowerPoint.app/Contents/Resources/DFonts"\n')
        self.assertEqual(self.found(), [])

    def test_python_imports_the_module_and_takes_the_lock(self):
        body = 'import subprocess\nsubprocess.run(["osascript", "-e", \'tell application "Microsoft PowerPoint"\'])\n'
        self.write("a/drive.py", body)
        self.write("b/drive.py", "import powerpoint\n" + body + "powerpoint.hold_lock()\n")
        self.write("c/drive.py", "import powerpoint\n" + body)
        self.assertEqual(self.found(), ["a/drive.py", "c/drive.py"])

    def test_rust_runs_under_lockf(self):
        body = 'fn f() { Command::new("osascript").arg("tell application \\"Microsoft PowerPoint\\""); }\n'
        self.write("../reference/src/a.rs", body)
        self.write("../reference/src/b.rs", body + 'fn g() { Command::new("lockf"); }\n')
        found = [line.split(":")[0] for line in check_lock.offenders(self.root)]
        self.assertEqual(found, ["testing/reference/src/a.rs"])

    def test_build_output_is_not_checked(self):
        self.write("target/x/run.sh", "osascript -e 'tell application \"Microsoft PowerPoint\"'\n")
        self.assertEqual(self.found(), [])


class Tree(unittest.TestCase):
    def test_every_script_under_testing_that_drives_powerpoint_uses_the_helper(self):
        self.assertEqual(check_lock.offenders(), [])


if __name__ == "__main__":
    unittest.main()
