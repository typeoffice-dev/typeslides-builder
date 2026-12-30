"""Decks of paragraphs in text boxes and in the cells of tables, for the probes that read where PowerPoint puts letters.

    from text_boxes import Deck, paragraph, run
    deck = Deck()
    deck.grid("a name", [("just", paragraph("some words")), ...], wide=210, high=60)
    deck.table("another", [[[("l", paragraph("a cell"))], ...], ...])
    write_decks(out_dir, {"some-deck": deck})

`write_decks` writes each deck and cases.json, which holds what each box states: its deck, its slide, its place in
points, its alignment and its paragraphs.

The presentations carry a `p:defaultTextStyle` with what PowerPoint writes in one: the base deck has none, and
PowerPoint breaks the words of the text boxes of such a presentation at any letter.
"""

import json
import os
import zipfile
from xml.sax.saxutils import escape

from probe_deck import LAYOUT_REL, Slide, deck_at, relationships, slide_xml, write_deck, xfrm

FIXTURES_COMMIT = "f2cc0b84deaabf1144b6834ca70392c7f9a88b5e"
BASE = "testing/fixtures/writer/05_charts.pptx"
E = 12700

PRESENTATION = "ppt/presentation.xml"
MATH_NS = "http://schemas.openxmlformats.org/officeDocument/2006/math"


def with_default_text_style(base):
    """What `write_deck` replaces to give the presentation of `base` the default text style of a deck made in PowerPoint."""
    levels = "".join(
        f'<a:lvl{n + 1}pPr marL="{457200 * n}" algn="l" defTabSz="914400" rtl="0" eaLnBrk="1" latinLnBrk="0" hangingPunct="1">'
        '<a:defRPr sz="1800" kern="1200"><a:solidFill><a:schemeClr val="tx1"/></a:solidFill><a:latin typeface="+mn-lt"/>'
        f'<a:ea typeface="+mn-ea"/><a:cs typeface="+mn-cs"/></a:defRPr></a:lvl{n + 1}pPr>'
        for n in range(9)
    )
    style = f'<p:defaultTextStyle><a:defPPr><a:defRPr lang="en-US"/></a:defPPr>{levels}</p:defaultTextStyle>'
    text = zipfile.ZipFile(base).read(PRESENTATION).decode()
    if "defaultTextStyle" in text or text.count("</p:presentation>") != 1:
        raise SystemExit("the base deck's presentation does not end as this probe expects")
    return {PRESENTATION: text.replace("</p:presentation>", f"{style}</p:presentation>").encode()}


def run(text, size=14, face="Arial", ea=None, lang="en-US", **more):
    """A run: `more` holds attributes of `a:rPr` (`altLang`, `b`, `i`, `u`, `strike`, `spc`, `kern`, `baseline`, `cap`, `err`,
    `dirty`, `noProof`), `highlight`, a colour, `rtl`, the value of its `a:rtl`, `action`, what a click on it does, `cs`, the
    face of its complex scripts, and `line`, `fill` and `effects`, the XML of the run's `a:ln`, of its fill (black where none
    is given) and of its `a:effectLst`. A `lang` of None is left out."""
    return {"text": text, "size": size, "face": face, "ea": ea or face, "lang": lang, **more}


def paragraph(*runs, **props):
    """A paragraph: `props` holds attributes of `a:pPr` in EMU or as they are written, `bullet` a character of Arial or the
    XML of its `a:bu...` elements, `tabs` places in EMU, `end` the language of its end mark and `spacing` its line spacing
    in percent."""
    return {"runs": [run(r) if isinstance(r, str) else r for r in runs], **props}


def korean(text, **more):
    return run(text, face="Malgun Gothic", lang="ko-KR", **more)


def japanese(text, **more):
    return run(text, face="Yu Gothic", lang="ja-JP", **more)


def chinese(text, **more):
    return run(text, face="Microsoft YaHei", lang="zh-CN", **more)


def thai(text, **more):
    return run(text, face="Tahoma", lang="th-TH", **more)


def equation(size=14):
    """`x = a + b` as an equation among the words of a line."""
    return {"text": "", "equation": ("x", "=", "a", "+", "b"), "size": size}


def equation_xml(r):
    size = round(r["size"] * 100)
    terms = "".join(
        f'<m:r><a:rPr lang="en-US" sz="{size}"{" i=" + chr(34) + "1" + chr(34) if term.isalpha() else ""}><a:latin typeface="Cambria Math"/></a:rPr><m:t>{term}</m:t></m:r>'
        for term in r["equation"]
    )
    return (
        '<mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006">'
        '<mc:Choice xmlns:a14="http://schemas.microsoft.com/office/drawing/2010/main" Requires="a14">'
        f'<a14:m xmlns:m="{MATH_NS}"><m:oMath>{terms}</m:oMath></a14:m></mc:Choice>'
        f'<mc:Fallback><a:r><a:rPr lang="en-US" sz="{size}"/><a:t>{"".join(r["equation"])}</a:t></a:r></mc:Fallback></mc:AlternateContent>'
    )


