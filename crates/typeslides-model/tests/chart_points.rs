//! What the chart reader makes of the points of a series: their names, their looks and the colours they
//! are filled in.

use crate::chart_common;

use chart_common::{line_rgb, plot};
use typecore_color::Rgb;
use typecore_model::chart::{MarkerSymbol, PointName};
use typecore_model::resolve::Effects;

const RED: &str = "<a:ln><a:solidFill><a:srgbClr val=\"FF0000\"/></a:solidFill></a:ln>";
const SER: &str = "<c:idx val=\"0\"/><c:order val=\"0\"/>";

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
    let look = point.look.expect("a look");
    assert_eq!(line_rgb(look.line), Some(Rgb::new(0xFE, 0xDC, 0xBA)));
    let Some(Effects::List(effects)) = look.effects else {
        panic!("an effect list: {:?}", look.effects);
    };
    assert_eq!(
        effects.glow.as_deref().and_then(|g| g.rad).map(|r| r.0),
        Some(127_000)
    );
}

/// A point has a format of its own by a `c:spPr` or a `c:marker` it states, an empty one too, and not by
/// anything else.
#[test]
fn a_point_is_formatted_by_its_shape_or_its_marker() {
    let formatted = |stated: &str| {
        let held = plot(&format!(
            "<c:lineChart><c:ser>{SER}<c:dPt><c:idx val=\"1\"/>{stated}</c:dPt></c:ser></c:lineChart>"
        ));
        held.data().series[0].data_points[0].formatted
    };
    assert!(formatted("<c:spPr/>"));
    assert!(formatted("<c:marker/>"));
    assert!(!formatted(""));
    assert!(!formatted(
        "<c:bubble3D val=\"0\"/><c:explosion val=\"25\"/>"
    ));
}

/// What a point or a marker looks like is stated by its `c:spPr`, an empty one too, or left to its
/// series; a point of no fill is filled in a colour of no alpha.
#[test]
fn a_point_holds_the_look_it_states() {
    let point = |stated: &str| {
        let held = plot(&format!(
            concat!(
                "<c:barChart><c:barDir val=\"col\"/><c:ser>{}<c:spPr>{}</c:spPr>",
                "<c:dPt><c:idx val=\"0\"/>{}</c:dPt></c:ser></c:barChart>"
            ),
            SER, RED, stated
        ));
        let data = held.data();
        let series = &data.series[0];
        let point = &series.data_points[0];
        let own = point.look.map(|look| line_rgb(look.line));
        let marker = point.marker.map(|marker| marker.look.is_some());
        let drawn = line_rgb(series.point_look(0).line);
        (own, point.color.map(|colour| colour.alpha), marker, drawn)
    };
    let red = Some(Rgb::new(0xFF, 0, 0));
    assert_eq!(point(""), (None, None, None, red));
    assert_eq!(point("<c:marker/>"), (None, None, Some(false), red));
    assert_eq!(
        point("<c:marker><c:spPr/></c:marker>"),
        (None, None, Some(true), red)
    );
    assert_eq!(point("<c:spPr/>"), (Some(None), None, None, None));
    assert_eq!(
        point("<c:spPr><a:noFill/></c:spPr>"),
        (Some(None), Some(0.0), None, None)
    );
    let filled = "<c:spPr><a:solidFill><a:srgbClr val=\"102030\"/></a:solidFill></c:spPr>";
    assert_eq!(point(filled), (Some(None), Some(1.0), None, None));
}

