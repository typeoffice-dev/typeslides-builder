"""Tests that the tools reading TypeCORE's schemas refuse to run on a schema file that differs
from its recorded SHA-256: rows.py here and testing/schema-instances/generate.py.
Run with `python3 -m unittest discover -s testing/coverage -p 'test_*.py'`."""
import os
import shutil
import subprocess
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
TESTING = os.path.dirname(HERE)
sys.path.insert(0, TESTING)
import typecore_checkout  # noqa: E402


class ChangedSchemasTest(unittest.TestCase):
    def test_the_tools_that_read_the_schemas_refuse_a_changed_byte(self):
        """rows.py and generate.py stop before reading anything when a schema differs."""
        with tempfile.TemporaryDirectory() as copy:
            shutil.copy(typecore_checkout.schemas("README.md"), copy)
            for name in ("ecma-376", "open-xml-sdk"):
                shutil.copytree(typecore_checkout.schemas(name), os.path.join(copy, name))
            with open(os.path.join(copy, "ecma-376", "pml.xsd"), "ab") as f:
                f.write(b" ")
            ecma, sdk = os.path.join(copy, "ecma-376"), os.path.join(copy, "open-xml-sdk")
            for command in ([os.path.join(HERE, "rows.py"), ecma, sdk],
                            [os.path.join(TESTING, "schema-instances", "generate.py"), ecma, sdk,
                             os.path.join(copy, "out")]):
                done = subprocess.run([sys.executable] + command, capture_output=True, text=True, timeout=120)
                self.assertNotEqual(done.returncode, 0, command[0])
                self.assertIn("ecma-376/pml.xsd", done.stderr, command[0])


if __name__ == "__main__":
    unittest.main()
