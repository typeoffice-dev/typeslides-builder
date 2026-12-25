"""The chart parts of the chart-3d probe: 3D chart groups under each `c:view3D`, walls and floor,
`c:gapDepth`, `c:shape`, surface bands and wireframe, and the chart flags of plan 06 G1a
(`c:autoTitleDeleted`, `c:showDLblsOverMax`, `c:minorTimeUnit`, patterned lines). Each
builder returns a list of `(description, chart part bytes)`.
"""

C_NS = (
    'xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" '
    'xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" '
    'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" '
    'xmlns:c15="http://schemas.microsoft.com/office/drawing/2012/chart"'
)
CATEGORIES = ["Q1", "Q2", "Q3", "Q4"]
VALUES = [[18, 30, 12, 26], [8, 14, 22, 6], [12, 20, 16, 10]]
COLOURS = ["E04040", "4060E0", "40A040"]
SURFACE = [[10, 25, 40, 30], [20, 35, 15, 45], [30, 5, 25, 20], [15, 40, 35, 10]]
BAND_COLOURS = ["FF0000", "FFC000", "00B050", "00B0F0", "7030A0", "000000"]


def solid(rgb):
    return f'<a:solidFill><a:srgbClr val="{rgb}"/></a:solidFill>'


def sp(fill=None, line=None, width=12700):
    body = solid(fill) if fill else ""
    if line == "none":
        body += "<a:ln><a:noFill/></a:ln>"
    elif line:
        body += f'<a:ln w="{width}">{solid(line)}</a:ln>'
    return f"<c:spPr>{body}</c:spPr>" if body else ""


def str_ref(values, formula="Sheet1!$A$2:$A$5"):
    pts = "".join(f'<c:pt idx="{i}"><c:v>{v}</c:v></c:pt>' for i, v in enumerate(values))
    return f'<c:strRef><c:f>{formula}</c:f><c:strCache><c:ptCount val="{len(values)}"/>{pts}</c:strCache></c:strRef>'


def num_ref(values, formula="Sheet1!$B$2:$B$5", code="General"):
    pts = "".join(f'<c:pt idx="{i}"><c:v>{v}</c:v></c:pt>' for i, v in enumerate(values))
    return (f'<c:numRef><c:f>{formula}</c:f><c:numCache><c:formatCode>{code}</c:formatCode>'
            f'<c:ptCount val="{len(values)}"/>{pts}</c:numCache></c:numRef>')


def view3d(rot_x=15, rot_y=20, r_ang=True, perspective=None, depth=None, height=None):
    out = f'<c:view3D><c:rotX val="{rot_x}"/>'
    if height is not None:
        out += f'<c:hPercent val="{height}"/>'
    out += f'<c:rotY val="{rot_y}"/>'
    if depth is not None:
        out += f'<c:depthPercent val="{depth}"/>'
    out += f'<c:rAngAx val="{int(r_ang)}"/>'
    if perspective is not None:
        out += f'<c:perspective val="{perspective}"/>'
    return out + "</c:view3D>"


def surface(tag, fill=None, line=None, thickness=0):
    return f'<c:{tag}><c:thickness val="{thickness}"/>{sp(fill, line)}</c:{tag}>'


WALLS_PLAIN = surface("floor") + surface("sideWall") + surface("backWall")


def space(plot, view="", walls=WALLS_PLAIN, title='<c:autoTitleDeleted val="1"/>', legend="", ext="", lang="",
          tx_pr=""):
    lang_xml = f'<c:lang val="{lang}"/>' if lang else ""
    return (
        "<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n"
        f'<c:chartSpace {C_NS}>{lang_xml}<c:roundedCorners val="0"/><c:chart>{title}{view}{walls}<c:plotArea>'
        f'<c:layout/>{plot}</c:plotArea>{legend}<c:plotVisOnly val="1"/><c:dispBlanksAs val="gap"/>{ext}</c:chart>'
        f'<c:spPr><a:noFill/><a:ln><a:noFill/></a:ln></c:spPr>{tx_pr}</c:chartSpace>'
    ).encode()


def axis_tail(id_, cross, pos, line="808080"):
    return (f'<c:delete val="0"/><c:axPos val="{pos}"/><c:majorTickMark val="out"/><c:minorTickMark val="none"/>'
            f'<c:tickLblPos val="nextTo"/>{sp(None, line)}<c:crossAx val="{cross}"/>')


def cat_ax(id_=1, cross=2, pos="b"):
    return (f'<c:catAx><c:axId val="{id_}"/><c:scaling><c:orientation val="minMax"/></c:scaling>'
            f'{axis_tail(id_, cross, pos)}<c:crosses val="autoZero"/><c:auto val="1"/><c:lblAlgn val="ctr"/>'
            '<c:lblOffset val="100"/><c:noMultiLvlLbl val="0"/></c:catAx>')


