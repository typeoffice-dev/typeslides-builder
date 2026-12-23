//! The chart reader on axes, combos and category levels (SlideGlance 1's chart parser
//! tests over the typed schema).

use crate::chart_common;

use chart_common::{RED_LINE, first_run, line_rgb, plot, width};
use typecore_color::Rgb;
use typecore_model::chart::{
    AxisCrosses, AxisGroup, AxisKind, AxisPosition, BarDirection, BuiltInUnit, ChartGrouping,
    ChartType, CrossBetween, MAX_CATEGORY_LEVELS, TickLabelPosition, TickMark, TimeUnit,
};

#[test]
fn reads_a_date_axis_and_a_series_axis_as_their_own_kinds() {
    let held = plot(concat!(
        "<c:lineChart><c:grouping val=\"standard\"/></c:lineChart>",
        "<c:dateAx><c:axId val=\"1\"/></c:dateAx>",
        "<c:valAx><c:axId val=\"2\"/></c:valAx>",
        "<c:serAx><c:axId val=\"3\"/></c:serAx>"
    ));
    let chart = held.data();
    assert_eq!(chart.category_axis.map(|a| a.kind), Some(AxisKind::Date));
    assert_eq!(chart.value_axis.map(|a| a.kind), Some(AxisKind::Value));
    assert_eq!(chart.series_axis.map(|a| a.kind), Some(AxisKind::Series));
}

#[test]
fn reads_axis_scaling() {
    let held = plot(concat!(
        "<c:barChart><c:barDir val=\"col\"/></c:barChart>",
        "<c:valAx><c:axId val=\"1\"/><c:scaling><c:logBase val=\"10\"/>",
        "<c:orientation val=\"maxMin\"/><c:max val=\"1000\"/><c:min val=\"-5.5\"/>",
        "</c:scaling></c:valAx>"
    ));
    let axis = held.data().value_axis.expect("a value axis");
    assert_eq!(axis.log_base, Some(10.0));
    assert_eq!(axis.reverse_order, Some(true));
    assert_eq!(axis.max, Some(1000.0));
    assert_eq!(axis.min, Some(-5.5));
}

#[test]
fn reads_axis_units_and_crossings() {
    let held = plot(concat!(
        "<c:barChart><c:barDir val=\"col\"/></c:barChart>",
        "<c:valAx><c:axId val=\"1\"/><c:crosses val=\"max\"/>",
        "<c:crossBetween val=\"midCat\"/>",
        "<c:majorUnit val=\"200\"/><c:minorUnit val=\"50\"/></c:valAx>",
        "<c:catAx><c:axId val=\"2\"/><c:crossesAt val=\"3.5\"/></c:catAx>"
    ));
    let chart = held.data();
    let value = chart.value_axis.expect("a value axis");
    assert_eq!(value.crosses, Some(AxisCrosses::Max));
    assert_eq!(value.cross_between, Some(CrossBetween::MidCat));
    assert_eq!(value.major_unit, Some(200.0));
    assert_eq!(value.minor_unit, Some(50.0));
    let category = chart.category_axis.expect("a category axis");
    assert_eq!(category.crosses_at, Some(3.5));
    assert_eq!(category.crosses, None);
}

