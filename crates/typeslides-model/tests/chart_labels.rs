//! Data label number formats as PowerPoint draws them.

use crate::chart_common;

use chart_common::plot;

const SER: &str = "<c:idx val=\"0\"/><c:order val=\"0\"/>";
const FORMAT: &str = "<c:numFmt formatCode=\"#,##0.0\" sourceLinked=\"0\"/>";
const EVERY_PART: &str = concat!(
    "<c:showLegendKey val=\"0\"/><c:showVal val=\"1\"/><c:showCatName val=\"0\"/>",
    "<c:showSerName val=\"0\"/><c:showPercent val=\"0\"/><c:showBubbleSize val=\"0\"/>"
);

/// The format code a series' `c:dLbls` holding `parts` after `c:numFmt` keeps, and whether it shows a share.
fn kept(parts: &str) -> (Option<String>, Option<bool>) {
    let held = plot(&format!(
        "<c:barChart><c:barDir val=\"col\"/><c:ser>{SER}<c:dLbls>{FORMAT}{parts}</c:dLbls></c:ser></c:barChart>"
    ));
    let chart = held.data();
    let labels = chart.series[0].data_labels.as_ref().expect("data labels");
    let code = labels.number_format.as_ref().map(|f| f.format_code.clone());
    (code, labels.show_percent)
}

/// A label set keeps its format whatever parts it states. One that leaves `c:showPercent` out shows a share, beside which
/// PowerPoint writes the value by the format of its cell: 16.113.4 for Mac drew `18` for a set stating `#,##0.0` beside only
/// `c:showVal`, and `18.0` once every part was stated (`testing/powerpoint-probes/ppt-findings`, `numfmt-original`,
/// `numfmt-stated`; `number-formats`, `places`).
#[test]
fn a_label_set_keeps_its_format_and_shows_the_share_it_leaves_out() {
    let format = Some("#,##0.0".to_owned());
    let shown = (format.clone(), Some(true));
    assert_eq!(kept("<c:showVal val=\"1\"/>"), shown);
    assert_eq!(kept(""), shown);
    let hidden = (format, Some(false));
    assert_eq!(kept(EVERY_PART), hidden);
    let with_category =
        EVERY_PART.replace("<c:showCatName val=\"0\"/>", "<c:showCatName val=\"1\"/>");
    assert_eq!(kept(&with_category), hidden);
}
