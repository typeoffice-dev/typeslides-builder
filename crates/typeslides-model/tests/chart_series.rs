//! The chart reader on series, labels, trendlines, the legend, points, caches and titles
//! (SlideGlance 1's chart parser tests over the typed schema).

use crate::chart_common;

use chart_common::{RED_LINE, fill_rgb, first_run, line_rgb, plot, space, width};
use typecore_color::Rgb;
use typecore_model::chart::{
    BarShape, ErrorBarDirection, ErrorBarType, ErrorValueType, LegendPosition, MarkerSymbol,
    PictureFormat, TrendlineType,
};
use typecore_model::resolve::{Effects, Fill};
use typecore_model::schema::a;

const SER: &str = "<c:idx val=\"0\"/><c:order val=\"0\"/>";

#[test]
fn reads_the_series_marker() {
    let held = plot(&format!(
        concat!(
            "<c:lineChart><c:grouping val=\"standard\"/><c:ser>{}",
            "<c:marker><c:symbol val=\"diamond\"/><c:size val=\"7\"/>",
            "<c:spPr><a:solidFill><a:srgbClr val=\"123456\"/></a:solidFill>",
            "<a:ln w=\"12700\"><a:solidFill><a:srgbClr val=\"654321\"/></a:solidFill></a:ln>",
            "</c:spPr></c:marker></c:ser></c:lineChart>"
        ),
        SER
    ));
    let chart = held.data();
    let marker = chart.series[0].marker.expect("a marker");
    assert_eq!(marker.symbol, Some(MarkerSymbol::Diamond));
    assert_eq!(marker.size, Some(7));
    assert_eq!(fill_rgb(marker.look.fill), Some(Rgb::new(0x12, 0x34, 0x56)));
    assert_eq!(line_rgb(marker.look.line), Some(Rgb::new(0x65, 0x43, 0x21)));
}

#[test]
fn reads_the_series_error_bars() {
    let held = plot(&format!(
        concat!(
            "<c:scatterChart><c:scatterStyle val=\"lineMarker\"/><c:ser>{ser}",
            "<c:errBars><c:errDir val=\"x\"/><c:errBarType val=\"both\"/>",
            "<c:errValType val=\"fixedVal\"/><c:noEndCap val=\"1\"/>",
            "<c:val val=\"2.5\"/>{line}</c:errBars>",
            "<c:errBars><c:errDir val=\"y\"/><c:errBarType val=\"plus\"/>",
            "<c:errValType val=\"cust\"/>",
            "<c:plus><c:numLit><c:pt idx=\"0\"><c:v>1</c:v></c:pt>",
            "<c:pt idx=\"1\"><c:v>2</c:v></c:pt></c:numLit></c:plus>",
            "<c:minus><c:numLit><c:pt idx=\"0\"><c:v>3</c:v></c:pt></c:numLit></c:minus>",
            "</c:errBars></c:ser></c:scatterChart>"
        ),
        ser = SER,
        line = RED_LINE
    ));
    let chart = held.data();
    let bars = &chart.series[0].error_bars;
    assert_eq!(bars.len(), 2);
    assert_eq!(bars[0].direction, Some(ErrorBarDirection::X));
    assert_eq!(bars[0].bar_type, Some(ErrorBarType::Both));
    assert_eq!(bars[0].value_type, Some(ErrorValueType::FixedValue));
    assert_eq!(bars[0].no_end_cap, Some(true));
    assert_eq!(bars[0].value, Some(2.5));
    assert!(bars[0].line.is_some());
    assert_eq!(bars[1].value_type, Some(ErrorValueType::Custom));
    assert_eq!(bars[1].plus, vec![1.0, 2.0]);
    assert_eq!(bars[1].minus, vec![3.0]);
}

