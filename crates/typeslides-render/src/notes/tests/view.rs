//! The notes page as the notes page view shows it: one page, the whole note in the body.

use super::*;
use crate::notes::page::notes_size;
use crate::notes::{render_notes_composing, render_notes_view};
use crate::slide::RenderOptions;
use crate::slide::drawer_tests::text::Fonts;
use typecore_render::element_style::Composing;
use typecore_render::text::Composed;
use typecore_text::editing::{TextPos, TextSpan};

fn page_shapes(paragraphs: &[&str]) -> String {
    [
        placeholder(2, "sldImg", 2, "", ""),
        placeholder(3, "body", 1, "", &body_of(paragraphs)),
    ]
    .concat()
}

/// A note longer than its body stays on the one page with the slide image, every paragraph
/// drawn, and the list reaches past the page's foot to the note's end.
#[test]
fn a_long_note_runs_past_the_page_on_one_view() {
    let lines: Vec<String> = (1..=60)
        .map(|n| format!("Paragraph {n} of a long note."))
        .collect();
    let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
    let deck = deck(&master_shapes(), "", Some(&page_shapes(&refs)));
    let view = render_notes_view(&deck, 0, &Fonts::new().options()).expect("a view");
    assert!(keys(&view).iter().any(|k| k.ends_with("/slide")));
    let drawn: Vec<String> = runs(&view)
        .into_iter()
        .map(|(_, r)| r.text().to_owned())
        .filter(|t| t.starts_with("Paragraph"))
        .collect();
    assert_eq!(drawn, lines);
    let page_height = notes_size(&deck).1;
    let height = view.list.bounds().height;
    assert!(height > page_height, "{height} against {page_height}");
    let last = runs(&view)
        .into_iter()
        .filter(|(_, r)| r.text().starts_with("Paragraph 60"))
        .map(|(at, r)| at.apply(r.origin()).y)
        .next()
        .expect("the last paragraph");
    assert!(last < height, "{last} inside {height}");
}

/// A note that fits leaves the view the page's size.
#[test]
fn a_short_note_is_the_pages_size() {
    let deck = deck(&master_shapes(), "", Some(&page_shapes(&["A note."])));
    let view = render_notes_view(&deck, 0, &Fonts::new().options()).expect("a view");
    assert_eq!(view.list.bounds().height, notes_size(&deck).1);
    let without = render_notes_view(&deck, 0, &RenderOptions::default()).expect("a view");
    assert_eq!(without.list.bounds().height, notes_size(&deck).1);
}

/// A deck with no notes master shows a page under PowerPoint's default one: the slide image
/// and the slide number, the note's own page or none.
#[test]
fn a_deck_with_no_notes_master_draws_the_default_page() {
    for page in [Some(page_shapes(&["A note."])), None] {
        let mut deck = deck(&master_shapes(), "", page.as_deref());
        deck.notes_master = None;
        let view = render_notes_view(&deck, 0, &Fonts::new().options()).expect("a view");
        assert!(
            keys(&view).iter().any(|k| k.ends_with("/slide")),
            "{page:?}"
        );
        assert_eq!(view.list.bounds().height, notes_size(&deck).1);
    }
}

/// The view's slide image is a picture: no element, placed words or keyed group of the slide
/// is recorded in it, so a press on the slide image reaches its placeholder, not a shape of
/// the slide, and the page's body takes a caret.
#[test]
fn the_slide_image_records_no_element_of_the_slide() {
    let fixture = Fixture {
        slide: rect_shape(
            4,
            (100, 100, 300, 80),
            "",
            r#"<a:solidFill><a:srgbClr val="4472C4"/></a:solidFill>"#,
        ),
        ..Fixture::default()
    };
    let deck = deck_of(
        fixture,
        &master_shapes(),
        "",
        Some(&page_shapes(&["A note."])),
    );
    let fonts = Fonts::new();
    let options = RenderOptions {
        edit_geometry: true,
        text_geometry: true,
        text_ranges: true,
        ..fonts.options()
    };
    let slide = format!("{}/", deck.slides[0].key);
    let page = format!("notes:{slide}");
    let on_slide = crate::render_slide(&deck, 0, &options).expect("the slide");
    assert!(
        on_slide
            .elements
            .iter()
            .any(|e| e.key.as_str().starts_with(&slide)),
        "the slide draws elements of its own"
    );
    let view = render_notes_view(&deck, 0, &options).expect("a view");
    assert!(view.text.iter().any(|t| t.key == format!("{page}1")));
    let mut keyed = Vec::new();
    every_key(&view.list.items, &mut keyed);
    let recorded = view
        .elements
        .iter()
        .map(|e| e.key.as_str().to_owned())
        .chain(view.text.iter().map(|t| t.key.clone()))
        .chain(keyed);
    for key in recorded {
        assert!(!key.starts_with(&slide), "{key}");
    }
}

