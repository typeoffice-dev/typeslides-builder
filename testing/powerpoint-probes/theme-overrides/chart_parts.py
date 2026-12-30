"""Charts, the frames that hold them and the shapes drawn over them."""

from pptx_deck import A, HEAD, R, rels

C = "http://schemas.openxmlformats.org/drawingml/2006/chart"
CDR = "http://schemas.openxmlformats.org/drawingml/2006/chartDrawing"
CHART_TYPE = "application/vnd.openxmlformats-officedocument.drawingml.chart+xml"
SHAPES_TYPE = "application/vnd.openxmlformats-officedocument.drawingml.chartshapes+xml"

# A colour map of a chart that gives accents 1, 2 and 3 other slots.
SWAPPED = ('<c:clrMapOvr bg1="lt1" tx1="dk1" bg2="lt2" tx2="dk2" accent1="accent5" accent2="accent6" accent3="accent1" '
           'accent4="accent4" accent5="accent5" accent6="accent6" hlink="hlink" folHlink="folHlink"/>')
END_PROPERTIES = '<a:endParaRPr lang="en-US"/>'


def text_props(size=1000):
    return (f'<c:txPr><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr sz="{size}"/></a:pPr>{END_PROPERTIES}</a:p>'
            '</c:txPr>')


def text_cache(values):
    points = "".join(f'<c:pt idx="{k}"><c:v>{value}</c:v></c:pt>' for k, value in enumerate(values))
    return f'<c:strCache><c:ptCount val="{len(values)}"/>{points}</c:strCache>'


def series(number):
    column = "BCD"[number]
    points = "".join(f'<c:pt idx="{k}"><c:v>{(number + 2) * (k + 1) % 7 + 1}</c:v></c:pt>' for k in range(3))
    return (f'<c:ser><c:idx val="{number}"/><c:order val="{number}"/>'
            f'<c:tx><c:strRef><c:f>S!${column}$1</c:f>{text_cache([f"Row {number + 1}"])}</c:strRef></c:tx>'
            '<c:invertIfNegative val="0"/>'
            f'<c:cat><c:strRef><c:f>S!$A$2:$A$4</c:f>{text_cache(["K1", "K2", "K3"])}</c:strRef></c:cat>'
            f'<c:val><c:numRef><c:f>S!${column}$2:${column}$4</c:f><c:numCache><c:formatCode>General</c:formatCode>'
            f'<c:ptCount val="3"/>{points}</c:numCache></c:numRef></c:val></c:ser>')


def axis(tag, ident, position, cross, more=""):
    return (f'<c:{tag}><c:axId val="{ident}"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/>'
            f'<c:axPos val="{position}"/>{more}<c:majorTickMark val="out"/><c:minorTickMark val="none"/>'
            f'<c:tickLblPos val="nextTo"/><c:crossAx val="{cross}"/><c:crosses val="autoZero"/></c:{tag}>')


def chart(number_style=None, own_map="", shapes=None, title="auto"):
    """A column chart of three series that state no fill, with its caches and no workbook."""
    styled_by = f'<c:style val="{number_style}"/>' if number_style else ""
    named = ('<c:title><c:tx><c:rich><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr/></a:pPr>'
             f'<a:r><a:rPr lang="en-US" sz="1400"/><a:t>{title}</a:t></a:r></a:p></c:rich></c:tx>'
             '<c:overlay val="0"/></c:title><c:autoTitleDeleted val="0"/>')
    columns = "".join(series(number) for number in range(3))
    value_axis = '<c:majorGridlines/><c:numFmt formatCode="General" sourceLinked="1"/>'
    plot = ('<c:plotArea><c:layout/><c:barChart><c:barDir val="col"/><c:grouping val="clustered"/>'
            f'<c:varyColors val="0"/>{columns}<c:gapWidth val="60"/><c:axId val="111"/><c:axId val="222"/>'
            f'</c:barChart>{axis("catAx", 111, "b", 222)}{axis("valAx", 222, "l", 111, value_axis)}</c:plotArea>')
    ending = f'<c:userShapes r:id="{shapes}"/>' if shapes else ""
    return (f'{HEAD}<c:chartSpace xmlns:c="{C}" xmlns:a="{A}" xmlns:r="{R}"><c:date1904 val="0"/>'
            f'<c:roundedCorners val="0"/>{styled_by}{own_map}<c:chart>{named}{plot}'
            '<c:legend><c:legendPos val="r"/><c:overlay val="0"/></c:legend><c:plotVisOnly val="1"/></c:chart>'
            f'{text_props()}{ending}</c:chartSpace>')


def add_chart(deck, number, xml, entries=()):
    """Adds the part of chart `number` with its relationships; returns its target from a slide."""
    deck.add(f"ppt/charts/chart{number}.xml", xml, CHART_TYPE)
    if entries:
        deck.files[f"ppt/charts/_rels/chart{number}.xml.rels"] = rels(*entries)
    return f"../charts/chart{number}.xml"


def frame(ident, x, y, rid, width=4000000, height=2500000):
    return (f'<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="{ident}" name="chart {ident}"/><p:cNvGraphicFramePr/>'
            f'<p:nvPr/></p:nvGraphicFramePr><p:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{width}" cy="{height}"/>'
            f'</p:xfrm><a:graphic><a:graphicData uri="{C}"><c:chart xmlns:c="{C}" r:id="{rid}"/></a:graphicData>'
            '</a:graphic></p:graphicFrame>')


def chart_slide(deck, targets, places, over=None, size=()):
    """A slide on layout 7 with a frame for each of the charts `targets`."""
    frames = "".join(frame(10 + i, *places[i], f"rId{11 + i}", *size) for i in range(len(targets)))
    related = [(f"rId{11 + i}", "chart", target, "") for i, target in enumerate(targets)]
    deck.slide(7, frames, over=over, more=related)


def drawn_shape(name, ident, left, top, width, bottom, props, refs, body):
    """A shape of a chart's drawing part, anchored by fractions of the chart."""
    return (f'<cdr:relSizeAnchor xmlns:cdr="{CDR}"><cdr:from><cdr:x>{left}</cdr:x><cdr:y>{top}</cdr:y></cdr:from>'
            f'<cdr:to><cdr:x>{left + width}</cdr:x><cdr:y>{bottom}</cdr:y></cdr:to><cdr:sp macro="" textlink="">'
            f'<cdr:nvSpPr><cdr:cNvPr id="{ident}" name="{name} {ident}"/><cdr:cNvSpPr/></cdr:nvSpPr><cdr:spPr>'
            '<a:xfrm><a:off x="0" y="0"/><a:ext cx="1" cy="1"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/>'
            f'</a:prstGeom>{props}</cdr:spPr>{refs}<cdr:txBody>{body}</cdr:txBody>'
            '</cdr:sp></cdr:relSizeAnchor>')


def paragraph(runs):
    """The text body of one paragraph."""
    return f"<a:bodyPr/><a:lstStyle/><a:p>{runs}</a:p>"


def drawing(shapes):
    return f'{HEAD}<c:userShapes xmlns:c="{C}" xmlns:a="{A}">{shapes}</c:userShapes>'