#[test]
fn reads_invert_if_negative_and_the_series_shape() {
    let held = plot(&format!(
        concat!(
            "<c:bar3DChart><c:barDir val=\"col\"/><c:ser>{}",
            "<c:invertIfNegative val=\"1\"/><c:shape val=\"pyramidToMax\"/></c:ser></c:bar3DChart>"
        ),
        SER
    ));
    let chart = held.data();
    assert_eq!(chart.series[0].invert_if_negative, Some(true));
    assert_eq!(chart.series[0].bar_shape, Some(BarShape::PyramidToMax));
    let held = plot(&format!(
        "<c:bubbleChart><c:ser>{SER}<c:bubble3D val=\"0\"/></c:ser></c:bubbleChart>"
    ));
    assert_eq!(held.data().series[0].bubble_3d, Some(false));
}

#[test]
fn reads_the_series_picture_options() {
    let held = plot(&format!(
        concat!(
            "<c:barChart><c:barDir val=\"col\"/><c:ser>{}",
            "<c:pictureOptions><c:applyToFront val=\"1\"/><c:applyToSides val=\"0\"/>",
            "<c:applyToEnd val=\"1\"/><c:pictureFormat val=\"stackScale\"/>",
            "<c:pictureStackUnit val=\"12\"/></c:pictureOptions></c:ser></c:barChart>"
        ),
        SER
    ));
    let options = held.data().series[0]
        .picture_options
        .expect("picture options");
    assert_eq!(options.apply_to_front, Some(true));
    assert_eq!(options.apply_to_sides, Some(false));
    assert_eq!(options.apply_to_end, Some(true));
    assert_eq!(options.format, Some(PictureFormat::StackScale));
    assert_eq!(options.stack_unit, Some(12.0));
}

#[test]
fn reads_the_series_order_and_the_cached_format_code() {
    let held = plot(concat!(
        "<c:barChart><c:barDir val=\"col\"/><c:ser><c:idx val=\"0\"/><c:order val=\"4\"/>",
        "<c:val><c:numRef><c:f>Sheet1!$B$2</c:f><c:numCache><c:formatCode>0.00%</c:formatCode>",
        "<c:pt idx=\"0\"><c:v>0.5</c:v></c:pt></c:numCache></c:numRef></c:val>",
        "</c:ser></c:barChart>"
    ));
    let chart = held.data();
    let series = &chart.series[0];
    assert_eq!(series.order, Some(4));
    assert_eq!(series.value_format.as_deref(), Some("0.00%"));
    assert_eq!(series.values, vec![0.5]);
}

/// `NaN` and `inf` read as numbers but name no point, so they are taken as 0 as an
/// unreadable value is.
#[test]
fn a_cached_value_that_is_not_finite_reads_as_zero() {
    let held = plot(concat!(
        "<c:barChart><c:barDir val=\"col\"/><c:ser><c:idx val=\"0\"/><c:order val=\"0\"/>",
        "<c:val><c:numLit><c:pt idx=\"0\"><c:v>NaN</c:v></c:pt><c:pt idx=\"1\"><c:v>inf</c:v></c:pt>",
        "<c:pt idx=\"2\"><c:v>x</c:v></c:pt><c:pt idx=\"3\"><c:v>2</c:v></c:pt></c:numLit></c:val>",
        "</c:ser></c:barChart>"
    ));
    assert_eq!(held.data().series[0].values, vec![0.0, 0.0, 0.0, 2.0]);
}