def val_ax(id_=2, cross=1, top=40, pos="l", grid=True, extra_scaling=""):
    grid_xml = f'<c:majorGridlines>{sp(None, "C0C0C0")}</c:majorGridlines>' if grid else ""
    top_xml = f'<c:max val="{top}"/>' if top is not None else ""
    return (f'<c:valAx><c:axId val="{id_}"/><c:scaling><c:orientation val="minMax"/>{top_xml}<c:min val="0"/>'
            f'{extra_scaling}</c:scaling><c:delete val="0"/><c:axPos val="{pos}"/>{grid_xml}'
            '<c:numFmt formatCode="General" sourceLinked="1"/><c:majorTickMark val="out"/>'
            f'<c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/>{sp(None, "808080")}<c:crossAx val="{cross}"/>'
            '<c:crosses val="autoZero"/><c:crossBetween val="between"/><c:majorUnit val="10"/></c:valAx>')


def ser_ax(id_=3, cross=2):
    return (f'<c:serAx><c:axId val="{id_}"/><c:scaling><c:orientation val="minMax"/></c:scaling>'
            f'{axis_tail(id_, cross, "b")}<c:crosses val="autoZero"/></c:serAx>')


def series(count=2, shape=None, kind="bar", names=True):
    out = ""
    for i in range(count):
        tx = f'<c:tx><c:strRef><c:f>Sheet1!${"BCD"[i]}$1</c:f><c:strCache><c:ptCount val="1"/><c:pt idx="0"><c:v>S{i + 1}</c:v></c:pt></c:strCache></c:strRef></c:tx>' if names else ""
        look = sp(None, COLOURS[i], 28575) if kind == "line" else sp(COLOURS[i])
        tail = '<c:invertIfNegative val="0"/>' if kind == "bar" else ""
        shape_xml = f'<c:shape val="{shape}"/>' if shape and kind == "bar" else ""
        extra = '<c:marker><c:symbol val="none"/></c:marker>' if kind == "line" else ""
        if kind == "pie":
            look = ""
            tail = '<c:explosion val="0"/>'
        out += (f'<c:ser><c:idx val="{i}"/><c:order val="{i}"/>{tx}{look}{tail}{extra}'
                f'<c:cat>{str_ref(CATEGORIES)}</c:cat><c:val>{num_ref(VALUES[i])}</c:val>'
                f'{"<c:smooth val=\"0\"/>" if kind == "line" else ""}{shape_xml}</c:ser>')
    return out


def bar3d(direction="col", grouping="clustered", count=2, shape="box", gap_width=150, gap_depth=None,
          ser_shape=None, three_axes=False):
    gd = f'<c:gapDepth val="{gap_depth}"/>' if gap_depth is not None else ""
    axes = '<c:axId val="1"/><c:axId val="2"/>' + ('<c:axId val="3"/>' if three_axes else '<c:axId val="0"/>')
    return (f'<c:bar3DChart><c:barDir val="{direction}"/><c:grouping val="{grouping}"/><c:varyColors val="0"/>'
            f'{series(count, ser_shape)}<c:gapWidth val="{gap_width}"/>{gd}<c:shape val="{shape}"/>'
            f'{axes}</c:bar3DChart>')


def bar_plot(direction="col", grouping="clustered", top=40, **kw):
    three = grouping == "standard"
    pos_cat, pos_val = ("l", "b") if direction == "bar" else ("b", "l")
    top = None if grouping == "percentStacked" else top
    plot = bar3d(direction, grouping, three_axes=three, **kw) + cat_ax(pos=pos_cat) + val_ax(top=top, pos=pos_val)
    return plot + (ser_ax() if three else "")


def deck_view():
    """3D clustered columns under each view; the default view first."""
    plot = bar_plot()
    cases = [
        ("default view: rotX 15 rotY 20 rAngAx 1", view3d()),
        ("rotX 0 rotY 0 rAngAx 1", view3d(0, 0)),
        ("rotX 30 rotY 20 rAngAx 1", view3d(30, 20)),
        ("rotX 15 rotY 50 rAngAx 1", view3d(15, 50)),
        ("rotX 15 rotY 340 rAngAx 1", view3d(15, 340)),
        ("rotX -20 rotY 20 rAngAx 1", view3d(-20, 20)),
        ("rotX 15 rotY 20 rAngAx 0 perspective 30", view3d(r_ang=False, perspective=30)),
        ("rotX 15 rotY 20 rAngAx 0 perspective 0", view3d(r_ang=False, perspective=0)),
        ("rotX 15 rotY 20 rAngAx 0 perspective 100", view3d(r_ang=False, perspective=100)),
        ("rotX 40 rotY 60 rAngAx 0 perspective 30", view3d(40, 60, r_ang=False, perspective=30)),
        ("rotX 15 rotY 20 rAngAx 1 depthPercent 300", view3d(depth=300)),
        ("rotX 15 rotY 20 rAngAx 1 depthPercent 30", view3d(depth=30)),
        ("rotX 15 rotY 20 rAngAx 1 hPercent 50", view3d(height=50)),
        ("rotX 15 rotY 20 rAngAx 0 hPercent 200", view3d(r_ang=False, perspective=30, height=200)),
        ("no c:view3D", ""),
    ]
    return [(d, space(plot, v)) for d, v in cases]


