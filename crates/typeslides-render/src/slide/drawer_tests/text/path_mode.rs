//! What SlideGlance 1's path mode drew for runs and bullets whose faces are
//! missing or that follow their text (its `text/path_mode/mod.rs` tests),
//! drawn end to end from decks written as XML.

use typecore_draw::{Affine, GlyphRun, Item, Paint, PathItem};
use typecore_font::BufferFontResolver;

use super::{Fonts, all, colour, dejavu, fill_colour, para, render, render_in, runs, text_shape};
use crate::slide::Rendered;

/// Every filled path's paint at any depth, the shape's own face left out.
fn path_paints(drawn: &Rendered) -> Vec<Paint> {
    all(drawn)
        .into_iter()
        .filter_map(|(_, i)| match i {
            Item::Path(PathItem { fill: Some(f), .. }) => Some(f.paint.clone()),
            _ => None,
        })
        .collect()
}

/// A run no face carries draws no glyph. The measurer paired to the drawing
/// measures such a run as taking no room, as the layout measured it, so its
/// underline has no length either; SlideGlance 1 measured it by the
/// character-class estimate instead and drew the underline alone. A face
/// that carries the run draws the underline in the run's colour.
#[test]
fn no_resolved_font_yields_decorations_only() {
    let underlined = text_shape(
        "rect",
        "",
        &para(
            r#"u="sng"><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill>"#,
            "Hi",
        ),
    );
    let faceless = render_in(underlined.clone(), &Fonts::of(BufferFontResolver::new()));
    assert!(runs(&faceless).is_empty());
    assert!(!path_paints(&faceless).contains(&Paint::Solid(colour("FF0000"))));
    let faced = render(underlined);
    assert!(path_paints(&faced).contains(&Paint::Solid(colour("FF0000"))));
}

/// A run no face carries draws no outline either: the outline strokes
/// glyphs, and there are none.
#[test]
fn render_segment_emits_outline_when_no_face() {
    let fonts = Fonts::of(BufferFontResolver::new());
    let drawn = render_in(
        text_shape(
            "rect",
            "",
            &para(
                r#"><a:ln w="9525"><a:solidFill><a:srgbClr val="000000"/></a:solidFill></a:ln>"#,
                "Hi",
            ),
        ),
        &fonts,
    );
    assert!(runs(&drawn).is_empty());
    assert!(all(&drawn).iter().all(|(_, i)| !matches!(
        i,
        Item::Path(PathItem {
            stroke: Some(_),
            ..
        })
    )));
}

/// A run's colour with an alpha is drawn with that alpha.
#[test]
fn build_path_fill_attrs_emits_alpha_when_translucent() {
    let drawn = render(text_shape(
        "rect",
        "",
        &para(
            r#"><a:solidFill><a:srgbClr val="0000FF"><a:alpha val="25000"/></a:srgbClr></a:solidFill>"#,
            "x",
        ),
    ));
    let fill = fill_colour(runs(&drawn)[0]).expect("a solid fill");
    assert!((fill.alpha - 0.25).abs() < 1e-9, "{fill:?}");
}

