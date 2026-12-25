"""Writes the decks PowerPoint saves as `.ppt` for the reader's test files: tables, embedded and linked
objects, borders, media, show settings, custom shows, comments, sounds and the actions of a click and of the pointer
standing over an object.

Usage: python3 -I make_decks.py <base.pptx> <out-dir> [<presetShapeDefinitions.xml> [<clip.mp4> <song.mp3>]]

`base.pptx` is a package with one master, whose second slide layout holds a title alone, and one slide on
it with notes (exported with `typeslides export`). The film and the song are those of the quarterly deck
(`testing/decks/quarterly/media`); without them the deck of media is left out. The definitions of the preset
shapes are ECMA-376's (TypeCORE's `testing/schemas/ecma-376-geometries`); without them the deck of adjusted
shapes is left out.
"""

import io
import math
import re
import struct
import sys
import wave
import zipfile
import zlib
from pathlib import Path
from xml.etree import ElementTree

DECL = '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n'
REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/"
NS = (
    'xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" '
    'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" '
    'xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"'
)
CT = "application/vnd.openxmlformats-officedocument."


def tone(hz, seconds=0.25, rate=8000):
    """A WAVE file of one tone."""
    out = io.BytesIO()
    with wave.open(out, "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(1)
        w.setframerate(rate)
        w.writeframes(bytes(int(128 + 90 * math.sin(2 * math.pi * hz * i / rate)) for i in range(int(rate * seconds))))
    return out.getvalue()


def png(w, h, rgb):
    row = b"\0" + bytes(rgb) * w
    chunk = lambda k, d: struct.pack(">I", len(d)) + k + d + struct.pack(">I", zlib.crc32(k + d))
    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0))
        + chunk(b"IDAT", zlib.compress(row * h))
        + chunk(b"IEND", b"")
    )


def workbook():
    """The smallest workbook with a sheet of three numbers."""
    m = "http://schemas.openxmlformats.org/spreadsheetml/2006/main"
    out = io.BytesIO()
    with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as z:
        z.writestr("[Content_Types].xml", DECL + '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/>' + f'<Override PartName="/xl/workbook.xml" ContentType="{CT}spreadsheetml.sheet.main+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="{CT}spreadsheetml.worksheet+xml"/></Types>')
        z.writestr("_rels/.rels", rels([("rId1", "officeDocument", "xl/workbook.xml")]))
        z.writestr("xl/workbook.xml", DECL + f'<workbook xmlns="{m}" xmlns:r="{REL[:-1]}"><sheets><sheet name="Sheet1" sheetId="1" r:id="rId1"/></sheets></workbook>')
        z.writestr("xl/_rels/workbook.xml.rels", rels([("rId1", "worksheet", "worksheets/sheet1.xml")]))
        z.writestr("xl/worksheets/sheet1.xml", DECL + f'<worksheet xmlns="{m}"><sheetData><row r="1"><c r="A1"><v>1</v></c><c r="B1"><v>2</v></c><c r="C1"><v>3</v></c></row></sheetData></worksheet>')
    return out.getvalue()


def rels(items):
    body = "".join(
        f'<Relationship Id="{i}" Type="{k if "://" in k else REL + k}" Target="{t}"' + (' TargetMode="External"' if mode else "") + "/>"
        for i, k, t, *mode in items
    )
    return DECL + f'<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{body}</Relationships>'


def xfrm(x, y, w, h, tag="a:xfrm"):
    return f'<{tag}><a:off x="{x}" y="{y}"/><a:ext cx="{w}" cy="{h}"/></{tag}>'


def title(text):
    return f'<p:sp><p:nvSpPr><p:cNvPr id="2" name="Title 1"/><p:cNvSpPr><a:spLocks noGrp="1"/></p:cNvSpPr><p:nvPr><p:ph type="title"/></p:nvPr></p:nvSpPr><p:spPr/><p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US"/><a:t>{text}</a:t></a:r></a:p></p:txBody></p:sp>'


def shape(i, name, box, text, link="", run=""):
    return (
        f'<p:sp><p:nvSpPr><p:cNvPr id="{i}" name="{name}">{link}</p:cNvPr><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr>{xfrm(*box)}'
        '<a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:solidFill><a:schemeClr val="accent1"/></a:solidFill></p:spPr>'
        f'<p:txBody><a:bodyPr anchor="ctr"/><a:lstStyle/><a:p><a:pPr algn="ctr"/><a:r><a:rPr lang="en-US" sz="1400">{run}</a:rPr><a:t>{text}</a:t></a:r></a:p></p:txBody></p:sp>'
    )


