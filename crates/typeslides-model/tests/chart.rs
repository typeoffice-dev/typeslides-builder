//! The chart reader on its plot, chart space and axes (SlideGlance 1's chart parser
//! tests over the typed schema).

use crate::chart_common;

use chart_common::{RED_LINE, fill_rgb, first_run, line_rgb, plot, space, space_under, width};
use typecore_color::Rgb;
use typecore_model::chart::{
    BarShape, BubbleSizeRepresents, ChartGrouping, DisplayBlanksAs, LayoutMode, LayoutTarget,
    OfPieSplitType, PictureFormat, ScatterStyle,
};
use typecore_model::resolve::Fill;

#[test]
fn reads_grouping_and_vary_colors() {
    let held = plot(concat!(
        "<c:barChart><c:barDir val=\"col\"/>",
        "<c:grouping val=\"percentStacked\"/>",
        "<c:varyColors val=\"1\"/><c:ser><c:idx val=\"0\"/><c:order val=\"0\"/></c:ser></c:barChart>"
    ));
    let chart = held.data();
    assert_eq!(chart.grouping, Some(ChartGrouping::PercentStacked));
    assert_eq!(chart.vary_colors, Some(true));
}

/// A series states its colour only with a fill in its `c:spPr`: an outline alone, or no
/// block, leaves the automatic colour, which is what lets PowerPoint vary the points.
#[test]
fn a_series_states_its_colour_only_with_a_fill() {
    let series_of = |ser: &str| {
        let held = plot(&format!(
            "<c:barChart><c:barDir val=\"col\"/>{ser}</c:barChart>"
        ));
        let s = held.data().series.into_iter().next().expect("one series");
        (s.color, s.color_stated)
    };
    let (filled, stated) = series_of(concat!(
        "<c:ser><c:idx val=\"0\"/><c:order val=\"0\"/><c:spPr><a:solidFill>",
        "<a:srgbClr val=\"00B4D8\"/></a:solidFill></c:spPr></c:ser>"
    ));
    assert!(stated);
    assert_eq!(filled.rgb, Rgb::new(0x00, 0xB4, 0xD8));
    let (no_fill, stated) = series_of(
        "<c:ser><c:idx val=\"0\"/><c:order val=\"0\"/><c:spPr><a:noFill/></c:spPr></c:ser>",
    );
    assert!(stated);
    // A bar filled with nothing is drawn clear (chart-look.pptx slides 24 and 25).
    assert!(no_fill.alpha.abs() < f64::EPSILON);
    assert!((filled.alpha - 1.0).abs() < f64::EPSILON);
    let (_, stated) = series_of(&format!(
        "<c:ser><c:idx val=\"0\"/><c:order val=\"0\"/>{RED_LINE}</c:ser>"
    ));
    assert!(!stated);
    let (_, stated) = series_of("<c:ser><c:idx val=\"0\"/><c:order val=\"0\"/></c:ser>");
    assert!(!stated);
}

/// `n` series stating no place, which then take their place in the list.
fn bare_series(n: usize) -> String {
    (0..n)
        .map(|i| format!("<c:ser><c:idx val=\"{i}\"/><c:order val=\"{i}\"/></c:ser>"))
        .collect()
}

/// The chart keeps its theme's accents, and an automatic series takes the colour for its
/// place among all the chart's series: accents 1 to 6 shaded while a second round is due,
/// as PowerPoint drew a 14-series column chart.
#[test]
fn automatic_series_colours_cycle_through_the_theme() {
    let held = space_under(
        &[("accent1", "C00000"), ("accent2", "00B050")],
        &format!(
            "<c:chart><c:plotArea><c:barChart>{}</c:barChart></c:plotArea></c:chart>",
            bare_series(7)
        ),
    );
    let chart = held.data();
    assert_eq!(chart.theme_accents[0], Rgb::new(0xC0, 0x00, 0x00));
    assert_eq!(chart.theme_accents[1], Rgb::new(0x00, 0xB0, 0x50));
    assert_eq!(chart.theme_accents.len(), 6);
    let rgb: Vec<String> = chart
        .series
        .iter()
        .map(|s| s.color.rgb.to_hex_upper())
        .collect();
    assert_eq!(rgb[0], "#AA0000", "{rgb:?}");
    assert_eq!(rgb[1], "#009B46", "{rgb:?}");
    assert_eq!(rgb[6], "#D18484", "{rgb:?}");
}

