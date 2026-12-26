"""Reads which shape PowerPoint selects when a click lands where a shape whose custom geometry
draws nothing would be, with a valid shape of the same geometry beside it as the control.

It brings PowerPoint to the front, so it runs only with the person's consent and under the
PowerPoint lock (`../lib/powerpoint.py`), through the on-screen driver of `../shape-editing`:

    python3 -I hit.py <work dir> <tools dir>

<work dir> holds `base.pptx` (`run.sh` writes it); <tools dir> holds the compiled `mouse` and
`ppt-windows` of `../shape-editing/mouse.swift` and `../screen-readings/ppt-windows.swift`. It writes
`<work dir>/hit.pptx` (one slide per case: a 5 by 4 in shape at (2, 2) in, red with a green line, two
magenta markers) and `hit-readings.json`: per case and click point the name of the shape selected,
and how many shapes the slide holds.
"""

import json
import os
import re
import sys
import zipfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "shape-editing"))
sys.path.insert(0, os.path.join(HERE, "..", "lib"))
import drive  # noqa: E402
import powerpoint  # noqa: E402

WORK, TOOLS = sys.argv[1:3]
E = 914400
SQUARE = '<a:moveTo><a:pt x="0" y="0"/></a:moveTo><a:lnTo><a:pt x="1000" y="0"/></a:lnTo><a:lnTo><a:pt x="1000" y="1000"/></a:lnTo><a:lnTo><a:pt x="0" y="1000"/></a:lnTo><a:close/>'
# case: (commands, fill, line, words)
CASES = {
    "undrawn": (SQUARE + "<a:close/>", True, True, False),
    "valid": (SQUARE, True, True, False),
    "undrawn-words": (SQUARE + "<a:close/>", True, True, True),
    "valid-words": (SQUARE, False, False, True),
    "undrawn-words-unpainted": (SQUARE + "<a:close/>", False, False, True),
    "valid-unpainted": (SQUARE, False, False, False),
    "undrawn-unpainted": (SQUARE + "<a:close/>", False, False, False),
}
POINTS = {"text": (4.5, 2.25), "centre": (4.5, 4.0), "edge": (2.0, 4.0), "outside": (1.0, 4.0)}


def shape(name, commands, fill, line, words):
    f = '<a:solidFill><a:srgbClr val="FF0000"/></a:solidFill>' if fill else "<a:noFill/>"
    ln = '<a:ln w="76200"><a:solidFill><a:srgbClr val="00FF00"/></a:solidFill></a:ln>' if line else "<a:ln><a:noFill/></a:ln>"
    text = (
        '<p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:pPr algn="ctr"/><a:r><a:rPr lang="en-US" sz="3200"/><a:t>Txt</a:t></a:r></a:p></p:txBody>'
        if words
        else ""
    )
    return (
        f'<p:sp><p:nvSpPr><p:cNvPr id="3" name="{name}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr>'
        f'<a:xfrm><a:off x="{2 * E}" y="{2 * E}"/><a:ext cx="{5 * E}" cy="{4 * E}"/></a:xfrm>'
        '<a:custGeom><a:avLst/><a:gdLst/><a:ahLst/><a:cxnLst/><a:rect l="0" t="0" r="r" b="b"/>'
        f'<a:pathLst><a:path w="1000" h="1000">{commands}</a:path></a:pathLst></a:custGeom>{f}{ln}</p:spPr>{text}</p:sp>'
    )


def marker(sid, name, x, y):
    return (
        f'<p:sp><p:nvSpPr><p:cNvPr id="{sid}" name="{name}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr>'
        f'<a:xfrm><a:off x="{round(x * E)}" y="{round(y * E)}"/><a:ext cx="{round(0.3 * E)}" cy="{round(0.3 * E)}"/></a:xfrm>'
        '<a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:solidFill><a:srgbClr val="FF00FF"/></a:solidFill>'
        "<a:ln><a:noFill/></a:ln></p:spPr></p:sp>"
    )