# A colour whose green is 0 and one whose red is: what a face adds to every channel alike reads apart
# from the share of its colour it keeps.
LIGHT_COLOURS = ("C80064", "0064C8")

LIGHT_VIEWS = [
    # (rotX, rotY), no perspective, the axes turned with the box: every quarter of the turn.
    *[(0, y, False, 0) for y in (0, 30, 60, 90, 120, 150, 180, 210, 240, 270, 300, 330)],
    *[(20, y, False, 0) for y in (110, 160, 200, 250, 290, 340)],
    *[(x, 20, False, 0) for x in (-90, -60, -30, -10, 45, 90)],
    # Right-angle axes.
    *[(0, y, True, None) for y in (30, 120, 210, 300)],
    # The eye near the box.
    *[(0, y, False, 100) for y in (0, 340)],
    (0, 0, False, 30),
]


LIGHT_PIES = [
    # (rotX, first slice, perspective).
    *[(x, 0, 0) for x in (10, 30, 50, 70, 90)],
    (30, 90, 0),
    *[(x, 0, 30) for x in (30, 75)],
    (75, 0, 100),
]


def light_pie():
    """A 3D pie of two half circles in LIGHT_COLOURS without borders, the first on the right."""
    points = "".join(
        f'<c:dPt><c:idx val="{i}"/><c:bubble3D val="0"/>{sp(colour, "none")}</c:dPt>' for i, colour in enumerate(LIGHT_COLOURS))
    ser = (f'<c:ser><c:idx val="0"/><c:order val="0"/><c:tx>{str_ref(["Share"], "Sheet1!$B$1")}</c:tx>{points}'
           f"<c:cat>{str_ref(['A', 'B'])}</c:cat><c:val>{num_ref([1, 1])}</c:val></c:ser>")
    return f'<c:pie3DChart><c:varyColors val="1"/>{ser}</c:pie3DChart>'


def light_columns(shape="box"):
    """The clustered columns of `view` in LIGHT_COLOURS."""
    plot = bar_plot(shape=shape)
    for old, new in zip(COLOURS, LIGHT_COLOURS):
        plot = plot.replace(f'val="{old}"', f'val="{new}"')
    return plot


def deck_light():
    """3D clustered columns, cylinders and a pie of two colours under views from every side."""
    def named(x, y, right_angle, p):
        return f"rotX {x} rotY {y} rAngAx {int(right_angle)}" + ("" if p is None else f" perspective {p}")

    cases = [(named(x, y, r, p), space(light_columns(), view3d(x, y, r_ang=r, perspective=p))) for x, y, r, p in LIGHT_VIEWS]
    cases += [(f"cylinders, {named(x, y, False, 0)}", space(light_columns("cylinder"), view3d(x, y, r_ang=False, perspective=0)))
              for x, y in ((0, 0), (30, 200))]
    cases += [(f"pie, {named(x, y, False, p)}", space(light_pie(), view3d(x, y, r_ang=False, perspective=p), ""))
              for x, y, p in LIGHT_PIES]
    return cases


def deck_bars():
    """Groupings, directions, shapes and gap depth under the default view."""
    v = view3d()
    vs = view3d(15, 20, r_ang=False, perspective=30)
    cases = [
        ("clustered columns", space(bar_plot(), v)),
        ("stacked columns", space(bar_plot(grouping="stacked", top=60), v)),
        ("percent stacked columns", space(bar_plot(grouping="percentStacked"), v)),
        ("standard (series axis) columns, rAngAx 0", space(bar_plot(grouping="standard"), vs)),
        ("clustered bars (barDir bar)", space(bar_plot(direction="bar"), v)),
        ("clustered columns, gapDepth 0", space(bar_plot(gap_depth=0), v)),
        ("clustered columns, gapDepth 500", space(bar_plot(gap_depth=500), v)),
        ("standard columns, gapDepth 50, rAngAx 0", space(bar_plot(grouping="standard", gap_depth=50), vs)),
        ("clustered columns, gapWidth 30", space(bar_plot(gap_width=30), v)),
        ("clustered columns, three series", space(bar_plot(count=3), v)),
    ]
    for shape in ["cylinder", "cone", "coneToMax", "pyramid", "pyramidToMax"]:
        cases.append((f"clustered columns, shape {shape}", space(bar_plot(shape=shape), v)))
        cases.append((f"standard columns, shape {shape}, rAngAx 0",
                      space(bar_plot(grouping="standard", shape=shape), vs)))
    cases.append(("clustered columns, group box, series 2 shape cylinder",
                  space(bar_plot(ser_shape="cylinder"), v)))
    cases.append(("stacked columns, shape cone", space(bar_plot(grouping="stacked", top=60, shape="cone"), v)))
    return cases


