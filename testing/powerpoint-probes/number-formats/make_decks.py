"""Writes the decks of the number formats probe into <work-dir> and what each chart states into <work-dir>/cases.json
({deck: [[chart, ...] per slide]}).

Usage: python3 -I make_decks.py <work-dir>

A chart of labels states `rows`, {name: [code, value]} by the name each label writes before its value, and `look`, what the
labels share; every other chart states its box on the slide in points and what is asked of it.
"""

import json
import os
import re
import sys
import zipfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path[:0] = [HERE, os.path.dirname(HERE)]
import axes  # noqa: E402
import calendars  # noqa: E402
import dates  # noqa: E402
import digits  # noqa: E402
import extended  # noqa: E402
import labels  # noqa: E402
import languages  # noqa: E402
import odd  # noqa: E402
import own  # noqa: E402
import places  # noqa: E402
import sections  # noqa: E402
import signs  # noqa: E402
from probe_deck import LAYOUT_REL, Slide, relationships, slide_xml, write_deck, xfrm  # noqa: E402

BASE = os.path.join(HERE, "..", "..", "consistency", "decks", "05_charts.pptx")
PRESENTATION = "ppt/presentation.xml"
WIDE, HIGH = 960, 540
CHART_NS = "http://schemas.openxmlformats.org/drawingml/2006/chart"
CHART_REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/chart"
CHART_TYPE = "application/vnd.openxmlformats-officedocument.drawingml.chart+xml"
EXTENDED_NS = "http://schemas.microsoft.com/office/drawing/2014/chartex"
EXTENDED_REL = "http://schemas.microsoft.com/office/2014/relationships/chartEx"
EXTENDED_TYPE = "application/vnd.ms-office.chartex+xml"
# PowerPoint opens a deck of extended charts whose parts have the style and the colours it writes beside them.
EXTENDED_BASE = os.path.join(HERE, "..", "..", "corpus", "decks", "first-product", "chartex-waterfall.pptx")
BESIDE = {
    "style": ("http://schemas.microsoft.com/office/2011/relationships/chartStyle", "application/vnd.ms-office.chartstyle+xml"),
    "colors": ("http://schemas.microsoft.com/office/2011/relationships/chartColorStyle", "application/vnd.ms-office.chartcolorstyle+xml"),
}
RELS_TYPE = "application/vnd.openxmlformats-package.relationships+xml"


def framed(number, box, part_is_extended):
    """The graphic frame that shows relationship `rId<number>`."""
    space, tag = (EXTENDED_NS, "cx:chart") if part_is_extended else (CHART_NS, "c:chart")
    prefix = tag.split(":")[0]
    frame = (
        f'<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="{number}" name="Chart {number}"/><p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr>'
        f'{xfrm(*box, tag="p:xfrm")}<a:graphic><a:graphicData uri="{space}"><{tag} xmlns:{prefix}="{space}" r:id="rId{number}"/></a:graphicData>'
        "</a:graphic></p:graphicFrame>"
    )
    if not part_is_extended:
        return frame
    return (
        '<mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006"><mc:Choice '
        'xmlns:cx1="http://schemas.microsoft.com/office/drawing/2015/9/8/chartex" Requires="cx1">'
        f"{frame}</mc:Choice><mc:Fallback/></mc:AlternateContent>"
    )


def beside(number):
    """The parts of the style and the colours of extended chart `number`, and the relationships that name them."""
    with zipfile.ZipFile(EXTENDED_BASE) as base:
        parts = {f"ppt/charts/{name}{number}.xml": (kind, base.read(f"ppt/charts/{name}-waterfall-plain.xml")) for name, (_, kind) in BESIDE.items()}
    rels = relationships(*((f"rId{at}", rel, f"{name}{number}.xml") for at, (name, (rel, _)) in enumerate(BESIDE.items(), start=1)))
    parts[f"ppt/charts/_rels/chartEx{number}.xml.rels"] = (RELS_TYPE, rels.encode())
    return parts


