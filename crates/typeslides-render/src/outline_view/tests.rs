//! A slide's rows in the outline, from decks written as XML: which placeholders are listed and in
//! what order, how their words are set, and the words an edit not built yet leaves.

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{Affine, GlyphRun, Item, Paint};
use typecore_render::boxes::text::SlideText;
use typecore_render::element_style::Composing;
use typecore_render::text::Composed;
use typecore_text::editing::{TextPos, TextSpan};
use typeslides_model::deck::Deck;

use super::{
    OutlineOptions, OutlineRow, outline_rows, render_outline_slide, render_outline_slide_composing,
};
use crate::slide::Rendered;
use crate::slide::drawer_tests::text::{Fonts, walk};
use crate::test_support::{Fixture, rect_shape};

/// px in a point.
const PX: f64 = 96.0 / 72.0;

/// A column 600 px wide: 14 pt words, a title's lines 26 pt apart and the others 25, a level
/// 11.5 pt right of the one above it, words 12 pt right of their bullet.
fn outline() -> OutlineOptions {
    OutlineOptions {
        width: 600.0,
        size_pt: 14.0,
        title_line_pt: 26.0,
        body_line_pt: 25.0,
        level_step_pt: 11.5,
        bullet_room_pt: 12.0,
        font_family: Some("Arial".to_owned()),
        font_family_ea: None,
        colour: None,
    }
}

/// One paragraph of `text`, its `a:pPr` holding `p_pr` and its run stating `r_pr`.
fn para(p_pr: &str, r_pr: &str, text: &str) -> String {
    format!(
        r#"<a:p><a:pPr{p_pr}</a:pPr><a:r><a:rPr lang="en-US"{r_pr}/><a:t>{text}</a:t></a:r></a:p>"#
    )
}

/// The `a:pPr` of a paragraph that takes no bullet from its placeholder.
const NO_BULLET: &str = "><a:buNone/>";