def deck_walls():
    v = view3d()
    plot = bar_plot()
    coloured = (surface("floor", "FFE0A0", "000000") + surface("sideWall", "A0E0FF", "000000")
                + surface("backWall", "D0FFD0", "000000"))
    thick = (surface("floor", "FFE0A0", "000000", 10) + surface("sideWall", "A0E0FF", "000000", 10)
             + surface("backWall", "D0FFD0", "000000", 10))
    return [
        ("walls and floor without fill", space(plot, v)),
        ("floor orange, side wall blue, back wall green, black borders", space(plot, v, coloured)),
        ("the same, thickness 10", space(plot, v, thick)),
        ("the same, thickness 10, rAngAx 0 perspective 30",
         space(plot, view3d(15, 20, r_ang=False, perspective=30), thick)),
        ("the same, rotX -20", space(plot, view3d(-20, 20), coloured)),
        ("no c:floor or walls stated", space(plot, v, "")),
        ("floor only, thickness 20, red", space(plot, v, surface("floor", "FF8080", None, 20))),
    ]


def line3d():
    return (f'<c:line3DChart><c:grouping val="standard"/><c:varyColors val="0"/>{series(2, kind="line")}'
            '<c:dLbls><c:showLegendKey val="0"/><c:showVal val="0"/><c:showCatName val="0"/><c:showSerName val="0"/>'
            '<c:showPercent val="0"/><c:showBubbleSize val="0"/></c:dLbls><c:gapDepth val="150"/>'
            '<c:axId val="1"/><c:axId val="2"/><c:axId val="3"/></c:line3DChart>')


def area3d(grouping="standard"):
    axes = '<c:axId val="1"/><c:axId val="2"/>' + ('<c:axId val="3"/>' if grouping == "standard" else '<c:axId val="0"/>')
    return (f'<c:area3DChart><c:grouping val="{grouping}"/><c:varyColors val="0"/>{series(2, kind="area")}'
            f'<c:gapDepth val="150"/>{axes}</c:area3DChart>')


def pie3d(explode=None):
    pts = ""
    if explode is not None:
        pts = f'<c:dPt><c:idx val="1"/><c:bubble3D val="0"/><c:explosion val="{explode}"/></c:dPt>'
    dpts = "".join(
        f'<c:dPt><c:idx val="{i}"/><c:bubble3D val="0"/>{sp(c)}</c:dPt>'
        for i, c in enumerate(["E04040", "4060E0", "40A040", "E0A040"]) if not (explode is not None and i == 1))
    ser = (f'<c:ser><c:idx val="0"/><c:order val="0"/>{dpts}{pts}<c:cat>{str_ref(CATEGORIES)}</c:cat>'
           f'<c:val>{num_ref(VALUES[0])}</c:val></c:ser>')
    return f'<c:pie3DChart><c:varyColors val="1"/>{ser}</c:pie3DChart>'


def surface_series():
    out = ""
    for i, values in enumerate(SURFACE):
        out += (f'<c:ser><c:idx val="{i}"/><c:order val="{i}"/><c:tx><c:v>R{i + 1}</c:v></c:tx>'
                f'<c:cat>{str_ref(CATEGORIES)}</c:cat><c:val>{num_ref(values)}</c:val></c:ser>')
    return out


def surface_plot(tag="surface3DChart", wireframe=False, bands=False):
    band_xml = ""
    if bands:
        band_xml = "<c:bandFmts>" + "".join(
            f'<c:bandFmt><c:idx val="{i}"/>{sp(c)}</c:bandFmt>' for i, c in enumerate(BAND_COLOURS)) + "</c:bandFmts>"
    return (f'<c:{tag}><c:wireframe val="{int(wireframe)}"/>{surface_series()}{band_xml}'
            f'<c:axId val="1"/><c:axId val="2"/><c:axId val="3"/></c:{tag}>'
            + cat_ax() + val_ax(top=50) + ser_ax())


def one_colour_pie():
    """A 3D pie of four equal slices in one colour without borders, so its outline and rim read
    against the slide alone."""
    dpts = "".join(f'<c:dPt><c:idx val="{i}"/><c:bubble3D val="0"/>{sp("4060E0", "none")}</c:dPt>'
                   for i in range(4))
    ser = (f'<c:ser><c:idx val="0"/><c:order val="0"/>{dpts}<c:cat>{str_ref(CATEGORIES)}</c:cat>'
           f'<c:val>{num_ref([1, 1, 1, 1])}</c:val></c:ser>')
    return f'<c:pie3DChart><c:varyColors val="1"/>{ser}</c:pie3DChart>'


