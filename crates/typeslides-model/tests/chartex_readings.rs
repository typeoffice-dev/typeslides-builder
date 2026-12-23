//! What an extended chart part reads for the rows PowerPoint 16.114 was probed on
//! (`testing/powerpoint-probes/chartex-drawing`): the chart space's colour map override
//! and format overrides, axis titles, units labels, tick marks and gridlines, and the
//! numeric dimensions that hold no values.

use typecore_color::Rgb;
use typecore_model::chartex::{ChartExData, TickMarksType, read};
use typecore_model::resolve::Fill;
use typecore_model::schema::a::SolidColorFillPropertiesChoiceChoice as Colour;
use typecore_model::schema::cx;
use typeslides_model::deck::Deck;
use typeslides_model::read_part;
use typeslides_model::resolve::Scope;

use crate::common;

struct Held {
    deck: Deck,
    space: cx::ChartSpace,
}

impl Held {
    fn data(&self) -> ChartExData<'_> {
        let scope = Scope::slide(&self.deck, 0).expect("the slide");
        read(&scope.theme(), &self.space)
            .expect("its colours resolve")
            .expect("a chart")
    }
}

const SCHEME: &str = concat!(
    r#"<a:dk1><a:srgbClr val="000000"/></a:dk1><a:lt1><a:srgbClr val="FFFFFF"/></a:lt1>"#,
    r#"<a:dk2><a:srgbClr val="808080"/></a:dk2><a:lt2><a:srgbClr val="808080"/></a:lt2>"#,
    r#"<a:accent1><a:srgbClr val="4472C4"/></a:accent1><a:accent2><a:srgbClr val="ED7D31"/></a:accent2>"#,
    r#"<a:accent3><a:srgbClr val="A5A5A5"/></a:accent3><a:accent4><a:srgbClr val="FFC000"/></a:accent4>"#,
    r#"<a:accent5><a:srgbClr val="5B9BD5"/></a:accent5><a:accent6><a:srgbClr val="70AD47"/></a:accent6>"#,
    r#"<a:hlink><a:srgbClr val="808080"/></a:hlink><a:folHlink><a:srgbClr val="808080"/></a:folHlink>"#,
);

const DATA: &str = concat!(
    r#"<cx:data id="0"><cx:strDim type="cat"><cx:lvl ptCount="3"><cx:pt idx="0">A</cx:pt>"#,
    r#"<cx:pt idx="1">B</cx:pt><cx:pt idx="2">C</cx:pt></cx:lvl></cx:strDim>"#,
    r#"<cx:numDim type="val"><cx:lvl ptCount="3"><cx:pt idx="0">10</cx:pt><cx:pt idx="1">25</cx:pt>"#,
    r#"<cx:pt idx="2">40</cx:pt></cx:lvl></cx:numDim></cx:data>"#,
);

/// A chart space of `data`, a chart of `chart` and `after` (what follows `cx:chart`).
fn space(data: &str, chart: &str, after: &str) -> Held {
    let deck = common::Fixture {
        clr_scheme: Some(SCHEME.into()),
        ..common::Fixture::default()
    }
    .deck();
    let xml = format!(
        concat!(
            r#"<cx:chartSpace xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" "#,
            r#"xmlns:cx="http://schemas.microsoft.com/office/drawing/2014/chartex">"#,
            r#"<cx:chartData>{}</cx:chartData><cx:chart>{}</cx:chart>{}</cx:chartSpace>"#,
        ),
        data, chart, after
    );
    let space = read_part(xml.as_bytes()).expect("an extended chart part");
    Held { deck, space }
}

/// A column chart of one series stating `attrs` and `inner` before its data id.
fn columns(attrs: &str, inner: &str) -> String {
    format!(
        concat!(
            r#"<cx:plotArea><cx:plotAreaRegion><cx:series layoutId="clusteredColumn"{}>{}"#,
            r#"<cx:dataId val="0"/><cx:layoutPr><cx:aggregation/></cx:layoutPr></cx:series>"#,
            r#"</cx:plotAreaRegion><cx:axis id="0"><cx:catScaling/><cx:tickLabels/></cx:axis>"#,
            r#"<cx:axis id="1"><cx:valScaling/><cx:tickLabels/></cx:axis></cx:plotArea>"#,
        ),
        attrs, inner
    )
}

fn rgb(hex: &str) -> Rgb {
    Rgb::from_hex(hex).expect("a colour")
}

/// The solid colour `fill` states, as `RRGGBB`.
fn solid(fill: Option<Fill<'_>>) -> Option<String> {
    match fill {
        Some(Fill::Solid(f)) => match f.choice.as_ref() {
            Some(Colour::SrgbClr(c)) => c.val.clone(),
            _ => None,
        },
        _ => None,
    }
}

