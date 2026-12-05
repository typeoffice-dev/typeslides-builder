"""Writes one probe deck per click link form: the quarterly deck (testing/decks/quarterly) with the
motion slide's box followed by one linked element, exported by the `typeslides` given.

Usage: python3 -I make_cases.py <typeslides> <out dir>
Writes <out dir>/cases/<name>/ (the deck folder) and <out dir>/<name>.pptx for each case below.
`base` adds no element; `pic` and `line` link a picture and a connector. `showMissing`, which the
builder refuses to write, is `showOnce` with its link's custom show id rewritten from 0 to 7, an id
the deck does not have (its one custom show is 0).
"""

import os
import shutil
import subprocess
import sys
import zipfile

HERE = os.path.dirname(os.path.abspath(__file__))
QUARTERLY = os.path.join(HERE, "..", "..", "decks", "quarterly")
TYPESLIDES_CLI, OUT = sys.argv[1], sys.argv[2]
FRAME = 'frame={{ x: "1cm", y: "11cm", width: "3cm", height: "1cm" }}'
BOX = ('<Shape key="box" frame={{ x: "19cm", y: "5cm", width: "4cm", height: "2cm" }} '
       'geometry="rect" fill={{ scheme: "accent2" }} descr="강조 상자" />')
CASES = {
    "base": None,
    "first": '{ jump: "first", tooltip: "첫 슬라이드로" }',
    "last": '{ jump: "last" }',
    "next": '{ jump: "next" }',
    "previous": '{ jump: "previous" }',
    "viewed": '{ jump: "lastViewed" }',
    "end": '{ jump: "end" }',
    "show": "{ show: 0, back: true }",
    "showOnce": "{ show: 0 }",
    "web": '{ to: "https://example.com/", tooltip: "예시 주소" }',
    "pic": "PIC",
    "line": "LINE",
}


def element(name, link):
    if link is None:
        return ""
    if link == "PIC":
        return (f'<Picture key="pic" {FRAME} src="img/logo.png" '
                'hyperlink={{ to: "https://example.com/pic", tooltip: "그림 링크" }} />')
    if link == "LINE":
        return ('<Connector key="line" frame={{ x: "22cm", y: "13cm", width: "4cm", height: "0cm" }} '
                'geometry="straightConnector1" line={{ width: "3pt", color: "#000000" }} '
                'hyperlink="https://example.com/line" />')
    return f'<Shape key="{name}" {FRAME} geometry="rect" hyperlink={{{link}}}><P>{name}</P></Shape>'


os.makedirs(OUT, exist_ok=True)
for name, link in CASES.items():
    folder = os.path.join(OUT, "cases", name)
    if os.path.exists(folder):
        shutil.rmtree(folder)
    shutil.copytree(QUARTERLY, folder)
    path = os.path.join(folder, "slides", "motion.tsx")
    text = open(path, encoding="utf-8").read()
    assert BOX in text, "the motion slide's box"
    text = text.replace(BOX, BOX + "\n      " + element(name, link))
    text = text.replace("import {\n  Animate,", "import {\n  Animate,\n  Connector,\n  P,", 1)
    open(path, "w", encoding="utf-8").write(text)
    subprocess.run([TYPESLIDES_CLI, "export", folder, os.path.join(OUT, f"{name}.pptx")], check=True,
                   stdout=subprocess.DEVNULL)


with zipfile.ZipFile(os.path.join(OUT, "showOnce.pptx")) as src, \
        zipfile.ZipFile(os.path.join(OUT, "showMissing.pptx"), "w", zipfile.ZIP_DEFLATED) as dst:
    for item in src.infolist():
        data = src.read(item.filename)
        if item.filename.startswith("ppt/slides/slide") and b"customshow?id=0" in data:
            data = data.replace(b"customshow?id=0", b"customshow?id=7")
        dst.writestr(item, data)