#[test]
fn reads_the_remaining_data_label_settings() {
    let held = plot(&format!(
        concat!(
            "<c:bubbleChart><c:dLbls>",
            "<c:numFmt formatCode=\"0.0\" sourceLinked=\"1\"/>",
            "<c:txPr><a:bodyPr/><a:p><a:r><a:t>L</a:t></a:r></a:p></c:txPr>",
            "<c:showLegendKey val=\"0\"/><c:showVal val=\"1\"/><c:showCatName val=\"0\"/>",
            "<c:showSerName val=\"0\"/><c:showPercent val=\"0\"/><c:showBubbleSize val=\"1\"/>",
            "<c:showLeaderLines val=\"1\"/>",
            "<c:leaderLines>{line}</c:leaderLines></c:dLbls></c:bubbleChart>"
        ),
        line = RED_LINE
    ));
    let labels = held.data().data_labels.expect("data labels");
    assert_eq!(labels.show_bubble_size, Some(true));
    assert_eq!(labels.show_leader_lines, Some(true));
    assert!(labels.leader_lines.and_then(|l| l.line).is_some());
    let format = labels.number_format.expect("a number format");
    assert_eq!(format.format_code, "0.0");
    assert_eq!(format.source_linked, Some(true));
    assert!(labels.text_properties.is_some());
}

#[test]
fn reads_deleted_data_labels() {
    let held = plot(&format!(
        "<c:barChart><c:barDir val=\"col\"/><c:ser>{SER}<c:dLbls><c:delete val=\"1\"/></c:dLbls></c:ser></c:barChart>"
    ));
    let chart = held.data();
    let labels = chart.series[0]
        .data_labels
        .as_ref()
        .expect("series data labels");
    assert_eq!(labels.delete, Some(true));
}

/// A data label's `c:spPr`: its fill and its outline, on the labels of a series and on
/// one point's own, which `chart-text.pptx` slide 14 draws as a box behind the text.
#[test]
fn reads_the_fill_and_outline_of_data_labels() {
    let held = plot(&format!(
        concat!(
            "<c:barChart><c:barDir val=\"col\"/><c:ser>{}<c:dLbls>",
            "<c:dLbl><c:idx val=\"1\"/><c:spPr><a:noFill/></c:spPr><c:showVal val=\"1\"/></c:dLbl>",
            "<c:spPr><a:solidFill><a:srgbClr val=\"FFF2CC\"/></a:solidFill>",
            "<a:ln w=\"19050\"><a:solidFill><a:srgbClr val=\"2E75B6\"/></a:solidFill></a:ln></c:spPr>",
            "<c:showVal val=\"1\"/></c:dLbls></c:ser></c:barChart>"
        ),
        SER
    ));
    let chart = held.data();
    let labels = chart.series[0].data_labels.as_ref().expect("labels");
    assert_eq!(fill_rgb(labels.look.fill), Some(Rgb::new(0xFF, 0xF2, 0xCC)));
    assert_eq!(width(labels.look.line), Some(19_050));
    let own = &labels.per_point[0].labels;
    assert!(
        matches!(own.look.fill, Some(Fill::None)),
        "{:?}",
        own.look.fill
    );
    assert_eq!(own.look.line, None);
}

#[test]
fn reads_per_point_data_labels() {
    let held = plot(&format!(
        concat!(
            "<c:barChart><c:barDir val=\"col\"/><c:ser>{}<c:dLbls>",
            "<c:dLbl><c:idx val=\"0\"/><c:delete val=\"1\"/></c:dLbl>",
            "<c:dLbl><c:idx val=\"2\"/>",
            "<c:layout><c:manualLayout><c:x val=\"0.02\"/></c:manualLayout></c:layout>",
            "<c:tx><c:rich><a:bodyPr/><a:p><a:r><a:t>Peak</a:t></a:r></a:p></c:rich></c:tx>",
            "<c:showVal val=\"1\"/></c:dLbl>",
            "<c:showVal val=\"0\"/></c:dLbls></c:ser></c:barChart>"
        ),
        SER
    ));
    let chart = held.data();
    let labels = chart.series[0]
        .data_labels
        .as_ref()
        .expect("series data labels");
    assert_eq!(labels.show_value, Some(false));
    assert_eq!(labels.per_point.len(), 2);
    assert_eq!(labels.per_point[0].idx, 0);
    assert_eq!(labels.per_point[0].labels.delete, Some(true));
    assert_eq!(labels.per_point[1].idx, 2);
    assert_eq!(first_run(labels.per_point[1].text), Some("Peak"));
    assert_eq!(labels.per_point[1].layout.expect("a layout").x, Some(0.02));
    assert_eq!(labels.per_point[1].labels.show_value, Some(true));
}