/// `colours` slides 2 and 7: under a `cx:clrMapOvr` mapping `accent1` to `accent3`, the
/// chart's automatic colours are the theme's `accent3` on.
#[test]
fn a_chart_spaces_colour_map_override_maps_its_automatic_colours() {
    let map = concat!(
        r#"<cx:clrMapOvr bg1="lt1" tx1="dk1" bg2="lt2" tx2="dk2" accent1="accent3" accent2="accent4" "#,
        r#"accent3="accent5" accent4="accent6" accent5="accent1" accent6="accent2" hlink="hlink" folHlink="folHlink"/>"#
    );
    let plain = space(DATA, &columns("", ""), "");
    assert_eq!(plain.data().theme.accents[0], rgb("4472C4"));
    let mapped = space(DATA, &columns("", ""), map);
    let theme = mapped.data().theme;
    assert_eq!(theme.accents[0], rgb("A5A5A5"));
    assert_eq!(theme.accents[1], rgb("FFC000"));
    assert_eq!(theme.accents[2], rgb("5B9BD5"));
}

/// `colours` slides 3 to 5: a `cx:fmtOvr` formats the series whose format index it names,
/// a series stating none taking its position; a fill the series states wins, with its format
/// index stated and without (`testing/powerpoint-probes/unprobed-rows`, `chartex` slides 1
/// and 2).
#[test]
fn a_format_override_formats_the_series_of_its_index() {
    let ovr = r#"<cx:fmtOvrs><cx:fmtOvr idx="0"><cx:spPr><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill></cx:spPr></cx:fmtOvr></cx:fmtOvrs>"#;
    let fill = |attrs: &str, inner: &str| {
        let held = space(DATA, &columns(attrs, inner), ovr);
        let data = held.data();
        (solid(data.series[0].look.fill), data.series[0].format_index)
    };
    assert_eq!(fill("", ""), (Some("FF0000".into()), None));
    assert_eq!(
        fill(r#" formatIdx="0""#, ""),
        (Some("FF0000".into()), Some(0))
    );
    assert_eq!(fill(r#" formatIdx="1""#, ""), (None, Some(1)));
    let own = r#"<cx:spPr><a:solidFill><a:srgbClr val="00FF00"/></a:solidFill></cx:spPr>"#;
    assert_eq!(fill("", own), (Some("00FF00".into()), None));
    assert_eq!(
        fill(r#" formatIdx="0""#, own),
        (Some("00FF00".into()), Some(0))
    );
}

/// `dims` slides 2 and 3: a series whose numbers are an `x` or a `y` dimension reads one
/// count to each category.
#[test]
fn an_x_or_y_dimension_holds_no_values() {
    for kind in ["x", "y"] {
        let data = DATA.replace(r#"type="val""#, &format!(r#"type="{kind}""#));
        let held = space(&data, &columns("", ""), "");
        let points = &held.data().series[0].points;
        assert_eq!(
            points.values,
            vec![Some(1.0); 3],
            "an {kind} dimension counts each category once"
        );
    }
    let held = space(DATA, &columns("", ""), "");
    assert_eq!(
        held.data().series[0].points.values,
        vec![Some(10.0), Some(25.0), Some(40.0)]
    );
}

#[test]
fn an_axis_reads_its_title_units_label_marks_gridlines_and_line() {
    let chart = concat!(
        r#"<cx:plotArea><cx:plotAreaRegion><cx:plotSurface><cx:spPr><a:solidFill><a:srgbClr val="00FFFF"/></a:solidFill></cx:spPr></cx:plotSurface>"#,
        r#"<cx:series layoutId="clusteredColumn"><cx:dataId val="0"/></cx:series></cx:plotAreaRegion>"#,
        r#"<cx:axis id="1"><cx:valScaling/>"#,
        r#"<cx:title><cx:tx><cx:txData><cx:v>Value Title</cx:v></cx:txData></cx:tx><cx:offset top="0.5" left="0.25"/></cx:title>"#,
        r#"<cx:units unit="thousands"><cx:unitsLabel/></cx:units>"#,
        r#"<cx:majorGridlines/><cx:minorGridlines><cx:spPr><a:ln><a:solidFill><a:srgbClr val="00B050"/></a:solidFill></a:ln></cx:spPr></cx:minorGridlines>"#,
        r#"<cx:majorTickMarks/><cx:minorTickMarks type="in"/><cx:tickLabels/>"#,
        r#"<cx:spPr><a:ln><a:noFill/></a:ln></cx:spPr></cx:axis></cx:plotArea>"#,
        r#"<cx:legend pos="b" align="min"/>"#,
    );
    let held = space(DATA, chart, "");
    let data = held.data();
    let axis = &data.axes[0];
    let title = axis.title.as_ref().expect("a title");
    assert_eq!(title.text, "Value Title");
    assert_eq!((title.offset.left, title.offset.top), (0.25, 0.5));
    let label = axis.units_label.as_ref().expect("a units label");
    assert_eq!(label.text, None);
    assert_eq!(axis.major_tick_marks, Some(TickMarksType::Cross));
    assert_eq!(axis.minor_tick_marks, Some(TickMarksType::In));
    assert!(axis.major_gridlines.is_some_and(|g| g.line.is_none()));
    assert!(axis.minor_gridlines.is_some_and(|g| g.line.is_some()));
    assert!(axis.line.line.is_some());
    assert_eq!(solid(data.plot_surface.fill), Some("00FFFF".into()));
}
