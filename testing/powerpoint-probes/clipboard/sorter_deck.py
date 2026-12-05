"""Writes a copy of a deck that PowerPoint opens in slide sorter view: a `viewProps` part with
`lastView="sldSorterView"`, related from the presentation. A paste into the sorter view takes
slides; the same paste into the normal view takes the clipboard's picture instead.

    python3 -I sorter_deck.py <in.pptx> <out.pptx>
"""

import sys
import zipfile

VIEW_PROPS = (
    '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n'
    '<p:viewPr xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" '
    'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" '
    'xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" lastView="sldSorterView">'
    "<p:gridSpacing cx=\"76200\" cy=\"76200\"/></p:viewPr>"
)
REL = (
    '<Relationship Id="rIdSorter" '
    'Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/viewProps" '
    'Target="viewProps.xml"/>'
)
OVERRIDE = (
    '<Override PartName="/ppt/viewProps.xml" '
    'ContentType="application/vnd.openxmlformats-officedocument.presentationml.viewProps+xml"/>'
)


def main(src, dst):
    with zipfile.ZipFile(src) as zin, zipfile.ZipFile(dst, "w", zipfile.ZIP_DEFLATED) as zout:
        if "ppt/viewProps.xml" in zin.namelist():
            sys.exit(f"{src} already has a viewProps part")
        for item in zin.infolist():
            data = zin.read(item.filename)
            if item.filename == "ppt/_rels/presentation.xml.rels":
                data = data.replace(b"</Relationships>", REL.encode() + b"</Relationships>")
            elif item.filename == "[Content_Types].xml":
                data = data.replace(b"</Types>", OVERRIDE.encode() + b"</Types>")
            zout.writestr(item, data)
        zout.writestr("ppt/viewProps.xml", VIEW_PROPS)


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])
