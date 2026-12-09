//! The notes text page: the note dealt out once over as many pages as it
//! needs, each carrying the slide's number.

use typecore_ooxml::value::Emu;

use super::*;
use crate::notes::{NotesTextOptions, notes_text, render_notes_text};
use crate::slide::RenderOptions;
use crate::slide::drawer_tests::text::Fonts;

/// The notes page of the fixture deck's slide holding `note` in its body,
/// with a slide number placeholder beside it.
pub(super) fn deck_with(note: &str) -> Deck {
    let paragraphs: Vec<&str> = note.split('\n').collect();
    let page = [
        placeholder(
            3,
            "body",
            1,
            &boxed((72, 400, 576, 480)),
            &body_of(&paragraphs),
        ),
        placeholder(
            4,
            "sldNum",
            5,
            &boxed((400, 900, 300, 30)),
            &body_of(&["1"]),
        ),
    ]
    .concat();
    deck(&master_shapes(), "", Some(&page))
}

fn arial() -> NotesTextOptions {
    NotesTextOptions {
        font_family: Some("Arial".to_owned()),
        ..NotesTextOptions::default()
    }
}

pub(super) fn pages_of(deck: &Deck) -> Vec<Rendered> {
    render_notes_text(deck, 0, &arial(), &Fonts::new().options()).expect("the pages")
}

/// A note long enough that no page holds it whole.
pub(super) fn long_note() -> String {
    (1..=90)
        .map(|n| format!("Sentence {n} of a note that runs well past one page of its own."))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Every character of a page's words that is not whitespace, its number's
/// first.
pub(super) fn inked(page: &Rendered) -> String {
    runs(page)
        .into_iter()
        .flat_map(|(_, r)| r.text().chars().collect::<Vec<_>>())
        .filter(|c| !c.is_whitespace())
        .collect()
}

#[test]
fn a_short_note_is_one_page_and_a_long_one_is_several() {
    assert_eq!(pages_of(&deck_with("One line of notes.")).len(), 1);
    let many = pages_of(&deck_with(&long_note()));
    assert!(many.len() > 1, "{} pages for a long note", many.len());
}

/// Every character of the note appears on exactly one page, in order: a
/// page carrying text it does not show would hand a reader the note again,
/// and a page dropping text would lose it with nothing to say so.
#[test]
fn a_note_is_dealt_out_once_over_its_pages_and_nothing_is_lost() {
    let note = long_note();
    let pages = pages_of(&deck_with(&note));
    assert!(pages.len() > 1);
    let want: String = note.chars().filter(|c| !c.is_whitespace()).collect();
    let mut read = String::new();
    for page in &pages {
        let inked = inked(page);
        read.push_str(
            inked
                .strip_prefix('1')
                .expect("every page opens with the slide's number"),
        );
    }
    assert_eq!(read, want);
}

#[test]
fn every_page_carries_the_slides_own_number() {
    let mut deck = deck_with(&long_note());
    deck.presentation.first_slide_num = Some(42);
    let pages = pages_of(&deck);
    assert!(pages.len() > 1);
    for page in &pages {
        assert_eq!(
            runs(page)[0].1.text(),
            "42",
            "the number names the slide, not the page"
        );
    }
}

#[test]
fn an_empty_note_is_one_page_carrying_its_number_and_nothing_else() {
    for deck in [
        deck_with(""),
        deck_with("   "),
        deck(&master_shapes(), "", None),
    ] {
        let pages = pages_of(&deck);
        assert_eq!(pages.len(), 1);
        let texts: Vec<&str> = runs(&pages[0]).into_iter().map(|(_, r)| r.text()).collect();
        assert_eq!(texts, ["1"]);
        assert!(keys(&pages[0]).iter().any(|k| k.ends_with("/rule")));
    }
}

/// A page is the notes page's size, PowerPoint's 7.5 by 10 in where the
/// deck states none.
#[test]
fn a_page_is_the_notes_pages_size() {
    let mut deck = deck_with("A note.");
    let bounds = |deck: &Deck| pages_of(deck)[0].list.bounds();
    assert_eq!((bounds(&deck).width, bounds(&deck).height), (720.0, 960.0));
    deck.presentation.notes_sz = Some(Box::new(a::PositiveSize2D {
        cx: Some(Emu(914_400 * 5)),
        cy: Some(Emu(914_400 * 8)),
        ..a::PositiveSize2D::default()
    }));
    assert_eq!((bounds(&deck).width, bounds(&deck).height), (480.0, 768.0));
    deck.presentation.notes_sz = None;
    assert_eq!((bounds(&deck).width, bounds(&deck).height), (720.0, 960.0));
}

#[test]
fn the_same_note_twice_renders_the_same_pages() {
    let deck = deck_with(&long_note());
    let lists = |pages: Vec<Rendered>| pages.into_iter().map(|p| p.list).collect::<Vec<_>>();
    assert_eq!(lists(pages_of(&deck)), lists(pages_of(&deck)));
}

/// Without fonts the page carries its rule and reports its words.
#[test]
fn without_fonts_the_words_are_reported() {
    let pages = render_notes_text(
        &deck_with("A note."),
        0,
        &arial(),
        &RenderOptions::default(),
    )
    .expect("a page");
    assert_eq!(pages.len(), 1);
    assert!(runs(&pages[0]).is_empty());
    assert!(!pages[0].not_drawn.is_empty());
}

/// The notes' text is every paragraph of the page's shapes but the slide
/// number's, empty paragraphs left out, joined by line feeds and trimmed.
#[test]
fn the_notes_text_leaves_out_the_slide_number_and_empty_paragraphs() {
    let deck = deck_with(" first\n\nsecond ");
    let notes = &deck.slides[0].notes.as_ref().expect("notes").notes;
    assert_eq!(notes_text(notes).as_deref(), Some("first\nsecond"));
    let empty = deck_with("");
    assert_eq!(
        notes_text(&empty.slides[0].notes.as_ref().expect("notes").notes),
        None
    );
}
