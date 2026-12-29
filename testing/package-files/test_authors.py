"""No package of the repository names a person: every author a package states, in its document
properties and its comment authors, also in a package inside it or written in base64, is one of
`ALLOWED`. PowerPoint writes the user's name into each file it saves, so a saved deck has those
fields emptied before it is committed. The published decks of others under testing/corpus are
kept byte for byte and are not read."""

import base64
import hashlib
import io
import re
import subprocess
import unittest
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
PUBLISHED = "testing/corpus/"
# Programs.
ALLOWED = {"", "python-pptx", "SlideGlance", "TypeSlides"}
# Other authors, by the SHA-256 of the name, so that no name stands here: the made-up authors the
# test decks and the probe scripts write their comments as, the creator python-pptx's template
# states, and the one of a signed sample whose signature holds its properties.
ALLOWED_DIGESTS = {
    "003bdd478a69b02547202cdaa0927dc4de1ccdc20f1b8af2f41726d27e76243b",
    "0d33b722b533bc03ee211290838a1983ad1fb1604e838cccf1a373d67f4288d8",
    "54bcbb82afbe58a6143ecec2c078c962102b9643993ef56c808e7475e46cf226",
    "d2b90968eea37a42d30c93c9c4c34b38ca25632088071b6c78e65994ec1d44f6",
    "6264ba2a656008d29d6dc84b6025dc1ccb7ee6597e1fe2f1d22bc087beecdeb0",
    "9551dadbf76a27457946e70d1aebebe2132f8d3bce6378d216c11853524dd3a6",
    "b9f00a2252474410f992662710d5635c578415220cdd6127cb159bfdf71ec51f",
    "71cc1d46f768718306eef654c98422aa81cc2c14fc7ad27f7bc9de84dc5e31ac",
}

PACKAGES = (".pptx", ".potx", ".ppsx", ".pptm", ".zip", ".docx", ".xlsx", ".xlsm", ".thmx")
TEXTS = (".json", ".html", ".txt", ".js", ".mjs")
FIELD = re.compile(rb"<(?:dc:creator|cp:lastModifiedBy|Manager)(?:\s[^>]*)?>([^<]*)</")
AUTHOR = re.compile(rb"<\w*:?(?:cmAuthor|author)\b[^>]*?\sname=\"([^\"]*)\"")
EMBEDDED = re.compile(rb"UEsDB[A-Za-z0-9+/=]{200,}")
DEPTH = 5


def authors(name, data, depth=0):
    """(part, author) for every author the package `data` and the packages inside it state."""
    if depth > DEPTH:
        return
    if data[:2] == b"PK":
        try:
            package = zipfile.ZipFile(io.BytesIO(data))
        except zipfile.BadZipFile:
            return
        for info in package.infolist():
            part = package.read(info)
            if info.filename.startswith("docProps/"):
                found = FIELD.findall(part)
            elif info.filename.endswith(".xml") and "uthors" in info.filename:
                found = AUTHOR.findall(part)
            else:
                found = []
            for author in found:
                yield f"{name} > {info.filename}", author.decode("utf-8", "replace").strip()
            yield from authors(f"{name} > {info.filename}", part, depth + 1)
    elif depth == 0 and name.endswith(TEXTS):
        for match in EMBEDDED.findall(data):
            encoded = match[: len(match) - len(match) % 4]
            yield from authors(f"{name} > base64", base64.b64decode(encoded), depth + 1)


def tracked():
    listed = subprocess.run(
        ["git", "-C", str(ROOT), "ls-files", "-z"], capture_output=True, check=True
    ).stdout.decode()
    return [
        path
        for path in listed.split("\0")
        if path.endswith(PACKAGES + TEXTS) and not path.startswith(PUBLISHED)
    ]


class Authors(unittest.TestCase):
    def test_no_package_names_a_person(self):
        found = []
        for path in tracked():
            for part, author in authors(path, (ROOT / path).read_bytes()):
                digest = hashlib.sha256(author.encode()).hexdigest()
                if author not in ALLOWED and digest not in ALLOWED_DIGESTS:
                    # The name itself is not printed: the part and its length say where to look.
                    found.append(f"{part}: an author of {len(author)} letters")
        self.assertEqual(found, [])


if __name__ == "__main__":
    unittest.main()