def frame(i, name, box, uri, body, locks='<a:graphicFrameLocks noGrp="1"/>'):
    return (
        f'<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="{i}" name="{name}"/><p:cNvGraphicFramePr>{locks}</p:cNvGraphicFramePr>'
        f'<p:nvPr/></p:nvGraphicFramePr>{xfrm(*box, tag="p:xfrm")}<a:graphic><a:graphicData uri="{uri}">{body}</a:graphicData></a:graphic></p:graphicFrame>'
    )


def cell(text, attributes="", properties="", props_attributes="", paragraphs=None):
    paragraphs = paragraphs or f'<a:p><a:r><a:rPr lang="en-US" sz="1400"/><a:t>{text}</a:t></a:r></a:p>' if text else "<a:p><a:endParaRPr lang=\"en-US\" sz=\"1400\"/></a:p>"
    return f'<a:tc{attributes}><a:txBody><a:bodyPr/><a:lstStyle/>{paragraphs}</a:txBody><a:tcPr{props_attributes}>{properties}</a:tcPr></a:tc>'


def rgb(value):
    return f'<a:solidFill><a:srgbClr val="{value}"/></a:solidFill>'


def line(side, width, value, dash="solid"):
    return f'<a:{side} w="{width}" cap="flat" cmpd="sng" algn="ctr">{rgb(value)}<a:prstDash val="{dash}"/></a:{side}>'


def table(widths, rows, properties="<a:tblPr/>"):
    grid = "".join(f'<a:gridCol w="{w}"/>' for w in widths)
    body = "".join(f'<a:tr h="{h}">{"".join(cells)}</a:tr>' for h, cells in rows)
    return f"<a:tbl>{properties}<a:tblGrid>{grid}</a:tblGrid>{body}</a:tbl>"


TABLE = "http://schemas.openxmlformats.org/drawingml/2006/table"
OLE = "http://schemas.openxmlformats.org/presentationml/2006/ole"


class Deck:
    def __init__(self, base):
        with zipfile.ZipFile(base) as z:
            self.parts = {n: z.read(n) for n in z.namelist()}
        for name in [n for n in self.parts if n.startswith(("ppt/slides/", "ppt/notesSlides/"))]:
            del self.parts[name]
        self.layout = "../slideLayouts/slideLayout2.xml"
        self.slides, self.presentation_rels, self.overrides, self.defaults = [], [], [], {}
        self.lists = ""

    def part(self, name, data, kind=None):
        self.parts[name] = data.encode("utf8") if isinstance(data, str) else data
        if kind:
            self.overrides.append((name, kind))

    def slide(self, shapes, links=(), after="", hidden=False):
        n = len(self.slides) + 1
        name = f"ppt/slides/slide{n}.xml"
        self.part(
            name,
            DECL + f'<p:sld {NS}{" show=\"0\"" if hidden else ""}><p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>'
            f"{shapes}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr>{after}</p:sld>",
            CT + "presentationml.slide+xml",
        )
        self.part(f"ppt/slides/_rels/slide{n}.xml.rels", rels([("rId1", "slideLayout", self.layout), *links]))
        self.slides.append(f"slides/slide{n}.xml")

    def write(self, path):
        text = self.parts["ppt/_rels/presentation.xml.rels"].decode("utf8")
        text = re.sub(r'<Relationship [^>]*relationships/slide"[^>]*/>', "", text)
        more = [(f"rId{100 + i}", "slide", t) for i, t in enumerate(self.slides)] + self.presentation_rels
        body = re.search(r"<Relationships[^>]*>(.*)</Relationships>", rels(more), re.S)[1]
        self.parts["ppt/_rels/presentation.xml.rels"] = text.replace("</Relationships>", body + "</Relationships>").encode("utf8")
        text = self.parts["ppt/presentation.xml"].decode("utf8")
        ids = "".join(f'<p:sldId id="{256 + i}" r:id="rId{100 + i}"/>' for i in range(len(self.slides)))
        text = re.sub(r"<p:sldIdLst>.*?</p:sldIdLst>", f"<p:sldIdLst>{ids}</p:sldIdLst>", text)
        text = re.sub(r"(<p:notesSz [^>]*/>)", lambda m: m[1] + self.lists, text)
        self.parts["ppt/presentation.xml"] = text.encode("utf8")
        text = self.parts["[Content_Types].xml"].decode("utf8")
        text = re.sub(r'<Override PartName="/ppt/(slides|notesSlides)/[^>]*/>', "", text)
        text = text.replace("<Override", "".join(f'<Default Extension="{e}" ContentType="{k}"/>' for e, k in self.defaults.items()) + "<Override", 1)
        text = text.replace("</Types>", "".join(f'<Override PartName="/{n}" ContentType="{k}"/>' for n, k in self.overrides) + "</Types>")
        self.parts["[Content_Types].xml"] = text.encode("utf8")
        with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as z:
            for name, data in self.parts.items():
                z.writestr(name, data)