def deck_solid():
    """Clustered 3D columns under rAngAx 0 at perspectives one apart, and a one-colour 3D pie at
    several tilts and heights, nearly without perspective, so its rim reads against its top."""
    plot = bar_plot()
    cases = [(f"rotX 15 rotY 20 rAngAx 0 perspective {p}", space(plot, view3d(r_ang=False, perspective=p)))
             for p in (0, 1, 2, 3, 30, 31, 32, 100, 101, 240)]
    for rot_x, height in ((10, 100), (20, 100), (30, 100), (20, 50), (20, 200), (20, 400)):
        cases.append((f"one-colour pie 3D, rotX {rot_x} hPercent {height} perspective 0",
                      space(one_colour_pie(), view3d(rot_x, 0, r_ang=False, perspective=0, height=height), "")))
    return cases


def deck_kinds():
    persp = view3d(15, 20, r_ang=False, perspective=30)
    return [
        ("line 3D, standard", space(line3d() + cat_ax() + val_ax() + ser_ax(), persp)),
        ("area 3D, standard", space(area3d() + cat_ax() + val_ax() + ser_ax(), persp)),
        ("area 3D, stacked", space(area3d("stacked") + cat_ax() + val_ax(top=60), view3d())),
        ("pie 3D, rotX 30", space(pie3d(), view3d(30, 0, r_ang=False, perspective=30), "")),
        ("pie 3D, rotX 75", space(pie3d(), view3d(75, 0, r_ang=False, perspective=30), "")),
        ("pie 3D, rotX 30 rotY 90, slice 2 exploded 25", space(pie3d(25), view3d(30, 90, r_ang=False, perspective=30), "")),
        ("pie 3D, rotX 30, hPercent 50", space(pie3d(), view3d(30, 0, r_ang=False, perspective=30, height=50), "")),
        ("surface 3D", space(surface_plot(), view3d(15, 20, r_ang=False, perspective=30))),
        ("surface 3D, wireframe", space(surface_plot(wireframe=True), view3d(15, 20, r_ang=False, perspective=30))),
        ("surface 3D, band formats", space(surface_plot(bands=True), view3d(15, 20, r_ang=False, perspective=30))),
        ("surface (contour), top view", space(surface_plot("surfaceChart"), view3d(90, 0, r_ang=False, perspective=0))),
        ("surface (contour), band formats", space(surface_plot("surfaceChart", bands=True), view3d(90, 0, r_ang=False, perspective=0))),
        ("surface (contour), wireframe", space(surface_plot("surfaceChart", wireframe=True), view3d(90, 0, r_ang=False, perspective=0))),
    ]


def flat_bars(count=1, labels="", top=40, names=True):
    return (f'<c:barChart><c:barDir val="col"/><c:grouping val="clustered"/><c:varyColors val="0"/>'
            f'{series(count, names=names)}{labels}<c:gapWidth val="150"/><c:axId val="1"/><c:axId val="2"/></c:barChart>'
            + cat_ax() + val_ax(top=top))


def labels_over_max(value):
    """`c:showDLblsOverMax` (ECMA-376 CT_Chart), after `c:dispBlanksAs`."""
    return f'<c:showDLblsOverMax val="{value}"/>'


def deck_flags():
    labels = ('<c:dLbls><c:dLblPos val="outEnd"/><c:showLegendKey val="0"/><c:showVal val="1"/><c:showCatName val="0"/>'
              '<c:showSerName val="0"/><c:showPercent val="0"/><c:showBubbleSize val="0"/></c:dLbls>')
    legend = '<c:legend><c:legendPos val="r"/><c:overlay val="0"/></c:legend>'
    return [
        ("one series, autoTitleDeleted 1", space(flat_bars(1), title='<c:autoTitleDeleted val="1"/>')),
        ("one series, autoTitleDeleted 0", space(flat_bars(1), title='<c:autoTitleDeleted val="0"/>')),
        ("one series, no autoTitleDeleted", space(flat_bars(1), title="")),
        ("two series, autoTitleDeleted 0", space(flat_bars(2), title='<c:autoTitleDeleted val="0"/>', legend=legend)),
        ("one pie series, autoTitleDeleted 0",
         space(pie3d().replace("pie3DChart", "pieChart"), "", "", title='<c:autoTitleDeleted val="0"/>')),
        ("one series, empty c:title, autoTitleDeleted 0",
         space(flat_bars(1), title='<c:title><c:overlay val="0"/></c:title><c:autoTitleDeleted val="0"/>')),
        ("two series, empty c:title, autoTitleDeleted 0",
         space(flat_bars(2), title='<c:title><c:overlay val="0"/></c:title><c:autoTitleDeleted val="0"/>', legend=legend)),
        ("one series, empty c:title, autoTitleDeleted 1",
         space(flat_bars(1), title='<c:title><c:overlay val="0"/></c:title><c:autoTitleDeleted val="1"/>')),
        ("one series without a name, autoTitleDeleted 0",
         space(flat_bars(1, names=False), title='<c:autoTitleDeleted val="0"/>')),
        ("one 3D column series, autoTitleDeleted 0",
         space(bar_plot(count=1), view3d(), title='<c:autoTitleDeleted val="0"/>')),
        ("labels, max 20, no showDataLabelsOverMaximum", space(flat_bars(2, labels, 20))),
        ("labels, max 20, showDataLabelsOverMaximum 1", space(flat_bars(2, labels, 20), ext=labels_over_max(1))),
        ("labels, max 20, showDataLabelsOverMaximum 0", space(flat_bars(2, labels, 20), ext=labels_over_max(0))),
        ("line labels, max 20, showDataLabelsOverMaximum 0", space(line_over_max(labels), ext=labels_over_max(0))),
        ("stacked column labels, max 30, showDataLabelsOverMaximum 0",
         space(flat_bars(2, labels.replace('outEnd', 'ctr'), 30).replace('"clustered"', '"stacked"').replace(
             '<c:gapWidth val="150"/>', '<c:gapWidth val="150"/><c:overlap val="100"/>'), ext=labels_over_max(0))),
    ]