/// The parts a `c:dLbls` leaves out are shown, and a deleting one shows nothing, as
/// PowerPoint 16.113.4 for Mac drew them (`testing/powerpoint-probes/vrt-variants`,
/// `label-parts`).
#[test]
fn the_parts_a_data_label_set_leaves_out_are_shown() {
    // Value, category, series name, percent, key, bubble size, and the delete flag.
    let parts_of = |d_lbls: &str| {
        let held = plot(&format!(
            "<c:barChart><c:barDir val=\"col\"/><c:ser>{SER}{d_lbls}</c:ser></c:barChart>"
        ));
        let chart = held.data();
        let l = chart.series[0].data_labels.as_ref().expect("data labels");
        [
            l.show_value,
            l.show_category_name,
            l.show_series_name,
            l.show_percent,
            l.show_legend_key,
            l.show_bubble_size,
            l.delete,
        ]
    };
    let all = [Some(true); 6];
    assert_eq!(
        parts_of("<c:dLbls><c:showVal val=\"1\"/></c:dLbls>")[..6],
        all
    );
    assert_eq!(parts_of("<c:dLbls/>")[..6], all);
    let stated = parts_of("<c:dLbls><c:showLegendKey val=\"0\"/><c:showVal val=\"1\"/></c:dLbls>");
    assert_eq!(stated[4], Some(false));
    assert_eq!(stated[1], Some(true));
    let deleted = parts_of("<c:dLbls><c:delete val=\"1\"/></c:dLbls>");
    assert_eq!(deleted, [None, None, None, None, None, None, Some(true)]);
}

#[test]
fn reads_the_remaining_trendline_settings() {
    let held = plot(&format!(
        concat!(
            "<c:scatterChart><c:scatterStyle val=\"marker\"/><c:ser>{ser}<c:trendline>",
            "<c:name>Fit</c:name>{line}",
            "<c:trendlineType val=\"poly\"/><c:order val=\"3\"/>",
            "<c:forward val=\"2\"/><c:backward val=\"1\"/><c:intercept val=\"0.5\"/>",
            "<c:dispRSqr val=\"1\"/><c:dispEq val=\"1\"/>",
            "<c:trendlineLbl>",
            "<c:layout><c:manualLayout><c:x val=\"0.3\"/></c:manualLayout></c:layout>",
            "<c:tx><c:rich><a:bodyPr/><a:p><a:r><a:t>R2</a:t></a:r></a:p></c:rich></c:tx>",
            "<c:numFmt formatCode=\"General\" sourceLinked=\"0\"/>",
            "<c:txPr><a:bodyPr/><a:p><a:r><a:t>E</a:t></a:r></a:p></c:txPr>",
            "</c:trendlineLbl></c:trendline></c:ser></c:scatterChart>"
        ),
        ser = SER,
        line = RED_LINE
    ));
    let chart = held.data();
    let trendline = &chart.series[0].trendlines[0];
    assert_eq!(trendline.trendline_type, TrendlineType::Poly);
    assert_eq!(trendline.name.as_deref(), Some("Fit"));
    assert_eq!(trendline.order, Some(3));
    assert_eq!(trendline.forward, Some(2.0));
    assert_eq!(trendline.backward, Some(1.0));
    assert_eq!(trendline.intercept, Some(0.5));
    assert_eq!(trendline.display_r_squared, Some(true));
    assert_eq!(trendline.display_equation, Some(true));
    assert_eq!(width(trendline.line), Some(19050));
    let label = trendline.label.as_ref().expect("a trendline label");
    assert_eq!(label.layout.expect("a layout").x, Some(0.3));
    assert_eq!(first_run(label.text), Some("R2"));
    assert_eq!(
        label
            .number_format
            .as_ref()
            .expect("a number format")
            .format_code,
        "General"
    );
    assert!(label.text_properties.is_some());
}