def tables(base):
    deck = Deck(base)
    # A heading over the whole width, a cell over two rows and one over two columns and two rows, own
    # borders, margins and anchors.
    lines = line("lnL", 12700, "C00000") + line("lnR", 12700, "C00000") + line("lnT", 38100, "00B050") + line("lnB", 38100, "00B050")
    rows = [
        (500000, [cell("Heading", ' gridSpan="4"', rgb("1F4E79"), ' anchor="ctr"')] + [cell("", ' hMerge="1"')] * 3),
        (600000, [cell("Two rows", ' rowSpan="2"', lines + rgb("FFE699"), ' anchor="b"'), cell("B2", "", line("lnB", 25400, "0070C0", "dash")), cell("C2"), cell("D2", "", rgb("C5E0B3"), ' marL="360000" marT="180000"')]),
        (700000, [cell("", ' vMerge="1"'), cell("B3"), cell("Square", ' gridSpan="2" rowSpan="2"', rgb("F8CBAD"), ' anchor="ctr"'), cell("", ' hMerge="1"')]),
        (400000, [cell("A4"), cell("B4", "", "<a:noFill/>"), cell("", ' vMerge="1" gridSpan="2"'), cell("", ' vMerge="1" hMerge="1"')]),
    ]
    deck.slide(title("Merged cells") + frame(4, "Table 3", (900000, 1800000, 8000000, 2200000), TABLE, table([2000000, 1500000, 2500000, 2000000], rows)))
    # A table style, whose bands and heading give the fills and borders.
    styled = '<a:tblPr firstRow="1" bandRow="1"><a:tableStyleId>{5C22544A-7EE6-4342-B048-85BDC9FD1C3A}</a:tableStyleId></a:tblPr>'
    deck.slide(title("Table style") + frame(4, "Table 3", (900000, 1800000, 6000000, 1600000), TABLE, table([2000000] * 3, [(400000, [cell(f"{c}{r}") for c in "ABC"]) for r in range(1, 5)], styled)))
    # Text of several paragraphs with bullets and runs, and a table without a border or a fill.
    paragraphs = (
        '<a:p><a:pPr marL="285750" indent="-285750"><a:buFont typeface="Arial"/><a:buChar char="&#8226;"/></a:pPr><a:r><a:rPr lang="en-US" sz="1400" b="1"/><a:t>Bold</a:t></a:r><a:r><a:rPr lang="en-US" sz="1400"/><a:t> and plain</a:t></a:r></a:p>'
        '<a:p><a:pPr marL="285750" indent="-285750"><a:buFont typeface="Arial"/><a:buChar char="&#8226;"/></a:pPr><a:r><a:rPr lang="ko-KR" sz="1400"><a:solidFill><a:srgbClr val="C00000"/></a:solidFill></a:rPr><a:t>&#46160; &#48264;&#51704; &#51460;</a:t></a:r></a:p>'
    )
    plain = [
        (900000, [cell("x", paragraphs=paragraphs), cell("Right", paragraphs='<a:p><a:pPr algn="r"/><a:r><a:rPr lang="en-US" sz="1800" i="1"/><a:t>Right</a:t></a:r></a:p>')]),
        (400000, [cell("A2"), cell("B2")]),
    ]
    deck.slide(title("Text in cells") + frame(4, "Table 3", (900000, 1800000, 6000000, 1300000), TABLE, table([3500000, 2500000], plain)) + shape(6, "After 5", (900000, 4000000, 2000000, 700000), "After"))
    return deck


def objects(base):
    deck = Deck(base)
    deck.defaults = {"png": "image/png", "xlsx": CT + "spreadsheetml.sheet"}
    deck.part("ppt/media/image1.png", png(120, 60, (0x44, 0x72, 0xC4)))
    deck.part("ppt/media/image2.png", png(60, 60, (0xED, 0x7D, 0x31)))
    deck.part("ppt/embeddings/Microsoft_Excel_Worksheet1.xlsx", workbook())

    def ole(attributes, kind, box, picture):
        x, y, w, h = box
        return (
            f'<p:oleObj {attributes} imgW="{w}" imgH="{h}">{kind}<p:pic><p:nvPicPr><p:cNvPr id="0" name=""/><p:cNvPicPr/><p:nvPr/></p:nvPicPr>'
            f'<p:blipFill><a:blip r:embed="{picture}"/><a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr>{xfrm(*box)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic></p:oleObj>'
        )

    box = (900000, 1800000, 3600000, 1800000)
    deck.slide(
        title("Embedded workbook") + frame(4, "Object 3", box, OLE, ole('name="Worksheet" r:id="rId2" progId="Excel.Sheet.12"', "<p:embed/>", box, "rId3"), '<a:graphicFrameLocks noChangeAspect="1"/>'),
        [("rId2", "package", "../embeddings/Microsoft_Excel_Worksheet1.xlsx"), ("rId3", "image", "../media/image1.png")],
    )
    box = (900000, 1800000, 1200000, 1200000)
    deck.slide(
        title("As an icon") + frame(4, "Object 3", box, OLE, ole('name="Worksheet" showAsIcon="1" r:id="rId2" progId="Excel.Sheet.12"', '<p:embed followColorScheme="full"/>', box, "rId3"), '<a:graphicFrameLocks noChangeAspect="1"/>'),
        [("rId2", "package", "../embeddings/Microsoft_Excel_Worksheet1.xlsx"), ("rId3", "image", "../media/image2.png")],
    )
    box = (900000, 1800000, 3600000, 1800000)
    deck.slide(
        title("Linked workbook") + frame(4, "Object 3", box, OLE, ole('name="Worksheet" r:id="rId2" progId="Excel.Sheet.12"', '<p:link updateAutomatic="1"/>', box, "rId3"), '<a:graphicFrameLocks noChangeAspect="1"/>'),
        [("rId2", "oleObject", "file:///C:\\\\numbers\\\\sales.xlsx", 1), ("rId3", "image", "../media/image1.png")],
    )
    return deck