def line_over_max(labels):
    ser = (f'<c:ser><c:idx val="0"/><c:order val="0"/>{sp(None, "4060E0", 28575)}<c:marker><c:symbol val="none"/>'
           f'</c:marker><c:dLbls><c:dLblPos val="t"/>{labels[labels.index("<c:showLegendKey"):]}<c:cat>{str_ref(CATEGORIES)}</c:cat>'
           f'<c:val>{num_ref(VALUES[0])}</c:val><c:smooth val="0"/></c:ser>')
    return (f'<c:lineChart><c:grouping val="standard"/><c:varyColors val="0"/>{ser}<c:marker val="1"/>'
            '<c:axId val="1"/><c:axId val="2"/></c:lineChart>' + cat_ax() + val_ax(top=20))


def deck_title_lang():
    """An empty `c:title` under `c:autoTitleDeleted val="1"`, which draws PowerPoint's own title
    text, under each chart and text language."""
    title = '<c:title><c:overlay val="0"/></c:title><c:autoTitleDeleted val="1"/>'
    plot = flat_bars(1)

    def tx_pr(lang):
        return (f'<c:txPr><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr lang="{lang}"/></a:pPr>'
                f'<a:endParaRPr lang="{lang}"/></a:p></c:txPr>')

    return [
        ("no c:lang", space(plot, title=title)),
        ("c:lang en-US", space(plot, title=title, lang="en-US")),
        ("c:lang ko-KR", space(plot, title=title, lang="ko-KR")),
        ("c:lang ja-JP", space(plot, title=title, lang="ja-JP")),
        ("c:lang de-DE", space(plot, title=title, lang="de-DE")),
        ("chart text lang ja-JP, no c:lang", space(plot, title=title, tx_pr=tx_pr("ja-JP"))),
        ("chart text lang de-DE, c:lang de-DE", space(plot, title=title, lang="de-DE", tx_pr=tx_pr("de-DE"))),
    ]


def date_plot(base="days", major=7, major_unit="days", minor=1, minor_unit="days", dates=None):
    dates = dates or [45000, 45010, 45031, 45045]
    ser = (f'<c:ser><c:idx val="0"/><c:order val="0"/>{sp(None, "4060E0", 28575)}<c:marker><c:symbol val="none"/>'
           f'</c:marker><c:cat>{num_ref(dates, "Sheet1!$A$2:$A$5", "m/d/yyyy")}</c:cat>'
           f'<c:val>{num_ref(VALUES[0])}</c:val><c:smooth val="0"/></c:ser>')
    minor_xml = (f'<c:minorUnit val="{minor}"/><c:minorTimeUnit val="{minor_unit}"/>' if minor else "")
    return (f'<c:lineChart><c:grouping val="standard"/><c:varyColors val="0"/>{ser}<c:marker val="1"/>'
            '<c:axId val="1"/><c:axId val="2"/></c:lineChart>'
            '<c:dateAx><c:axId val="1"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/>'
            f'<c:axPos val="b"/><c:majorGridlines>{sp(None, "808080")}</c:majorGridlines>'
            f'<c:minorGridlines>{sp(None, "FF8080")}</c:minorGridlines>'
            '<c:numFmt formatCode="m/d/yyyy" sourceLinked="1"/><c:majorTickMark val="out"/><c:minorTickMark val="out"/>'
            f'<c:tickLblPos val="nextTo"/>{sp(None, "000000")}<c:crossAx val="2"/><c:crosses val="autoZero"/>'
            f'<c:auto val="1"/><c:lblOffset val="100"/><c:baseTimeUnit val="{base}"/>'
            f'<c:majorUnit val="{major}"/><c:majorTimeUnit val="{major_unit}"/>{minor_xml}</c:dateAx>'
            + val_ax(cross=1, grid=False))