#[test]
fn reads_the_remaining_legend_settings() {
    let held = space(concat!(
        "<c:chart><c:plotArea><c:pieChart/></c:plotArea>",
        "<c:legend><c:legendPos val=\"t\"/>",
        "<c:legendEntry><c:idx val=\"1\"/><c:delete val=\"1\"/></c:legendEntry>",
        "<c:legendEntry><c:idx val=\"2\"/>",
        "<c:txPr><a:bodyPr/><a:p><a:r><a:t>E2</a:t></a:r></a:p></c:txPr></c:legendEntry>",
        "<c:layout><c:manualLayout><c:x val=\"0.6\"/><c:h val=\"0.2\"/>",
        "</c:manualLayout></c:layout>",
        "<c:overlay val=\"1\"/>",
        "<c:txPr><a:bodyPr/><a:p><a:r><a:t>Legend</a:t></a:r></a:p></c:txPr>",
        "</c:legend></c:chart>"
    ));
    let legend = held.data().legend.expect("a legend");
    assert_eq!(legend.position, LegendPosition::T);
    assert_eq!(legend.overlay, Some(true));
    let layout = legend.layout.expect("a legend layout");
    assert_eq!(layout.x, Some(0.6));
    assert_eq!(layout.height, Some(0.2));
    assert_eq!(first_run(legend.text_properties), Some("Legend"));
    assert_eq!(legend.entries.len(), 2);
    assert_eq!(legend.entries[0].idx, 1);
    assert_eq!(legend.entries[0].delete, Some(true));
    assert_eq!(legend.entries[1].idx, 2);
    assert!(legend.entries[1].text_properties.is_some());
}

/// A legend stating no position stands at the bottom, as SlideGlance 1 read it.
#[test]
fn a_legend_stating_no_position_stands_at_the_bottom() {
    let held = space("<c:chart><c:plotArea><c:pieChart/></c:plotArea><c:legend/></c:chart>");
    assert_eq!(
        held.data().legend.expect("a legend").position,
        LegendPosition::B
    );
}

#[test]
fn reads_the_remaining_data_point_settings() {
    let held = plot(&format!(
        concat!(
            "<c:bar3DChart><c:barDir val=\"col\"/><c:ser>{}<c:dPt>",
            "<c:idx val=\"1\"/><c:invertIfNegative val=\"1\"/>",
            "<c:marker><c:symbol val=\"star\"/></c:marker>",
            "<c:bubble3D val=\"1\"/><c:explosion val=\"25\"/>",
            "<c:spPr><a:solidFill><a:srgbClr val=\"ABCDEF\"/></a:solidFill>",
            "<a:ln w=\"6350\"><a:solidFill><a:srgbClr val=\"FEDCBA\"/></a:solidFill></a:ln>",
            "<a:effectLst><a:glow rad=\"127000\"><a:srgbClr val=\"FF0000\"/></a:glow></a:effectLst>",
            "</c:spPr>",
            "<c:pictureOptions><c:applyToEnd val=\"1\"/></c:pictureOptions>",
            "</c:dPt></c:ser></c:bar3DChart>"
        ),
        SER
    ));
    let chart = held.data();
    let point = &chart.series[0].data_points[0];
    assert_eq!(point.idx, 1);
    assert_eq!(point.color.map(|c| c.rgb), Some(Rgb::new(0xAB, 0xCD, 0xEF)));
    assert_eq!(point.explosion, Some(25.0));
    assert_eq!(point.invert_if_negative, Some(true));
    assert_eq!(point.bubble_3d, Some(true));
    assert_eq!(
        point.marker.and_then(|m| m.symbol),
        Some(MarkerSymbol::Star)
    );
    assert_eq!(
        point.picture_options.and_then(|o| o.apply_to_end),
        Some(true)
    );
    assert_eq!(line_rgb(point.look.line), Some(Rgb::new(0xFE, 0xDC, 0xBA)));
    let Some(Effects::List(effects)) = point.look.effects else {
        panic!("an effect list: {:?}", point.look.effects);
    };
    assert_eq!(
        effects.glow.as_deref().and_then(|g| g.rad).map(|r| r.0),
        Some(127_000)
    );
}

