//! A placeholder's look through the styles of the placeholders it pairs with. Each of the three
//! states its `p:spPr` over its `p:style`, and the nearer one stands over the whole of the next.
//! Measured in PowerPoint 16.114 (`testing/powerpoint-probes/theme-overrides`, `held` and `order`).

use crate::common;

use common::*;
use typecore_model::resolve::{AppliedShape, Effects, Fill, RunFill, Source};
use typecore_model::schema::a;
use typeslides_model::deck::Deck;
use typeslides_model::resolve::{Scope, stage};
use typeslides_model::schema::p;

const PH: &str = r#"<p:ph type="body" idx="1"/>"#;

/// Three formats, told apart by the color of the fill, the width of the line and the blur of the
/// shadow.
const FORMATS: &str = concat!(
    r#"<a:fillStyleLst><a:solidFill><a:srgbClr val="F10000"/></a:solidFill><a:solidFill><a:srgbClr val="F20000"/></a:solidFill><a:solidFill><a:srgbClr val="F30000"/></a:solidFill></a:fillStyleLst>"#,
    r#"<a:lnStyleLst><a:ln w="1"><a:solidFill><a:srgbClr val="A10000"/></a:solidFill></a:ln><a:ln w="2"><a:solidFill><a:srgbClr val="A20000"/></a:solidFill></a:ln><a:ln w="3"><a:solidFill><a:srgbClr val="A30000"/></a:solidFill><a:prstDash val="dash"/></a:ln></a:lnStyleLst>"#,
    r#"<a:effectStyleLst><a:effectStyle><a:effectLst><a:outerShdw blurRad="1"/></a:effectLst></a:effectStyle><a:effectStyle><a:effectLst><a:outerShdw blurRad="2"/></a:effectLst></a:effectStyle><a:effectStyle><a:effectLst><a:outerShdw blurRad="3"/></a:effectLst></a:effectStyle></a:effectStyleLst>"#,
);

/// A style that names format `i` for the line, the fill and the effects.
fn style(i: u32) -> String {
    let color = r#"<a:schemeClr val="accent1"/>"#;
    format!(
        r#"<p:style><a:lnRef idx="{i}">{color}</a:lnRef><a:fillRef idx="{i}">{color}</a:fillRef><a:effectRef idx="{i}">{color}</a:effectRef><a:fontRef idx="minor"/></p:style>"#
    )
}

/// A placeholder with `sp_pr` in its shape properties, then `style`.
fn placeholder(sp_pr: &str, style: &str) -> String {
    format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="2" name="s"/><p:cNvSpPr/><p:nvPr>{PH}</p:nvPr></p:nvSpPr><p:spPr>{sp_pr}</p:spPr>{style}</p:sp>"#
    )
}

fn deck(master: String, layout: String, slide: String) -> Deck {
    Fixture {
        master,
        layout,
        slide,
        fmt_scheme: Some(FORMATS.into()),
        ..Fixture::default()
    }
    .deck()
}

/// What a look comes to: the color of its fill, the width and the color of its line, and the blur
/// of its shadow, each with where it comes from.
type Look<'a> = [Option<(String, Source<'a>)>; 4];

fn look<'a>(applied: &AppliedShape<'a>) -> Look<'a> {
    let color = |fill: Fill<'_>| match fill {
        Fill::Solid(solid) => match solid.choice.as_ref() {
            Some(a::SolidColorFillPropertiesChoiceChoice::SrgbClr(c)) => c.val.clone().unwrap(),
            other => panic!("a stated color: {other:?}"),
        },
        Fill::None => "none".into(),
        other => panic!("a solid fill: {other:?}"),
    };
    let blur = |effects: Effects<'_>| match effects {
        Effects::List(list) => {
            let shadow = list.outer_shdw.as_deref();
            shadow.map_or("none".into(), |s| s.blur_rad.unwrap().0.to_string())
        }
        other => panic!("an effect list: {other:?}"),
    };
    let line = &applied.line;
    [
        applied
            .fill
            .as_ref()
            .map(|f| (color(f.value.value), f.source)),
        line.width.as_ref().map(|w| (w.value.to_string(), w.source)),
        line.fill.as_ref().map(|f| (color(f.value.value), f.source)),
        applied
            .effects
            .as_ref()
            .map(|e| (blur(e.value.value), e.source)),
    ]
}

