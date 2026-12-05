"""Writes the master decks of the repair readings into <out-dir> from <base.pptx>, a package with
one master, one layout under it and one slide.

    mm-master.pptx          a connector stating a custom geometry in the master a slide follows
    mm-unused-master.pptx   the same connector in a second master with a layout of its own, which no
                            slide follows
    mm-unused-plain.pptx    that second master without the connector

Usage: python3 -I make_masters.py <base.pptx> <out-dir>

A package that holds two masters from the start is one PowerPoint saved (a package edited to hold a
second master was flagged invalid by PowerPoint without any connector); a connector is put in a
part of such a package by `python3 -I make_masters.py --in-part <part> <saved.pptx> <out.pptx>`.
"""

import re
import sys
import zipfile

CONNECTOR = (
    '<p:cxnSp><p:nvCxnSpPr><p:cNvPr id="902" name="Link 2"/><p:cNvCxnSpPr/><p:nvPr/></p:nvCxnSpPr>'
    '<p:spPr><a:xfrm><a:off x="914400" y="914400"/><a:ext cx="3657600" cy="1828800"/></a:xfrm>'
    '<a:custGeom><a:avLst/><a:gdLst/><a:ahLst/><a:cxnLst/><a:rect l="0" t="0" r="r" b="b"/>'
    '<a:pathLst><a:path w="10" h="10"><a:moveTo><a:pt x="0" y="0"/></a:moveTo>'
    '<a:lnTo><a:pt x="10" y="10"/></a:lnTo></a:path></a:pathLst></a:custGeom></p:spPr></p:cxnSp>'
)
RELS = (
    '<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships '
    'xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{}</Relationships>'
)
REL = '<Relationship Id="{}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/{}" Target="{}"/>'
KINDS = {
    "master": "application/vnd.openxmlformats-officedocument.presentationml.slideMaster+xml",
    "layout": "application/vnd.openxmlformats-officedocument.presentationml.slideLayout+xml",
    "theme": "application/vnd.openxmlformats-officedocument.theme+xml",
}


def read(path):
    with zipfile.ZipFile(path) as z:
        return {name: z.read(name) for name in z.namelist()}


def write(path, files):
    with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as z:
        for name, data in files.items():
            z.writestr(name, data)


def edit(files, name, change):
    files[name] = change(files[name].decode("utf8")).encode("utf8")


def with_connector(files, part):
    edit(files, part, lambda xml: xml.replace("</p:spTree>", CONNECTOR + "</p:spTree>", 1))


def with_second_master(files, connector):
    master = files["ppt/slideMasters/slideMaster1.xml"].decode("utf8")
    master = re.sub(
        r"<p:sldLayoutIdLst>.*?</p:sldLayoutIdLst>",
        '<p:sldLayoutIdLst><p:sldLayoutId id="2147483900" r:id="rId1"/></p:sldLayoutIdLst>',
        master,
        flags=re.S,
    )
    if connector:
        master = master.replace("</p:spTree>", CONNECTOR + "</p:spTree>", 1)
    files["ppt/slideMasters/slideMaster2.xml"] = master.encode("utf8")
    files["ppt/slideMasters/_rels/slideMaster2.xml.rels"] = RELS.format(
        REL.format("rId1", "slideLayout", "../slideLayouts/slideLayout90.xml")
        + REL.format("rId2", "theme", "../theme/theme90.xml")
    ).encode("utf8")
    files["ppt/slideLayouts/slideLayout90.xml"] = files["ppt/slideLayouts/slideLayout1.xml"]
    files["ppt/slideLayouts/_rels/slideLayout90.xml.rels"] = RELS.format(
        REL.format("rId1", "slideMaster", "../slideMasters/slideMaster2.xml")
    ).encode("utf8")
    rels = files["ppt/slideMasters/_rels/slideMaster1.xml.rels"].decode("utf8")
    theme = re.search(r'Target="\.\./theme/(theme\d+\.xml)"', rels).group(1)
    files["ppt/theme/theme90.xml"] = files["ppt/theme/" + theme]
    edit(
        files,
        "ppt/presentation.xml",
        lambda xml: xml.replace(
            "</p:sldMasterIdLst>",
            '<p:sldMasterId id="2147483899" r:id="rId90"/></p:sldMasterIdLst>',
            1,
        ),
    )
    edit(
        files,
        "ppt/_rels/presentation.xml.rels",
        lambda xml: xml.replace(
            "</Relationships>",
            REL.format("rId90", "slideMaster", "slideMasters/slideMaster2.xml") + "</Relationships>",
        ),
    )
    types = "".join(
        f'<Override PartName="{part}" ContentType="{KINDS[kind]}"/>'
        for part, kind in (
            ("/ppt/slideMasters/slideMaster2.xml", "master"),
            ("/ppt/slideLayouts/slideLayout90.xml", "layout"),
            ("/ppt/theme/theme90.xml", "theme"),
        )
    )
    edit(files, "[Content_Types].xml", lambda xml: xml.replace("</Types>", types + "</Types>"))


def main(args):
    if len(args) == 4 and args[0] == "--in-part":
        files = read(args[2])
        with_connector(files, args[1])
        write(args[3], files)
        return
    if len(args) != 2:
        sys.exit(__doc__)
    base, out = args
    files = read(base)
    with_connector(files, "ppt/slideMasters/slideMaster1.xml")
    write(f"{out}/mm-master.pptx", files)
    for name, connector in (("mm-unused-master", True), ("mm-unused-plain", False)):
        files = read(base)
        with_second_master(files, connector)
        write(f"{out}/{name}.pptx", files)


if __name__ == "__main__":
    main(sys.argv[1:])