#[test]
fn reads_values_and_categories_given_inline() {
    let held = plot(&format!(
        concat!(
            "<c:barChart><c:barDir val=\"col\"/><c:ser>{}",
            "<c:cat><c:strLit><c:ptCount val=\"2\"/><c:pt idx=\"1\"><c:v>B</c:v></c:pt>",
            "<c:pt idx=\"0\"><c:v>A</c:v></c:pt></c:strLit></c:cat>",
            "<c:val><c:numLit><c:formatCode>0</c:formatCode><c:ptCount val=\"2\"/>",
            "<c:pt idx=\"0\"><c:v>11</c:v></c:pt>",
            "<c:pt idx=\"1\"><c:v>22</c:v></c:pt></c:numLit></c:val>",
            "</c:ser></c:barChart>"
        ),
        SER
    ));
    let chart = held.data();
    assert_eq!(chart.categories, vec!["A", "B"]);
    assert_eq!(chart.series[0].values, vec![11.0, 22.0]);
    assert_eq!(chart.series[0].value_format.as_deref(), Some("0"));
}

#[test]
fn reads_numeric_categories_given_inline() {
    let held = plot(&format!(
        concat!(
            "<c:barChart><c:barDir val=\"col\"/><c:ser>{}",
            "<c:cat><c:numLit><c:ptCount val=\"2\"/><c:pt idx=\"0\"><c:v>2024</c:v></c:pt>",
            "<c:pt idx=\"1\"><c:v>2025</c:v></c:pt></c:numLit></c:cat>",
            "</c:ser></c:barChart>"
        ),
        SER
    ));
    assert_eq!(held.data().categories, vec!["2024", "2025"]);
}

/// A series' `a:ln` is kept as stated: its width, its dash and its ends, and a hiding
/// `a:noFill` (the renderer reads them).
#[test]
fn a_series_line_is_kept_as_stated() {
    let held = plot(&format!(
        concat!(
            r#"<c:lineChart><c:ser>{}<c:spPr><a:ln w="28575" cap="rnd"><a:solidFill>"#,
            r#"<a:srgbClr val="FF0000"/></a:solidFill><a:prstDash val="sysDash"/></a:ln></c:spPr>"#,
            r#"</c:ser></c:lineChart>"#
        ),
        SER
    ));
    let chart = held.data();
    let line = chart.series[0].look.line.expect("the stated line");
    assert_eq!(width(Some(line)), Some(28_575));
    assert_eq!(line.cap, Some(a::LineCap::Rnd));
    assert!(matches!(
        line.choice_2,
        Some(a::LinePropertiesChoice2Choice::PrstDash(_))
    ));
    assert!(!chart.series[0].color_stated);
}

