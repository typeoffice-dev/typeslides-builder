//! Data label number formats as PowerPoint draws them.

use crate::chart_common;

use chart_common::plot;

const SER: &str = "<c:idx val=\"0\"/><c:order val=\"0\"/>";
const FORMAT: &str = "<c:numFmt formatCode=\"#,##0.0\" sourceLinked=\"0\"/>";
const EVERY_PART: &str = concat!(
    "<c:showLegendKey val=\"0\"/><c:showVal val=\"1\"/><c:showCatName val=\"0\"/>",
    "<c:showSerName val=\"0\"/><c:showPercent val=\"0\"/><c:showBubbleSize val=\"0\"/>"
);

/// The format code a series' `c:dLbls` holding `parts` after `c:numFmt` keeps.
fn kept_format(parts: &str) -> Option<String> {
    let held = plot(&format!(
        "<c:barChart><c:barDir val=\"col\"/><c:ser>{SER}<c:dLbls>{FORMAT}{parts}</c:dLbls></c:ser></c:barChart>"
    ));
    let chart = held.data();
    let labels = chart.series[0].data_labels.as_ref().expect("data labels");
    labels.number_format.as_ref().map(|f| f.format_code.clone())
}

/// PowerPoint 16.113.4 for Mac drew `18` for a label set stating `#,##0.0` beside only
/// `c:showVal`, and `18.0` once every part was stated
/// (`testing/powerpoint-probes/ppt-findings`, `numfmt-original`, `numfmt-stated`).
#[test]
fn a_label_set_leaving_a_part_out_draws_its_numbers_in_their_source_format() {
    assert_eq!(kept_format("<c:showVal val=\"1\"/>"), None);
    assert_eq!(kept_format(""), None);
    assert_eq!(kept_format(EVERY_PART), Some("#,##0.0".to_owned()));
    let with_category =
        EVERY_PART.replace("<c:showCatName val=\"0\"/>", "<c:showCatName val=\"1\"/>");
    assert_eq!(kept_format(&with_category), Some("#,##0.0".to_owned()));
}
