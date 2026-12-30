//! The words of the shapes over a chart, as PowerPoint 16.114 drew them
//! (`testing/powerpoint-probes/theme-overrides`, `words` and `chart`).

use typecore_draw::Item;
use typecore_model::held::Held;
use typecore_model::parts::{ChartDrawing, ThemeOverride};
use typecore_render::test_support::drawn::{Run, colour, fills, hex, near, runs, runs_of};

use crate::render_slide;
use crate::slide::drawer_tests::text::Fonts;
use crate::test_support::{CLR_SCHEME, with_columns, xml};

/// The namespaces of a chart and of the drawing over it.
const NS: &str = r#"xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:cdr="http://schemas.openxmlformats.org/drawingml/2006/chartDrawing""#;

/// A list style whose first two levels state a look: `size` in hundredths of a point, `rest` of the
/// paragraph's and the letters' attributes, the letters in the scheme's `colour`.
fn stated(size: u32, paragraph: &str, letters: &str, colour: &str) -> String {
    [1, 2]
        .map(|level| {
            format!(
                r#"<a:lvl{level}pPr marL="0" {paragraph}><a:defRPr sz="{size}" {letters}><a:solidFill><a:schemeClr val="{colour}"/></a:solidFill></a:defRPr></a:lvl{level}pPr>"#
            )
        })
        .concat()
}