/// A paragraph with a bullet, at `level`.
fn bulleted(level: u8, text: &str) -> String {
    para(
        &format!(r#" lvl="{level}"><a:buFont typeface="Arial"/><a:buChar char="&#8226;"/>"#),
        "",
        text,
    )
}

/// A placeholder of `ty` holding `paragraphs`, its box 40 px high at `y` on the slide.
fn placeholder(id: u32, ty: &str, y: i64, paragraphs: &str) -> String {
    rect_shape(
        id,
        (100, y, 700, 40),
        &format!(r#"<p:ph type="{ty}" idx="{id}"/>"#),
        r#"<a:solidFill><a:srgbClr val="C00000"/></a:solidFill>"#,
    )
    .replace(
        "</p:sp>",
        &format!(
            "<p:txBody><a:bodyPr lIns=\"90000\" anchor=\"b\"/><a:lstStyle/>{paragraphs}</p:txBody></p:sp>"
        ),
    )
}

fn deck_of(shapes: &str) -> Deck {
    Fixture {
        slide: shapes.to_owned(),
        ..Fixture::default()
    }
    .deck()
}

/// A slide whose tree holds a body with two levels, a text box, the date, the title and a
/// subtitle, in this order.
fn listed() -> Deck {
    deck_of(
        &[
            placeholder(
                2,
                "body",
                200,
                &(bulleted(0, "First point") + &bulleted(1, "Second point")),
            ),
            rect_shape(3, (0, 400, 100, 40), "", "").replace(
                "</p:sp>",
                &format!(
                    "<p:txBody><a:bodyPr/><a:lstStyle/>{}</p:txBody></p:sp>",
                    para(">", "", "A text box")
                ),
            ),
            placeholder(4, "dt", 500, &para(">", "", "Today")),
            placeholder(
                5,
                "title",
                20,
                &para(r#" algn="ctr">"#, r#" sz="4400""#, "The title"),
            ),
            placeholder(
                6,
                "subTitle",
                100,
                &para(NO_BULLET, r#" b="1""#, "A subtitle"),
            ),
        ]
        .concat(),
    )
}

fn drawn(deck: &Deck, outline: &OutlineOptions) -> Rendered {
    render_outline_slide(deck, 0, outline, &Fonts::new().options()).expect("the rows")
}

/// Every glyph run with its map to the list.
fn runs(page: &Rendered) -> Vec<(Affine, &GlyphRun)> {
    let mut out = Vec::new();
    walk(&page.list.items, Affine::IDENTITY, &mut out);
    out.into_iter()
        .filter_map(|(at, item)| match item {
            Item::Glyphs(run) => Some((at, run)),
            _ => None,
        })
        .collect()
}

/// The box the words `text` are drawn in, as x, y and height.
fn at(page: &Rendered, text: &str) -> (f64, f64, f64) {
    let hits = SlideText::new(&page.list, &page.text).search(text);
    assert_eq!(hits.len(), 1, "「{text}」: {hits:?}");
    let b = hits[0].boxes[0];
    (b.x, b.y, b.height)
}

/// The keys of the top groups, in drawing order.
fn keys(page: &Rendered) -> Vec<String> {
    page.list
        .items
        .iter()
        .filter_map(|i| match i {
            Item::Group(g) => g.key.as_ref().map(|k| k.as_str().to_owned()),
            _ => None,
        })
        .collect()
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 0.01
}

/// The title comes first wherever the tree holds it, then the bodies, keyed as the slide keys
/// them; a text box and the date are not listed.
#[test]
fn a_slide_lists_its_title_then_its_bodies() {
    let deck = listed();
    assert_eq!(
        outline_rows(&deck, 0),
        vec![
            (3, OutlineRow::Title, 1),
            (0, OutlineRow::Body, 2),
            (4, OutlineRow::Body, 1)
        ]
    );
    let page = drawn(&deck, &outline());
    assert_eq!(keys(&page), ["slide/3", "slide/0", "slide/4"]);
    let words: Vec<&str> = page.text.iter().map(|t| t.key.as_str()).collect();
    assert_eq!(words, ["slide/3", "slide/0", "slide/4"]);
    let text = SlideText::new(&page.list, &page.text);
    assert!(text.search("A text box").is_empty() && text.search("Today").is_empty());
    assert!(outline_rows(&deck, 1).is_empty(), "no such slide");
}

/// The bodies of a comparison slide are listed by their indices, whatever the tree's order.
#[test]
fn the_bodies_are_listed_in_the_order_of_their_indices() {
    let body = |id: u32| placeholder(id, "body", 100, &para(NO_BULLET, "", &format!("Body {id}")));
    let title = placeholder(9, "title", 20, &para(">", "", "The title"));
    let deck = deck_of(&[body(3), body(1), title, body(4), body(2)].concat());
    let places: Vec<usize> = outline_rows(&deck, 0).iter().map(|row| row.0).collect();
    assert_eq!(places, [2, 1, 4, 0, 3]);
    let keys = keys(&drawn(&deck, &outline()));
    assert_eq!(
        keys,
        ["slide/2", "slide/1", "slide/4", "slide/0", "slide/3"]
    );
}

/// The words of every placeholder are at the pane's size and only the title's are bold,
/// whatever the slide states; nothing of a placeholder's own box is drawn.
#[test]
fn every_word_is_at_the_panes_size_and_only_the_title_is_bold() {
    let page = drawn(&listed(), &outline());
    let drawn = runs(&page);
    assert!(!drawn.is_empty());
    for (_, run) in &drawn {
        assert!(
            close(run.size(), 14.0 * PX),
            "{} at {}",
            run.text(),
            run.size()
        );
    }
    // The fixture's face has no bold of its own: bold is drawn emboldened, an outlined copy
    // under the glyphs.
    let outlined = |text: &str| {
        drawn
            .iter()
            .any(|(_, r)| r.text().contains(text) && r.stroke.is_some())
    };
    assert!(outlined("title"), "the title is bold");
    assert!(!outlined("subtitle"), "a body's bold run is not");
    fn paths(items: &[Item]) -> usize {
        items
            .iter()
            .map(|i| match i {
                Item::Path(_) => 1,
                Item::Group(g) => paths(&g.items),
                _ => 0,
            })
            .sum()
    }
    assert_eq!(paths(&page.list.items), 0, "no box is filled");
}

/// Lines stand the pane's distance apart, one placeholder under the other, and the list is as
/// tall as its lines. Every line starts at its level's indent, a bullet where the words of a
/// paragraph without one start.
#[test]
fn lines_stand_the_panes_distance_apart_and_a_level_a_step_right_of_the_one_above() {
    let page = drawn(&listed(), &outline());
    let title = at(&page, "The title");
    let first = at(&page, "First point");
    let second = at(&page, "Second point");
    let subtitle = at(&page, "A subtitle");
    assert!(close(second.1 - first.1, 25.0 * PX), "{first:?} {second:?}");
    assert!(
        close(subtitle.1 - second.1, 25.0 * PX),
        "{second:?} {subtitle:?}"
    );
    assert!(first.1 > title.1 + 20.0 * PX, "{title:?} {first:?}");
    let bounds = page.list.bounds();
    assert!(
        close(bounds.width, 600.0) && close(bounds.height, (26.0 + 3.0 * 25.0) * PX),
        "{bounds:?}"
    );
    assert!(
        close(title.0, 0.0),
        "a centred title starts at the column's left: {title:?}"
    );
    assert!(close(subtitle.0, 0.0), "{subtitle:?}");
    assert!(close(first.0, 12.0 * PX), "{first:?}");
    assert!(close(second.0, (11.5 + 12.0) * PX), "{second:?}");
    let bullets: Vec<f64> = runs(&page)
        .iter()
        .filter(|(_, r)| r.text() == "\u{2022}")
        .map(|(at, r)| at.apply(r.origin()).x)
        .collect();
    assert_eq!(bullets.len(), 2);
    assert!(
        close(bullets[0], 0.0) && close(bullets[1], 11.5 * PX),
        "{bullets:?}"
    );
}

/// A paragraph wider than the column goes on under its own words, not under its bullet.
#[test]
fn a_long_paragraph_wraps_at_the_columns_width_under_its_words() {
    let long = format!("Start {}end", "words ".repeat(40));
    let page = drawn(
        &deck_of(&placeholder(2, "body", 0, &bulleted(0, &long))),
        &outline(),
    );
    let lines = page.list.bounds().height / (25.0 * PX);
    assert!(lines > 2.5 && close(lines, lines.round()), "{lines} lines");
    let (start, end) = (at(&page, "Start"), at(&page, "end"));
    assert!(
        close(end.1 - start.1, (lines - 1.0) * 25.0 * PX),
        "{start:?} {end:?}"
    );
    assert!(
        end.0 >= start.0 - 0.01 && end.0 < 600.0,
        "{start:?} {end:?}"
    );
}

/// The pane's colour draws the words and the bullets, whatever colour the slide resolves them to.
#[test]
fn the_panes_colour_draws_every_word_and_bullet() {
    let grey = ResolvedColor::new(Rgb::new(40, 40, 40), 1.0);
    let fills = |page: &Rendered| -> Vec<ResolvedColor> {
        runs(page)
            .iter()
            .filter_map(|(_, r)| match r.fill.as_ref().map(|f| &f.paint) {
                Some(Paint::Solid(c)) => Some(*c),
                _ => None,
            })
            .collect()
    };
    let deck = listed();
    let own = drawn(&deck, &outline());
    let set = drawn(
        &deck,
        &OutlineOptions {
            colour: Some(grey),
            ..outline()
        },
    );
    assert!(fills(&own).iter().all(|c| *c != grey));
    assert_eq!(fills(&set).len(), fills(&own).len());
    assert!(fills(&set).iter().all(|c| *c == grey), "{:?}", fills(&set));
}

/// A slide that lists nothing is one title line tall and draws nothing; an empty title keeps its
/// line over the bodies.
#[test]
fn a_slide_that_lists_nothing_keeps_one_line() {
    let nothing = drawn(&deck_of(&rect_shape(2, (0, 0, 10, 10), "", "")), &outline());
    assert!(nothing.list.items.is_empty());
    assert!(close(nothing.list.bounds().height, 26.0 * PX));
    let empty = "<a:p><a:endParaRPr lang=\"en-US\"/></a:p>";
    let page = drawn(
        &deck_of(
            &(placeholder(2, "title", 0, empty)
                + &placeholder(3, "body", 60, &para(NO_BULLET, "", "Words"))),
        ),
        &outline(),
    );
    assert!(runs(&page).iter().all(|(_, r)| r.text() == "Words"));
    assert!(close(page.list.bounds().height, (26.0 + 25.0) * PX));
}

/// Of the placeholders that write no text body, as those of a new slide, the title keeps the line
/// of one paragraph without words, with a place for the caret in it, and the body is not listed.
#[test]
fn a_title_without_a_text_body_keeps_its_line() {
    let without_body = |id: u32, ty: &str| {
        let ph = format!(r#"<p:ph type="{ty}" idx="{id}"/>"#);
        rect_shape(id, (100, 0, 700, 40), &ph, "")
    };
    let deck = deck_of(&(without_body(2, "body") + &without_body(3, "title")));
    assert_eq!(outline_rows(&deck, 0), [(1, OutlineRow::Title, 1)]);
    let page = drawn(&deck, &outline());
    assert!(runs(&page).is_empty());
    assert!(close(page.list.bounds().height, 26.0 * PX));
    assert_eq!(page.text.len(), 1, "the words the caret stands in");
}

/// Words composed into the title that take more lines move the bodies down, exactly as the same
/// words built move them; a key the outline does not list is not drawn.
#[test]
fn composed_words_draw_the_rows_as_the_same_words_built() {
    let more = "more words ".repeat(12);
    let with = |title: &str| {
        deck_of(
            &(placeholder(2, "title", 0, &para(">", "", title))
                + &placeholder(3, "body", 60, &bulleted(0, "First point"))),
        )
    };
    let deck = with("The title");
    let fonts = Fonts::new();
    let edits = [Composed {
        range: TextSpan {
            start: TextPos::new(0, 4),
            end: TextPos::new(0, 4),
        },
        text: &more,
    }];
    let composing = Composing {
        key: "slide/0",
        cell: None,
        edits: &edits,
        refit: false,
        crop: None,
    };
    let composed =
        render_outline_slide_composing(&deck, 0, &outline(), &[composing], &fonts.options())
            .expect("a drawing")
            .expect("the title is listed");
    let built = drawn(&with(&format!("The {more}title")), &outline());
    assert!(composed.list.bounds().height > drawn(&deck, &outline()).list.bounds().height);
    assert_eq!(composed.list.bounds(), built.list.bounds());
    assert_eq!(at(&composed, "First point"), at(&built, "First point"));
    assert_eq!(at(&composed, "title").1, at(&built, "title").1);
    let elsewhere = Composing {
        key: "slide/7",
        ..composing
    };
    assert!(
        render_outline_slide_composing(&deck, 0, &outline(), &[elsewhere], &fonts.options())
            .expect("a drawing")
            .is_none()
    );
}