def run_xml(r):
    if "equation" in r:
        return equation_xml(r)
    names = ("lang", "altLang", "b", "i", "u", "strike", "spc", "kern", "baseline", "cap", "err", "dirty", "noProof")
    more = "".join(f' {name}="{r[name]}"' for name in names if r.get(name) is not None)
    highlight = f'<a:highlight><a:srgbClr val="{r["highlight"]}"/></a:highlight>' if "highlight" in r else ""
    fill = r.get("fill", '<a:solidFill><a:srgbClr val="000000"/></a:solidFill>')
    props = (
        f'{more} sz="{round(r["size"] * 100)}">{r.get("line", "")}{fill}{r.get("effects", "")}'
        f'{highlight}<a:latin typeface="{r["face"]}"/><a:ea typeface="{r["ea"]}"/><a:cs typeface="{r.get("cs", r["face"])}"/>'
        f'{f"""<a:hlinkClick r:id="" action="{r["action"]}"/>""" if "action" in r else ""}'
        f'{"" if r.get("rtl") is None else f"""<a:rtl val="{r["rtl"]}"/>"""}'
    )
    out = []
    for i, piece in enumerate(r["text"].split("\n")):
        if i:
            out.append(f"<a:br><a:rPr{props}</a:rPr></a:br>")
        if piece and r.get("field"):
            out.append(f'<a:fld id="{{B6F15528-21DE-4FAA-801E-634DDDAF4B2B}}" type="{r["field"]}"><a:rPr{props}</a:rPr><a:t>{piece}</a:t></a:fld>')
        elif piece:
            out.append(f"<a:r><a:rPr{props}</a:rPr><a:t>{escape(piece)}</a:t></a:r>")
    return "".join(out)


def paragraph_xml(p, algn, rtl):
    names = ("marL", "marR", "indent", "eaLnBrk", "latinLnBrk", "hangingPunct", "lvl")
    more = "".join(f' {name}="{p[name]}"' for name in names if name in p)
    way = p.get("rtl", rtl)
    if way is not None:
        more += f' rtl="{way}"'
    bullet = p.get("bullet", "")
    if bullet and not bullet.startswith("<"):
        bullet = f'<a:buFont typeface="Arial"/><a:buChar char="{bullet}"/>'
    tabs = "".join(f'<a:tab pos="{pos}" algn="{kind}"/>' for pos, kind in p.get("tabs", ()))
    tabs = f"<a:tabLst>{tabs}</a:tabLst>" if tabs else ""
    end = f'<a:endParaRPr lang="{p["end"]}" sz="1400"/>' if "end" in p else ""
    aligned = f' algn="{algn}"' if algn else ""
    spacing = f'<a:lnSpc><a:spcPct val="{round(p["spacing"] * 1000)}"/></a:lnSpc>' if "spacing" in p else ""
    return f'<a:p><a:pPr{aligned}{more}>{spacing}{bullet}{tabs}</a:pPr>{"".join(run_xml(r) for r in p["runs"])}{end}</a:p>'


def body_xml(paragraphs, algn, rtl, body, insets, inside, style=""):
    left, top, right, bottom = (v * E for v in insets)
    style = f"<a:lstStyle>{style}</a:lstStyle>" if style else "<a:lstStyle/>"
    return (
        f'<p:txBody><a:bodyPr {body} lIns="{left}" tIns="{top}" rIns="{right}" bIns="{bottom}">{inside}</a:bodyPr>{style}'
        f'{"".join(paragraph_xml(p, algn, rtl) for p in paragraphs)}</p:txBody>'
    )


def box_xml(ident, name, place, text, turn):
    at = xfrm(*place)
    if turn:
        at = at.replace("<a:xfrm>", f'<a:xfrm rot="{turn * 60000}">')
    return (
        f'<p:sp><p:nvSpPr><p:cNvPr id="{ident}" name="{name}"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr><p:spPr>{at}'
        f'<a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:noFill/><a:ln w="3175"><a:solidFill><a:srgbClr val="D0D0D0"/></a:solidFill></a:ln>'
        f"</p:spPr>{text}</p:sp>"
    )