def write_deck(path):
    z = zipfile.ZipFile(os.path.join(WORK, "base.pptx"))
    slide = z.read("ppt/slides/slide1.xml").decode("utf8")
    rels = z.read("ppt/slides/_rels/slide1.xml.rels").decode("utf8")
    types = z.read("[Content_Types].xml").decode("utf8")
    pres = z.read("ppt/presentation.xml").decode("utf8")
    pres_rels = z.read("ppt/_rels/presentation.xml.rels").decode("utf8")
    skip = {"ppt/slides/slide1.xml", "ppt/slides/_rels/slide1.xml.rels", "[Content_Types].xml", "ppt/presentation.xml", "ppt/_rels/presentation.xml.rels"}
    out = zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED)
    for info in z.infolist():
        if info.filename not in skip:
            out.writestr(info, z.read(info.filename))
    overrides, new_rels, ids = [], [], []
    for n, (name, spec) in enumerate(CASES.items(), 1):
        body = marker(10, "MarkTL", 0.2, 0.2) + marker(11, "MarkBR", 9.5, 7.0) + shape(name, *spec)
        s = re.sub(r"(<p:grpSpPr>.*?</p:grpSpPr>).*?(</p:spTree>)", lambda m: m.group(1) + body + m.group(2), slide, count=1, flags=re.S)
        s = re.sub(r"<p:timing.*?</p:timing>", "", s, flags=re.S)
        out.writestr(f"ppt/slides/slide{n}.xml", s)
        out.writestr(f"ppt/slides/_rels/slide{n}.xml.rels", rels)
        overrides.append(f'<Override PartName="/ppt/slides/slide{n}.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.slide+xml"/>')
        new_rels.append(f'<Relationship Id="rIdP{n}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide" Target="slides/slide{n}.xml"/>')
        ids.append(f'<p:sldId id="{300 + n}" r:id="rIdP{n}"/>')
    types = re.sub(r'<Override PartName="/ppt/slides/slide1.xml"[^>]*/>', "", types).replace("</Types>", "".join(overrides) + "</Types>")
    pres_rels = re.sub(r'<Relationship [^>]*Target="slides/slide1.xml"[^>]*/>', "", pres_rels).replace("</Relationships>", "".join(new_rels) + "</Relationships>")
    pres = re.sub(r"<p:sldIdLst>.*?</p:sldIdLst>", "<p:sldIdLst>" + "".join(ids) + "</p:sldIdLst>", pres, flags=re.S)
    out.writestr("[Content_Types].xml", types)
    out.writestr("ppt/presentation.xml", pres)
    out.writestr("ppt/_rels/presentation.xml.rels", pres_rels)
    out.close()


def selected(run):
    try:
        return drive.ppt('return name of shape 1 of shape range of selection of document window 1 of presentation "hit.pptx"')
    except RuntimeError:
        return None


def reading(run):
    open_now = drive.ppt("return name of every presentation")
    if open_now.strip() not in ("", "missing value"):
        raise drive.Stop(f"a presentation is open that this run did not open: {open_now}")
    run.open("hit")
    m = run.front("hit")
    out = {}
    for n, name in enumerate(CASES, 1):
        run.go("hit", n)
        shapes = drive.ppt(f'return count of shapes of slide {n} of presentation "hit.pptx"')
        out[name] = {"shapes": int(shapes)}
        for label, at in POINTS.items():
            run.deselect(m)
            run.click(m.pt(*at))
            out[name][label] = selected(run)
        run.deselect(m)
    run.close("hit")
    return out


def main():
    powerpoint.hold_lock()
    write_deck(os.path.join(WORK, "hit.pptx"))
    os.makedirs(os.path.join(WORK, "shots"), exist_ok=True)
    drive.TOOLS = TOOLS

    def once():
        run = drive.Run(WORK, os.path.join(WORK, "shots"), TOOLS)
        with run.session:
            try:
                return reading(run)
            finally:
                for deck in list(run.decks):
                    run.close(deck)
                run.hide()

    result = powerpoint.undisturbed(once)
    json.dump(result, open(os.path.join(HERE, "hit-readings.json"), "w"), indent=1)
    open(os.path.join(HERE, "hit-readings.json"), "a").write("\n")
    print(json.dumps(result, indent=1))


if __name__ == "__main__":
    main()