/// What is drawn of a slide with a chart and a shape over it whose top left corner is the chart's,
/// at 40, 40 px. The shape is filled in the first accent and has `style` and the paragraph `said`;
/// the master, the presentation and the chart state a text style each, and `map` is the chart's
/// own colour map. The chart's theme override has a dark colour and two accents of its own.
fn drawn_over_a_chart(style: &str, said: &str, map: Option<&str>) -> Vec<Item> {
    let accent = r#"<a:solidFill><a:schemeClr val="accent1"/></a:solidFill>"#;
    let shapes = format!(
        r#"<c:userShapes {NS}><cdr:relSizeAnchor><cdr:from><cdr:x>0</cdr:x><cdr:y>0</cdr:y></cdr:from><cdr:to><cdr:x>0.5</cdr:x><cdr:y>0.5</cdr:y></cdr:to><cdr:sp macro="" textlink=""><cdr:nvSpPr><cdr:cNvPr id="2" name="s"/><cdr:cNvSpPr/></cdr:nvSpPr><cdr:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="1" cy="1"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom>{accent}</cdr:spPr>{style}<cdr:txBody><a:bodyPr/><a:lstStyle/>{said}</cdr:txBody></cdr:sp></cdr:relSizeAnchor></c:userShapes>"#
    );
    let drawing = ChartDrawing {
        drawing: xml(&shapes),
        rels: Vec::new(),
    };
    let mut deck = with_columns(1, Some(drawing), Vec::new());
    let master = stated(1400, r#"algn="r" latinLnBrk="1""#, r#"i="1""#, "accent2");
    let master = format!("<p:txStyles><p:otherStyle>{master}</p:otherStyle></p:txStyles>");
    deck.masters[0].master.tx_styles = Some(Box::new(xml(&master)));
    let presentation = stated(800, r#"algn="ctr" latinLnBrk="1""#, r#"b="1""#, "accent3");
    deck.presentation.default_text_style = Some(Box::new(xml(&format!(
        "<p:defaultTextStyle>{presentation}</p:defaultTextStyle>"
    ))));
    let mut chart = (*deck.charts[0]).clone();
    let own =
        r#"<a:p><a:pPr algn="r"><a:defRPr sz="900"/></a:pPr><a:endParaRPr lang="en-US"/></a:p>"#;
    chart.chart.tx_pr = Some(Box::new(xml(&format!(
        "<c:txPr {NS}><a:bodyPr/><a:lstStyle/>{own}</c:txPr>"
    ))));
    let colours = CLR_SCHEME
        .replacen("000000", "336699", 1)
        .replacen("4472C4", "11AA22", 1)
        .replacen("ED7D31", "CC5500", 1);
    chart.theme_override = Some(ThemeOverride {
        styles: xml(&format!(
            r#"<a:themeOverride><a:clrScheme name="own">{colours}</a:clrScheme></a:themeOverride>"#
        )),
        rels: Vec::new(),
    });
    chart.chart.clr_map_ovr = map.map(|map| Box::new(xml(&format!("<c:clrMapOvr {NS} {map}/>"))));
    deck.charts[0] = Held::new(chart);

    let fonts = Fonts::new();
    let drawn = render_slide(&deck, 0, &fonts.options()).expect("a slide");
    drawn.list.items
}

/// The fills of [`drawn_over_a_chart`] as `RRGGBB` and the run of the shape's words.
fn over_a_chart(style: &str, said: &str, map: Option<&str>) -> (Vec<String>, Run) {
    let items = drawn_over_a_chart(style, said, map);
    let mut words = runs_of(&items, "words");
    assert_eq!(words.len(), 1, "{words:?}");
    let filled = fills(&items).iter().map(hex).collect();
    (filled, words.remove(0))
}

/// A paragraph with the properties `paragraph` whose words have the properties `letters`.
fn said(paragraph: &str, letters: &str) -> String {
    format!(
        r#"<a:p>{paragraph}<a:r><a:rPr lang="en-US">{letters}</a:rPr><a:t>words</a:t></a:r></a:p>"#
    )
}

/// A style whose font reference takes the minor face, in `colour`.
fn minor(colour: &str) -> String {
    format!(
        r#"<cdr:style><a:lnRef idx="0"/><a:fillRef idx="0"/><a:effectRef idx="0"/><a:fontRef idx="minor">{colour}</a:fontRef></cdr:style>"#
    )
}

const ACCENT: &str = r#"<a:schemeClr val="accent1"/>"#;

/// Words that state nothing are 11 pt, black and at the left, whatever the master, the presentation,
/// the chart and its theme state; a style of the shape colours them, and level 2 stands 36 pt in.
#[test]
fn words_over_a_chart_take_no_text_style_but_the_built_in_one() {
    let level = r#"<a:pPr lvl="1"/>"#;
    for (style, paragraph, x, hex) in [
        (String::new(), "", 49.6, "000000"),
        (minor(ACCENT), "", 49.6, "11AA22"),
        (minor(""), "", 49.6, "000000"),
        (String::new(), level, 97.6, "000000"),
    ] {
        let (_, words) = over_a_chart(&style, &said(paragraph, ""), None);
        assert!(near(words.size, 11.0 * 4.0 / 3.0, 1e-6), "{words:?}");
        assert!(near(words.x, x, 0.1), "{words:?}");
        assert_eq!(words.fill, Some(colour(hex)), "{words:?}");
    }
}

/// A line ends behind a whole word, with a style of the shape and without one, though the text
/// styles of the master and the presentation let a Latin word break at any character.
#[test]
fn a_latin_word_over_a_chart_stays_whole() {
    const WORD: &str = "documentation";
    let said = said("", "").replace("words", &[WORD; 12].join(" "));
    for style in [String::new(), minor(ACCENT)] {
        let drawn = runs(&drawn_over_a_chart(&style, &said, None));
        let of_the_shape: Vec<&Run> = drawn.iter().filter(|r| r.text.contains(WORD)).collect();
        let words = of_the_shape.iter().flat_map(|r| r.text.split_whitespace());
        assert_eq!(words.collect::<Vec<_>>(), [WORD; 12], "{drawn:?}");
        let last = of_the_shape.last().expect("words");
        assert!(last.y > of_the_shape[0].y + 1.0, "one line: {drawn:?}");
    }
}

/// The colour map of a chart is its words' alone: the shape is filled through the slide's.
#[test]
fn words_over_a_chart_take_its_colour_map() {
    let map = r#"bg1="lt1" tx1="dk1" bg2="lt2" tx2="dk2" accent1="accent2" accent2="accent2" accent3="accent3" accent4="accent4" accent5="accent5" accent6="accent6" hlink="hlink" folHlink="folHlink""#;
    let accent = said("", &format!("<a:solidFill>{ACCENT}</a:solidFill>"));
    for (map, hex) in [(None, "11AA22"), (Some(map), "CC5500")] {
        let (filled, words) = over_a_chart("", &accent, map);
        assert_eq!(words.fill, Some(colour(hex)));
        assert!(filled.contains(&"4472C4".to_owned()), "{filled:?}");
    }
}
