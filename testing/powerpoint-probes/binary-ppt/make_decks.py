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


# ECMA-376 `ST_TextAutonumberScheme`.
KINDS_OF_NUMBERS = (
    "alphaLcParenBoth alphaUcParenBoth alphaLcParenR alphaUcParenR alphaLcPeriod alphaUcPeriod arabicParenBoth arabicParenR arabicPeriod arabicPlain "
    "romanLcParenBoth romanUcParenBoth romanLcParenR romanUcParenR romanLcPeriod romanUcPeriod circleNumDbPlain circleNumWdBlackPlain circleNumWdWhitePlain "
    "arabicDbPeriod arabicDbPlain ea1ChsPeriod ea1ChsPlain ea1ChtPeriod ea1ChtPlain ea1JpnChsDbPeriod ea1JpnKorPlain ea1JpnKorPeriod arabic1Minus arabic2Minus "
    "hebrew2Minus thaiAlphaPeriod thaiAlphaParenR thaiAlphaParenBoth thaiNumPeriod thaiNumParenR thaiNumParenBoth hindiAlphaPeriod hindiNumPeriod hindiNumParenR hindiAlpha1Period"
).split()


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


def checks(w, h):
    """A picture whose colours change across and down, with a red corner."""
    rows = b"".join(
        b"\0" + b"".join(bytes((255, 0, 0)) if x < w // 4 and y < h // 4 else bytes((x * 255 // w, y * 255 // h, 255 - x * 255 // w)) for x in range(w))
        for y in range(h)
    )
    plain = png(w, h, (0, 0, 0))
    chunk = lambda k, d: struct.pack(">I", len(d)) + k + d + struct.pack(">I", zlib.crc32(k + d))
    return plain[:33] + chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b"")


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

    def slide(self, shapes, links=(), after="", hidden=False, ground=""):
        n = len(self.slides) + 1
        name = f"ppt/slides/slide{n}.xml"
        self.part(
            name,
            DECL + f'<p:sld {NS}{" show=\"0\"" if hidden else ""}><p:cSld>{ground}<p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>'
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


def glowing(i, name, box, text, turn=0):
    """A shape with an effect the older format has no property for: it shows which description was read."""
    turned = f' rot="{turn}"' if turn else ""
    return (
        f'<p:sp><p:nvSpPr><p:cNvPr id="{i}" name="{name}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr>{xfrm(*box).replace("<a:xfrm>", f"<a:xfrm{turned}>")}'
        f'<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>{rgb("A0C0E0")}<a:ln w="25400">{rgb("204060")}</a:ln>'
        f'<a:effectLst><a:glow rad="101600"><a:srgbClr val="FF8000"/></a:glow></a:effectLst></p:spPr>'
        f'<p:txBody><a:bodyPr anchor="ctr"/><a:lstStyle/><a:p><a:pPr algn="ctr"/><a:r><a:rPr lang="en-US" sz="1400"/><a:t>{text}</a:t></a:r></a:p></p:txBody></p:sp>'
    )


def newer(base):
    """Shapes, tables and groups with something only newer versions describe, each of its own name and text, so that
    the older description of one can be altered beside its newer copy and read back."""
    deck = Deck(base)
    place = lambda n: (600000 + (n % 4) * 2800000, 1500000 + (n // 4) * 1200000, 2200000, 800000)
    deck.slide(title("Shapes") + "".join(glowing(4 + n, f"Shape {n + 1:02}", place(n), f"S{n + 1:02} text", 600000 if n == 7 else 0) for n in range(16)))
    one = lambda n: table([1500000] * 2, [(400000, [cell(f"T{n} left"), cell("right")]), (400000, [cell("a", '', line("lnB", 25400, "C00000")), cell("b")])])
    deck.slide(title("Tables") + "".join(frame(3 + n, f"Table {n}", (600000 + 3800000 * ((n - 1) % 3), 1600000 + 1600000 * ((n - 1) // 3), 3000000, 800000), TABLE, one(n)) for n in range(1, 5)))
    def group(i, n):
        x = 600000 + 5000000 * (n - 1)
        box = xfrm(x, 1600000, 4200000, 800000)[:-9] + f'<a:chOff x="{x}" y="1600000"/><a:chExt cx="4200000" cy="800000"/></a:xfrm>'
        return f'<p:grpSp><p:nvGrpSpPr><p:cNvPr id="{i}" name="Group {n}"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr>{box}</p:grpSpPr>' + "".join(
            glowing(i + 1 + k, f"Part {n}{k}", (x + 2200000 * k, 1600000, 2000000, 800000), f"G{n}{k} text") for k in range(2)) + "</p:grpSp>"
    deck.slide(title("Groups") + group(10, 1) + group(20, 2))
    return deck


def looks(base):
    """Fills, shadows, lines, pictures and texts, each differing from the shape beside it in one thing its name says."""
    deck = Deck(base)
    deck.part("ppt/media/image1.png", checks(32, 24))
    deck.defaults["png"] = "image/png"
    picture = [("rId2", "image", "../media/image1.png")]
    place = lambda n, across=8: (300_000 + (n % across) * 11_600_000 // across, 1_300_000 + (n // across) * 900_000, 9_800_000 // across, 650_000)

    def grid(heading, cases, links=(), across=8):
        """A slide of `cases`: the name of each, the look its `p:spPr` states, and more of the shape."""
        body = ""
        for n, (name, look, *more) in enumerate(cases):
            geometry, attributes, text = (list(more) + ["rect", "", ""][len(more):])
            words = text or f'<a:p><a:r><a:rPr lang="en-US" sz="800"/><a:t>{name}</a:t></a:r></a:p>'
            body += (
                f'<p:sp><p:nvSpPr><p:cNvPr id="{3 + n}" name="{name}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr>{xfrm(*place(n, across))}'
                f'<a:prstGeom prst="{geometry}"><a:avLst/></a:prstGeom>{look}</p:spPr><p:txBody>{attributes if attributes.startswith("<") else f"<a:bodyPr{attributes}/>"}<a:lstStyle/>{words}</p:txBody></p:sp>'
            )
        deck.slide(title(heading) + body, links)

    thin = f'<a:ln w="9525">{rgb("404040")}</a:ln>'
    stop = lambda at, value, more="": f'<a:gs pos="{at}"><a:srgbClr val="{value}">{more}</a:srgbClr></a:gs>'
    two = stop(0, "FF0000") + stop(100000, "0000FF")
    three = stop(0, "FF0000") + stop(50000, "FFFF00") + stop(100000, "0000FF")
    shade = lambda stops, way, more="": f'<a:gradFill{more}><a:gsLst>{stops}</a:gsLst>{way}</a:gradFill>{thin}'
    along = lambda degrees, scaled=0: f'<a:lin ang="{degrees * 60000}" scaled="{scaled}"/>'
    out = lambda path, l, t, r, b: f'<a:path path="{path}"><a:fillToRect l="{l}" t="{t}" r="{r}" b="{b}"/></a:path>'
    grid("Gradients", [
        *((f"two at {a}", shade(two, along(a))) for a in (0, 45, 90, 135, 180, 225, 270, 315)),
        *((f"three at {a}", shade(three, along(a))) for a in (0, 45, 90, 270)),
        ("scaled", shade(two, along(45, 1))), ("with the shape", shade(two, along(45), ' rotWithShape="1"')),
        ("mirrored", shade(stop(0, "FF0000") + stop(50000, "0000FF") + stop(100000, "FF0000"), along(90))),
        ("mirrored aside", shade(stop(0, "FF0000") + stop(30000, "0000FF") + stop(100000, "FF0000"), along(90))),
        ("uneven", shade(stop(0, "FF0000") + stop(20000, "FFFF00") + stop(70000, "00B050") + stop(100000, "0000FF"), along(90))),
        ("inside", shade(stop(20000, "FF0000") + stop(80000, "0000FF"), along(90))),
        ("clear ends", shade(stop(0, "FF0000", '<a:alpha val="20000"/>') + stop(100000, "0000FF", '<a:alpha val="80000"/>'), along(90))),
        ("clear middle", shade(stop(0, "FF0000") + stop(50000, "FFFF00", '<a:alpha val="30000"/>') + stop(100000, "0000FF"), along(90))),
        ("rect middle", shade(two, out("rect", 50000, 50000, 50000, 50000))), ("rect corner", shade(two, out("rect", 0, 0, 100000, 100000))),
        ("circle middle", shade(three, out("circle", 50000, 50000, 50000, 50000))), ("shape", shade(three, out("shape", 50000, 50000, 50000, 50000))),
        ("theme stops", shade('<a:gs pos="0"><a:schemeClr val="accent1"><a:lumMod val="40000"/><a:lumOff val="60000"/></a:schemeClr></a:gs><a:gs pos="100000"><a:schemeClr val="accent2"/></a:gs>', along(90))),
        ("a line", f'{rgb("FFFFFF")}<a:ln w="76200"><a:gradFill><a:gsLst>{three}</a:gsLst>{along(0)}</a:gradFill></a:ln>'),
    ])
    flat = rgb("A0C0E0") + thin
    outer = lambda more, inner='<a:srgbClr val="800000"/>': f"{flat}<a:effectLst><a:outerShdw{more}>{inner}</a:outerShdw></a:effectLst>"
    half = '<a:srgbClr val="800000"><a:alpha val="50000"/></a:srgbClr>'
    grid("Shadows", [
        *((f"to {a}", outer(f' dist="76200" dir="{a * 60000}" algn="ctr" rotWithShape="0"')) for a in (0, 45, 90, 135, 180, 225, 270, 315)),
        ("half clear", outer(' dist="76200" dir="2700000" algn="ctr" rotWithShape="0"', half)),
        ("blurred", outer(' blurRad="76200" dist="76200" dir="2700000" algn="ctr" rotWithShape="0"', half)),
        ("larger", outer(' dist="0" dir="0" sx="120000" sy="120000" algn="ctr" rotWithShape="0"', half)),
        ("larger from a corner", outer(' dist="0" dir="0" sx="120000" sy="120000" algn="br" rotWithShape="0"', half)),
        ("flattened", outer(' dist="0" dir="0" sy="50000" kx="-2453608" algn="bl" rotWithShape="0"', half)),
        ("flattened back", outer(' dist="0" dir="0" sy="-50000" kx="2453608" algn="bl" rotWithShape="0"', half)),
        ("inner", f'{flat}<a:effectLst><a:innerShdw dist="76200" dir="2700000">{half}</a:innerShdw></a:effectLst>'),
        *((f"preset {n}", f'{flat}<a:effectLst><a:prstShdw prst="shdw{n}" dist="76200" dir="2700000">{half}</a:prstShdw></a:effectLst>') for n in (1, 3, 5, 13, 14, 17, 18)),
        ("of a line", f'<a:noFill/>{thin}<a:effectLst><a:outerShdw dist="76200" dir="2700000" algn="ctr" rotWithShape="0">{half}</a:outerShdw></a:effectLst>'),
        ("of a text", f'<a:noFill/><a:ln><a:noFill/></a:ln><a:effectLst><a:outerShdw dist="38100" dir="2700000" algn="ctr" rotWithShape="0">{half}</a:outerShdw></a:effectLst>'),
    ])
    drawn = lambda attributes="", more="", width=57150: f'{rgb("F0F0F0")}<a:ln w="{width}"{attributes}>{rgb("204060")}{more}</a:ln>'
    dash = lambda kind: f'<a:prstDash val="{kind}"/>'
    grid("Lines", [
        *((f"dash {d}", drawn("", dash(d))) for d in ("dot", "dash", "lgDash", "dashDot", "lgDashDot", "lgDashDotDot", "sysDash", "sysDot", "sysDashDot", "sysDashDotDot")),
        ("dash of its own", drawn("", '<a:custDash><a:ds d="300000" sp="100000"/><a:ds d="100000" sp="100000"/></a:custDash>')),
        *((f"cap {c}", drawn(f' cap="{c}"', dash("dash"))) for c in ("rnd", "sq", "flat")),
        *((f"{c} line", drawn(f' cmpd="{c}"')) for c in ("dbl", "thickThin", "thinThick", "tri")),
        ("round join", drawn("", "<a:round/>")), ("bevel join", drawn("", "<a:bevel/>")), ("miter join", drawn("", '<a:miter lim="800000"/>')), ("low miter", drawn("", '<a:miter lim="200000"/>')),
        ("inside", drawn(' algn="in"')), ("half clear", f'{rgb("F0F0F0")}<a:ln w="57150"><a:solidFill><a:srgbClr val="204060"><a:alpha val="50000"/></a:srgbClr></a:solidFill></a:ln>'),
        ("pattern line", f'{rgb("F0F0F0")}<a:ln w="76200"><a:pattFill prst="wdUpDiag"><a:fgClr><a:srgbClr val="C00000"/></a:fgClr><a:bgClr><a:srgbClr val="FFFFFF"/></a:bgClr></a:pattFill></a:ln>'),
        ("hair", drawn("", "", 0)),
    ])
    blip = lambda more="": f'<a:blip r:embed="rId2">{more}</a:blip>'
    tile = lambda more: f'<a:blipFill dpi="0" rotWithShape="0">{blip()}<a:srcRect/><a:tile {more}/></a:blipFill>{thin}'
    pattern = lambda kind: f'<a:pattFill prst="{kind}"><a:fgClr><a:srgbClr val="C00000"/></a:fgClr><a:bgClr><a:srgbClr val="FFFF99"/></a:bgClr></a:pattFill>{thin}'
    even = 'tx="0" ty="0" sx="100000" sy="100000"'
    grid("Pictures and patterns as fills", [
        ("stretched", f'<a:blipFill dpi="0" rotWithShape="0">{blip()}<a:srcRect/><a:stretch><a:fillRect/></a:stretch></a:blipFill>{thin}'),
        ("stretched inside", f'<a:blipFill dpi="0" rotWithShape="0">{blip()}<a:srcRect/><a:stretch><a:fillRect l="10000" t="20000" r="30000" b="10000"/></a:stretch></a:blipFill>{thin}'),
        ("clear", f"""<a:blipFill dpi="0" rotWithShape="0">{blip('<a:alphaModFix amt="40000"/>')}<a:srcRect/><a:stretch><a:fillRect/></a:stretch></a:blipFill>{thin}"""),
        ("tiled", tile(f'{even} flip="none" algn="tl"')), ("tiled half", tile('tx="0" ty="0" sx="50000" sy="50000" flip="none" algn="tl"')),
        ("tiled moved", tile('tx="95250" ty="47625" sx="100000" sy="100000" flip="none" algn="tl"')), ("tiled from the middle", tile(f'{even} flip="none" algn="ctr"')),
        ("tiled mirrored", tile(f'{even} flip="xy" algn="tl"')),
        *((f"pattern {k}", pattern(k)) for k in ("pct5", "pct50", "wdUpDiag", "cross", "smCheck", "horzBrick", "weave", "lgConfetti")),
    ], picture)
    body = ""
    for n, (name, change, crop) in enumerate([
        ("plain", "", ""), ("bright", '<a:lum bright="30000"/>', ""), ("dark", '<a:lum bright="-30000"/>', ""), ("much contrast", '<a:lum contrast="40000"/>', ""),
        ("little contrast", '<a:lum contrast="-40000"/>', ""), ("washed out", '<a:lum bright="70000" contrast="-70000"/>', ""), ("grey", "<a:grayscl/>", ""),
        ("black and white", '<a:biLevel thresh="50000"/>', ""), ("a colour cleared", '<a:clrChange><a:clrFrom><a:srgbClr val="FF0000"/></a:clrFrom><a:clrTo><a:srgbClr val="FF0000"><a:alpha val="0"/></a:srgbClr></a:clrTo></a:clrChange>', ""),
        ("two tones", '<a:duotone><a:srgbClr val="000080"/><a:srgbClr val="FFFF80"/></a:duotone>', ""), ("half clear", '<a:alphaModFix amt="50000"/>', ""),
        ("cropped", "", ' l="25000" t="10000" r="5000" b="20000"'), ("cropped outwards", "", ' l="-20000" r="-20000"'),
    ]):
        body += (
            f'<p:pic><p:nvPicPr><p:cNvPr id="{3 + n}" name="{name}"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr><p:blipFill>{blip(change)}<a:srcRect{crop}/><a:stretch><a:fillRect/></a:stretch></p:blipFill>'
            f'<p:spPr>{xfrm(*place(n))}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic>'
        )
    deck.slide(title("Pictures") + body, picture)
    solid = '<a:sp3d extrusionH="152400"><a:extrusionClr><a:srgbClr val="804000"/></a:extrusionClr></a:sp3d>'
    seen = lambda camera, turn="": f'<a:scene3d><a:camera prst="{camera}">{turn}</a:camera><a:lightRig rig="legacyFlat3" dir="b"/></a:scene3d>'
    grid("Depth", [
        *((f"seen from {c}", flat + seen(c) + solid) for c in ("legacyObliqueTopRight", "legacyObliqueBottomLeft", "legacyObliqueFront", "legacyPerspectiveTopRight", "legacyPerspectiveFront", "orthographicFront", "isometricTopUp")),
        ("turned", flat + seen("orthographicFront", '<a:rot lat="1200000" lon="2400000" rev="0"/>') + solid),
        ("bevelled", flat + seen("orthographicFront") + '<a:sp3d><a:bevelT w="101600" h="50800"/></a:sp3d>'),
    ])
    words = lambda paragraph, run, text="Words 가나": f'<a:p><a:pPr{paragraph}/><a:r><a:rPr lang="en-US" sz="1200"{run[0]}>{run[1]}</a:rPr><a:t>{text}</a:t></a:r></a:p>'
    plain = "<a:noFill/>" + thin
    many = lambda paragraph, inner="", text="One\tTwo\tThree 가나다라 마바사, 아자차카 타파하.": f'<a:p><a:pPr{paragraph}>{inner}</a:pPr><a:r><a:rPr lang="ko-KR" altLang="en-US" sz="1000"/><a:t>{text}</a:t></a:r></a:p>'
    kinds = "".join(f'<a:tab pos="{at}" algn="{kind}"/>' for at, kind in ((400_000, "l"), (900_000, "ctr"), (1_400_000, "r"), (1_900_000, "dec")))
    grid("Texts", [
        ("tab stops", plain, "rect", "", many("", f"<a:tabLst>{kinds}</a:tabLst>", "a\tb\tc\t1.25\td")), ("tabs apart", plain, "rect", "", many(' defTabSz="300000"')),
        ("right to left", plain, "rect", "", many(' algn="r" rtl="1"')), ("no word breaks", plain, "rect", "", many(' latinLnBrk="1"')),
        ("no Asian rules", plain, "rect", "", many(' eaLnBrk="0"')), ("no hanging", plain, "rect", "", many(' hangingPunct="0"')),
        *((f"on the line {a}", plain, "rect", "", f'<a:p><a:pPr fontAlgn="{a}"/><a:r><a:rPr lang="en-US" sz="800"/><a:t>small </a:t></a:r><a:r><a:rPr lang="en-US" sz="2400"/><a:t>Large</a:t></a:r></a:p>') for a in ("base", "t", "ctr", "b")),
        ("justified", plain, "rect", "", many(' algn="just"')), ("distributed", plain, "rect", "", many(' algn="dist"')),
        ("languages", plain, "rect", "", '<a:p>' + "".join(f'<a:r><a:rPr lang="{l}" sz="1000"{m}/><a:t>{t} </a:t></a:r>' for l, m, t in (("en-GB", "", "grey"), ("fr-FR", ' altLang="ko-KR"', "gris"), ("ja-JP", "", "灰色"), ("zh-CN", "", "灰色"), ("ko-KR", ' noProof="1"', "회색"))) + "</a:p>"),
        ("struck", plain, "rect", "", words("", (' strike="sngStrike"', ""))), ("two lines under", plain, "rect", "", words("", (' u="dbl"', ""))), ("raised", plain, "rect", "", words("", (' baseline="30000"', ""))),
        ("lowered", plain, "rect", "", words("", (' baseline="-25000"', ""))), ("spread", plain, "rect", "", words("", (' spc="300"', ""))), ("small capitals", plain, "rect", "", words("", (' cap="small"', ""))),
        ("shadowed text", plain, "rect", "", words("", ("", rgb("204060") + '<a:effectLst><a:outerShdw dist="38100" dir="2700000" algn="tl"><a:srgbClr val="C0C0C0"/></a:outerShdw></a:effectLst>'))),
        ("three fonts", plain, "rect", "", words("", ("", '<a:latin typeface="Georgia"/><a:ea typeface="Batang"/><a:cs typeface="Tahoma"/>'))),
        ("columns", plain, "rect", ' numCol="2" spcCol="100000"', many("")), ("not wrapped", plain, "rect", ' wrap="none"', many("")), ("upright", plain, "rect", ' vert="vert"', words("", ("", ""), "세로 12")),
        ("upright digits", plain, "rect", ' vert="eaVert"', words("", (' kumimoji="1"', ""), "세로 12")), ("turned text", plain, "rect", ' rot="1800000"', words("", ("", ""))),
    ], across=5)
    warp = lambda kind, run="", inner="": (
        f"word {kind}{run}", "<a:noFill/>", "rect", f'<a:bodyPr wrap="none"><a:prstTxWarp prst="{kind}"><a:avLst/></a:prstTxWarp></a:bodyPr>',
        f'<a:p><a:r><a:rPr lang="en-US" sz="2400"{run}>{inner or rgb("C00000")}<a:latin typeface="Georgia"/></a:rPr><a:t>Word Art</a:t></a:r></a:p>',
    )
    arts = [warp("textPlain"), warp("textPlain", ' b="1"'), warp("textPlain", ' i="1"'), warp("textPlain", ' u="sng"'), warp("textArchUp"), warp("textWave1"), warp("textInflate"), warp("textDeflate"), warp("textCanUp"), warp("textCircle")]
    grid("Words as shapes", [(n.replace('"', ""), look, g, a, t) for n, look, g, a, t in arts])
    joined = "".join(shape(3 + n, f"End {n}", (600_000 + 3_000_000 * n, 1_800_000 + 1_500_000 * (n % 2), 1_200_000, 700_000), f"end {n}") for n in range(4))
    for n, (kind, start, end) in enumerate((("straightConnector1", (3, 3), (4, 1)), ("bentConnector3", (4, 3), (5, 1)), ("curvedConnector3", (5, 3), (6, 1)))):
        x, y = 1_800_000 + 3_000_000 * n, 2_150_000 if n % 2 == 0 else 3_650_000
        turn = "" if n % 2 == 0 else ' flipV="1"'
        joined += (
            f'<p:cxnSp><p:nvCxnSpPr><p:cNvPr id="{20 + n}" name="{kind}"/><p:cNvCxnSpPr><a:stCxn id="{start[0]}" idx="{start[1]}"/><a:endCxn id="{end[0]}" idx="{end[1]}"/></p:cNvCxnSpPr><p:nvPr/></p:nvCxnSpPr>'
            f'<p:spPr>{xfrm(x, 2_150_000, 1_800_000, 1_500_000).replace("<a:xfrm>", f"<a:xfrm{turn}>")}<a:prstGeom prst="{kind}"><a:avLst/></a:prstGeom>{thin}</p:spPr></p:cxnSp>'
        )
    deck.slide(title("Connections") + joined)
    return deck


def shadowed(base):
    """Words in shadow, in dark and light colours on a light slide, a dark slide and dark shapes; fills that let more or
    less through; and words of scripts that take a font of their own."""
    deck = Deck(base)
    place = lambda n: (300_000 + n % 8 * 1_450_000, 1_300_000 + n // 8 * 800_000, 1_300_000, 600_000)
    box = lambda n, name, look, words: (
        f'<p:sp><p:nvSpPr><p:cNvPr id="{3 + n}" name="{name}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr>{xfrm(*place(n))}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>'
        f'{look}<a:ln><a:noFill/></a:ln></p:spPr><p:txBody><a:bodyPr/><a:lstStyle/><a:p>{words}</a:p></p:txBody></p:sp>'
    )
    scheme = lambda name: f'<a:solidFill><a:schemeClr val="{name}"/></a:solidFill>'
    colours = [(c, rgb(c)) for c in (
        "000000", "202020", "404040", "606060", "707070", "7F7F7F", "808080", "909090", "A0A0A0", "B0B0B0", "C0C0C0", "D0D0D0", "E0E0E0", "FFFFFF",
        "FF0000", "00FF00", "0000FF", "FFFF00", "00FFFF", "FF00FF", "800000", "008000", "000080", "FF8000",
    )] + [(c, scheme(c)) for c in ("tx1", "bg1", "tx2", "bg2", "accent1", "accent2", "accent3", "accent4")]
    shade = '<a:effectLst><a:outerShdw dist="38100" dir="2700000" algn="tl"><a:srgbClr val="123456"/></a:outerShdw></a:effectLst>'
    cast = lambda look: "".join(
        box(n, name, look, f'<a:r><a:rPr lang="en-US" sz="1400">{colour}{shade}</a:rPr><a:t>{name}</a:t></a:r>') for n, (name, colour) in enumerate(colours)
    )
    deck.slide(title("On a light slide") + cast("<a:noFill/>"))
    deck.slide(title("On a dark slide") + cast("<a:noFill/>"), ground=f"<p:bg><p:bgPr>{rgb('102040')}<a:effectLst/></p:bgPr></p:bg>")
    deck.slide(title("On dark shapes") + cast(rgb("102040")))
    shares = (1, 2, 3, 5, 7, 9, 11, 13, 17, 19, 23, 27, 31, 33, 37, 41, 43, 47, 53, 59, 61, 67, 71, 73, 77, 83, 87, 89, 93, 95, 97, 99)
    clear = lambda share: f'<a:solidFill><a:srgbClr val="C00000"><a:alpha val="{share * 1000}"/></a:srgbClr></a:solidFill>'
    deck.slide(title("Clear") + "".join(box(n, f"clear {share}", clear(share), '<a:endParaRPr lang="en-US"/>') for n, share in enumerate(shares)))
    scripts = [("Arabic", "ar-SA", "مرحبا", 1), ("Hebrew", "he-IL", "שלום", 1), ("Thai", "th-TH", "สวัสดี", 0), ("Hindi", "hi-IN", "नमस्ते", 0), ("Korean", "ko-KR", "안녕", 0)]
    faces = [("", ""), (" in Tahoma", '<a:cs typeface="Tahoma"/>'), (" in three", '<a:latin typeface="Georgia"/><a:ea typeface="Batang"/><a:cs typeface="Tahoma"/>')]
    deck.slide(title("Scripts") + "".join(
        box(n, name + face, "<a:noFill/>", f'<a:pPr rtl="{back}"/><a:r><a:rPr lang="{language}" sz="1400">{fonts}</a:rPr><a:t>{text} abc</a:t></a:r>')
        for n, (name, language, text, back, face, fonts) in enumerate((*s, *f) for s in scripts for f in faces)
    ))
    return deck


def grounds(base):
    """The same words in shadow on shapes of many greys and colours, in a dark, a black and a light colour, and in the
    colour of the shape itself: which grounds count as dark for the colour of the shadow."""
    deck = Deck(base)
    greys = [f"{v:02X}" * 3 for v in (0x00, 0x10, 0x20, 0x30, 0x40, 0x50, 0x58, 0x60, 0x68, 0x70, 0x78, 0x7F, 0x80, 0x81, 0x88, 0x90, 0x98, 0xA0, 0xB0, 0xC0, 0xD0, 0xE0, 0xF0, 0xFF)]
    colours = ["FF0000", "00FF00", "0000FF", "FFFF00", "00FFFF", "FF00FF", "800000", "008000", "000080", "808000", "008080", "800080", "FF8000", "80FF00", "0080FF", "FF8080", "80FF80", "8080FF", "C00000", "00C000", "0000C0", "C0C000", "00C0C0", "C000C0"]
    shade = '<a:effectLst><a:outerShdw dist="38100" dir="2700000" algn="tl"><a:srgbClr val="123456"/></a:outerShdw></a:effectLst>'
    for heading, colour in (("Dark words", lambda c: "202020"), ("Black words", lambda c: "000000"), ("Light words", lambda c: "F0F0F0"), ("Words of the ground", lambda c: c)):
        deck.slide(title(heading) + "".join(
            f'<p:sp><p:nvSpPr><p:cNvPr id="{3 + n}" name="{c}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr>{xfrm(300_000 + n % 8 * 1_450_000, 1_300_000 + n // 8 * 800_000, 1_300_000, 600_000)}'
            f'<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>{rgb(c)}<a:ln><a:noFill/></a:ln></p:spPr><p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US" sz="1400">{rgb(colour(c))}{shade}</a:rPr><a:t>{c}</a:t></a:r></a:p></p:txBody></p:sp>'
            for n, c in enumerate(greys + colours)
        ))
    return deck


def faces(base):
    """Words in fonts of which another package holds the faces (`testing/fixtures/embedded-fonts`), in each style."""
    deck = Deck(base)
    run = lambda text, font, style="": f'<a:r><a:rPr lang="en-US" sz="2800"{style}><a:latin typeface="{font}"/><a:ea typeface="{font}"/></a:rPr><a:t>{text}</a:t></a:r>'
    styles = [("Regular ", ""), ("Bold ", ' b="1"'), ("Italic ", ' i="1"'), ("Both", ' b="1" i="1"')]
    lines = "".join(run(text, "Crimson Text", style) for text, style in styles), run("한글 임베드 가나다 Hangul", "Gowun Dodum")
    deck.slide(title("Fonts of its own") + "".join(
        f'<p:sp><p:nvSpPr><p:cNvPr id="{4 + i}" name="Box {4 + i}"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr><p:spPr>{xfrm(600_000, 1_600_000 + 1_000_000 * i, 9_000_000, 700_000)}'
        f'<a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:noFill/></p:spPr><p:txBody><a:bodyPr wrap="square"/><a:lstStyle/><a:p>{line}</a:p></p:txBody></p:sp>' for i, line in enumerate(lines)
    ))
    return deck


def words(base):
    """Words that look as versions before 2007 cannot have them look, alone and beside plain ones: in several paragraphs
    and lines, with a field, with a link and in a placeholder."""
    deck = Deck(base)
    lit = lambda body: f"<a:effectLst>{body}</a:effectLst>"
    glow = lit('<a:glow rad="101600"><a:srgbClr val="FF8000"/></a:glow>')
    shadow = lit('<a:outerShdw blurRad="50800" dist="76200" dir="2700000" algn="tl"><a:srgbClr val="C00000"><a:alpha val="60000"/></a:srgbClr></a:outerShdw>')
    mirror = lit('<a:reflection stA="60000" endPos="60000" dist="12700" dir="5400000" sy="-100000" algn="bl" rotWithShape="0"/>')
    mix = '<a:gradFill><a:gsLst><a:gs pos="0"><a:srgbClr val="C00000"/></a:gs><a:gs pos="100000"><a:srgbClr val="0040C0"/></a:gs></a:gsLst><a:lin ang="0" scaled="0"/></a:gradFill>'
    edge = '<a:ln w="12700"><a:solidFill><a:srgbClr val="C00000"/></a:solidFill></a:ln>'
    looks = {
        "glow": ("", glow), "shadow": ("", shadow), "mirror": ("", mirror), "mix": ("", mix), "edge": ("", edge), "edge alone": ("", edge + "<a:noFill/>"),
        "struck": (' strike="sngStrike"', ""), "struck twice": (' strike="dblStrike"', ""), "capitals": (' cap="all"', ""), "small capitals": (' cap="small"', ""),
        "spread": (' spc="600"', ""), "tight": (' spc="-150"', ""), "raised": (' baseline="30000"', ""), "wavy": (' u="wavy"', ""), "lined": (' u="sng"', '<a:uFill><a:solidFill><a:srgbClr val="00A040"/></a:solidFill></a:uFill>'),
        "marked": ("", '<a:highlight><a:srgbClr val="FFFF00"/></a:highlight>'), "theme": ("", '<a:solidFill><a:schemeClr val="accent3"><a:lumMod val="75000"/></a:schemeClr></a:solidFill>'), "clear": ("", '<a:solidFill><a:srgbClr val="C00000"><a:alpha val="40000"/></a:srgbClr></a:solidFill>'),
        "half a point": (' sz="1450"', ""), "unkerned": (' kern="0"', ""),
    }
    size = lambda look: "" if "sz=" in look[0] else ' sz="1800"'
    run = lambda text, look=("", ""), more="": f'<a:r><a:rPr lang="en-US"{size(look)}{look[0]}>{look[1]}{more}</a:rPr><a:t>{text}</a:t></a:r>'
    box = lambda i, place, body, frame='<a:bodyPr wrap="square"/>': (
        f'<p:sp><p:nvSpPr><p:cNvPr id="{i}" name="Box {i}"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr><p:spPr>{xfrm(*place)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:noFill/></p:spPr>'
        f'<p:txBody>{frame}<a:lstStyle/>{body}</p:txBody></p:sp>'
    )
    place = lambda n: (400_000 + n % 4 * 2_900_000, 1_300_000 + n // 4 * 900_000, 2_800_000, 700_000)
    deck.slide(title("Whole texts") + "".join(box(3 + n, place(n), f"<a:p>{run(name, look)}</a:p>") for n, (name, look) in enumerate(looks.items())))
    deck.slide(title("Among plain words") + "".join(box(3 + n, place(n), f"<a:p>{run('plain ')}{run(name, look)}{run(' plain')}</a:p>") for n, (name, look) in enumerate(looks.items())))
    lines = f"<a:p>{run('First ')}{run('glowing', looks['glow'])}</a:p><a:p>{run('Second')}<a:br><a:rPr lang=\"en-US\" sz=\"1800\"/></a:br>{run('spread', looks['spread'])}</a:p><a:p/><a:p>{run('Fourth', looks['mix'])}</a:p>"
    field = f'<a:p>{run("Page ")}<a:fld id="{{B6F15528-21DE-4FAA-801E-634DDDAF4B2B}}" type="slidenum"><a:rPr lang="en-US" sz="1800">{glow}</a:rPr><a:t>3</a:t></a:fld>{run(" ends", looks["glow"])}</a:p>'
    link = f'<a:p>{run("A link ")}{run("that glows", looks["glow"], "<a:hlinkClick r:id=\"rId31\"/>")}{run(" here", looks["struck"])}</a:p>'
    held = '<p:sp><p:nvSpPr><p:cNvPr id="9" name="Content 8"/><p:cNvSpPr><a:spLocks noGrp="1"/></p:cNvSpPr><p:nvPr><p:ph type="body" idx="1"/></p:nvPr></p:nvSpPr><p:spPr/><p:txBody><a:bodyPr/><a:lstStyle/>' + f"<a:p>{run('In a placeholder ')}{run('glowing', looks['glow'])}</a:p><a:p>{run('capitals', looks['capitals'])}</a:p></p:txBody></p:sp>"
    deck.layout = "../slideLayouts/slideLayout1.xml"
    deck.slide(title("Lines, a field, a link and a placeholder") + held + box(4, (6_500_000, 1_500_000, 5_000_000, 2_000_000), lines) + box(5, (6_500_000, 3_700_000, 5_000_000, 700_000), field) + box(6, (6_500_000, 4_600_000, 5_000_000, 700_000), link),
               [("rId31", "hyperlink", "https://example.com/words", True)])
    frames = {
        "columns": '<a:bodyPr wrap="square" numCol="2" spcCol="180000"/>', "smaller": '<a:bodyPr wrap="square"><a:normAutofit fontScale="62500" lnSpcReduction="20000"/></a:bodyPr>',
        "turned": '<a:bodyPr wrap="square" rot="1800000"/>', "upright": '<a:bodyPr wrap="square" upright="1"/>', "letters below": '<a:bodyPr wrap="square" vert="wordArtVert"/>',
        "waved": '<a:bodyPr wrap="square"><a:prstTxWarp prst="textWave1"><a:avLst/></a:prstTxWarp></a:bodyPr>', "raised": '<a:bodyPr wrap="square"><a:sp3d extrusionH="57150"><a:bevelT w="38100" h="38100"/></a:sp3d></a:bodyPr>',
        "clipped": '<a:bodyPr wrap="square" vertOverflow="clip" horzOverflow="clip"/>',
    }
    words = "".join(f"<a:p>{run(line)}</a:p>" for line in ("one", "two", "three", "four"))
    deck.layout = "../slideLayouts/slideLayout2.xml"
    deck.slide(title("Frames of a text") + "".join(box(3 + n, (400_000 + n % 4 * 2_900_000, 1_400_000 + n // 4 * 2_500_000, 2_600_000, 2_100_000), f"<a:p>{run(name)}</a:p>{words}", frame) for n, (name, frame) in enumerate(frames.items())))
    return deck


def shades(base):
    """Words in shadow under a scheme whose colours all differ from black and white: on black, on grounds near black and
    near white, on fills of several colours, and in colours near black."""
    deck = Deck(base)
    name = "ppt/theme/theme1.xml"
    theme = deck.parts[name].decode("utf8")
    for role, value in (("dk1", "102030"), ("lt1", "F4E8C8"), ("dk2", "305070"), ("lt2", "88AACC")):
        theme = re.sub(f"<a:{role}>.*?</a:{role}>", f'<a:{role}><a:srgbClr val="{value}"/></a:{role}>', theme)
    deck.parts[name] = theme.encode("utf8")
    greys = [f"{v:02X}" * 3 for v in range(0, 256, 17)] + ["010101", "040404", "080808", "0C0C0C", "202020", "303030", "7F7F7F", "808080"]
    colours = "FF0000 00FF00 0000FF FFFF00 00FFFF FF00FF 800000 008000 000080 808000 008080 800080 FF8000 80FF00 0080FF FF8080 80FF80 8080FF F4E8C8 88AACC 102030 305070 EDEFF2 1A1A1A".split()
    light = [f"{v:02X}" * 3 for v in range(0xE1, 0xF0)] + "FFFFE0 FFE0FF E0FFFF FFFFC0 FFC0FF C0FFFF FFFF80 FFF0C0 F0FFC0 E0E0FF E0FFE0 FFE0E0 F0F0C0 C0F0F0 FFF8F0 F4E8C8 FFFFA0 F8F8E0 E0F8F8 F8E0F8 FFEEDD DDFFEE EEDDFF".split()
    shade = '<a:effectLst><a:outerShdw dist="38100" dir="2700000" algn="tl"><a:srgbClr val="123456"/></a:outerShdw></a:effectLst>'
    scheme = lambda value: f'<a:solidFill><a:schemeClr val="{value}"/></a:solidFill>'
    box = lambda n, name, look, colour: (
        f'<p:sp><p:nvSpPr><p:cNvPr id="{3 + n}" name="{name}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr>{xfrm(300_000 + n % 8 * 1_450_000, 1_300_000 + n // 8 * 800_000, 1_300_000, 600_000)}'
        f'<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>{look}<a:ln><a:noFill/></a:ln></p:spPr><p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US" sz="1400">{colour}{shade}</a:rPr><a:t>{name}</a:t></a:r></a:p></p:txBody></p:sp>'
    )
    page = lambda heading, shapes, ground="": deck.slide(title(heading) + "".join(box(n, *s) for n, s in enumerate(shapes)), ground=ground and f"<p:bg><p:bgPr>{ground}<a:effectLst/></p:bgPr></p:bg>")
    page("On black shapes", [(c, rgb("000000"), rgb(c)) for c in greys + colours])
    page("On a black slide", [(c, "<a:noFill/>", rgb(c)) for c in greys + colours], rgb("000000"))
    page("Near white", [(c, rgb(c), rgb("202020")) for c in light])
    page("Near black", [(c, rgb(c), rgb("F0F0F0")) for c in greys[:1] + [f"{v:02X}" * 3 for v in range(1, 16)]])
    page("Words near black", [(c, rgb("102040"), rgb(c)) for c in ["000000"] + [f"{v:02X}" * 3 for v in range(1, 16)] + ["000001", "000100", "010000", "00000F", "000F00", "0F0000"]])
    mix = lambda a, b: f'<a:gradFill><a:gsLst><a:gs pos="0"><a:srgbClr val="{a}"/></a:gs><a:gs pos="100000"><a:srgbClr val="{b}"/></a:gs></a:gsLst><a:lin ang="5400000" scaled="0"/></a:gradFill>'
    dots = lambda a, b: f'<a:pattFill prst="pct50"><a:fgClr><a:srgbClr val="{a}"/></a:fgClr><a:bgClr><a:srgbClr val="{b}"/></a:bgClr></a:pattFill>'
    clear = lambda c, share: f'<a:solidFill><a:srgbClr val="{c}"><a:alpha val="{share}"/></a:srgbClr></a:solidFill>'
    mixed = [("dark to light", mix("102040", "FFFFFF")), ("light to dark", mix("FFFFFF", "102040")), ("dark on light", dots("102040", "FFFFFF")), ("light on dark", dots("FFFFFF", "102040")),
             ("dark, clear", clear("102040", 10_000)), ("light, clear", clear("FFFFFF", 10_000)), *((n, scheme(n)) for n in ("tx1", "bg1", "tx2", "bg2", "accent1"))]
    for heading, ground in (("On a slide of the master", ""), ("On a dark slide", rgb("102040")), ("On a mixed slide", mix("102040", "FFFFFF")), ("On another mixed slide", mix("FFFFFF", "102040"))):
        page(heading, [("none", "<a:noFill/>", rgb("202020"))] + [(n, look, rgb("202020")) for n, look in mixed] + [(n, "<a:noFill/>", scheme(n)) for n in ("tx1", "bg1", "tx2", "bg2")], ground)
    return deck


def cast(base):
    """Words in shadow by the styles of the master, on slides of several grounds, and words of their own on fills that are
    pictures and in the cells of a table."""
    deck = Deck(base)
    shade = '<a:effectLst><a:outerShdw blurRad="38100" dist="38100" dir="2700000" algn="tl"><a:srgbClr val="123456"/></a:outerShdw></a:effectLst>'
    name = "ppt/slideMasters/slideMaster1.xml"
    master = deck.parts[name].decode("utf8").replace('<a:latin typeface="+mj-lt"/>', shade + '<a:latin typeface="+mj-lt"/>')
    levels = "".join(f'<a:lvl{i}pPr><a:defRPr sz="{2000 - 200 * i}">{look}</a:defRPr></a:lvl{i}pPr>' for i, look in ((1, shade), (2, rgb("F0F0F0") + shade), (3, "")))
    deck.parts[name] = master.replace("</p:titleStyle>", f"</p:titleStyle><p:bodyStyle>{levels}</p:bodyStyle>").encode("utf8")
    for n, colour in ((1, (16, 32, 64)), (2, (255, 255, 255))):
        deck.part(f"ppt/media/image{n}.png", png(16, 16, colour))
    deck.defaults = {"png": "image/png"}
    pictures = [("rId21", "image", "../media/image1.png"), ("rId22", "image", "../media/image2.png")]
    picture = lambda n, how="<a:stretch><a:fillRect/></a:stretch>": f'<a:blipFill dpi="0" rotWithShape="1"><a:blip r:embed="rId2{n}"/><a:srcRect/>{how}</a:blipFill>'
    line = lambda text, level=0, more="": f'<a:p><a:pPr lvl="{level}"/><a:r><a:rPr lang="en-US">{more}</a:rPr><a:t>{text}</a:t></a:r></a:p>'
    held = lambda look="": (
        f'<p:sp><p:nvSpPr><p:cNvPr id="4" name="Content 3"/><p:cNvSpPr><a:spLocks noGrp="1"/></p:cNvSpPr><p:nvPr><p:ph type="body" idx="1"/></p:nvPr></p:nvSpPr><p:spPr>{look}</p:spPr>'
        f'<p:txBody><a:bodyPr/><a:lstStyle/>{line("First level")}{line("Second level", 1)}{line("Third level", 2)}{line("In red", 0, rgb("FF0000"))}{line("In black", 0, rgb("000000"))}{line("In white", 0, rgb("FFFFFF"))}{line("Of its own", 2, shade)}</p:txBody></p:sp>'
    )
    box = lambda i, name, look: (
        f'<p:sp><p:nvSpPr><p:cNvPr id="{i}" name="{name}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr>{xfrm(700_000 + (i - 10) % 4 * 2_700_000, 5_200_000, 2_400_000, 600_000)}'
        f'<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>{look}<a:ln><a:noFill/></a:ln></p:spPr><p:txBody><a:bodyPr/><a:lstStyle/>{line(name, 0, rgb("202020") + shade)}</p:txBody></p:sp>'
    )
    ground = lambda fill: f"<p:bg><p:bgPr>{fill}<a:effectLst/></p:bgPr></p:bg>"
    tiled = '<a:tile tx="0" ty="0" sx="100000" sy="100000" flip="none" algn="tl"/>'
    boxes = box(10, "dark picture", picture(1)) + box(11, "light picture", picture(2)) + box(12, "dark tiles", picture(1, tiled)) + box(13, "no fill", "<a:noFill/>")
    deck.layout = "../slideLayouts/slideLayout1.xml"
    for heading, back in (("On white", ""), ("On blue", ground(rgb("102040"))), ("On black", ground(rgb("000000"))), ("On a dark picture", ground(picture(1))), ("On a light picture", ground(picture(2)))):
        deck.slide(title(heading) + held() + boxes, pictures, ground=back)
    deck.slide(title("On a fill of its own") + held(rgb("102040")), pictures)
    said = lambda name: f'<a:p><a:r><a:rPr lang="en-US" sz="1400">{rgb("202020")}{shade}</a:rPr><a:t>{name}</a:t></a:r></a:p>'
    cells = [cell("", "", look, "", said(name)) for name, look in (("blue", rgb("102040")), ("white", rgb("FFFFFF")), ("black", rgb("000000")), ("none", "<a:noFill/>"))]
    deck.layout = "../slideLayouts/slideLayout2.xml"
    for heading, back in (("Cells on white", ""), ("Cells on blue", ground(rgb("102040")))):
        deck.slide(title(heading) + frame(4, "Table 3", (900000, 1800000, 8000000, 600000), TABLE, table([2000000] * 4, [(600000, cells)])), ground=back)
    return deck


def fitted(base):
    """Placeholders whose frames shrink their text, and letters shown as capitals or kerned from several sizes."""
    deck = Deck(base)
    deck.layout = "../slideLayouts/slideLayout1.xml"
    run = lambda text, more="": f'<a:r><a:rPr lang="en-US"{more}/><a:t>{text}</a:t></a:r>'
    line = lambda runs, level=0, more="": f'<a:p><a:pPr lvl="{level}">{more}</a:pPr>{runs}</a:p>'
    spaced = '<a:lnSpc><a:spcPct val="90000"/></a:lnSpc><a:spcBef><a:spcPts val="1200"/></a:spcBef><a:spcAft><a:spcPct val="50000"/></a:spcAft>'
    texts = line(run("First level")) + line(run("Second level"), 1) + line(run("Of 24 points", ' sz="2400"')) + line(run("Of 14.5 points ", ' sz="1450"') + run("and of its level")) + line(run("With spacing"), 0, spaced) + "<a:p/>" + line(run("After an empty one"))
    held = lambda fit: (
        '<p:sp><p:nvSpPr><p:cNvPr id="4" name="Content 3"/><p:cNvSpPr><a:spLocks noGrp="1"/></p:cNvSpPr><p:nvPr><p:ph type="body" idx="1"/></p:nvPr></p:nvSpPr><p:spPr/>'
        f'<p:txBody><a:bodyPr>{fit}</a:bodyPr><a:lstStyle/>{texts}</p:txBody></p:sp>'
    )
    for heading, fit in (
        ("Not shrunk", "<a:normAutofit/>"),
        ("Letters", '<a:normAutofit fontScale="92500"/>'),
        ("Lines", '<a:normAutofit lnSpcReduction="10000"/>'),
        ("Letters and lines", '<a:normAutofit fontScale="62500" lnSpcReduction="20000"/>'),
        ("A quarter", '<a:normAutofit fontScale="25000" lnSpcReduction="20000"/>'),
        ("None", "<a:noAutofit/>"),
    ):
        deck.slide(title(heading) + held(fit))
    box = lambda i, runs: (
        f'<p:sp><p:nvSpPr><p:cNvPr id="{i}" name="Box {i}"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr><p:spPr>{xfrm(700_000 + (i - 10) % 2 * 5_000_000, 1_700_000 + (i - 10) // 2 * 700_000, 4_800_000, 500_000)}'
        f'<a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:noFill/></p:spPr><p:txBody><a:bodyPr wrap="square"/><a:lstStyle/>{line(runs)}</p:txBody></p:sp>'
    )
    words = [
        run("Mixed Case Of Words", ' cap="all"'),
        run("Mixed Case Of Words", ' cap="small"'),
        run("ALL UPPER", ' cap="all"'),
        run("Plain Words ") + run("Then Capitals", ' cap="all"') + run(" And Plain"),
        run("stra\u00dfe \u00c4pfel \u0130stanbul", ' cap="all"'),
        run("Kerned from none", ' kern="0"'),
        run("Kerned from 24", ' kern="2400"'),
        run("Kerned from 12", ' kern="1200"'),
    ]
    deck.layout = "../slideLayouts/slideLayout2.xml"
    deck.slide(title("Capitals and kerning") + "".join(box(10 + i, runs) for i, runs in enumerate(words)))
    return deck


def asides(base):
    """Texts whose looks the older format holds but for one run, so that a copy stands beside each: in placeholders that take their
    paragraphs' looks from the master and in text boxes, each with one thing stated by its paragraphs."""
    deck = Deck(base)
    run = lambda text, more="": f'<a:r><a:rPr lang="en-US"{more}/><a:t>{text}</a:t></a:r>'
    newer = run("half a point", ' sz="1450"')
    line = lambda runs, inside="", more="": f'<a:p><a:pPr{more}>{inside}</a:pPr>{runs}</a:p>'
    points = lambda tag, n: f'<a:{tag}><a:spcPts val="{n}"/></a:{tag}>'
    share = lambda tag, n: f'<a:{tag}><a:spcPct val="{n}"/></a:{tag}>'
    none = points("spcBef", 0)
    empty = "<a:p/>"
    texts = {
        "nothing stated": line(run("Plain ") + newer),
        "kerned from 24": line(run("Plain ") + run("kerned", ' kern="2400"')),
        "capitals": line(run("Plain ") + run("capitals", ' cap="all"')),
        "none before": line(run("Plain ") + newer, none),
        "12 points before": line(run("Plain ") + newer, points("spcBef", 1200)),
        "20 % before": line(run("Plain ") + newer, share("spcBef", 20000)),
        "none before, 6 points after": line(run("Plain ") + newer, none + points("spcAft", 600)),
        "none before, 50 % after": line(run("Plain ") + newer, none + share("spcAft", 50000)),
        "none before, lines of 80 %": line(run("Plain ") + newer, share("lnSpc", 80000) + none),
        "none before, lines of 30 points": line(run("Plain ") + newer, points("lnSpc", 3000) + none),
        "none before, words not broken": line(run("Plain ") + newer, none, ' latinLnBrk="0" hangingPunct="0"'),
        "none before, no bullet": line(run("Plain ") + newer, none + "<a:buNone/>"),
        "none before, another bullet": line(run("Plain ") + newer, none + '<a:buFont typeface="Arial"/><a:buChar char="-"/>'),
        "none before, centred": line(run("Plain ") + newer, none, ' algn="ctr"'),
        "none before, level 2": line(run("Plain ") + newer, none, ' lvl="1"'),
        "none before, two paragraphs": line(run("Plain"), none) + line(run("Plain ") + newer, none),
        "none before, an empty paragraph": line(run("Plain"), none) + f"<a:p><a:pPr>{none}</a:pPr></a:p>" + line(run("Plain ") + newer, none),
        "two paragraphs": line(run("Plain")) + line(run("Plain ") + newer),
        "none before, one of 24 points": line(run("Plain ", ' sz="2400"') + newer, none),
        "an empty paragraph first": empty + line(run("Plain ") + newer),
        "an empty paragraph last": line(run("Plain ") + newer) + empty,
        "two empty paragraphs last": line(run("Plain ") + newer) + empty * 2,
        "an empty paragraph of a size": line(run("Plain ") + newer) + '<a:p><a:endParaRPr lang="en-US" sz="1800"/></a:p>' + line(run("Plain")),
        "a paragraph of a space": line(run("Plain ") + newer) + line(run(" ")) + line(run("Plain")),
        "a paragraph of a line break": line(run("Plain ") + newer) + line("<a:br/>") + line(run("Plain")),
        "none before, four levels": "".join(line(run(f"Level {n + 1} ") + (newer if n == 3 else ""), none, f' lvl="{n}"') for n in range(4)),
    }
    held = lambda text: (
        '<p:sp><p:nvSpPr><p:cNvPr id="4" name="Content 3"/><p:cNvSpPr><a:spLocks noGrp="1"/></p:cNvSpPr><p:nvPr><p:ph type="body" idx="1"/></p:nvPr></p:nvSpPr><p:spPr/>'
        f'<p:txBody><a:bodyPr><a:noAutofit/></a:bodyPr><a:lstStyle/>{text}</p:txBody></p:sp>'
    )
    box = lambda i, text: (
        f'<p:sp><p:nvSpPr><p:cNvPr id="{i}" name="Box {i}"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr><p:spPr>{xfrm(250_000 + (i - 10) % 6 * 1_950_000, 1_500_000 + (i - 10) // 6 * 1_000_000, 1_850_000, 900_000)}'
        f'<a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:noFill/></p:spPr><p:txBody><a:bodyPr wrap="square"/><a:lstStyle/>{text}</p:txBody></p:sp>'
    )
    deck.layout = "../slideLayouts/slideLayout1.xml"
    for heading, text in texts.items():
        deck.slide(title(heading) + held(text))
    deck.layout = "../slideLayouts/slideLayout2.xml"
    deck.slide(title("In text boxes") + "".join(box(10 + i, text) for i, text in enumerate(texts.values())))
    return deck


def settings(base):
    """What a presentation is set to beside what it shows: names of slides, the locks and the black and white modes of
    shapes, headers and footers of masters, guides and the grid, what is printed, tags, and what is said about the file."""
    deck = Deck(base)
    deck.part("ppt/media/image1.png", checks(24, 24))
    deck.defaults = {"png": "image/png"}
    place = lambda i: (400_000 + i % 5 * 2_250_000, 1_500_000 + i // 5 * 1_200_000, 2_000_000, 900_000)
    locked = lambda name: name and f' {name}="1"'

    def one(i, name, locks="", mode=""):
        return (
            f'<p:sp><p:nvSpPr><p:cNvPr id="{i + 10}" name="{name}"/><p:cNvSpPr>{locks}</p:cNvSpPr><p:nvPr/></p:nvSpPr><p:spPr{mode}>{xfrm(*place(i))}'
            '<a:prstGeom prst="roundRect"><a:avLst/></a:prstGeom><a:solidFill><a:srgbClr val="4080C0"/></a:solidFill><a:ln w="19050"><a:solidFill><a:srgbClr val="C04000"/></a:solidFill></a:ln></p:spPr>'
            f'<p:txBody><a:bodyPr anchor="ctr"/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US" sz="1200"/><a:t>{name}</a:t></a:r></a:p></p:txBody></p:sp>'
        )

    of_shapes = "noGrp noSelect noRot noChangeAspect noMove noResize noEditPoints noAdjustHandles noChangeArrowheads noChangeShapeType noTextEdit".split()
    deck.slide(title("Locks of shapes") + "".join(one(i, n or "none", f"<a:spLocks{locked(n)}/>" if n else "") for i, n in enumerate(["", *of_shapes])))
    of_pictures = "noGrp noSelect noRot noChangeAspect noMove noResize noCrop".split()
    picture = lambda i, n: (
        f'<p:pic><p:nvPicPr><p:cNvPr id="{i + 10}" name="{n or "none"}"/><p:cNvPicPr><a:picLocks{locked(n)}/></p:cNvPicPr><p:nvPr/></p:nvPicPr><p:blipFill><a:blip r:embed="rId2"/><a:stretch><a:fillRect/></a:stretch></p:blipFill>'
        f'<p:spPr>{xfrm(*place(i))}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic>'
    )
    line_of = lambda i, n: (
        f'<p:cxnSp><p:nvCxnSpPr><p:cNvPr id="{i + 10}" name="line {n}"/><p:cNvCxnSpPr><a:cxnSpLocks{locked(n)}/></p:cNvCxnSpPr><p:nvPr/></p:nvCxnSpPr><p:spPr>{xfrm(*place(i))}<a:prstGeom prst="line"><a:avLst/></a:prstGeom>'
        '<a:ln w="19050"><a:solidFill><a:srgbClr val="C04000"/></a:solidFill></a:ln></p:spPr></p:cxnSp>'
    )
    group = lambda i, n: (
        f'<p:grpSp><p:nvGrpSpPr><p:cNvPr id="{i + 10}" name="group {n}"/><p:cNvGrpSpPr><a:grpSpLocks{locked(n)}/></p:cNvGrpSpPr><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm><a:off x="{place(i)[0]}" y="{place(i)[1]}"/><a:ext cx="2000000" cy="900000"/>'
        f'<a:chOff x="{place(i)[0]}" y="{place(i)[1]}"/><a:chExt cx="2000000" cy="900000"/></a:xfrm></p:grpSpPr>{one(i, f"in {n}").replace(f"id=\"{i + 10}\"", f"id=\"{i + 60}\"", 1)}</p:grpSp>'
    )
    others = [picture(i, n) for i, n in enumerate(["", *of_pictures])]
    others += [line_of(i + 8, n) for i, n in enumerate(("noMove", "noEditPoints", "noChangeAspect"))]
    others += [group(i + 11, n) for i, n in enumerate(("noUngrp", "noRot", "noChangeAspect", "noMove"))]
    deck.slide(title("Locks of others") + "".join(others), [("rId2", "image", "../media/image1.png")])
    modes = "clr auto gray ltGray invGray grayWhite blackGray blackWhite black white hidden".split()
    deck.slide(title("Black and white") + "".join(one(i, m, "", f' bwMode="{m}"') for i, m in enumerate(modes)))
    deck.slide(title("A ground"), ground='<p:bg bwMode="white"><p:bgPr><a:solidFill><a:srgbClr val="FFE0C0"/></a:solidFill><a:effectLst/></p:bgPr></p:bg>')
    deck.slide(title("With tags").replace("<p:nvPr>", '<p:nvPr userDrawn="1">'), [("rId3", "tags", "../tags/tag2.xml")])
    for n in range(1, 6):
        name = f"ppt/slides/slide{n}.xml"
        deck.parts[name] = deck.parts[name].replace(b"<p:cSld>", f'<p:cSld name="Page {n}">'.encode("utf8"))
    name = "ppt/slides/slide5.xml"
    deck.parts[name] = deck.parts[name].replace(b"</p:cSld>", b'<p:custDataLst><p:tags r:id="rId3"/></p:custDataLst></p:cSld>')
    # Of the headers and footers the slides show no footer, the notes no date.
    name = "ppt/slideMasters/slideMaster1.xml"
    deck.parts[name] = deck.parts[name].replace(b"<p:txStyles>", b'<p:hf ftr="0" hdr="0"/><p:txStyles>').replace(b"<p:sldMaster ", b'<p:sldMaster preserve="1" ')
    name = "ppt/notesMasters/notesMaster1.xml"
    deck.parts[name] = re.sub(rb"(<p:clrMap [^>]*/>)", rb'\1<p:hf dt="0"/>', deck.parts[name], count=1)
    tag = lambda *pairs: DECL + f'<p:tagLst {NS}>' + "".join(f'<p:tag name="{k}" val="{v}"/>' for k, v in pairs) + "</p:tagLst>"
    kind = CT + "presentationml.tags+xml"
    deck.part("ppt/tags/tag1.xml", tag(("OWNER", "Corpus"), ("STATE", "draft &amp; checked")), kind)
    deck.part("ppt/tags/tag2.xml", tag(("PAGE", "five")), kind)
    deck.lists = '<p:custDataLst><p:tags r:id="rId92"/></p:custDataLst>'
    deck.part("ppt/presProps.xml", DECL + f'<p:presentationPr {NS}><p:prnPr prnWhat="handouts6" clrMode="gray" hiddenSlides="0" scaleToFitPaper="1" frameSlides="1"/></p:presentationPr>', CT + "presentationml.presProps+xml")
    scale = lambda n: f'<p:cViewPr varScale="1"><p:scale><a:sx n="{n}" d="100"/><a:sy n="{n}" d="100"/></p:scale><p:origin x="-120" y="-60"/></p:cViewPr>'
    deck.part(
        "ppt/viewProps.xml",
        DECL + f'<p:viewPr {NS} lastView="sldSorterView"><p:normalViewPr showOutlineIcons="0"><p:restoredLeft sz="22000"/><p:restoredTop sz="71000"/></p:normalViewPr>'
        f'<p:slideViewPr><p:cSldViewPr snapToGrid="1" snapToObjects="1" showGuides="1">{scale(70)}<p:guideLst><p:guide orient="horz" pos="1000"/><p:guide orient="horz" pos="3000"/><p:guide pos="1500"/><p:guide pos="6000"/></p:guideLst></p:cSldViewPr></p:slideViewPr>'
        f'<p:sorterViewPr>{scale(50)}</p:sorterViewPr><p:notesTextViewPr>{scale(100)}</p:notesTextViewPr><p:notesViewPr><p:cSldViewPr>{scale(80)}<p:guideLst><p:guide orient="horz" pos="2880"/><p:guide pos="2160"/></p:guideLst></p:cSldViewPr></p:notesViewPr>'
        '<p:gridSpacing cx="180000" cy="180000"/></p:viewPr>',
        CT + "presentationml.viewProps+xml",
    )
    deck.presentation_rels = [("rId91", "presProps", "presProps.xml"), ("rId92", "tags", "tags/tag1.xml"), ("rId93", "viewProps", "viewProps.xml")]
    deck.part(
        "docProps/core.xml",
        DECL + '<cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:dcterms="http://purl.org/dc/terms/" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance">'
        "<dc:title>Settings &amp; more &#51228;&#47785;</dc:title><dc:subject>What a file says of itself</dc:subject><dc:creator>Ada Example</dc:creator><cp:keywords>one, two</cp:keywords><dc:description>A comment&#10;on two lines</dc:description>"
        '<cp:category>Tests</cp:category><cp:contentStatus>Final</cp:contentStatus><dcterms:created xsi:type="dcterms:W3CDTF">2004-05-06T07:08:09Z</dcterms:created></cp:coreProperties>',
        "application/vnd.openxmlformats-package.core-properties+xml",
    )
    deck.part("docProps/app.xml", DECL + '<Properties xmlns="http://schemas.openxmlformats.org/officeDocument/2006/extended-properties"><Manager>Grace Example</Manager><Company>Example &amp; Co</Company><HyperlinkBase>https://example.com/base/</HyperlinkBase></Properties>', CT + "extended-properties+xml")
    kinds = [("Client", "lpwstr", "Example"), ("Count", "i4", "42"), ("Share", "r8", "0.25"), ("Checked", "bool", "true"), ("Due", "filetime", "2005-06-07T00:00:00Z")]
    deck.part(
        "docProps/custom.xml",
        DECL + '<Properties xmlns="http://schemas.openxmlformats.org/officeDocument/2006/custom-properties" xmlns:vt="http://schemas.openxmlformats.org/officeDocument/2006/docPropsVTypes">'
        + "".join(f'<property fmtid="{{D5CDD505-2E9C-101B-9397-08002B2CF9AE}}" pid="{i}" name="{n}"><vt:{k}>{v}</vt:{k}></property>' for i, (n, k, v) in enumerate(kinds, 2)) + "</Properties>",
        CT + "custom-properties+xml",
    )
    more = [("rId71", "http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties", "docProps/core.xml"), ("rId72", "extended-properties", "docProps/app.xml"), ("rId73", "custom-properties", "docProps/custom.xml")]
    body = re.search(r"<Relationships[^>]*>(.*)</Relationships>", rels(more), re.S)[1]
    deck.parts["_rels/.rels"] = deck.parts["_rels/.rels"].replace(b"</Relationships>", body.encode("utf8") + b"</Relationships>")
    return deck


def bullets(base):
    """Numbers, pictures as bullets and fonts of further scripts, stated by the master for the levels of its texts, by
    the paragraphs of a placeholder and by those of a text box."""
    deck = Deck(base)
    deck.layout = "../slideLayouts/slideLayout1.xml"
    deck.part("ppt/media/image1.png", checks(24, 24))
    deck.part("ppt/media/image2.png", png(16, 16, (0, 160, 80)))
    deck.defaults = {"png": "image/png"}
    pictures = [("rId21", "image", "../media/image1.png"), ("rId22", "image", "../media/image2.png")]
    picture = lambda n: f'<a:buBlip><a:blip r:embed="rId2{n}"/></a:buBlip>'
    dot = '<a:buFont typeface="Arial"/><a:buChar char="&#8226;"/>'
    number = lambda kind, first="": f'<a:buFont typeface="+mj-lt"/><a:buAutoNum type="{kind}"{first}/>'
    fonts = '<a:latin typeface="+mn-lt"/><a:ea typeface="Batang"/><a:cs typeface="Tahoma"/>'
    marks = [dot, number("arabicPeriod"), picture(1), number("romanUcPeriod", ' startAt="3"'), dot]
    levels = "".join(
        f'<a:lvl{i}pPr marL="{342900 * i}" indent="-342900">{mark}<a:defRPr sz="{2000 - 100 * i}">{fonts if i < 3 else ""}</a:defRPr></a:lvl{i}pPr>'
        for i, mark in enumerate(marks, 1)
    )
    name = "ppt/slideMasters/slideMaster1.xml"
    master = deck.parts[name].decode("utf8").replace('<a:latin typeface="+mj-lt"/>', '<a:latin typeface="+mj-lt"/><a:ea typeface="Gulim"/><a:cs typeface="Arial"/>')
    deck.parts[name] = master.replace("</p:titleStyle>", f"</p:titleStyle><p:bodyStyle>{levels}</p:bodyStyle>").encode("utf8")
    name = "ppt/slideMasters/_rels/slideMaster1.xml.rels"
    more = re.search(r"<Relationships[^>]*>(.*)</Relationships>", rels(pictures), re.S)[1]
    deck.parts[name] = deck.parts[name].decode("utf8").replace("</Relationships>", more + "</Relationships>").encode("utf8")

    def paragraph(text, level=0, mark="", props="", margins=' marL="342900" indent="-342900"'):
        return f'<a:p><a:pPr lvl="{level}"{margins if mark else ""}>{mark}</a:pPr><a:r><a:rPr lang="en-US">{props}</a:rPr><a:t>{text}</a:t></a:r></a:p>'

    held = lambda body: f'<p:sp><p:nvSpPr><p:cNvPr id="4" name="Content 3"/><p:cNvSpPr><a:spLocks noGrp="1"/></p:cNvSpPr><p:nvPr><p:ph idx="1"/></p:nvPr></p:nvSpPr><p:spPr/><p:txBody><a:bodyPr/><a:lstStyle/>{body}</p:txBody></p:sp>'
    box = lambda i, place, body: (
        f'<p:sp><p:nvSpPr><p:cNvPr id="{i}" name="Box {i}"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr><p:spPr>{xfrm(*place)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr>'
        f'<p:txBody><a:bodyPr wrap="square"/><a:lstStyle/>{body}</p:txBody></p:sp>'
    )
    of_master = "".join(paragraph(f"Level {i + 1}, {word}", i) for i in range(5) for word in ("one", "two"))
    further = '<a:latin typeface="Georgia"/><a:ea typeface="Batang"/><a:cs typeface="Tahoma"/>'
    own = "".join([
        paragraph("Letters from the third", 0, number("alphaLcParenR", ' startAt="3"')), paragraph("The next letter", 0, number("alphaLcParenR", ' startAt="3"')),
        paragraph("A picture", 0, picture(1)), paragraph("Another picture", 0, picture(2)), paragraph("The mark of the master"),
        paragraph("Roman numbers", 0, number("romanLcParenBoth")), paragraph("Numbers in circles", 0, number("circleNumDbPlain", ' startAt="9"'), further),
        paragraph("A number of the master", 1), paragraph("Not numbered", 1, "<a:buNone/>"), paragraph("A character", 1, dot), paragraph("Numbered again", 1),
    ])
    deck.slide(title("Marks of the master") + held(of_master), pictures)
    deck.slide(title("Marks of their own") + held(own), pictures)
    deck.slide(title("Marks in a box") + box(4, (457_200, 1_602_000, 9_000_000, 4_500_000), own), pictures)
    columns = [KINDS_OF_NUMBERS[at : at + 14] for at in range(0, len(KINDS_OF_NUMBERS), 14)]
    deck.slide(title("Kinds of numbers") + "".join(
        box(4 + i, (300_000 + 3_900_000 * i, 1_300_000, 3_800_000, 5_000_000), "".join(paragraph(kind, 0, number(kind)) for kind in column))
        for i, column in enumerate(columns)
    ))
    return deck


def entrances(effects, builds="", media=""):
    """The timing of a page on which `effects` follow one another: the shape, how its effect starts (`click`, `after` or
    `with`), what goes under it, and what it does in place of a wipe from the left."""
    ids = iter(range(3, 10_000))
    steps = []
    for spid, start, under, act in effects:
        step, group, effect, first, second = (next(ids) for _ in range(5))
        at = f'<p:tgtEl><p:spTgt spid="{spid}"/></p:tgtEl>'
        does = act or (
            f'<p:set><p:cBhvr><p:cTn id="{first}" dur="1" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst></p:cTn>{at}<p:attrNameLst><p:attrName>style.visibility</p:attrName></p:attrNameLst></p:cBhvr>'
            f'<p:to><p:strVal val="visible"/></p:to></p:set><p:animEffect transition="in" filter="wipe(left)"><p:cBhvr><p:cTn id="{second}" dur="500"/>{at}</p:cBhvr></p:animEffect>'
        )
        preset = 'presetID="22" presetClass="entr" presetSubtype="8"' if not act else 'presetID="1" presetClass="mediacall" presetSubtype="0"'
        under = f"<p:subTnLst>{under.format(id=effect, at=at)}</p:subTnLst>" if under else ""
        node = (
            f'<p:par><p:cTn id="{effect}" {preset} fill="hold" nodeType="{start}Effect"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst>{does.format(id=first, at=at)}</p:childTnLst>{under}</p:cTn></p:par>'
        )
        steps.append(
            f'<p:par><p:cTn id="{step}" fill="hold"><p:stCondLst><p:cond delay="indefinite"/>'
            + ('<p:cond evt="onBegin" delay="0"><p:tn val="2"/></p:cond>' if start == "after" else "")
            + f'</p:stCondLst><p:childTnLst><p:par><p:cTn id="{group}" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst>{node}</p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn></p:par>'
        )
    turn = lambda name, event: f'<p:{name}><p:cond evt="{event}" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:{name}>'
    return (
        '<p:timing><p:tnLst><p:par><p:cTn id="1" dur="indefinite" restart="never" nodeType="tmRoot"><p:childTnLst><p:seq concurrent="1" nextAc="seek"><p:cTn id="2" dur="indefinite" nodeType="mainSeq"><p:childTnLst>'
        + "".join(steps)
        + f'</p:childTnLst></p:cTn>{turn("prevCondLst", "onPrev")}{turn("nextCondLst", "onNext")}</p:seq>{media}</p:childTnLst></p:cTn></p:par></p:tnLst>{builds}</p:timing>'
    )


def kinds(base):
    """An entrance on shapes of every kind, on texts of several levels, with sounds and with what follows the effect: what
    each states for versions before PowerPoint 2002."""
    deck = Deck(base)
    deck.part("ppt/media/tone1.wav", tone(440)); deck.defaults["wav"] = "audio/x-wav"
    deck.part("ppt/media/dot1.png", png(64, 36, (31, 78, 121))); deck.defaults["png"] = "image/png"
    links = [("rId2", "audio", "../media/tone1.wav"), ("rId3", "image", "../media/dot1.png")]
    box = lambda n: (400_000 + n % 5 * 2_250_000, 1_600_000 + n // 5 * 1_500_000, 2_000_000, 1_100_000)
    words = lambda i, name, n, fill, lines: (
        f'<p:sp><p:nvSpPr><p:cNvPr id="{i}" name="{name}"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr><p:spPr>{xfrm(*box(n))}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>{fill}</p:spPr><p:txBody><a:bodyPr/><a:lstStyle/>'
        + "".join(f'<a:p><a:pPr lvl="{level}"/>' + (f'<a:r><a:rPr lang="en-US" sz="1200"/><a:t>{text}</a:t></a:r>' if text else "") + "</a:p>" for text, level in lines)
        + "</p:txBody></p:sp>"
    )
    empty = f'<p:sp><p:nvSpPr><p:cNvPr id="5" name="No words"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr>{xfrm(*box(2))}<a:prstGeom prst="ellipse"><a:avLst/></a:prstGeom>{rgb("70AD47")}</p:spPr></p:sp>'
    picture = f'<p:pic><p:nvPicPr><p:cNvPr id="6" name="Picture"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr><p:blipFill><a:blip r:embed="rId3"/><a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr>{xfrm(*box(3))}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic>'
    x, y, w, h = box(4)
    group = f'<p:grpSp><p:nvGrpSpPr><p:cNvPr id="7" name="Group"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{w}" cy="{h}"/><a:chOff x="{x}" y="{y}"/><a:chExt cx="{w}" cy="{h}"/></a:xfrm></p:grpSpPr>{shape(8, "Left", (x, y, w // 3, h), "L")}{shape(9, "Right", (x + w // 2, y, w // 2, h), "R")}</p:grpSp>'
    x, y, w, h = box(5)
    connector = f'<p:cxnSp><p:nvCxnSpPr><p:cNvPr id="10" name="Connector"/><p:cNvCxnSpPr/><p:nvPr/></p:nvCxnSpPr><p:spPr>{xfrm(x, y, w, h)}<a:prstGeom prst="straightConnector1"><a:avLst/></a:prstGeom><a:ln w="25400">{rgb("C00000")}</a:ln></p:spPr></p:cxnSp>'
    cells = table([1_000_000, 1_000_000], [(400_000, [cell("a"), cell("b")]), (400_000, [cell("c"), cell("d")])])
    lines = [("One", 0), ("under one", 1), ("deeper", 2), ("Two", 0), ("", 0), ("under two", 1), ("Three", 0)]
    every = title("Kinds") + words(3, "Words", 0, "", [("Two words", 0)]) + shape(4, "Filled", box(1), "Filled") + empty + picture + group + connector + frame(11, "Table", box(6), TABLE, cells)
    order = [2, 3, 4, 5, 6, 7, 10, 11]
    deck.slide(every, links, entrances([(i, "click", "", "") for i in order]))
    deck.slide(every, links, entrances([(i, "after" if n % 2 else "click", "", "") for n, i in enumerate(order)]))
    for name in ("one", "two", "three", "in reverse", "by itself", "with its ground"):
        both = words(3, "Plain", 0, "", lines) + words(4, "Ground", 2, rgb("DDEBF7"), lines)
        deck.slide(title(f"Levels {name}") + both, links, entrances([(3, "click", "", ""), (4, "click", "", "")]))
    begins = '<p:cTn display="0" masterRel="sameClick"><p:stCondLst><p:cond evt="begin" delay="0"><p:tn val="{id}"/></p:cond></p:stCondLst>'
    sound = f'<p:audio><p:cMediaNode>{begins}<p:endCondLst><p:cond evt="onStopAudio" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:endCondLst></p:cTn><p:tgtEl><p:sndTgt r:embed="rId2" name="tone1.wav"/></p:tgtEl></p:cMediaNode></p:audio>'
    dims = lambda colour: '<p:animClr clrSpc="rgb" dir="cw"><p:cBhvr override="childStyle"><p:cTn dur="1" fill="hold" display="0" masterRel="nextClick" afterEffect="1"/>{at}<p:attrNameLst><p:attrName>ppt_c</p:attrName></p:attrNameLst></p:cBhvr><p:to>' + colour + "</p:to></p:animClr>"
    after = [sound, dims('<a:schemeClr val="accent2"/>'), dims('<a:srgbClr val="7F7F7F"/>') + sound, ""]
    deck.slide(title("Under") + "".join(shape(3 + n, f"Under {n}", box(n), f"Under {n}") for n in range(4)), links, entrances([(3 + n, "click", under, "") for n, under in enumerate(after)]))
    return deck


def played(base):
    """A sound that plays at a click, by itself and with others: what its picture states for versions before PowerPoint
    2002."""
    deck = Deck(base)
    deck.part("ppt/media/tone1.wav", tone(440, 2)); deck.defaults["wav"] = "audio/x-wav"
    deck.part("ppt/media/dot1.png", png(64, 36, (31, 78, 121))); deck.defaults["png"] = "image/png"
    links = [("rId2", "audio", "../media/tone1.wav"), ("rId3", "image", "../media/dot1.png")]
    icon = lambda i, x: (
        f'<p:pic><p:nvPicPr><p:cNvPr id="{i}" name="Sound {i}"><a:hlinkClick r:id="" action="ppaction://media"/></p:cNvPr><p:cNvPicPr><a:picLocks noChangeAspect="1"/></p:cNvPicPr><p:nvPr><a:wavAudioFile r:embed="rId2" name="tone1.wav"/></p:nvPr></p:nvPicPr>'
        f'<p:blipFill><a:blip r:embed="rId3"/><a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr>{xfrm(x, 2_000_000, 1_600_000, 900_000)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic>'
    )
    node = lambda spid, more="", own="": f'<p:audio><p:cMediaNode vol="80000"{more}><p:cTn id="{900 + spid}"{own} fill="hold" display="0"><p:stCondLst><p:cond delay="indefinite"/></p:stCondLst></p:cTn><p:tgtEl><p:spTgt spid="{spid}"/></p:tgtEl></p:cMediaNode></p:audio>'
    plays = '<p:cmd type="call" cmd="playFrom(0.0)"><p:cBhvr><p:cTn id="{id}" dur="2000" fill="hold"/>{at}</p:cBhvr></p:cmd>'
    for heading, start, more, own in (
        ("At a click", "click", "", ""), ("By itself", "after", "", ""), ("Hidden while it is not playing", "after", ' showWhenStopped="0"', ""),
        ("Again and again", "after", "", ' repeatCount="indefinite"'), ("Over three slides", "after", ' numSld="3"', ""),
    ):
        both = icon(3, 900_000) + shape(4, "Box", (4_000_000, 2_000_000, 2_000_000, 900_000), "Box")
        deck.slide(title(heading) + both, links, entrances([(3, start, "", plays), (4, "click", "", "")], media=node(3, more, own)))
    deck.slide(title("Only there") + icon(3, 900_000), links, entrances([(3, "click", "", "")], media=node(3)))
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
    newer(base).write(out / "old-newer.pptx")
    looks(base).write(out / "old-looks.pptx")
    shadowed(base).write(out / "old-shadowed.pptx")
    grounds(base).write(out / "old-grounds.pptx")
    words(base).write(out / "old-words.pptx")
    faces(base).write(out / "old-faces.pptx")
    cast(base).write(out / "old-cast.pptx")
    fitted(base).write(out / "old-fitted.pptx")
    asides(base).write(out / "old-asides.pptx")
    settings(base).write(out / "old-settings.pptx")
    shades(base).write(out / "old-shades.pptx")
    bullets(base).write(out / "old-bullets.pptx")
    kinds(base).write(out / "old-kinds.pptx")
    played(base).write(out / "old-played.pptx")
    if len(sys.argv) > 3:
        adjustments(base, sys.argv[3]).write(out / "old-adjust.pptx")
    if len(sys.argv) == 6:
        clip, song = (Path(p).read_bytes() for p in sys.argv[4:])
        media(base, clip, song).write(out / "old-media.pptx")


if __name__ == "__main__":
    main()