#[test]
fn reads_the_axis_number_format_and_display_units() {
    let held = plot(concat!(
        "<c:barChart><c:barDir val=\"col\"/></c:barChart>",
        "<c:valAx><c:axId val=\"1\"/>",
        "<c:numFmt formatCode=\"#,##0\" sourceLinked=\"0\"/>",
        "<c:dispUnits><c:builtInUnit val=\"millions\"/>",
        "<c:dispUnitsLbl><c:layout><c:manualLayout><c:x val=\"0.1\"/></c:manualLayout></c:layout>",
        "<c:tx><c:rich><a:bodyPr/><a:p><a:r><a:rPr b=\"1\"/><a:t>M</a:t></a:r>",
        "<a:r><a:rPr i=\"1\"/><a:t>illions</a:t></a:r></a:p></c:rich></c:tx>",
        "<c:txPr><a:bodyPr/><a:p><a:r><a:t>U</a:t></a:r></a:p></c:txPr>",
        "</c:dispUnitsLbl></c:dispUnits></c:valAx>"
    ));
    let axis = held.data().value_axis.expect("a value axis");
    let format = axis.number_format.expect("a number format");
    assert_eq!(format.format_code, "#,##0");
    assert_eq!(format.source_linked, Some(false));
    let units = axis.display_units.expect("display units");
    assert_eq!(units.built_in, Some(BuiltInUnit::Millions));
    assert_eq!(units.custom, None);
    let label = units.label.expect("a display-unit label");
    assert_eq!(label.text.as_deref(), Some("Millions"));
    // The rich body is the part's own, each run keeping its formatting.
    let rich = label.rich.expect("the rich text body");
    assert_eq!(rich.p[0].choice.len(), 2);
    assert_eq!(label.layout.expect("a layout").x, Some(0.1));
    assert!(label.text_properties.is_some());
}

#[test]
fn reads_a_custom_display_unit() {
    let held = plot(concat!(
        "<c:barChart><c:barDir val=\"col\"/></c:barChart>",
        "<c:valAx><c:axId val=\"1\"/><c:dispUnits><c:custUnit val=\"2500\"/>",
        "</c:dispUnits></c:valAx>"
    ));
    let units = held
        .data()
        .value_axis
        .expect("a value axis")
        .display_units
        .expect("display units");
    assert_eq!(units.custom, Some(2500.0));
    assert_eq!(units.built_in, None);
    assert_eq!(units.label, None);
}

#[test]
fn reads_tick_skips_and_the_multi_level_label_switch() {
    let held = plot(concat!(
        "<c:barChart><c:barDir val=\"col\"/></c:barChart>",
        "<c:catAx><c:axId val=\"1\"/><c:tickLblSkip val=\"2\"/>",
        "<c:tickMarkSkip val=\"3\"/><c:noMultiLvlLbl val=\"1\"/></c:catAx>"
    ));
    let axis = held.data().category_axis.expect("a category axis");
    assert_eq!(axis.tick_label_skip, Some(2));
    assert_eq!(axis.tick_mark_skip, Some(3));
    assert_eq!(axis.no_multi_level_labels, Some(true));
}

#[test]
fn reads_tick_marks_deletion_and_the_label_position() {
    let held = plot(concat!(
        "<c:barChart><c:barDir val=\"col\"/></c:barChart>",
        "<c:catAx><c:axId val=\"1\"/><c:delete val=\"1\"/>",
        "<c:majorTickMark val=\"cross\"/><c:minorTickMark val=\"in\"/>",
        "<c:tickLblPos val=\"low\"/></c:catAx>"
    ));
    let axis = held.data().category_axis.expect("a category axis");
    assert_eq!(axis.delete, Some(true));
    assert_eq!(axis.major_tick_mark, Some(TickMark::Cross));
    assert_eq!(axis.minor_tick_mark, Some(TickMark::In));
    assert_eq!(axis.tick_label_position, Some(TickLabelPosition::Low));
}

#[test]
fn reads_the_side_an_axis_is_written_for() {
    let held = plot(concat!(
        "<c:barChart><c:barDir val=\"col\"/></c:barChart>",
        "<c:catAx><c:axId val=\"1\"/><c:axPos val=\"b\"/></c:catAx>",
        "<c:valAx><c:axId val=\"2\"/><c:axPos val=\"r\"/></c:valAx>"
    ));
    let chart = held.data();
    assert_eq!(
        chart.category_axis.and_then(|a| a.position),
        Some(AxisPosition::Bottom)
    );
    assert_eq!(
        chart.value_axis.and_then(|a| a.position),
        Some(AxisPosition::Right)
    );
}