/// The automatic colours of `count` bare series under `c:style` `style`, read under
/// accents C00000, 00B050, 7030A0, 00B0F0, FFC000 and FF66CC and a text colour of 7F0000.
fn styled_series_colours(style: u32, count: usize) -> Vec<String> {
    let held = space_under(
        &[
            ("dk1", "7F0000"),
            ("accent1", "C00000"),
            ("accent2", "00B050"),
            ("accent3", "7030A0"),
            ("accent4", "00B0F0"),
            ("accent5", "FFC000"),
            ("accent6", "FF66CC"),
        ],
        &format!(
            "<c:style val=\"{style}\"/><c:chart><c:plotArea><c:barChart>{}</c:barChart></c:plotArea></c:chart>",
            bare_series(count)
        ),
    );
    held.data()
        .series
        .iter()
        .map(|s| s.color.rgb.to_hex_upper())
        .collect()
}

/// The chart style chooses the series colours, as PowerPoint for Mac 16.113 drew column
/// charts under that theme: style 1 deals greys tinted from the text colour, style 4 (and
/// 12, the same place in the next row) spreads accent 2 from dark to light, and style 2
/// cycles the accents.
#[test]
fn the_chart_style_chooses_the_series_colours() {
    assert_eq!(
        styled_series_colours(1, 7),
        [
            "#855555", "#AF9E9E", "#937272", "#7E4646", "#9E8383", "#C8C1C1", "#B69A9A"
        ]
    );
    let accent_2 = ["#00843A", "#009B46", "#00B050", "#84C693", "#B5D9BC"];
    assert_eq!(styled_series_colours(4, 5), accent_2);
    assert_eq!(styled_series_colours(12, 5), accent_2);
    assert_eq!(
        styled_series_colours(2, 3),
        ["#C00000", "#00B050", "#7030A0"]
    );
}

/// PowerPoint writes the 2010 `c14:style` in place of `c:style` under
/// `mc:AlternateContent`, numbered 100 above it.
#[test]
fn a_2010_style_reads_as_the_style_it_stands_for() {
    let held = space(concat!(
        r#"<mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006">"#,
        r#"<mc:Choice Requires="c14" xmlns:c14="http://schemas.microsoft.com/office/drawing/2007/8/2/chart">"#,
        r#"<c14:style val="104"/></mc:Choice><mc:Fallback><c:style val="4"/></mc:Fallback>"#,
        r#"</mc:AlternateContent><c:chart><c:plotArea><c:barChart><c:barDir val="col"/>"#,
        r#"</c:barChart></c:plotArea></c:chart>"#
    ));
    assert_eq!(held.data().style, Some(4));
}

#[test]
fn reads_the_chart_space_and_plot_area_fill_and_border() {
    let held = space(concat!(
        "<c:chart><c:plotArea><c:barChart><c:barDir val=\"col\"/></c:barChart>",
        "<c:spPr><a:solidFill><a:srgbClr val=\"FFFF00\"/></a:solidFill>",
        "<a:ln w=\"19050\"><a:solidFill><a:srgbClr val=\"FF0000\"/></a:solidFill></a:ln>",
        "</c:spPr></c:plotArea></c:chart>",
        "<c:spPr><a:noFill/><a:ln><a:noFill/></a:ln></c:spPr>"
    ));
    let chart = held.data();
    assert!(matches!(chart.space.fill, Some(Fill::None)), "{chart:?}");
    assert!(chart.space.line.is_some());
    assert_eq!(
        fill_rgb(chart.plot_area.fill),
        Some(Rgb::new(0xFF, 0xFF, 0))
    );
    assert_eq!(line_rgb(chart.plot_area.line), Some(Rgb::new(0xFF, 0, 0)));

    let held = plot("<c:barChart><c:barDir val=\"col\"/></c:barChart>");
    let plain = held.data();
    assert_eq!(plain.space.fill, None);
    assert_eq!(plain.plot_area.fill, None);
    assert_eq!(plain.plot_area.line, None);
}

