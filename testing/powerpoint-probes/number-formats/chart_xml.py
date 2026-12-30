"""The elements the charts of this probe are written from."""

from xml.sax.saxutils import escape, quoteattr

CHART_NS = "http://schemas.openxmlformats.org/drawingml/2006/chart"
NS = (
    f'xmlns:c="{CHART_NS}" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" '
    'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" '
    'xmlns:c15="http://schemas.microsoft.com/office/drawing/2012/chart"'
)
UNSEEN = "<c:spPr><a:noFill/><a:ln><a:noFill/></a:ln></c:spPr>"
FACE = "Arial"
AXIS_IDS = '<c:axId val="1"/><c:axId val="2"/>'


def text_look(size, language="en-US", colour=None):
    """The words' look: their size in points, their language (None states none) and their colour."""
    spoken = f' lang="{language}"' if language else ""
    fill = f'<a:solidFill><a:srgbClr val="{colour}"/></a:solidFill>' if colour else ""
    return (
        '<c:txPr><a:bodyPr rot="0" vert="horz" wrap="none" lIns="0" tIns="0" rIns="0" bIns="0" anchor="ctr"/><a:lstStyle/><a:p><a:pPr>'
        f'<a:defRPr{spoken} sz="{round(size * 100)}" b="0">{fill}<a:latin typeface="{FACE}"/></a:defRPr></a:pPr><a:endParaRPr{spoken}/></a:p></c:txPr>'
    )


def number_format(code, linked=False):
    """`c:numFmt`, its `sourceLinked` left out where `linked` is None; nothing where `code` is None."""
    if code is None:
        return ""
    tied = "" if linked is None else f' sourceLinked="{int(linked)}"'
    return f"<c:numFmt formatCode={quoteattr(code)}{tied}/>"


def shown(*parts, without=()):
    """The six parts a label may show, each stated but those in `without`: `val`, `cat`, `ser`, `percent`, `size`."""
    order = (("LegendKey", "key"), ("Val", "val"), ("CatName", "cat"), ("SerName", "ser"), ("Percent", "percent"), ("BubbleSize", "size"))
    return "".join(f'<c:show{name} val="{int(part in parts)}"/>' for name, part in order if part not in without)


def points(values, codes=None):
    own = {i: f" formatCode={quoteattr(code)}" for i, code in (codes or {}).items()}
    held = "".join(f'<c:pt idx="{i}"{own.get(i, "")}><c:v>{escape(str(v))}</c:v></c:pt>' for i, v in enumerate(values))
    return f'<c:ptCount val="{len(values)}"/>{held}'


def words(values, column="A"):
    return f"<c:strRef><c:f>Sheet1!${column}$2:${column}${len(values) + 1}</c:f><c:strCache>{points(values)}</c:strCache></c:strRef>"


def numbers(values, code="General", codes=None, column="B"):
    """The values with the code of their cells (None states none) and the points' own `codes`."""
    stated = "" if code is None else f"<c:formatCode>{escape(code)}</c:formatCode>"
    return (
        f"<c:numRef><c:f>Sheet1!${column}$2:${column}${len(values) + 1}</c:f>"
        f"<c:numCache>{stated}{points(values, codes)}</c:numCache></c:numRef>"
    )


def series(body, number=0, name=None):
    titled = f"<c:tx><c:strRef><c:f>Sheet1!${'BCDE'[number]}$1</c:f><c:strCache>{points((name,))}</c:strCache></c:strRef></c:tx>" if name else ""
    return f'<c:ser><c:idx val="{number}"/><c:order val="{number}"/>{titled}{body}</c:ser>'


def bars(held, *, way="col", grouping="clustered", labels="", gap=50):
    over = "" if grouping == "clustered" else '<c:overlap val="100"/>'
    return (
        f'<c:barChart><c:barDir val="{way}"/><c:grouping val="{grouping}"/><c:varyColors val="0"/>{held}{labels}'
        f'<c:gapWidth val="{gap}"/>{over}{AXIS_IDS}</c:barChart>'
    )


def scaling(low=None, high=None, turned=False):
    ends = "".join(f'<c:{name} val="{end}"/>' for name, end in (("max", high), ("min", low)) if end is not None)
    return f'<c:scaling><c:orientation val="{"maxMin" if turned else "minMax"}"/>{ends}</c:scaling>'


NAMES_REST = '<c:auto val="1"/><c:lblAlgn val="ctr"/><c:lblOffset val="100"/><c:noMultiLvlLbl val="0"/>'
DAYS_REST = '<c:auto val="0"/><c:lblOffset val="100"/><c:baseTimeUnit val="{unit}"/><c:majorUnit val="1"/><c:majorTimeUnit val="{unit}"/>'
VALUES_REST = '<c:crossBetween val="between"/>'


def axis(kind, number, side, scale, *, deleted=False, code=None, linked=False, look="", rest=""):
    """`c:catAx`, `c:dateAx` or `c:valAx`, `number` 1 crossing 2."""
    return (
        f'<c:{kind}><c:axId val="{number}"/>{scale}<c:delete val="{int(deleted)}"/><c:axPos val="{side}"/>{number_format(code, linked)}'
        f'<c:majorTickMark val="none"/><c:minorTickMark val="none"/><c:tickLblPos val="low"/>{look}<c:crossAx val="{3 - number}"/>'
        f'<c:crosses val="autoZero"/>{rest}</c:{kind}>'
    )


UNSEEN_NAMES = axis("catAx", 1, "b", scaling(), deleted=True, rest=NAMES_REST)
UNSEEN_VALUES = axis("valAx", 2, "l", scaling(), deleted=True, rest=VALUES_REST)


def inner(x, y, w, h):
    """The plot area's own box as shares of the chart."""
    places = "".join(f'<c:{name} val="{share}"/>' for name, share in zip("xywh", (x, y, w, h)))
    return (
        '<c:layout><c:manualLayout><c:layoutTarget val="inner"/><c:xMode val="edge"/><c:yMode val="edge"/>'
        f"{places}</c:manualLayout></c:layout>"
    )


def chart_space(plot, *, size=8, date1904="0", tongue=None, layout="<c:layout/>", language="en-US"):
    """A chart part around `plot`, the groups and the axes of its plot area. `date1904` is the value of that
    element, `on` for one without a value and None for none; `tongue` is the value of `c:lang`."""
    system = {None: "", "on": "<c:date1904/>"}.get(date1904, f'<c:date1904 val="{date1904}"/>')
    edited = f'<c:lang val="{tongue}"/>' if tongue else ""
    return (
        "<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n"
        f'<c:chartSpace {NS}>{system}{edited}<c:roundedCorners val="0"/><c:chart><c:autoTitleDeleted val="1"/>'
        f'<c:plotArea>{layout}{plot}</c:plotArea><c:plotVisOnly val="1"/><c:dispBlanksAs val="gap"/></c:chart>'
        f"{UNSEEN}{text_look(size, language)}</c:chartSpace>"
    )