/// The points of the first series are named by the first series that states names: words as they stand,
/// numbers with the format of their cell or of all, nothing where the cache holds none, and as many as
/// there are values.
#[test]
fn points_are_named_by_the_caches() {
    let names = |chart: &str, across: &str, second: &str| {
        let ser = |i: u32, across: &str| {
            format!(
                concat!(
                    "<c:ser><c:idx val=\"{0}\"/><c:order val=\"{0}\"/>{1}<c:{2}><c:numLit>",
                    "<c:ptCount val=\"4\"/><c:pt idx=\"0\"><c:v>5</c:v></c:pt></c:numLit></c:{2}></c:ser>"
                ),
                i,
                across,
                if chart == "scatterChart" {
                    "yVal"
                } else {
                    "val"
                }
            )
        };
        let held = plot(&format!(
            "<c:{chart}>{}{}</c:{chart}>",
            ser(0, across),
            ser(1, second)
        ));
        held.data().point_names()
    };
    let word = |text: &str| PointName::Text(text.to_owned());
    let number = |value: f64, format: Option<&str>| PointName::Number {
        value,
        format: format.map(str::to_owned),
    };
    let words = concat!(
        "<c:cat><c:strLit><c:ptCount val=\"3\"/><c:pt idx=\"0\"><c:v>A</c:v></c:pt>",
        "<c:pt idx=\"2\"><c:v>C</c:v></c:pt></c:strLit></c:cat>"
    );
    let told = [word("A"), word(""), word("C"), word("")];
    assert_eq!(names("lineChart", words, ""), told);
    assert_eq!(names("lineChart", "", words), told);
    let counted: Vec<PointName> = (1..=4).map(|n| number(f64::from(n), None)).collect();
    assert_eq!(names("lineChart", "", ""), counted);
    let numbers = concat!(
        "<c:numLit><c:formatCode>0.0</c:formatCode><c:ptCount val=\"5\"/>",
        "<c:pt idx=\"0\"><c:v>1.5</c:v></c:pt>",
        "<c:pt idx=\"1\" formatCode=\"0%\"><c:v>2</c:v></c:pt>",
        "<c:pt idx=\"3\"><c:v>#N/A</c:v></c:pt>",
        "<c:pt idx=\"4\"><c:v>9</c:v></c:pt></c:numLit>"
    );
    let measured = [
        number(1.5, Some("0.0")),
        number(2.0, Some("0%")),
        word(""),
        word("#N/A"),
    ];
    for (chart, tag) in [("lineChart", "cat"), ("scatterChart", "xVal")] {
        let across = format!("<c:{tag}>{numbers}</c:{tag}>");
        assert_eq!(names(chart, &across, words), measured, "{chart}");
    }
}

/// The name of a point stands after the names of the groups it is in, the outermost first; one before the
/// first group of a level has none of it.
#[test]
fn points_are_named_under_the_groups_they_stand_in() {
    let named = |levels: &str| {
        let held = plot(&format!(
            concat!(
                "<c:barChart><c:barDir val=\"col\"/><c:ser>{}<c:cat><c:multiLvlStrRef><c:f>N</c:f>",
                "<c:multiLvlStrCache><c:ptCount val=\"4\"/>{}</c:multiLvlStrCache></c:multiLvlStrRef></c:cat>",
                "<c:val><c:numLit><c:ptCount val=\"4\"/></c:numLit></c:val></c:ser></c:barChart>"
            ),
            SER, levels
        ));
        let name = |name: PointName| match name {
            PointName::Text(text) => text,
            PointName::Number { .. } => panic!("a number: {name:?}"),
        };
        let names = held.data().point_names();
        names.into_iter().map(name).collect::<Vec<_>>()
    };
    let level = |points: &[(u32, &str)]| {
        let point =
            |(at, name): &(u32, &str)| format!("<c:pt idx=\"{at}\"><c:v>{name}</c:v></c:pt>");
        let points: String = points.iter().map(point).collect();
        format!("<c:lvl>{points}</c:lvl>")
    };
    let quarters = level(&[(0, "Q1"), (1, "Q2"), (2, "Q3"), (3, "Q4")]);
    let years = level(&[(0, "2024"), (2, "2025")]);
    let kinds = level(&[(0, "Plan"), (3, "Forecast")]);
    assert_eq!(
        named(&format!("{quarters}{years}{kinds}")),
        [
            "Plan 2024 Q1",
            "Plan 2024 Q2",
            "Plan 2025 Q3",
            "Forecast 2025 Q4"
        ]
    );
    let late = level(&[(2, "2025")]);
    assert_eq!(
        named(&format!("{quarters}{late}")),
        ["Q1", "Q2", "2025 Q3", "2025 Q4"]
    );
}