fn every_key(items: &[Item], out: &mut Vec<String>) {
    for item in items {
        match item {
            Item::Group(g) => {
                out.extend(g.key.as_ref().map(|k| k.as_str().to_owned()));
                every_key(&g.items, out);
            }
            Item::Warp(w) => every_key(&w.source().items, out),
            Item::Path(_) | Item::Glyphs(_) | Item::Picture(_) => {}
        }
    }
}

/// The view's body drawn alone with words not built yet: the body's group keyed as the page
/// keys it, placed where the page draws it, its words as the edits leave them; nothing for a
/// key that names no body placeholder of the page.
#[test]
fn the_body_is_drawn_alone_with_the_words_not_built_yet() {
    let deck = deck(&master_shapes(), "", Some(&page_shapes(&["A note."])));
    let fonts = Fonts::new();
    let options = fonts.options();
    let body = format!("notes:{}/1", deck.slides[0].key);
    let edits = [Composed {
        range: TextSpan {
            start: TextPos::new(0, 2),
            end: TextPos::new(0, 2),
        },
        text: "short ",
    }];
    let composing = Composing {
        key: &body,
        cell: None,
        edits: &edits,
        refit: false,
        crop: None,
    };
    let alone = render_notes_composing(&deck, 0, &composing, &options)
        .expect("a drawing")
        .expect("the body");
    assert_eq!(keys(&alone), vec![body.clone()]);
    let words: String = runs(&alone).into_iter().map(|(_, r)| r.text()).collect();
    assert_eq!(words, "A short note.");
    let view = render_notes_view(&deck, 0, &options).expect("a view");
    let first = |r: &Rendered| {
        runs(r)
            .into_iter()
            .map(|(at, run)| at.apply(run.origin()))
            .next()
            .expect("a run")
    };
    assert_eq!(
        first(&alone),
        first(&view),
        "placed where the page draws it"
    );

    let image = format!("notes:{}/0", deck.slides[0].key);
    let elsewhere = Composing {
        key: &image,
        ..composing
    };
    assert!(
        render_notes_composing(&deck, 0, &elsewhere, &options)
            .expect("a drawing")
            .is_none()
    );
}

/// Words composed into the view's body that run it past the page make the list as tall as the
/// same words built: the composed lines are drawn above the list's foot.
#[test]
fn composed_words_that_run_past_the_page_make_the_view_as_tall_as_them() {
    let note = super::text::long_note();
    let short = deck(&master_shapes(), "", Some(&page_shapes(&["A note."])));
    let built_note = format!("A {note}note.");
    let built = deck(&master_shapes(), "", Some(&page_shapes(&[&built_note])));
    let fonts = Fonts::new();
    let options = fonts.options();
    let body = format!("notes:{}/1", short.slides[0].key);
    let edits = [Composed {
        range: TextSpan {
            start: TextPos::new(0, 2),
            end: TextPos::new(0, 2),
        },
        text: &note,
    }];
    let composing = Composing {
        key: &body,
        cell: None,
        edits: &edits,
        refit: false,
        crop: None,
    };
    let alone = render_notes_composing(&short, 0, &composing, &options)
        .expect("a drawing")
        .expect("the body");
    let view = render_notes_view(&built, 0, &options).expect("a view");
    assert!(view.list.bounds().height > notes_size(&built).1);
    assert_eq!(alone.list.bounds(), view.list.bounds());
}