JUMP = "ppaction://hlinkshowjump?jump="


def link(kind, action="", rel="", sound="", more=""):
    act = f' action="{action}"' if action else ""
    snd = f'<a:snd r:embed="{sound}" name="{sound}.wav"/>' if sound else ""
    return f'<a:{kind} r:id="{rel}"{act}{more}>{snd}</a:{kind}>' if snd else f'<a:{kind} r:id="{rel}"{act}{more}/>'


def shows(base, setting):
    deck = Deck(base)
    deck.defaults = {"wav": "audio/x-wav"}
    for i, hz in enumerate((440, 660, 880), 1):
        deck.part(f"ppt/media/audio{i}.wav", tone(hz))
    sounds = [(f"rId{i + 1}", "audio", f"../media/audio{i}.wav") for i in (1, 2, 3)]
    column = lambda i: (600000 + (i % 4) * 2800000, 1700000 + (i // 4) * 1100000, 2500000, 800000)
    # What a click does.
    actions = [
        ("next", link("hlinkClick", JUMP + "nextslide")), ("previous", link("hlinkClick", JUMP + "previousslide")),
        ("first", link("hlinkClick", JUMP + "firstslide")), ("last", link("hlinkClick", JUMP + "lastslide")),
        ("last viewed", link("hlinkClick", JUMP + "lastslideviewed")), ("end", link("hlinkClick", JUMP + "endshow")),
        ("custom show", link("hlinkClick", "ppaction://customshow?id=0")), ("and back", link("hlinkClick", "ppaction://customshow?id=1&amp;return=true")),
        ("web", link("hlinkClick", "", "rId5", more=' tooltip="A web page"')), ("slide 3", link("hlinkClick", "ppaction://hlinksldjump", "rId6")),
        ("sound", link("hlinkClick", "ppaction://noaction", "", "rId2", ' highlightClick="1"')), ("program", link("hlinkClick", "ppaction://program", "rId7")),
    ]
    links = sounds + [("rId5", "hyperlink", "https://example.com/a?b=1", 1), ("rId6", "slide", "slide3.xml"), ("rId7", "hyperlink", "file:///C:\\\\tools\\\\calc.exe", 1)]
    comments = [("rId8", "comments", "../comments/comment1.xml")]
    sound = '<p:sndAc><p:stSnd loop="1"><p:snd r:embed="rId3" name="tone2.wav"/></p:stSnd></p:sndAc>'
    deck.slide(
        title("Click") + "".join(shape(4 + i, f"Click {n}", column(i), n, act) for i, (n, act) in enumerate(actions)),
        links + comments, f'<p:transition spd="slow" advTm="3000"><p:push dir="u"/>{sound}</p:transition>',
    )
    # What the pointer standing over a shape does, and both on one shape and on a run of text.
    hover = [
        ("next", link("hlinkHover", JUMP + "nextslide"), ""), ("web", link("hlinkHover", "", "rId5"), ""),
        ("slide 3", link("hlinkHover", "ppaction://hlinksldjump", "rId6"), ""), ("sound", link("hlinkHover", "ppaction://noaction", "", "rId4"), ""),
        ("both", link("hlinkClick", JUMP + "firstslide") + link("hlinkHover", JUMP + "lastslide"), ""),
        ("run hover", "", link("hlinkMouseOver", JUMP + "nextslide")), ("run both", "", link("hlinkClick", "", "rId5") + link("hlinkMouseOver", "ppaction://hlinksldjump", "rId6")),
    ]
    deck.slide(title("Pointer over") + "".join(shape(4 + i, f"Over {n}", column(i), n, act, run) for i, (n, act, run) in enumerate(hover)), links, '<p:transition advClick="0" advTm="1500"/>')
    deck.slide(title("Third"), [("rId2", "comments", "../comments/comment2.xml")], '<p:transition><p:sndAc><p:endSnd/></p:sndAc></p:transition>')
    deck.slide(title("Hidden"), hidden=True)
    deck.slide(title("Fifth"))
    kind = CT + "presentationml.comments+xml"
    note = lambda a, i, at, x, y, text: f'<p:cm authorId="{a}" dt="{at}" idx="{i}"><p:pos x="{x}" y="{y}"/><p:text>{text}</p:text></p:cm>'
    deck.part("ppt/comments/comment1.xml", DECL + f'<p:cmLst {NS}>' + note(0, 1, "2004-05-06T07:08:09.120", 100, 200, "First comment") + note(1, 1, "2005-06-07T08:09:10.000", 1000, 300, "&#46160; &#48264;&#51704; &#47700;&#47784;&#10;on two lines") + "</p:cmLst>", kind)
    deck.part("ppt/comments/comment2.xml", DECL + f'<p:cmLst {NS}>' + note(0, 2, "2004-05-07T00:00:00.000", 10, 10, "Third slide") + "</p:cmLst>", kind)
    deck.part("ppt/commentAuthors.xml", DECL + f'<p:cmAuthorLst {NS}><p:cmAuthor id="0" name="Ada Example" initials="AE" lastIdx="2" clrIdx="0"/><p:cmAuthor id="1" name="&#44608;&#49436;&#50672;" initials="KS" lastIdx="1" clrIdx="1"/></p:cmAuthorLst>', CT + "presentationml.commentAuthors+xml")
    deck.part("ppt/presProps.xml", DECL + f'<p:presentationPr {NS}>{setting}</p:presentationPr>', CT + "presentationml.presProps+xml")
    deck.presentation_rels = [("rId90", "commentAuthors", "commentAuthors.xml"), ("rId91", "presProps", "presProps.xml")]
    of = lambda *n: "".join(f'<p:sld r:id="rId{99 + i}"/>' for i in n)
    deck.lists = f'<p:custShowLst><p:custShow name="Short" id="0"><p:sldLst>{of(1, 3)}</p:sldLst></p:custShow><p:custShow name="&#44144;&#44845;&#47196;" id="1"><p:sldLst>{of(5, 3, 1, 3)}</p:sldLst></p:custShow></p:custShowLst>'
    return deck


KIOSK = f'<p:showPr loop="1" useTimings="0"><p:kiosk restart="120000"/><p:sldRg st="2" end="4"/><p:penClr><a:srgbClr val="00B050"/></p:penClr></p:showPr>'
WINDOW = '<p:showPr showNarration="0" showAnimation="0"><p:browse showScrollbar="1"/><p:custShow id="1"/><p:penClr><a:schemeClr val="accent2"/></p:penClr></p:showPr>'


def borders(base):
    deck = Deck(base)
    none = "".join(f"<a:{side}><a:noFill/></a:{side}>" for side in ("lnL", "lnR", "lnT", "lnB"))
    # Cells without some or all of their borders, diagonals, and lines of other compounds and dashes.
    rows = [
        (500000, [cell("No borders", "", none), cell("Top only", "", "".join(f"<a:{side}><a:noFill/></a:{side}>" for side in ("lnL", "lnR")) + line("lnT", 25400, "7030A0") + "<a:lnB><a:noFill/></a:lnB>"), cell("As the table", "", "")]),
        (600000, [cell("Down", "", line("lnTlToBr", 12700, "C00000")), cell("Up", "", line("lnBlToTr", 19050, "0070C0", "sysDot")), cell("Both", "", line("lnTlToBr", 12700, "C00000") + line("lnBlToTr", 12700, "C00000"))]),
        (500000, [cell("Double", "", line("lnB", 57150, "00B050").replace('cmpd="sng"', 'cmpd="dbl"')), cell("Dash", "", line("lnB", 28575, "00B050", "lgDashDot")), cell("Half", "", '<a:lnB w="38100"><a:solidFill><a:srgbClr val="C00000"><a:alpha val="50000"/></a:srgbClr></a:solidFill></a:lnB>')]),
    ]
    deck.slide(title("Borders") + frame(4, "Table 3", (900000, 1800000, 7500000, 1600000), TABLE, table([2500000] * 3, rows)))
    # Right to left, text along the side, gradient fill, all margins at none, a row higher than its text.
    gradient = '<a:gradFill><a:gsLst><a:gs pos="0"><a:srgbClr val="FFFFFF"/></a:gs><a:gs pos="100000"><a:srgbClr val="1F4E79"/></a:gs></a:gsLst><a:lin ang="5400000" scaled="0"/></a:gradFill>'
    rows = [
        (900000, [cell("First"), cell("Along", "", "", ' vert="vert"'), cell("Up", "", "", ' vert="vert270" anchor="ctr"')]),
        (300000, [cell("Gradient", "", gradient), cell("No margin", "", "", ' marL="0" marR="0" marT="0" marB="0"'), cell("Half", "", '<a:solidFill><a:srgbClr val="FFC000"><a:alpha val="50000"/></a:srgbClr></a:solidFill>')]),
    ]
    deck.slide(title("Right to left") + frame(4, "Table 3", (900000, 1800000, 7500000, 1300000), TABLE, table([2000000, 2500000, 3000000], rows, '<a:tblPr rtl="1" firstRow="1"/>')))
    # A table in the place of a placeholder, and one of a single cell with a link in its text.
    held = frame(4, "Content 3", (900000, 1800000, 5000000, 800000), TABLE, table([2500000] * 2, [(400000, [cell("In a"), cell("placeholder")]), (400000, [cell("a"), cell("b")])]))
    held = held.replace("<p:nvPr/>", '<p:nvPr><p:ph idx="1"/></p:nvPr>', 1)
    linked = '<a:p><a:r><a:rPr lang="en-US" sz="1400"><a:hlinkClick r:id="rId2"/></a:rPr><a:t>A link</a:t></a:r></a:p>'
    single = frame(5, "Table 4", (900000, 3200000, 3000000, 500000), TABLE, table([3000000], [(500000, [cell("x", paragraphs=linked)])]))
    deck.slide(title("In a placeholder") + held + single, [("rId2", "hyperlink", "https://example.com/", True)])
    return deck


def media(base, clip, song):
    """Sounds and films in shapes: embedded, linked, and a track of a disc."""
    deck = Deck(base)
    deck.part("ppt/media/tone1.wav", tone(440)); deck.defaults["wav"] = "audio/x-wav"
    deck.part("ppt/media/clip1.mp4", clip); deck.defaults["mp4"] = "video/mp4"
    deck.part("ppt/media/song1.mp3", song); deck.defaults["mp3"] = "audio/mpeg"
    deck.part("ppt/media/poster1.png", png(64, 36, (31, 78, 121))); deck.defaults["png"] = "image/png"

    def played(i, name, x, kind, more=""):
        return (
            f'<p:pic><p:nvPicPr><p:cNvPr id="{i}" name="{name}"><a:hlinkClick r:id="" action="ppaction://media"/></p:cNvPr><p:cNvPicPr><a:picLocks noChangeAspect="1"/></p:cNvPicPr>'
            f'<p:nvPr>{kind}{more}</p:nvPr></p:nvPicPr><p:blipFill><a:blip r:embed="rId9"/><a:stretch><a:fillRect/></a:stretch></p:blipFill>'
            f'<p:spPr>{xfrm(x, 2000000, 1600000, 900000)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic>'
        )

    def embedded(rid):
        return f'<p:extLst><p:ext uri="{{DAA4B4D4-6D71-4841-9C94-3DE7FCFB9230}}"><p14:media xmlns:p14="http://schemas.microsoft.com/office/powerpoint/2010/main" r:embed="{rid}"/></p:ext></p:extLst>'

    def node(tag, spid, more="", inner="", volume="80000"):
        return (
            f'<p:{tag}{more}><p:cMediaNode vol="{volume}"{inner}><p:cTn id="{spid + 40}" fill="hold" display="0"><p:stCondLst><p:cond delay="indefinite"/></p:stCondLst></p:cTn>'
            f'<p:tgtEl><p:spTgt spid="{spid}"/></p:tgtEl></p:cMediaNode></p:{tag}>'
        )

    def timing(nodes):
        return f'<p:timing><p:tnLst><p:par><p:cTn id="1" dur="indefinite" restart="never" nodeType="tmRoot"><p:childTnLst>{nodes}</p:childTnLst></p:cTn></p:par></p:tnLst></p:timing>'

    poster = ("rId9", "image", "../media/poster1.png")
    ms = "http://schemas.microsoft.com/office/2007/relationships/media"
    deck.slide(
        title("Embedded")
        + played(4, "Wave 3", 900000, '<a:wavAudioFile r:embed="rId2" name="tone1.wav"/>')
        + played(5, "Song 4", 2900000, '<a:audioFile r:link="rId3"/>', embedded("rId4"))
        + played(6, "Clip 5", 4900000, '<a:videoFile r:link="rId5"/>', embedded("rId6")),
        [("rId2", "audio", "../media/tone1.wav"), ("rId3", "audio", "../media/song1.mp3"), ("rId4", ms, "../media/song1.mp3"), ("rId5", "video", "../media/clip1.mp4"), ("rId6", ms, "../media/clip1.mp4"), poster],
        timing(node("audio", 4, "", ' showWhenStopped="0"') + node("audio", 5, "", ' numSld="3"') + node("video", 6, ' fullScrn="1"', ' mute="1"')),
    )
    deck.slide(
        title("Linked")
        + played(4, "Wave 3", 900000, '<a:audioFile r:link="rId2"/>')
        + played(5, "Film 4", 2900000, '<a:videoFile r:link="rId3"/>')
        + played(6, "Song 5", 4900000, '<a:audioFile r:link="rId4"/>')
        + played(7, "Disc 6", 6900000, '<a:audioCd><a:st track="2" time="5"/><a:end track="3" time="65"/></a:audioCd>'),
        [("rId2", "audio", "file:///C:/sounds/bell.wav", True), ("rId3", "video", "file:///C:/films/trip.avi", True), ("rId4", "audio", "file:///C:/sounds/tune.mid", True), poster],
        timing(node("audio", 4) + node("video", 5) + node("audio", 6) + node("audio", 7)),
    )
    return deck


def links(base):
    """Every kind of action on a shape, in a text box and in the text of a placeholder, and links of objects."""
    deck = Deck(base)
    deck.defaults = {"wav": "audio/x-wav", "png": "image/png", "xlsx": CT + "spreadsheetml.sheet"}
    deck.part("ppt/media/audio1.wav", tone(440))
    deck.part("ppt/media/image1.png", png(120, 60, (0x44, 0x72, 0xC4)))
    deck.part("ppt/embeddings/Microsoft_Excel_Worksheet1.xlsx", workbook())
    column = lambda i: (600000 + (i % 4) * 2800000, 1700000 + (i // 4) * 1100000, 2500000, 800000)
    there = [
        ("rId2", "audio", "../media/audio1.wav"), ("rId3", "hyperlink", "other.pptx", 1), ("rId4", "hyperlink", "file:///C:\\papers\\my%20report.docx", 1),
        ("rId5", "hyperlink", "mailto:ada@example.com?subject=Hello%20there", 1), ("rId6", "hyperlink", "https://example.com/page#part", 1),
        ("rId7", "hyperlink", "file:///C:\\Program%20Files\\a%20b.exe", 1), ("rId8", "slide", "slide3.xml"), ("rId9", "hyperlink", "../notes/plan.txt", 1),
    ]
    acts = [
        ("other deck", "ppaction://hlinkpres?slideindex=2&amp;slidetitle=Some title", "rId3", "", ""), ("file", "ppaction://hlinkfile", "rId4", "", ""),
        ("mail", "", "rId5", "", ""), ("anchor", "", "rId6", "", ""), ("macro", "ppaction://macro?name=DoIt", "", "", ""),
        ("next with sound", JUMP + "nextslide", "", "rId2", ""), ("stop sounds", JUMP + "nextslide", "", "", ' endSnd="1"'),
        ("program", "ppaction://program", "rId7", "", ""), ("slide with a tip", "ppaction://hlinksldjump", "rId8", "", ' tooltip="To the third"'),
        ("relative file", "ppaction://hlinkfile", "rId9", "", ' tooltip="The plan"'), ("back to the show", "ppaction://customshow?id=0&amp;return=true", "", "", ""),
    ]
    on = lambda kind: [(n, link(kind, a, r, s, m)) for n, a, r, s, m in acts]
    deck.slide(title("On shapes") + "".join(shape(4 + i, f"Click {n}", column(i), n, a) for i, (n, a) in enumerate(on("hlinkClick"))), there)
    deck.slide(title("On texts") + "".join(shape(4 + i, f"Text {n}", column(i), n, "", a) for i, (n, a) in enumerate(on("hlinkClick"))), there)
    run = lambda text, props="": f'<a:r><a:rPr lang="en-US">{props}</a:rPr><a:t>{text}</a:t></a:r>'
    body = "".join(f"<a:p>{run('go to ')}{run(n, a)}{run(' now')}</a:p>" for n, a in on("hlinkClick")[:6]) + f"<a:p>{run('over it', link('hlinkMouseOver', JUMP + 'lastslide'))}</a:p>"
    held = f'<p:sp><p:nvSpPr><p:cNvPr id="4" name="Content 3"/><p:cNvSpPr><a:spLocks noGrp="1"/></p:cNvSpPr><p:nvPr><p:ph idx="1"/></p:nvPr></p:nvSpPr><p:spPr/><p:txBody><a:bodyPr/><a:lstStyle/>{body}</p:txBody></p:sp>'
    named = title("x").replace(run("x").replace("></a:rPr>", "/>"), run("A ") + run("title", link("hlinkClick", "", "rId6")))
    deck.slide(named + held, there)
    objects = [
        ("opened", "<p:embed/>", "rId10", link("hlinkClick", "ppaction://ole?verb=0")), ("edited", "<p:embed/>", "rId10", link("hlinkClick", "ppaction://ole?verb=1")),
        ("a range", '<p:link updateAutomatic="1"/>', "rId11", ""), ("by hand", "<p:link/>", "rId12", ""), ("beside it", '<p:link updateAutomatic="1"/>', "rId13", ""),
    ]
    shown = ""
    for i, (n, kind, rid, act) in enumerate(objects):
        box = column(i)
        shown += frame(
            4 + i, f"Object {n}", box, OLE,
            f'<p:oleObj name="Worksheet" r:id="{rid}" imgW="{box[2]}" imgH="{box[3]}" progId="Excel.Sheet.12">{kind}<p:pic><p:nvPicPr><p:cNvPr id="0" name=""/><p:cNvPicPr/><p:nvPr/></p:nvPicPr>'
            f'<p:blipFill><a:blip r:embed="rId14"/><a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr>{xfrm(*box)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic></p:oleObj>',
            '<a:graphicFrameLocks noChangeAspect="1"/>',
        ).replace(f'name="Object {n}"/>', f'name="Object {n}">{act}</p:cNvPr>')
    deck.slide(title("Objects") + shown, [
        ("rId10", "package", "../embeddings/Microsoft_Excel_Worksheet1.xlsx"), ("rId11", "oleObject", "file:///C:\\numbers\\sales.xlsx!Sheet1!R1C1:R3C3", 1),
        ("rId12", "oleObject", "file:///C:\\numbers\\my%20costs.xlsx", 1), ("rId13", "oleObject", "sales.xlsx", 1), ("rId14", "image", "../media/image1.png"),
    ])
    deck.lists = '<p:custShowLst><p:custShow name="Short" id="0"><p:sldLst><p:sld r:id="rId100"/><p:sld r:id="rId102"/></p:sldLst></p:custShow></p:custShowLst>'
    return deck


def adjustments(base, presets):
    """Every preset with adjustments, wide and tall: as it stands, and with one value after another at two others.
    The name of a shape states the preset, the box and the values."""
    ns = "{http://schemas.openxmlformats.org/drawingml/2006/main}"
    boxes = {"wide": (900_000, 600_000), "tall": (600_000, 900_000)}
    cases = []
    for preset in ElementTree.parse(presets).getroot():
        values = [(g.get("name"), int(g.get("fmla").split()[1])) for g in preset.findall(f"{ns}avLst/{ns}gd")]
        if not values:
            continue
        sets = [dict(values)]
        for name, value in values:
            for share in (0.8, 0.5):
                # A default of nothing gets a value that shows.
                sets.append({**dict(values), name: round(value * share) if value else round(20_000 * share)})
        cases += [(preset.tag, box, one) for box in boxes for one in sets]
    deck, across, down = Deck(base), 12, 7
    for page in range(0, len(cases), across * down):
        shapes = ""
        for i, (preset, box, values) in enumerate(cases[page:page + across * down]):
            w, h = boxes[box]
            name = " ".join([preset, box, *(f"{n}={v}" for n, v in values.items())])
            guides = "".join(f'<a:gd name="{n}" fmla="val {v}"/>' for n, v in values.items())
            tag = "p:cxnSp" if "onnector" in preset else "p:sp"
            kind = "CxnSp" if tag == "p:cxnSp" else "Sp"
            shapes += (
                f'<{tag}><p:nv{kind}Pr><p:cNvPr id="{i + 2}" name="{name}"/><p:cNv{kind}Pr/><p:nvPr/></p:nv{kind}Pr><p:spPr>'
                f'{xfrm(60_000 + i % across * 1_000_000, 40_000 + i // across * 960_000, w, h)}<a:prstGeom prst="{preset}"><a:avLst>{guides}</a:avLst></a:prstGeom>'
                f'<a:ln w="9525"><a:solidFill><a:srgbClr val="203040"/></a:solidFill></a:ln></p:spPr></{tag}>'
            )
        deck.slide(shapes)
    return deck


def main():
    if len(sys.argv) not in (3, 4, 6):
        raise SystemExit(__doc__)
    base, out = Path(sys.argv[1]), Path(sys.argv[2])
    out.mkdir(parents=True, exist_ok=True)
    tables(base).write(out / "old-tables.pptx")
    objects(base).write(out / "old-objects.pptx")
    shows(base, KIOSK).write(out / "old-shows.pptx")
    shows(base, WINDOW).write(out / "old-window.pptx")
    borders(base).write(out / "old-borders.pptx")
    links(base).write(out / "old-links.pptx")
    if len(sys.argv) > 3:
        adjustments(base, sys.argv[3]).write(out / "old-adjust.pptx")
    if len(sys.argv) == 6:
        clip, song = (Path(p).read_bytes() for p in sys.argv[4:])
        media(base, clip, song).write(out / "old-media.pptx")


if __name__ == "__main__":
    main()