/// The underline of a run stating no fill is drawn opaque black, as its
/// glyphs are.
#[test]
fn render_text_decorations_uses_default_color_when_none() {
    let drawn = render(text_shape("rect", "", &para(r#"u="sng">"#, "x")));
    assert!(path_paints(&drawn).contains(&Paint::Solid(colour("000000"))));
}

/// The bullet's glyph run.
fn bullet(drawn: &Rendered) -> &GlyphRun {
    runs(drawn)
        .into_iter()
        .find(|r| r.text() == "\u{2022}")
        .expect("the bullet is drawn")
}

/// With `buFontTx`, `buSzTx` and `buClrTx` the bullet is drawn in the run's
/// face, at the run's size, in the run's colour; a stated `buSzPct` still
/// scales it and a stated `buClr` still colours it.
#[test]
fn a_bullet_under_the_three_follows_text_flags_is_outlined_from_the_run() {
    let bulleted = |stated: &str| {
        format!(
            r#"<a:p><a:pPr>{stated}<a:buChar char="&#8226;"/></a:pPr><a:r><a:rPr lang="en-US" sz="1100"><a:solidFill><a:srgbClr val="123456"/></a:solidFill></a:rPr><a:t>x</a:t></a:r></a:p>"#
        )
    };
    let follows = render(text_shape(
        "rect",
        "",
        &bulleted("<a:buClrTx/><a:buSzTx/><a:buFontTx/>"),
    ));
    let run = bullet(&follows);
    assert_eq!(fill_colour(run), Some(colour("123456")));
    let size = run.size();
    assert!((size - 11.0 * 96.0 / 72.0).abs() < 1e-9, "{size}");
    let stated = render(text_shape(
        "rect",
        "",
        &bulleted(
            r#"<a:buClr><a:srgbClr val="FF0000"/></a:buClr><a:buSzPct val="50000"/><a:buFontTx/>"#,
        ),
    ));
    let run = bullet(&stated);
    assert_eq!(fill_colour(run), Some(colour("FF0000")));
    assert!((run.size() - size / 2.0).abs() < 1e-9, "{}", run.size());
}

/// A number beside a bold, slanted and outlined run is drawn as the run is: widened, slanted and
/// outlined where the face is none of them. A character takes the outline and neither of the
/// others (`testing/powerpoint-probes/bullet-look`).
#[test]
fn a_number_is_widened_slanted_and_outlined_as_its_run_and_a_character_outlined_alone() {
    let bulleted = |bullet: &str, run: &str| {
        render(text_shape(
            "rect",
            "",
            &format!(
                r#"<a:p><a:pPr>{bullet}</a:pPr><a:r><a:rPr lang="en-US" sz="1800" {run}</a:rPr><a:t>x</a:t></a:r></a:p>"#
            ),
        ))
    };
    let slanted = |drawn: &Rendered, text: &str| {
        all(drawn).iter().any(|(_, item)| {
            matches!(item, Item::Group(g) if g.transform != Affine::IDENTITY
                && matches!(g.items.first(), Some(Item::Glyphs(run)) if run.text() == text))
        })
    };
    let drawn_as = |drawn: &Rendered, text: &str| -> Vec<(bool, bool)> {
        runs(drawn)
            .into_iter()
            .filter(|run| run.text() == text)
            .map(|run| (run.fill.is_some(), run.stroke.is_some()))
            .collect()
    };
    let number = r#"<a:buAutoNum type="arabicPeriod"/>"#;
    let character = r#"<a:buChar char="&#8226;"/>"#;
    let widened = vec![(false, true), (true, false)];
    let plain = vec![(true, false)];

    let styled = bulleted(number, r#"b="1" i="1">"#);
    assert_eq!(drawn_as(&styled, "1."), widened);
    assert!(slanted(&styled, "1.") && slanted(&styled, "x"));
    let styled = bulleted(character, r#"b="1" i="1">"#);
    assert_eq!(drawn_as(&styled, "\u{2022}"), plain);
    assert!(!slanted(&styled, "\u{2022}") && slanted(&styled, "x"));

    let outline = r#"><a:ln w="12700"><a:solidFill><a:srgbClr val="1B2A4A"/></a:solidFill></a:ln>"#;
    for (bullet, text) in [(number, "1."), (character, "\u{2022}")] {
        let outlined = bulleted(bullet, outline);
        assert_eq!(drawn_as(&outlined, text), vec![(true, true)], "{text}");
    }
}

/// A deck pinning a face this machine lacks for its bullets and its text
/// still draws its bullets, in the face the chain substitutes for the text.
#[test]
fn a_bullet_whose_faces_are_all_missing_takes_the_chains_substitute() {
    let mut resolver = BufferFontResolver::new();
    // The platform default the chain ends in for `Other`.
    resolver.insert("Arial", dejavu());
    let fonts = Fonts::of(resolver);
    let drawn = render_in(
        text_shape(
            "rect",
            "",
            r#"<a:p><a:pPr><a:buFont typeface="Pinned Face"/><a:buChar char="&#8226;"/></a:pPr><a:r><a:rPr lang="en-US" sz="1800"><a:latin typeface="Pinned Face"/></a:rPr><a:t>x</a:t></a:r></a:p>"#,
        ),
        &fonts,
    );
    assert!(!bullet(&drawn).glyphs().is_empty());
}

/// A field draws its value, not the text the file stores for it, so the cut
/// is found among the drawn characters: a stored placeholder twenty
/// characters long that draws one digit cuts the body where `<#>` does.
#[test]
fn a_field_is_cut_where_its_drawn_value_ends_not_its_stored_text() {
    let words = "a paragraph long enough to run well past the bottom of a short frame at full size, carrying on for several more lines";
    let drawn = |stored: &str| {
        let paragraphs = format!(
            r#"<a:p><a:fld id="{{1}}" type="slidenum"><a:rPr lang="en-US" sz="4000"/><a:t>{stored}</a:t></a:fld><a:r><a:rPr lang="en-US" sz="4000"/><a:t> {words}</a:t></a:r></a:p>"#
        );
        let rendered = render(text_shape("rect", r#"vertOverflow="clip""#, &paragraphs));
        runs(&rendered)
            .iter()
            .map(|r| r.text().to_owned())
            .collect::<Vec<_>>()
    };
    let short = drawn("&lt;#&gt;");
    assert!(short[0].starts_with('1'), "{short:?}");
    assert!(
        short.concat().len() < words.len(),
        "the words are cut: {short:?}"
    );
    assert_eq!(drawn(&"x".repeat(20)), short);
}