#[test]
fn a_typed_title_keeps_each_runs_own_properties() {
    let held = space(concat!(
        r#"<c:chart><c:title><c:tx><c:rich><a:bodyPr rot="-5400000"/><a:p>"#,
        r#"<a:r><a:rPr sz="2000" b="1"><a:solidFill><a:srgbClr val="00FF00"/></a:solidFill>"#,
        r#"<a:latin typeface="Georgia"/></a:rPr><a:t>Sales </a:t></a:r>"#,
        r#"<a:r><a:rPr sz="1200" i="1"/><a:t>2026</a:t></a:r></a:p></c:rich></c:tx></c:title>"#,
        r#"<c:plotArea><c:barChart><c:barDir val="col"/><c:axId val="1"/><c:axId val="2"/></c:barChart>"#,
        r#"<c:catAx><c:axId val="1"/><c:title><c:tx><c:rich><a:bodyPr/><a:p><a:r>"#,
        r#"<a:rPr sz="900" u="sng"/><a:t>Quarter</a:t></a:r></a:p></c:rich></c:tx></c:title>"#,
        r#"<c:crossAx val="2"/></c:catAx><c:valAx><c:axId val="2"/><c:crossAx val="1"/></c:valAx>"#,
        r#"</c:plotArea></c:chart>"#,
    ));
    let chart = held.data();
    assert_eq!(chart.title.as_deref(), Some("Sales 2026"));
    let rich = chart.title_rich.expect("the typed title body");
    assert_eq!(rich.p[0].choice.len(), 2);
    let axis = chart.category_axis.expect("a category axis");
    assert_eq!(axis.title.as_deref(), Some("Quarter"));
    assert!(axis.title_rich.is_some());
    let held = space(concat!(
        r#"<c:chart><c:title><c:tx><c:strRef><c:f>Sheet1!$A$1</c:f><c:strCache>"#,
        r#"<c:ptCount val="1"/><c:pt idx="0"><c:v>Cell</c:v></c:pt></c:strCache></c:strRef>"#,
        r#"</c:tx></c:title><c:plotArea><c:barChart><c:barDir val="col"/></c:barChart>"#,
        r#"</c:plotArea></c:chart>"#,
    ));
    let from_cell = held.data();
    assert_eq!(from_cell.title.as_deref(), Some("Cell"));
    assert_eq!(from_cell.title_rich, None);
}

/// A chart space holding no chart, or a chart with no sub-chart, reads as no chart.
#[test]
fn a_chart_space_without_a_sub_chart_is_no_chart() {
    use typecore_model::chart::read;
    use typeslides_model::resolve::Scope;
    let held = space("<c:chart><c:plotArea/></c:chart>");
    let deck = held.deck();
    let scope = Scope::slide(deck, 0).expect("the slide");
    assert_eq!(read(&scope.theme(), held.space()).expect("read"), None);
}

/// A chart space's `c:clrMapOvr` maps the theme's colours for the whole chart: bars filled
/// `accent1` under an override mapping it to `accent3` draw in `accent3`
/// (`testing/powerpoint-probes/not-drawn`, `same-chart-colour-map`).
#[test]
fn a_chart_spaces_colour_map_override_maps_its_theme_colours() {
    let bars = concat!(
        "<c:chart><c:plotArea><c:barChart><c:barDir val=\"col\"/><c:ser><c:idx val=\"0\"/><c:order val=\"0\"/>",
        "<c:spPr><a:solidFill><a:schemeClr val=\"accent1\"/></a:solidFill></c:spPr>",
        "<c:val><c:numLit><c:ptCount val=\"1\"/><c:pt idx=\"0\"><c:v>1</c:v></c:pt></c:numLit></c:val>",
        "</c:ser></c:barChart></c:plotArea></c:chart>"
    );
    let map = concat!(
        r#"<c:clrMapOvr bg1="lt1" tx1="dk1" bg2="lt2" tx2="dk2" accent1="accent3" accent2="accent4" "#,
        r#"accent3="accent5" accent4="accent6" accent5="accent1" accent6="accent2" hlink="hlink" folHlink="folHlink"/>"#
    );
    let plain = space(bars);
    assert_eq!(
        plain.data().series[0].color.rgb,
        Rgb::from_hex("4472C4").unwrap()
    );
    let mapped = space(&format!("{map}{bars}"));
    assert_eq!(
        mapped.data().series[0].color.rgb,
        Rgb::from_hex("A5A5A5").unwrap()
    );
}