#[test]
fn reads_the_time_units_of_a_date_axis() {
    let held = plot(concat!(
        "<c:lineChart><c:grouping val=\"standard\"/></c:lineChart>",
        "<c:dateAx><c:axId val=\"1\"/><c:baseTimeUnit val=\"days\"/>",
        "<c:majorTimeUnit val=\"months\"/><c:minorTimeUnit val=\"years\"/></c:dateAx>"
    ));
    let axis = held.data().category_axis.expect("a date axis");
    assert_eq!(axis.base_time_unit, Some(TimeUnit::Days));
    assert_eq!(axis.major_time_unit, Some(TimeUnit::Months));
    assert_eq!(axis.minor_time_unit, Some(TimeUnit::Years));
}

#[test]
fn reads_the_turn_an_axis_title_body_states_and_leaves_an_unstated_one_open() {
    let title = |body_pr: &str| {
        let held = plot(&format!(
            "<c:barChart><c:barDir val=\"col\"/></c:barChart>\
<c:catAx><c:axId val=\"1\"/><c:title><c:tx><c:rich>{body_pr}\
<a:p><a:r><a:t>Q</a:t></a:r></a:p></c:rich></c:tx></c:title></c:catAx>"
        ));
        held.data()
            .category_axis
            .expect("a category axis")
            .title_rotation
    };
    assert_eq!(
        title("<a:bodyPr rot=\"-5400000\" vert=\"horz\"/>"),
        Some(-90.0)
    );
    assert_eq!(title("<a:bodyPr rot=\"0\"/>"), Some(0.0));
    assert_eq!(title("<a:bodyPr/>"), None);
}

#[test]
fn reads_the_axis_text_properties_its_line_and_the_gridline_lines() {
    let held = plot(&format!(
        concat!(
            "<c:barChart><c:barDir val=\"col\"/></c:barChart>",
            "<c:catAx><c:axId val=\"1\"/>",
            "<c:majorGridlines>{line}</c:majorGridlines>",
            "<c:minorGridlines>{line}</c:minorGridlines>",
            "<c:title><c:tx><c:rich><a:bodyPr/><a:p><a:r><a:t>Quarter</a:t></a:r></a:p></c:rich></c:tx>",
            "<c:layout><c:manualLayout><c:y val=\"0.9\"/></c:manualLayout></c:layout>",
            "<c:txPr><a:bodyPr/><a:p><a:r><a:t>AT</a:t></a:r></a:p></c:txPr></c:title>",
            "{line}",
            "<c:txPr><a:bodyPr/><a:p><a:r><a:t>Axis</a:t></a:r></a:p></c:txPr></c:catAx>"
        ),
        line = RED_LINE
    ));
    let axis = held.data().category_axis.expect("a category axis");
    assert_eq!(axis.title.as_deref(), Some("Quarter"));
    assert_eq!(first_run(axis.text_properties), Some("Axis"));
    assert_eq!(line_rgb(axis.line), Some(Rgb::new(0xFF, 0, 0)));
    assert_eq!(width(axis.major_gridline), Some(19050));
    assert_eq!(width(axis.minor_gridline), Some(19050));
    assert_eq!(axis.title_layout.expect("a title layout").y, Some(0.9));
    assert!(axis.title_text_properties.is_some());
}

#[test]
fn gridlines_are_the_elements_presence_and_nothing_else() {
    // `CT_ChartLines` holds only a `c:spPr`, so the element carries no value to read: it
    // is there or it is not.
    let held = plot(concat!(
        "<c:barChart><c:barDir val=\"col\"/></c:barChart>",
        "<c:catAx><c:axId val=\"1\"/></c:catAx>",
        "<c:valAx><c:axId val=\"2\"/><c:majorGridlines/>",
        "<c:minorGridlines><c:spPr><a:ln w=\"19050\"/></c:spPr></c:minorGridlines>",
        "</c:valAx>"
    ));
    let chart = held.data();
    let category = chart.category_axis.expect("a category axis");
    assert!(!category.major_gridlines);
    assert!(!category.minor_gridlines);
    let value = chart.value_axis.expect("a value axis");
    assert!(value.major_gridlines);
    assert!(value.minor_gridlines);
    assert!(value.minor_gridline.is_some());
}