def deck_dates():
    return [
        ("date axis, major 7 days, minor 1 days", space(date_plot())),
        ("date axis, major 7 days, minor 2 days", space(date_plot(minor=2))),
        ("date axis, major 1 months, minor 7 days", space(date_plot(major=1, major_unit="months", minor=7))),
        ("date axis, major 1 months, minor 1 months", space(date_plot(major=1, major_unit="months", minor=1, minor_unit="months"))),
        ("date axis, major 14 days, no minor unit", space(date_plot(major=14, minor=None))),
        ("date axis over 3 years, major 1 years, minor 3 months",
         space(date_plot("months", 1, "years", 3, "months", [44927, 45292, 45658, 46023]))),
        ("date axis over 3 years, major 1 years, minor 1 years",
         space(date_plot("months", 1, "years", 1, "years", [44927, 45292, 45658, 46023]))),
    ]


PATTERNS = ["pct50", "dkDnDiag", "smCheck", "horz"]


def patt_line(prst, fg="000000", bg="FFFFFF", width=38100):
    return (f'<a:ln w="{width}"><a:pattFill prst="{prst}"><a:fgClr><a:srgbClr val="{fg}"/></a:fgClr>'
            f'<a:bgClr><a:srgbClr val="{bg}"/></a:bgClr></a:pattFill></a:ln>')


def patterned_line_chart(prst, where):
    line_sp = f"<c:spPr>{patt_line(prst, 'E04040', 'FFFF00')}</c:spPr>"
    plain = sp(None, "E04040", 38100)
    ser = (f'<c:ser><c:idx val="0"/><c:order val="0"/>{line_sp if where == "series" else plain}'
           f'<c:marker><c:symbol val="none"/></c:marker><c:cat>{str_ref(CATEGORIES)}</c:cat>'
           f'<c:val>{num_ref(VALUES[0])}</c:val><c:smooth val="0"/></c:ser>')
    grid = f"<c:majorGridlines><c:spPr>{patt_line(prst, '0000FF', 'FFFFFF', 25400)}</c:spPr></c:majorGridlines>" \
        if where == "grid" else f'<c:majorGridlines>{sp(None, "C0C0C0")}</c:majorGridlines>'
    ax_line = f"<c:spPr>{patt_line(prst, '000000', 'FF00FF', 50800)}</c:spPr>" if where == "axis" else sp(None, "808080")
    val = (f'<c:valAx><c:axId val="2"/><c:scaling><c:orientation val="minMax"/><c:max val="40"/><c:min val="0"/>'
           f'</c:scaling><c:delete val="0"/><c:axPos val="l"/>{grid}<c:numFmt formatCode="General" sourceLinked="1"/>'
           f'<c:majorTickMark val="out"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/>{ax_line}'
           '<c:crossAx val="1"/><c:crosses val="autoZero"/><c:crossBetween val="between"/><c:majorUnit val="10"/></c:valAx>')
    return space(f'<c:lineChart><c:grouping val="standard"/><c:varyColors val="0"/>{ser}<c:marker val="1"/>'
                 '<c:axId val="1"/><c:axId val="2"/></c:lineChart>' + cat_ax() + val)


def patterned_bar_chart(prst):
    ser = (f'<c:ser><c:idx val="0"/><c:order val="0"/><c:spPr>{solid("A0C0FF")}{patt_line(prst, "000000", "FF0000", 76200)}'
           f'</c:spPr><c:invertIfNegative val="0"/><c:cat>{str_ref(CATEGORIES)}</c:cat>'
           f'<c:val>{num_ref(VALUES[0])}</c:val></c:ser>')
    return space(f'<c:barChart><c:barDir val="col"/><c:grouping val="clustered"/><c:varyColors val="0"/>{ser}'
                 '<c:gapWidth val="150"/><c:axId val="1"/><c:axId val="2"/></c:barChart>' + cat_ax() + val_ax())


def deck_patterns():
    cases = [("plain lines", patterned_line_chart("pct50", "none"))]
    for prst in PATTERNS:
        cases.append((f"series line {prst}, red on yellow, 3 pt", patterned_line_chart(prst, "series")))
    cases.append(("gridlines dkDnDiag, blue on white, 2 pt", patterned_line_chart("dkDnDiag", "grid")))
    cases.append(("value axis line smCheck, black on magenta, 4 pt", patterned_line_chart("smCheck", "axis")))
    cases.append(("column outline pct50, black on red, 6 pt", patterned_bar_chart("pct50")))
    cases.append(("column outline dkDnDiag, black on red, 6 pt", patterned_bar_chart("dkDnDiag")))
    return cases


def trendline_bars(code):
    trend = ('<c:trendline><c:spPr><a:ln w="19050">' + solid("000000") + '</a:ln></c:spPr>'
             '<c:trendlineType val="linear"/><c:dispRSqr val="1"/><c:dispEq val="1"/>'
             f'<c:trendlineLbl><c:numFmt formatCode="{code}" sourceLinked="0"/></c:trendlineLbl></c:trendline>')
    ser = (f'<c:ser><c:idx val="0"/><c:order val="0"/>{sp(COLOURS[0])}<c:invertIfNegative val="0"/>{trend}'
           f'<c:cat>{str_ref(CATEGORIES)}</c:cat><c:val>{num_ref(VALUES[0])}</c:val></c:ser>')
    return (f'<c:barChart><c:barDir val="col"/><c:grouping val="clustered"/><c:varyColors val="0"/>{ser}'
            '<c:gapWidth val="150"/><c:axId val="1"/><c:axId val="2"/></c:barChart>' + cat_ax() + val_ax())


