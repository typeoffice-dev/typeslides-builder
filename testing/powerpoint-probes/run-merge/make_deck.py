"""Write the run-merge probe deck over a corpus deck PowerPoint wrote.

    python3 -I make_deck.py <base.pptx> <out.pptx>

Slide 1 holds one text box per case, each named after it: adjacent runs that state the same
properties, the same but for their spell-check state, and the same but for their language,
so the runs PowerPoint writes back once it saves the deck say which it joins.
"""
import os
import re
import sys
import zipfile

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
from probe_deck import LAYOUT_REL, Slide, relationships, slide_xml, write_deck, xfrm  # noqa: E402


def run(text, attributes):
    return f'<a:r><a:rPr {attributes}/><a:t>{text}</a:t></a:r>'


CASES = [
    ("same", run("Hello ", 'lang="en-US"') + run("world", 'lang="en-US"')),
    ("spell-check", run("Hello ", 'lang="en-US" dirty="0"') + run("wrold", 'lang="en-US" dirty="0" err="1"')),
    ("language", run("Hello ", 'lang="en-US"') + run("world", 'lang="de-DE"')),
    ("bare", '<a:r><a:t>Hello </a:t></a:r><a:r><a:t>world</a:t></a:r>'),
]


def shape(i, name, runs):
    return (
        f'<p:sp><p:nvSpPr><p:cNvPr id="{i + 2}" name="{name}"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr>'
        f'<p:spPr>{xfrm(20, 40 + i * 80, 400, 60)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr>'
        f'<p:txBody><a:bodyPr wrap="square"/><a:lstStyle/><a:p>{runs}</a:p></p:txBody></p:sp>'
    )


def main():
    base, out = sys.argv[1], sys.argv[2]
    rels = zipfile.ZipFile(base).read("ppt/slides/_rels/slide1.xml.rels").decode()
    layout = re.search(r'Target="(\.\./slideLayouts/slideLayout\d+\.xml)"', rels).group(1)
    tree = "".join(shape(i, *case) for i, case in enumerate(CASES))
    write_deck(base, out, [Slide(slide_xml(tree), relationships(("rId1", LAYOUT_REL, layout)))])


if __name__ == "__main__":
    main()