/// The look of the slide's placeholder in `deck`.
#[track_caller]
fn assert_looks(deck: &Deck, expected: [Option<(&str, Source<'_>)>; 4]) {
    let scope = Scope::slide(deck, 0).unwrap();
    let applied = scope.shape_properties(slide_shapes(deck)[0]);
    let expected = expected.map(|e| e.map(|(value, source)| (value.to_string(), source)));
    assert_eq!(look(&applied), expected);
}

/// The look format `i` gives.
fn format(i: u32) -> [Option<(String, Source<'static>)>; 4] {
    let theme = Source::Theme("m");
    [
        Some((format!("F{i}0000"), theme)),
        Some((i.to_string(), theme)),
        Some((format!("A{i}0000"), theme)),
        Some((i.to_string(), theme)),
    ]
}

#[track_caller]
fn assert_looks_as_format(deck: &Deck, i: u32) {
    let format = format(i);
    let expected = format.each_ref().map(|value| {
        let (value, source) = value.as_ref().unwrap();
        Some((value.as_str(), *source))
    });
    assert_looks(deck, expected);
}

#[test]
fn a_placeholder_takes_the_style_of_the_one_it_pairs_with() {
    let bare = || placeholder("", "");
    let of_layout = deck(bare(), placeholder("", &style(2)), bare());
    assert_looks_as_format(&of_layout, 2);
    let of_master = deck(placeholder("", &style(3)), bare(), bare());
    assert_looks_as_format(&of_master, 3);
    // The nearest style stands in the place of the others whole.
    let of_slide = deck(
        placeholder("", &style(3)),
        placeholder("", &style(2)),
        placeholder("", &style(1)),
    );
    assert_looks_as_format(&of_slide, 1);
}

const STATED: &str = concat!(
    r#"<a:solidFill><a:srgbClr val="00FF00"/></a:solidFill>"#,
    r#"<a:ln w="9"><a:solidFill><a:srgbClr val="0000FF"/></a:solidFill></a:ln>"#,
    r#"<a:effectLst><a:outerShdw blurRad="9"/></a:effectLst>"#,
);

fn stated(source: Source<'_>) -> [Option<(&'static str, Source<'_>)>; 4] {
    ["00FF00", "9", "0000FF", "9"].map(|value| Some((value, source)))
}

/// Shape properties stand over the style beside them and under a style stated nearer.
#[test]
fn a_nearer_style_stands_over_the_properties_of_what_is_paired() {
    let bare = || placeholder("", "");
    let both = placeholder(STATED, &style(2));
    assert_looks(
        &deck(bare(), both.clone(), bare()),
        stated(stage::layout("l")),
    );
    assert_looks_as_format(&deck(bare(), both, placeholder("", &style(1))), 1);
    let on_master = placeholder(STATED, "");
    assert_looks_as_format(&deck(on_master, placeholder("", &style(2)), bare()), 2);
}

/// A reference of index 0 states no fill, no line and no effects, and what stands above it is not
/// drawn. A line's width is still taken from there.
#[test]
fn a_reference_that_names_no_format_hides_what_stands_above() {
    let slide = placeholder("", &style(0));
    let deck = deck(placeholder("", ""), placeholder(STATED, ""), slide);
    let scope = Scope::slide(&deck, 0).unwrap();
    let applied = scope.shape_properties(slide_shapes(&deck)[0]);
    let nothing = |fill: Option<Fill<'_>>| matches!(fill, None | Some(Fill::None));
    assert!(nothing(applied.fill.map(|f| f.value.value)));
    assert!(nothing(applied.line.fill.map(|f| f.value.value)));
    assert!(applied.effects.is_none());
    let width = applied.line.width.map(|w| (w.value, w.source));
    assert_eq!(width, Some((9, stage::layout("l"))));
}

/// A line is taken one property at a time through the styles as well.
#[test]
fn a_line_takes_from_further_up_what_nearer_ones_do_not_state() {
    let slide = placeholder(r#"<a:ln w="7"/>"#, "");
    let layout = placeholder("", &style(1));
    let master = placeholder("", &style(3));
    let deck = deck(master, layout, slide);
    let scope = Scope::slide(&deck, 0).unwrap();
    let line = scope.shape_properties(slide_shapes(&deck)[0]).line;
    assert_eq!(
        line.width.map(|w| (w.value, w.source)),
        Some((7, Source::Own))
    );
    let theme = Source::Theme("m");
    let fill = line.fill.expect("the fill of the layout's format");
    let Fill::Solid(solid) = fill.value.value else {
        panic!("a solid line")
    };
    let Some(a::SolidColorFillPropertiesChoiceChoice::SrgbClr(color)) = &solid.choice else {
        panic!("a stated color")
    };
    assert_eq!((color.val.as_deref(), fill.source), (Some("A10000"), theme));
    // Format 1 states no dash; the master's format 3 does.
    assert_eq!(line.dash.map(|dash| dash.source), Some(theme));
}

/// The faces of a run in a placeholder whose layout and master placeholders state a list style and
/// a font reference each: `take` takes the first of them away, one after another.
#[test]
fn a_font_reference_stands_under_the_list_style_beside_it() {
    let sites = [
        "own list",
        "own reference",
        "layout list",
        "layout reference",
        "master list",
        "master reference",
        "master text style",
    ];
    // A color tells which of them the run takes, as a reference states one beside its font.
    let color = |i: usize| format!(r#"<a:srgbClr val="00000{i}"/>"#);
    let list = |i: usize, from: usize| match i >= from {
        true => format!(
            "<a:lvl1pPr><a:defRPr><a:solidFill>{}</a:solidFill></a:defRPr></a:lvl1pPr>",
            color(i)
        ),
        false => String::new(),
    };
    let node = |i: usize, from: usize| {
        let reference = match i + 1 >= from {
            true => format!(
                r#"<p:style><a:lnRef idx="0"/><a:fillRef idx="0"/><a:effectRef idx="0"/><a:fontRef idx="minor">{}</a:fontRef></p:style>"#,
                color(i + 1)
            ),
            false => String::new(),
        };
        let body = body("", &list(i, from), ONE_RUN);
        format!(
            r#"<p:sp><p:nvSpPr><p:cNvPr id="2" name="s"/><p:cNvSpPr/><p:nvPr>{PH}</p:nvPr></p:nvSpPr><p:spPr/>{reference}<p:txBody>{body}</p:txBody></p:sp>"#
        )
    };
    for (from, site) in sites.iter().enumerate() {
        let deck = Fixture {
            slide: node(0, from),
            layout: node(2, from),
            master: node(4, from),
            tx_styles: format!("<p:bodyStyle>{}</p:bodyStyle>", list(6, from)),
            ..Fixture::default()
        }
        .deck();
        let scope = Scope::slide(&deck, 0).unwrap();
        let shape: &p::Shape = slide_shapes(&deck)[0];
        let chain = scope.shape_text(shape);
        let paragraph = &shape.tx_body.as_deref().unwrap().p[0];
        let run = chain.run_properties(&chain.paragraph(paragraph), None);
        let fill = run.fill.unwrap_or_else(|| panic!("{site}: no color"));
        assert_eq!(hex(&fill.value), format!("00000{from}"), "{site}");
    }
}

fn hex(fill: &RunFill<'_>) -> String {
    let stated = match fill {
        RunFill::Color(color) => match color.choice.as_ref() {
            Some(a::ColorChoiceChoice::SrgbClr(color)) => color.val.clone(),
            _ => None,
        },
        RunFill::Stated(a::TextCharacterPropertiesChoiceChoice::SolidFill(solid)) => {
            match solid.choice.as_ref() {
                Some(a::SolidColorFillPropertiesChoiceChoice::SrgbClr(color)) => color.val.clone(),
                _ => None,
            }
        }
        RunFill::Stated(_) => None,
    };
    stated.unwrap_or_else(|| panic!("a stated color: {fill:?}"))
}