class Deck:
    def __init__(self):
        self.slides = []
        self.cases = []

    def add(self, name, boxes):
        """A slide of `boxes`: `(place, algn, what cases.json holds of it, its XML by its id)`."""
        self.slides.append("".join(xml(i + 2) for i, (_, _, _, xml) in enumerate(boxes)))
        for place, algn, held, _ in boxes:
            self.cases.append({"slide": len(self.slides), "case": name, "place": place, "algn": algn, **held})

    def box(self, name, place, algn, paragraphs, rtl=None, body='wrap="square"', insets=(0, 0, 0, 0), inside="<a:noAutofit/>", turn=0, style=""):
        """A text box for `add`, its paragraphs all under `algn`; `style` is the XML its `a:lstStyle` holds."""
        held = {"rtl": rtl, "body": body, "insets": insets, "inside": inside, "turn": turn, "paragraphs": paragraphs}
        text = body_xml(paragraphs, algn, rtl, body, insets, inside, style)
        return place, algn, held, lambda ident: box_xml(ident, f"{name} {algn}", place, text, turn)

    def grid(self, name, items, wide, high, gap=5, **more):
        """A slide of boxes one beside the other and row under row, one for each of `items`: an alignment and a paragraph."""
        across = (720 - gap) // (wide + gap)
        self.add(name, [self.box(name, (gap + i % across * (wide + gap), gap + i // across * (high + gap), wide, high), algn, [p], **more)
                        for i, (algn, p) in enumerate(items)])

    def table(self, name, rows, wide=136, high=None, cell=""):
        """A slide with a table of `rows`, as `cells` takes them, 330 pt high where `high` states no row's height."""
        self.add(name, self.cells(rows, wide, high or 330 // len(rows), cell))

    def cells(self, rows, wide=136, high=60, cell="", at=(20, 20), insets=(7.2, 3.6, 7.2, 3.6)):
        """A table for `add`: `rows` of cells, each cell its paragraphs with their alignments. `insets` are the margins of its
        cells, stated where they are not what PowerPoint gives a cell that states none (7.2 and 3.6 pt); `cell` holds other
        attributes of its `a:tcPr`. `high` is the height the rows state."""
        columns = len(rows[0])
        if insets != (7.2, 3.6, 7.2, 3.6):
            cell = " ".join([*(f'{side}="{round(v * E)}"' for side, v in zip(("marL", "marT", "marR", "marB"), insets)), cell]).strip()

        def cell_xml(paragraphs):
            text = "".join(paragraph_xml(p, algn, None) for algn, p in paragraphs)
            return f"<a:tc><a:txBody><a:bodyPr/><a:lstStyle/>{text}</a:txBody><a:tcPr{cell and ' ' + cell}/></a:tc>"

        def frame(ident):
            lines = "".join(f'<a:tr h="{high * E}">{"".join(cell_xml(paragraphs) for paragraphs in row)}</a:tr>' for row in rows)
            return (
                f'<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="{ident}" name="table"/><p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr>'
                f'{xfrm(*at, wide * columns, high * len(rows), "p:xfrm")}<a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/table">'
                f'<a:tbl><a:tblPr/><a:tblGrid>{f"""<a:gridCol w="{round(wide * E)}"/>""" * columns}</a:tblGrid>{lines}</a:tbl></a:graphicData></a:graphic></p:graphicFrame>'
            )

        boxes = []
        for r, row in enumerate(rows):
            for c, paragraphs in enumerate(row):
                held = {"rtl": None, "body": f"table {cell}".strip(), "insets": insets, "inside": "", "turn": 0,
                        "paragraphs": [p for _, p in paragraphs]}
                place = (at[0] + c * wide, at[1] + r * high, wide, high)
                boxes.append((place, [algn for algn, _ in paragraphs], held, frame if not boxes else (lambda ident: "")))
        return boxes


def write_deck_alone(out, name, deck):
    """`deck` written as `name`.pptx into the folder `out`, without its cases."""
    os.makedirs(out, exist_ok=True)
    rels = relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml"))
    base = deck_at(FIXTURES_COMMIT, BASE)
    write_deck(base, os.path.join(out, f"{name}.pptx"), [Slide(slide_xml(tree), rels) for tree in deck.slides], with_default_text_style(base))
    print(name, len(deck.slides), "slides,", len(deck.cases), "boxes")


def write_decks(out, decks):
    """`decks`, by their names, written into the folder `out` with cases.json."""
    cases = []
    for name, deck in decks.items():
        write_deck_alone(out, name, deck)
        cases += [{"deck": name, **case} for case in deck.cases]
    with open(os.path.join(out, "cases.json"), "w") as f:
        json.dump(cases, f, ensure_ascii=False, indent=1)