#[test]
fn reads_gap_width_overlap_and_gap_depth() {
    let held = plot(concat!(
        "<c:bar3DChart><c:barDir val=\"col\"/>",
        "<c:gapWidth val=\"182%\"/><c:gapDepth val=\"150\"/></c:bar3DChart>"
    ));
    let chart = held.data();
    assert_eq!(chart.gap_width, Some(182.0));
    assert_eq!(chart.gap_depth, Some(150.0));
    let held = plot("<c:barChart><c:barDir val=\"col\"/><c:overlap val=\"-27%\"/></c:barChart>");
    assert_eq!(held.data().overlap, Some(-27.0));
}

#[test]
fn reads_first_slice_angle() {
    let held = plot("<c:pieChart><c:firstSliceAng val=\"90\"/></c:pieChart>");
    assert_eq!(held.data().first_slice_angle, Some(90));
}

#[test]
fn reads_scatter_style() {
    let held = plot("<c:scatterChart><c:scatterStyle val=\"smoothMarker\"/></c:scatterChart>");
    assert_eq!(held.data().scatter_style, Some(ScatterStyle::SmoothMarker));
}

#[test]
fn reads_the_solid_a_3d_bar_is_drawn_as() {
    let held =
        plot("<c:bar3DChart><c:barDir val=\"col\"/><c:shape val=\"cylinder\"/></c:bar3DChart>");
    assert_eq!(held.data().bar_shape, Some(BarShape::Cylinder));
}

#[test]
fn reads_wireframe_and_band_formats() {
    let held = plot(concat!(
        "<c:surfaceChart><c:wireframe val=\"0\"/>",
        "<c:bandFmts><c:bandFmt><c:idx val=\"3\"/>",
        "<c:spPr><a:solidFill><a:srgbClr val=\"00FF00\"/></a:solidFill></c:spPr>",
        "</c:bandFmt></c:bandFmts></c:surfaceChart>"
    ));
    let chart = held.data();
    assert_eq!(chart.wireframe, Some(false));
    assert_eq!(chart.band_formats.len(), 1);
    assert_eq!(chart.band_formats[0].idx, 3);
    assert_eq!(
        fill_rgb(chart.band_formats[0].look.fill),
        Some(Rgb::new(0, 0xFF, 0))
    );
}

#[test]
fn reads_bubble_scale_negative_bubbles_and_size_representation() {
    let held = plot(concat!(
        "<c:bubbleChart><c:bubbleScale val=\"75%\"/>",
        "<c:showNegBubbles val=\"1\"/><c:sizeRepresents val=\"w\"/>",
        "</c:bubbleChart>"
    ));
    let chart = held.data();
    assert_eq!(chart.bubble_scale, Some(75.0));
    assert_eq!(chart.show_negative_bubbles, Some(true));
    assert_eq!(
        chart.bubble_size_represents,
        Some(BubbleSizeRepresents::Width)
    );
}

#[test]
fn reads_split_type_and_custom_split() {
    let held = plot(concat!(
        "<c:ofPieChart><c:ofPieType val=\"bar\"/>",
        "<c:splitType val=\"cust\"/>",
        "<c:custSplit><c:secondPiePt val=\"2\"/><c:secondPiePt val=\"5\"/></c:custSplit>",
        "</c:ofPieChart>"
    ));
    let chart = held.data();
    assert_eq!(chart.split_type, Some(OfPieSplitType::Custom));
    assert_eq!(chart.custom_split, vec![2, 5]);
    // A split position left out stays out: the renderer chooses it from the point count.
    assert_eq!(chart.split_pos, None);
}

#[test]
fn reads_drop_hi_low_and_series_lines() {
    let held = plot(&format!(
        concat!(
            "<c:lineChart><c:grouping val=\"standard\"/>",
            "<c:dropLines>{line}</c:dropLines>",
            "<c:hiLowLines>{line}</c:hiLowLines>",
            "</c:lineChart>"
        ),
        line = RED_LINE
    ));
    let chart = held.data();
    assert_eq!(width(chart.drop_lines.and_then(|l| l.line)), Some(19050));
    assert_eq!(
        line_rgb(chart.hi_low_lines.and_then(|l| l.line)),
        Some(Rgb::new(0xFF, 0, 0))
    );
    let held = plot(&format!(
        "<c:ofPieChart><c:ofPieType val=\"pie\"/><c:serLines>{RED_LINE}</c:serLines></c:ofPieChart>"
    ));
    assert!(held.data().series_lines.and_then(|l| l.line).is_some());
}