def ordered_bars(orders):
    out = ""
    for i, order in enumerate(orders):
        out += (f'<c:ser><c:idx val="{i}"/><c:order val="{order}"/><c:tx><c:v>S{i + 1}</c:v></c:tx>{sp(COLOURS[i])}'
                f'<c:invertIfNegative val="0"/><c:cat>{str_ref(CATEGORIES)}</c:cat><c:val>{num_ref(VALUES[i])}</c:val></c:ser>')
    return (f'<c:barChart><c:barDir val="col"/><c:grouping val="clustered"/><c:varyColors val="0"/>{out}'
            '<c:gapWidth val="150"/><c:axId val="1"/><c:axId val="2"/></c:barChart>' + cat_ax() + val_ax())


def deck_g0():
    """The rows coverage moved to not drawn: the series' c:order and a trendline label's
    number format."""
    legend = '<c:legend><c:legendPos val="r"/><c:overlay val="0"/></c:legend>'
    return [
        ("series order 0 1 (as listed)", space(ordered_bars([0, 1]), legend=legend)),
        ("series order 1 0 (swapped)", space(ordered_bars([1, 0]), legend=legend)),
        ("three series order 2 0 1", space(ordered_bars([2, 0, 1]), legend=legend)),
        ("trendline label numFmt 0.000", space(trendline_bars("0.000"))),
        ("trendline label numFmt General", space(trendline_bars("General"))),
        ("trendline label numFmt 0%", space(trendline_bars("0%"))),
    ]


def picture_bars(options, shape="box", point=""):
    """3D columns filled with the picture `rId1`, under `c:pictureOptions` `options`, the first
    series' `c:dPt` `point`."""
    blip = ('<a:blipFill><a:blip r:embed="rId1"/><a:stretch><a:fillRect/></a:stretch></a:blipFill>')
    out = ""
    for i in range(2):
        out += (f'<c:ser><c:idx val="{i}"/><c:order val="{i}"/><c:spPr>{blip}</c:spPr><c:invertIfNegative val="0"/>'
                f'{options}{point if i == 0 else ""}<c:cat>{str_ref(CATEGORIES)}</c:cat><c:val>{num_ref(VALUES[i])}</c:val></c:ser>')
    plot = (f'<c:bar3DChart><c:barDir val="col"/><c:grouping val="clustered"/><c:varyColors val="0"/>{out}'
            f'<c:gapWidth val="150"/><c:shape val="{shape}"/><c:axId val="1"/><c:axId val="2"/><c:axId val="0"/>'
            '</c:bar3DChart>' + cat_ax() + val_ax())
    return space(plot, view3d())


def picture_options(front=None, sides=None, end=None, fmt=None):
    body = ""
    for tag, v in (("applyToFront", front), ("applyToSides", sides), ("applyToEnd", end)):
        if v is not None:
            body += f'<c:{tag} val="{int(v)}"/>'
    if fmt:
        body += f'<c:pictureFormat val="{fmt}"/>'
    return f"<c:pictureOptions>{body}</c:pictureOptions>"


def deck_pictures():
    return [
        ("picture columns, no pictureOptions", picture_bars("")),
        ("applyToFront 1 sides 0 end 0", picture_bars(picture_options(True, False, False))),
        ("applyToFront 0 sides 1 end 0", picture_bars(picture_options(False, True, False))),
        ("applyToFront 0 sides 0 end 1", picture_bars(picture_options(False, False, True))),
        ("all three 1", picture_bars(picture_options(True, True, True))),
        ("pictureFormat stack", picture_bars(picture_options(fmt="stack"))),
        ("cylinder, no pictureOptions", picture_bars("", "cylinder")),
        ("walls and floor filled with the picture", space(bar_plot(), view3d(), picture_walls(0, ""))),
        ("the same, thickness 10", space(bar_plot(), view3d(), picture_walls(10, ""))),
        ("the same, thickness 10, applyToFront 0",
         space(bar_plot(), view3d(), picture_walls(10, picture_options(front=False)))),
        ("point 1 of series 1: applyToFront 0", picture_bars("", point=(
            '<c:dPt><c:idx val="1"/><c:invertIfNegative val="0"/><c:bubble3D val="0"/>'
            + picture_options(front=False) + '</c:dPt>'))),
    ]


def picture_walls(thickness, options):
    blip = ('<c:spPr><a:blipFill><a:blip r:embed="rId1"/><a:stretch><a:fillRect/></a:stretch></a:blipFill></c:spPr>')
    return "".join(f'<c:{tag}><c:thickness val="{thickness}"/>{blip}{options}</c:{tag}>'
                   for tag in ("floor", "sideWall", "backWall"))