/// Names of groups that would make the names of many points long together are left out past a bound, and
/// each name ends at the length every name of a chart ends at.
#[test]
fn the_names_of_groups_are_bounded() {
    let count = 20_000;
    let outer = "g".repeat(5_000);
    let inner: String = (0..count)
        .map(|at| format!("<c:pt idx=\"{at}\"><c:v>p</c:v></c:pt>"))
        .collect();
    let held = plot(&format!(
        concat!(
            "<c:barChart><c:barDir val=\"col\"/><c:ser>{ser}<c:cat><c:multiLvlStrRef><c:f>N</c:f>",
            "<c:multiLvlStrCache><c:ptCount val=\"{count}\"/><c:lvl>{inner}</c:lvl>",
            "<c:lvl><c:pt idx=\"0\"><c:v>{outer}</c:v></c:pt></c:lvl></c:multiLvlStrCache>",
            "</c:multiLvlStrRef></c:cat><c:val><c:numLit><c:ptCount val=\"{count}\"/></c:numLit></c:val>",
            "</c:ser></c:barChart>"
        ),
        ser = SER,
        count = count,
        inner = inner,
        outer = outer
    ));
    let names = held.data().point_names();
    let length = |name: &PointName| match name {
        PointName::Text(text) => text.len(),
        PointName::Number { .. } => panic!("a number: {name:?}"),
    };
    let whole: usize = names.iter().map(length).sum();
    assert_eq!(names.len(), count);
    assert!(length(&names[0]) > 1_000, "{}", length(&names[0]));
    assert!(whole < (1 << 20) + 2 * count, "{whole} characters");
}

/// The chart has as many categories as its longest series has values: names past them are not used, and
/// values past the names have none.
#[test]
fn a_chart_has_the_categories_its_values_fill() {
    let categories = |names: u32, values: u32| {
        let point = |at: u32| format!("<c:pt idx=\"{at}\"><c:v>N{at}</c:v></c:pt>");
        let named: String = (0..names).map(point).collect();
        let held = plot(&format!(
            concat!(
                "<c:lineChart><c:ser>{}<c:cat><c:strLit><c:ptCount val=\"{}\"/>{}</c:strLit></c:cat>",
                "<c:val><c:numLit><c:ptCount val=\"{}\"/></c:numLit></c:val></c:ser></c:lineChart>"
            ),
            SER, names, named, values
        ));
        held.data().categories
    };
    assert_eq!(categories(3, 2), ["N0", "N1"]);
    assert_eq!(categories(2, 3), ["N0", "N1", ""]);
}

/// A series drawn as a line fills nothing: it and its points keep the automatic colour whatever fill they
/// state. One of a 3D line chart, a ribbon, and one of a filled radar chart are filled.
#[test]
fn a_series_drawn_as_a_line_states_no_colour_by_a_fill() {
    let fill = |hex: &str| {
        format!("<c:spPr><a:solidFill><a:srgbClr val=\"{hex}\"/></a:solidFill></c:spPr>")
    };
    let read = |chart: &str, stated: &str| {
        let point = format!("<c:dPt><c:idx val=\"0\"/>{}</c:dPt>", fill("ABCDEF"));
        let held = plot(&format!(
            "<c:{chart}>{stated}<c:ser>{SER}{}{point}</c:ser></c:{chart}>",
            fill("102030")
        ));
        let data = held.data();
        let series = &data.series[0];
        let colour = (series.color.rgb, series.color_stated);
        (colour, series.data_points[0].color.map(|c| c.rgb))
    };
    let automatic = ((Rgb::new(0x44, 0x72, 0xC4), false), None);
    let filled = (
        (Rgb::new(0x10, 0x20, 0x30), true),
        Some(Rgb::new(0xAB, 0xCD, 0xEF)),
    );
    assert_eq!(read("lineChart", ""), automatic);
    assert_eq!(read("scatterChart", ""), automatic);
    assert_eq!(
        read("radarChart", "<c:radarStyle val=\"marker\"/>"),
        automatic
    );
    assert_eq!(read("radarChart", "<c:radarStyle val=\"filled\"/>"), filled);
    assert_eq!(read("line3DChart", ""), filled);
    assert_eq!(read("areaChart", ""), filled);
}