#[test]
fn an_axis_line_stated_without_fill_is_kept_as_one() {
    let axis_line = |sp_pr: &str| {
        let held = plot(&format!(
            concat!(
                r#"<c:barChart><c:barDir val="col"/><c:axId val="1"/><c:axId val="2"/></c:barChart>"#,
                r#"<c:catAx><c:axId val="1"/>{}<c:crossAx val="2"/></c:catAx>"#,
                r#"<c:valAx><c:axId val="2"/><c:crossAx val="1"/></c:valAx>"#,
            ),
            sp_pr
        ));
        held.data()
            .category_axis
            .expect("a category axis")
            .line
            .cloned()
    };
    let hidden = axis_line(r#"<c:spPr><a:ln w="9525"><a:noFill/></a:ln></c:spPr>"#)
        .expect("the stated line");
    assert!(matches!(
        hidden.choice,
        Some(typecore_model::schema::a::LinePropertiesChoiceChoice::NoFill(_))
    ));
    assert_eq!(axis_line(""), None, "no line stated");
    let red = axis_line(RED_LINE);
    assert_eq!(line_rgb(red.as_ref()), Some(Rgb::new(0xFF, 0, 0)));
}

#[test]
fn the_representative_type_is_the_first_sub_chart_in_document_order() {
    let held = plot(concat!(
        "<c:lineChart><c:grouping val=\"standard\"/><c:ser><c:idx val=\"0\"/><c:order val=\"0\"/></c:ser></c:lineChart>",
        "<c:barChart><c:barDir val=\"col\"/><c:ser><c:idx val=\"1\"/><c:order val=\"1\"/></c:ser></c:barChart>"
    ));
    let chart = held.data();
    assert_eq!(chart.chart_type, ChartType::Line);
    assert!(chart.is_combo);
    assert_eq!(chart.series[0].sub_chart_type, Some(ChartType::Line));
    assert_eq!(chart.series[1].sub_chart_type, Some(ChartType::Bar));
    // And the sub-chart properties come from that same first node.
    assert_eq!(chart.grouping, Some(ChartGrouping::Standard));
}

#[test]
fn each_sub_chart_of_a_combo_keeps_its_own_properties() {
    // `c:grouping`, `c:gapWidth`, `c:overlap` and `c:barDir` belong to the sub-chart that
    // states them, and a sub-chart on the second pair of axes is told from one on the
    // first (`chart-combo.pptx`).
    let ser = |i: u32| format!("<c:ser><c:idx val=\"{i}\"/><c:order val=\"{i}\"/></c:ser>");
    let held = plot(&format!(
        concat!(
            "<c:areaChart><c:grouping val=\"stacked\"/>{}",
            "<c:axId val=\"1\"/><c:axId val=\"2\"/></c:areaChart>",
            "<c:barChart><c:barDir val=\"col\"/><c:grouping val=\"clustered\"/>{}",
            "<c:gapWidth val=\"60\"/><c:overlap val=\"-10\"/>",
            "<c:axId val=\"1\"/><c:axId val=\"2\"/></c:barChart>",
            "<c:lineChart><c:grouping val=\"standard\"/>{}",
            "<c:axId val=\"3\"/><c:axId val=\"4\"/></c:lineChart>",
            "<c:catAx><c:axId val=\"1\"/><c:crossAx val=\"2\"/></c:catAx>",
            "<c:valAx><c:axId val=\"2\"/><c:crossAx val=\"1\"/></c:valAx>",
            "<c:valAx><c:axId val=\"4\"/><c:crossAx val=\"3\"/><c:crosses val=\"max\"/></c:valAx>",
            "<c:catAx><c:axId val=\"3\"/><c:delete val=\"0\"/><c:crossAx val=\"4\"/></c:catAx>"
        ),
        ser(0),
        ser(1),
        ser(2)
    ));
    let chart = held.data();
    let kinds: Vec<_> = chart
        .sub_charts
        .iter()
        .map(|c| {
            (
                c.chart_type,
                c.axis_group,
                c.grouping,
                c.gap_width,
                c.overlap,
            )
        })
        .collect();
    assert_eq!(
        kinds,
        vec![
            (
                ChartType::Area,
                AxisGroup::Primary,
                Some(ChartGrouping::Stacked),
                None,
                None
            ),
            (
                ChartType::Bar,
                AxisGroup::Primary,
                Some(ChartGrouping::Clustered),
                Some(60.0),
                Some(-10.0)
            ),
            (
                ChartType::Line,
                AxisGroup::Secondary,
                Some(ChartGrouping::Standard),
                None,
                None
            ),
        ]
    );
    assert_eq!(chart.sub_charts[1].bar_direction, Some(BarDirection::Col));
    // The category axis the secondary sub-chart lays along is an axis of its own.
    let second = chart
        .secondary_category_axis
        .expect("the second pair's category axis");
    assert_eq!(second.delete, Some(false));
    assert_eq!(chart.series[2].axis_group, Some(AxisGroup::Secondary));
}

#[test]
fn a_secondary_pair_on_the_primary_category_axis_has_no_axis_of_its_own() {
    let held = plot(concat!(
        "<c:barChart><c:barDir val=\"col\"/><c:ser><c:idx val=\"0\"/><c:order val=\"0\"/></c:ser><c:axId val=\"1\"/><c:axId val=\"2\"/></c:barChart>",
        "<c:lineChart><c:grouping val=\"standard\"/><c:ser><c:idx val=\"1\"/><c:order val=\"1\"/></c:ser><c:axId val=\"1\"/><c:axId val=\"3\"/></c:lineChart>",
        "<c:catAx><c:axId val=\"1\"/></c:catAx>",
        "<c:valAx><c:axId val=\"2\"/></c:valAx><c:valAx><c:axId val=\"3\"/></c:valAx>"
    ));
    let chart = held.data();
    assert!(chart.secondary_category_axis.is_none());
    assert_eq!(chart.series[1].axis_group, Some(AxisGroup::Secondary));
}

/// `chart-combo.pptx` slide 8: a scatter on the second pair lists its x axis before its y
/// axis, and the second axis in the file is its x; the secondary value axis is the one the
/// sub-chart names second.
#[test]
fn a_scatter_on_the_second_pair_finds_its_value_axis_by_its_ids() {
    let held = plot(concat!(
        "<c:barChart><c:barDir val=\"col\"/><c:ser><c:idx val=\"0\"/><c:order val=\"0\"/></c:ser><c:axId val=\"1\"/><c:axId val=\"2\"/></c:barChart>",
        "<c:scatterChart><c:ser><c:idx val=\"1\"/><c:order val=\"1\"/></c:ser><c:axId val=\"3\"/><c:axId val=\"4\"/></c:scatterChart>",
        "<c:catAx><c:axId val=\"1\"/></c:catAx>",
        "<c:valAx><c:axId val=\"2\"/></c:valAx>",
        "<c:valAx><c:axId val=\"3\"/><c:delete val=\"1\"/></c:valAx>",
        "<c:valAx><c:axId val=\"4\"/><c:crosses val=\"max\"/></c:valAx>"
    ));
    let chart = held.data();
    let value = chart.secondary_value_axis.expect("the second y axis");
    assert_eq!(value.crosses, Some(AxisCrosses::Max));
    let x = chart.secondary_category_axis.expect("the second x axis");
    assert_eq!(x.delete, Some(true));
    assert_eq!(chart.series[1].axis_group, Some(AxisGroup::Secondary));
}

#[test]
fn a_multi_level_axis_keeps_its_outer_levels() {
    // The first `c:lvl` is the innermost, one label to a point; each later one names a
    // group at the index of its first point.
    let held = plot(concat!(
        "<c:barChart><c:barDir val=\"col\"/><c:ser><c:idx val=\"0\"/><c:order val=\"0\"/><c:cat><c:multiLvlStrRef>",
        "<c:f>Sheet1!$A$2:$B$5</c:f><c:multiLvlStrCache><c:ptCount val=\"4\"/>",
        "<c:lvl><c:pt idx=\"0\"><c:v>A</c:v></c:pt><c:pt idx=\"1\"><c:v>B</c:v></c:pt>",
        "<c:pt idx=\"2\"><c:v>C</c:v></c:pt><c:pt idx=\"3\"><c:v>D</c:v></c:pt></c:lvl>",
        "<c:lvl><c:pt idx=\"2\"><c:v>South</c:v></c:pt><c:pt idx=\"0\"><c:v>North</c:v></c:pt></c:lvl>",
        "<c:lvl><c:pt idx=\"0\"><c:v>2024</c:v></c:pt></c:lvl>",
        "</c:multiLvlStrCache></c:multiLvlStrRef></c:cat></c:ser></c:barChart>"
    ));
    let chart = held.data();
    assert_eq!(chart.categories, ["A", "B", "C", "D"]);
    let levels: Vec<Vec<(u32, &str)>> = chart
        .category_levels
        .iter()
        .map(|l| l.iter().map(|p| (p.idx, p.label.as_str())).collect())
        .collect();
    assert_eq!(
        levels,
        vec![vec![(0, "North"), (2, "South")], vec![(0, "2024")]]
    );
}

#[test]
fn a_file_with_more_levels_than_a_chart_draws_keeps_the_first_eight() {
    let lvls: String = (0..40)
        .map(|k| format!("<c:lvl><c:pt idx=\"0\"><c:v>L{k}</c:v></c:pt></c:lvl>"))
        .collect();
    let held = plot(&format!(
        "<c:barChart><c:barDir val=\"col\"/><c:ser><c:idx val=\"0\"/><c:order val=\"0\"/><c:cat><c:multiLvlStrRef>\
         <c:f>Sheet1!$A$1</c:f><c:multiLvlStrCache><c:ptCount val=\"1\"/>{lvls}</c:multiLvlStrCache>\
         </c:multiLvlStrRef></c:cat></c:ser></c:barChart>"
    ));
    let chart = held.data();
    // The innermost level is the categories; the rest are kept up to the bound.
    assert_eq!(chart.category_levels.len(), MAX_CATEGORY_LEVELS);
    assert_eq!(chart.category_levels[0][0].label, "L1");
}

/// A multi-level cache's `c:ptCount` is kept beside its levels: the last outer group reaches
/// it (`testing/powerpoint-probes/unprobed-rows`, `charts` slide 10).
#[test]
fn a_multi_level_cache_keeps_its_point_count() {
    let held = plot(concat!(
        "<c:barChart><c:barDir val=\"col\"/><c:ser><c:idx val=\"0\"/><c:order val=\"0\"/><c:cat><c:multiLvlStrRef>",
        "<c:f>Sheet1!$A$2:$B$3</c:f><c:multiLvlStrCache><c:ptCount val=\"7\"/>",
        "<c:lvl><c:pt idx=\"0\"><c:v>A</c:v></c:pt><c:pt idx=\"1\"><c:v>B</c:v></c:pt></c:lvl>",
        "<c:lvl><c:pt idx=\"0\"><c:v>H1</c:v></c:pt></c:lvl>",
        "</c:multiLvlStrCache></c:multiLvlStrRef></c:cat></c:ser></c:barChart>"
    ));
    assert_eq!(held.data().category_level_count, Some(7));
}

/// Each axis keeps its own id and the id of the axis it crosses (`c:crossAx`), which a
/// combination chart's axes are placed by (`testing/powerpoint-probes/unprobed-rows`,
/// `charts` slides 1 to 5).
#[test]
fn an_axis_keeps_the_axis_it_crosses() {
    let held = plot(concat!(
        "<c:barChart><c:barDir val=\"col\"/><c:axId val=\"1\"/><c:axId val=\"2\"/></c:barChart>",
        "<c:catAx><c:axId val=\"1\"/><c:crossAx val=\"4\"/></c:catAx>",
        "<c:valAx><c:axId val=\"2\"/><c:crossAx val=\"1\"/></c:valAx>"
    ));
    let chart = held.data();
    let category = chart.category_axis.expect("a category axis");
    assert_eq!((category.id, category.crossed), (Some(1), Some(4)));
    let value = chart.value_axis.expect("a value axis");
    assert_eq!((value.id, value.crossed), (Some(2), Some(1)));
}