#[test]
fn reads_up_down_bars() {
    let held = plot(concat!(
        "<c:lineChart><c:grouping val=\"standard\"/>",
        "<c:upDownBars><c:gapWidth val=\"150\"/>",
        "<c:upBars><c:spPr><a:solidFill><a:srgbClr val=\"FFFFFF\"/></a:solidFill>",
        "</c:spPr></c:upBars>",
        "<c:downBars><c:spPr><a:solidFill><a:srgbClr val=\"000000\"/></a:solidFill>",
        "</c:spPr></c:downBars></c:upDownBars></c:lineChart>"
    ));
    let bars = held.data().up_down_bars.expect("up-down bars");
    assert_eq!(bars.gap_width, Some(150.0));
    assert_eq!(
        fill_rgb(bars.up_bars.expect("up bars").look.fill),
        Some(Rgb::new(0xFF, 0xFF, 0xFF))
    );
    assert_eq!(
        fill_rgb(bars.down_bars.expect("down bars").look.fill),
        Some(Rgb::new(0, 0, 0))
    );
}

#[test]
fn reads_style_rounded_corners_and_text_properties() {
    let held = space(concat!(
        "<c:roundedCorners val=\"1\"/><c:style val=\"26\"/>",
        "<c:chart><c:plotArea><c:pieChart/></c:plotArea></c:chart>",
        "<c:txPr><a:bodyPr/><a:p><a:r><a:t>Base</a:t></a:r></a:p></c:txPr>"
    ));
    let chart = held.data();
    assert_eq!(chart.style, Some(26));
    assert_eq!(chart.rounded_corners, Some(true));
    assert_eq!(first_run(chart.text_properties), Some("Base"));
}

#[test]
fn reads_auto_title_deleted_and_display_blanks_as() {
    let held = space(concat!(
        "<c:chart><c:autoTitleDeleted val=\"1\"/>",
        "<c:plotArea><c:pieChart/></c:plotArea>",
        "<c:dispBlanksAs val=\"gap\"/><c:showDLblsOverMax val=\"1\"/></c:chart>"
    ));
    let chart = held.data();
    assert_eq!(chart.auto_title_deleted, Some(true));
    assert_eq!(chart.display_blanks_as, Some(DisplayBlanksAs::Gap));
    assert_eq!(chart.show_data_labels_over_max, Some(true));
}

#[test]
fn reads_the_3d_view() {
    let held = space(concat!(
        "<c:chart><c:view3D><c:rotX val=\"-30\"/><c:hPercent val=\"120%\"/>",
        "<c:rotY val=\"20\"/><c:depthPercent val=\"200%\"/>",
        "<c:rAngAx val=\"0\"/><c:perspective val=\"45\"/></c:view3D>",
        "<c:plotArea><c:pie3DChart/></c:plotArea></c:chart>"
    ));
    let view = held.data().view_3d.expect("a 3-D view");
    assert_eq!(view.rotation_x, Some(-30));
    assert_eq!(view.rotation_y, Some(20));
    assert_eq!(view.depth_percent, Some(200));
    assert_eq!(view.right_angle_axes, Some(false));
    assert_eq!(view.perspective, Some(45));
    assert_eq!(view.height_percent, Some(120));
}

#[test]
fn reads_floor_back_wall_and_side_wall() {
    let held = space(concat!(
        "<c:chart>",
        "<c:floor><c:thickness val=\"5\"/>",
        "<c:spPr><a:solidFill><a:srgbClr val=\"112233\"/></a:solidFill></c:spPr>",
        "<c:pictureOptions><c:pictureFormat val=\"stack\"/>",
        "<c:pictureStackUnit val=\"2.5\"/></c:pictureOptions></c:floor>",
        "<c:sideWall><c:thickness val=\"0%\"/></c:sideWall>",
        "<c:backWall><c:thickness val=\"7\"/></c:backWall>",
        "<c:plotArea><c:bar3DChart><c:barDir val=\"col\"/></c:bar3DChart>",
        "</c:plotArea></c:chart>"
    ));
    let chart = held.data();
    let floor = chart.floor.expect("a floor");
    assert_eq!(floor.thickness, Some(5));
    assert_eq!(fill_rgb(floor.look.fill), Some(Rgb::new(0x11, 0x22, 0x33)));
    let options = floor.picture_options.expect("picture options");
    assert_eq!(options.format, Some(PictureFormat::Stack));
    assert_eq!(options.stack_unit, Some(2.5));
    assert_eq!(chart.side_wall.expect("a side wall").thickness, Some(0));
    assert_eq!(chart.back_wall.expect("a back wall").thickness, Some(7));
}