def write(path, slides, part_is_extended=False):
    """`slides` hold (box, chart part) pairs."""
    made, count = [], 0
    base = EXTENDED_BASE if part_is_extended else BASE
    folder, rel, kind = ("charts/chartEx", EXTENDED_REL, EXTENDED_TYPE) if part_is_extended else ("charts/chart", CHART_REL, CHART_TYPE)
    for charts in slides:
        tree, rels, parts = "", [("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml")], {}
        for number, (box, part) in enumerate(charts, start=2):
            count += 1
            tree += framed(number, box, part_is_extended)
            rels.append((f"rId{number}", rel, f"../{folder}{count}.xml"))
            parts[f"ppt/{folder}{count}.xml"] = (kind, part.encode())
            if part_is_extended:
                parts |= beside(count)
        made.append(Slide(slide_xml(tree), relationships(*rels), parts=parts))
    write_deck(base, path, made, replace={PRESENTATION: sized(base)})


def sized(path):
    """The presentation part of the deck at `path` with slides of `WIDE` by `HIGH` points."""
    with zipfile.ZipFile(path) as base:
        text = base.read(PRESENTATION).decode()
    text, count = re.subn(r'(<p:sldSz) cx="\d+" cy="\d+"', rf'\1 cx="{WIDE * 12700}" cy="{HIGH * 12700}"', text)
    if count != 1:
        raise SystemExit(f"{path} states {count} slide sizes")
    return text.encode()


def columns(groups):
    """The slides of the labels of `groups`, (name, rows, look) each, with what their charts state."""
    slides, stated, count = [], [], 0
    for name, rows, look in groups:
        for start in range(0, len(rows), labels.ROWS):
            held = rows[start : start + labels.ROWS]
            names = [f"k{count + i:04d}" for i in range(len(held))]
            count += len(held)
            if not slides or len(slides[-1]) == len(labels.BASES):
                slides.append([])
                stated.append([])
            part = labels.chart(held, names, labels.BASES[len(slides[-1])], **look)
            slides[-1].append(((0, 0, WIDE, HIGH), part))
            stated[-1].append({"group": name, "look": look, "rows": dict(zip(names, held))})
    return slides, stated


