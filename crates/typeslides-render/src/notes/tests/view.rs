//! The notes page as the notes page view shows it: one page, the whole note in the body.

use super::*;
use crate::notes::page::notes_size;
use crate::notes::render_notes_view;
use crate::slide::RenderOptions;
use crate::slide::drawer_tests::text::Fonts;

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