#[test]
fn reads_the_data_table() {
    let held = plot(concat!(
        "<c:barChart><c:barDir val=\"col\"/></c:barChart>",
        "<c:dTable><c:showHorzBorder val=\"1\"/><c:showVertBorder val=\"0\"/>",
        "<c:showOutline val=\"1\"/><c:showKeys val=\"1\"/>",
        "<c:spPr><a:ln w=\"3175\"><a:solidFill><a:srgbClr val=\"808080\"/>",
        "</a:solidFill></a:ln></c:spPr>",
        "<c:txPr><a:bodyPr/><a:p><a:r><a:t>Table</a:t></a:r></a:p></c:txPr></c:dTable>"
    ));
    let table = held.data().data_table.expect("a data table");
    assert_eq!(table.show_horizontal_border, Some(true));
    assert_eq!(table.show_vertical_border, Some(false));
    assert_eq!(table.show_outline, Some(true));
    assert_eq!(table.show_legend_keys, Some(true));
    assert_eq!(width(table.line), Some(3175));
    assert_eq!(first_run(table.text_properties), Some("Table"));
}

#[test]
fn reads_the_plot_area_and_title_layouts_and_the_title_text_properties() {
    let held = space(concat!(
        "<c:chart><c:title>",
        "<c:tx><c:rich><a:bodyPr/><a:p><a:r><a:t>Revenue</a:t></a:r></a:p></c:rich></c:tx>",
        "<c:layout><c:manualLayout><c:xMode val=\"edge\"/><c:yMode val=\"factor\"/>",
        "<c:x val=\"0.25\"/><c:y val=\"0.05\"/></c:manualLayout></c:layout>",
        "<c:overlay val=\"1\"/>",
        "<c:txPr><a:bodyPr/><a:p><a:r><a:t>T</a:t></a:r></a:p></c:txPr></c:title>",
        "<c:plotArea><c:layout><c:manualLayout><c:layoutTarget val=\"inner\"/>",
        "<c:wMode val=\"edge\"/><c:hMode val=\"edge\"/>",
        "<c:w val=\"0.8\"/><c:h val=\"0.6\"/></c:manualLayout></c:layout>",
        "<c:pieChart/></c:plotArea></c:chart>"
    ));
    let chart = held.data();
    assert_eq!(chart.title.as_deref(), Some("Revenue"));
    assert_eq!(chart.title_overlay, Some(true));
    let title_layout = chart.title_layout.expect("a title layout");
    assert_eq!(title_layout.x, Some(0.25));
    assert_eq!(title_layout.y, Some(0.05));
    assert_eq!(title_layout.x_mode, Some(LayoutMode::Edge));
    assert_eq!(title_layout.y_mode, Some(LayoutMode::Factor));
    let plot_layout = chart.plot_area_layout.expect("a plot area layout");
    assert_eq!(plot_layout.target, Some(LayoutTarget::Inner));
    assert_eq!(plot_layout.width, Some(0.8));
    assert_eq!(plot_layout.height, Some(0.6));
    assert_eq!(plot_layout.width_mode, Some(LayoutMode::Edge));
    assert_eq!(plot_layout.height_mode, Some(LayoutMode::Edge));
    assert_eq!(
        chart
            .title_text_properties
            .expect("title text properties")
            .p
            .len(),
        1
    );
}

/// The theme's minor faces and its two dark colours reach the chart: the one the text of the slide takes and
/// its `dk1`.
#[test]
fn the_theme_gives_the_minor_faces_and_the_dark_colours() {
    let held = plot("<c:barChart><c:barDir val=\"col\"/></c:barChart>");
    let chart = held.data();
    assert_eq!(chart.theme_minor_font.as_deref(), Some("Calibri"));
    // The fixture's East Asian slot is empty, which names no face.
    assert_eq!(chart.theme_minor_font_ea, None);
    assert_eq!(
        chart
            .theme_minor_script_fonts
            .get("Hang")
            .map(String::as_str),
        Some("Malgun Gothic")
    );
    let black = Some(Rgb::new(0, 0, 0));
    assert_eq!(
        (chart.theme_text_color, chart.theme_dark_color),
        (black, black)
    );
}