def grid(charts, wide, high):
    """The slides of `charts`, (what it states, chart part) each, side by side in frames of `wide` by `high` points."""
    across, down = WIDE // wide, HIGH // high
    slides, stated = [], []
    for i, (case, part) in enumerate(charts):
        place = i % (across * down)
        if place == 0:
            slides.append([])
            stated.append([])
        box = (place % across * wide, place // across * high, wide, high)
        slides[-1].append((box, part))
        stated[-1].append({"box": box, **case})
    return slides, stated


def crossed(groups, **look):
    return [(name, [(code, value) for code in codes for value in values], look) for name, codes, values in groups]


def two_looks(groups):
    """The colours of labels whose words state a colour and of labels whose words state none."""
    return crossed(groups) + [(f"{name}, no colour stated", rows, {"colour": None}) for name, rows, _ in crossed(groups)]


def systems():
    codes, values = dates.SYSTEMS
    return [
        (f"date1904 {system}", [(code, value) for code in codes for value in values], {"date1904": system}) for system in ("0", "1", "on", None)
    ]


def spoken():
    """The same codes in labels of several languages, and beside a chart's own `c:lang`."""
    moments = dates.MOMENTS[:2]
    made = [(f"language {tongue}", [(code, value) for code in languages.SPOKEN for value in moments], {"language": tongue}) for tongue in languages.LANGUAGES]
    for own, chart in ((None, "ko-KR"), ("en-US", "ko-KR"), ("ko-KR", "en-US"), ("de-DE", "ko-KR")):
        made.append((f"language {own} in a chart of {chart}", [(code, moments[0]) for code in languages.SPOKEN], {"language": own, "tongue": chart}))
    for tongue in ("ko-KR", "en-US"):
        values = ("1234.567", "-5", "0", moments[0], moments[1])
        made.append((f"Korean codes in {tongue}", [(code, value) for code in languages.KOREAN for value in values], {"language": tongue}))
    return made


def names():
    """The names of months and days in every language."""
    every = [(f"[$-{tag}]{languages.NAMES}", day) for tag in languages.TAGS.values() for day in languages.DATES]
    beside = [(f"[$-{languages.TAGS[tongue]}]{languages.WITH_DAY}", day) for tongue in languages.INFLECTED for day in languages.DATES]
    return [("names", every, {}), ("names beside a day", beside, {})]


def unnamed():
    """Labels that show their value alone."""
    codes = [code for name, codes, _ in digits.GROUPS if name in ("spaces", "general") for code in codes]
    return [("value alone", [(code, value) for code in codes for value in ("1234.567", "-5")], {"named": False})]


def calendar_days():
    """Days in calendars of their own, and the names of months beside a day."""
    days = [(calendars.QURA, day) for day in calendars.MIDDLES]
    return crossed([("calendars", calendars.CALENDARS, calendars.DAYS)]) + [("months beside a day", calendars.GENITIVE, {}), ("umm al-qura", days, {})]


def eastern():
    """Numbers in numerals and words of their own."""
    return crossed([("numerals by byte", calendars.NUMERALS, calendars.DIGITS), ("east numbers", calendars.EAST, calendars.EAST_NUMBERS), ("east codes", calendars.EAST_CODES, calendars.EAST_VALUES)])


def alone(charts):
    """The slides of `charts`, one filling each."""
    held = list(charts)
    box = (0, 0, WIDE, HIGH)
    return [[(box, part)] for _, part in held], [[{"box": box, **case}] for case, _ in held]


def halves(groups):
    first = ("places", "thousands", "percent", "powers", "literals")
    return [g for g in groups if g[0] in first], [g for g in groups if g[0] not in first]


def decks():
    """Each deck's name with its slides, what their charts state, and whether they are extended charts."""
    one, two = halves(digits.GROUPS)
    yield "digits-1", *columns(crossed(one)), False
    yield "digits-2", *columns(crossed(two) + unnamed()), False
    yield "sections", *columns(crossed(sections.GROUPS) + two_looks(sections.COLOURS)), False
    yield "dates", *columns(crossed(dates.GROUPS) + systems()), False
    yield "languages", *columns(crossed(languages.GROUPS) + spoken()), False
    yield "names", *columns(names()), False
    yield "axes", *grid(axes.charts(), *axes.FRAME), False
    yield "places", *grid(places.charts(), 190, 108), False
    yield "signs", *columns(crossed([("signs", signs.SIGNS, signs.SIGNED), *signs.TEXTS, ("sizes", ("General",), signs.SIZES)])), False
    yield "counts", *columns(crossed(signs.COUNTS)), False
    yield "calendars", *columns(calendar_days()), False
    yield "east", *columns(eastern()), False
    yield "axes-general", *grid(axes.general(), *axes.FRAME), False
    yield "places-coloured", *grid(places.more(), 190, 108), False
    yield "bands", *grid(places.bands(), 240, 180), False
    yield "own-labels", *grid(own.charts(), 190, 108), False
    yield "extended", *alone(extended.charts()), True
    yield "extended-refused", *alone(extended.refused(extended.REFUSED)), True
    yield "extended-empty", *alone(extended.refused(extended.EMPTY)), True
    for name, codes in odd.GROUPS:
        yield f"odd-{name}", *columns(crossed([(name, codes, odd.VALUES)])), False


def main():
    out = sys.argv[1]
    os.makedirs(out, exist_ok=True)
    cases = {}
    for name, slides, stated, part_is_extended in decks():
        write(os.path.join(out, f"tf-{name}.pptx"), slides, part_is_extended)
        cases[f"tf-{name}"] = stated
        print(f"tf-{name}: {len(slides)} slides, {sum(map(len, slides))} charts")
    with open(os.path.join(out, "cases.json"), "w", encoding="utf-8") as f:
        json.dump(cases, f, ensure_ascii=False, indent=1)


if __name__ == "__main__":
    main()
