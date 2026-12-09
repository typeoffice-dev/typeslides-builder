//! The notes text page: the note dealt out once over as many pages as it
//! needs, each carrying the slide's number.

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{DisplayList, Paint};
use typecore_ooxml::value::Emu;

use super::*;
use crate::notes::{
    NotesPaneOptions, NotesTextOptions, notes_text, render_notes_pane, render_notes_text,
};
use crate::slide::RenderOptions;
use crate::slide::drawer_tests::text::Fonts;
use typecore_render::boxes::text::SlideText;

/// The notes page of the fixture deck's slide holding `note` in its body,
/// with a slide number placeholder beside it.
fn deck_with(note: &str) -> Deck {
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

fn pages_of(deck: &Deck) -> Vec<Rendered> {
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
fn inked(page: &Rendered) -> String {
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

/// The notes pane at `width` px, set in Arial at 13 pt with a 12 px inset.
fn pane_of(deck: &Deck, width: f64) -> Rendered {
    let pane = NotesPaneOptions {
        width,
        inset: 12.0,
        font_size_pt: 13.0,
        font_family: Some("Arial".to_owned()),
        font_family_ea: None,
        colour: None,
    };
    render_notes_pane(deck, 0, &pane, &Fonts::new().options()).expect("the pane")
}

/// The pane's colour draws every word, whatever colour the run resolves to,
/// as PowerPoint's notes pane draws its text in the pane's text colour.
#[test]
fn the_notes_pane_draws_its_words_in_the_pane_colour() {
    let deck = deck_with("Revenue fell in the north.");
    let white = ResolvedColor::new(Rgb::new(255, 255, 255), 1.0);
    let pane = NotesPaneOptions {
        width: 900.0,
        inset: 12.0,
        font_size_pt: 13.0,
        font_family: Some("Arial".to_owned()),
        font_family_ea: None,
        colour: Some(white),
    };
    let rendered = render_notes_pane(&deck, 0, &pane, &Fonts::new().options()).expect("the pane");
    let fills = text_fills(&rendered.list);
    assert!(!fills.is_empty(), "the words are drawn");
    assert!(fills.iter().all(|c| *c == white), "{fills:?}");
    let plain = text_fills(&pane_of(&deck, 900.0).list);
    assert!(plain.iter().all(|c| *c != white), "{plain:?}");
}

/// A note searched in the pane finds every occurrence with the boxes the
/// pane draws it in and the excerpt a list of results shows, as a slide's
/// words are found.
#[test]
fn the_notes_pane_finds_a_query_with_its_boxes_and_its_excerpt() {
    let deck = deck_with("Revenue fell in the north.\nCosts fell faster than revenue did.");
    let wide = pane_of(&deck, 900.0);
    let hits = SlideText::new(&wide.list, &wide.text).search("fell");
    assert_eq!(hits.len(), 2, "{hits:?}");
    let key = format!("notes:{}/text", deck.slides[0].key);
    for hit in &hits {
        assert_eq!(hit.key, key);
        assert_eq!(hit.boxes.len(), 1, "{hit:?}");
        let b = hit.boxes[0];
        assert!(b.x >= 12.0 && b.y >= 0.0, "{b:?}");
        assert!(
            b.x + b.width <= wide.list.bounds().width
                && b.y + b.height <= wide.list.bounds().height,
            "{b:?} is outside the pane"
        );
    }
    assert_eq!(hits[0].excerpt.before, "Revenue ");
    assert_eq!(hits[0].excerpt.matched, "fell");
    assert!(hits[1].boxes[0].y > hits[0].boxes[0].y, "{hits:?}");
}

/// The pane wraps the note at its width and grows with the lines it takes,
/// finding the same occurrences at every width.
#[test]
fn the_notes_pane_wraps_at_its_width_and_is_as_tall_as_its_lines() {
    let deck = deck_with(&long_note());
    let wide = pane_of(&deck, 900.0);
    let narrow = pane_of(&deck, 300.0);
    assert_eq!(narrow.list.bounds().width, 300.0);
    assert!(
        narrow.list.bounds().height > wide.list.bounds().height * 2.0,
        "{} against {}",
        narrow.list.bounds().height,
        wide.list.bounds().height
    );
    let found = |r: &Rendered| {
        SlideText::new(&r.list, &r.text)
            .search("sentence")
            .into_iter()
            .map(|h| h.excerpt.matched)
            .collect::<Vec<_>>()
    };
    assert_eq!(found(&wide).len(), 90);
    assert_eq!(found(&wide), found(&narrow));
    assert_eq!(inked(&wide), inked(&narrow));
}

/// A slide without notes gives an empty pane its insets tall.
#[test]
fn a_slide_without_notes_gives_an_empty_pane() {
    let pane = pane_of(&deck_with(""), 400.0);
    assert_eq!(pane.list.bounds().height, 24.0);
    assert!(pane.text.is_empty());
    assert!(runs(&pane).is_empty());
}

/// The solid colours the glyphs of `list` are filled with, in order.
fn text_fills(list: &DisplayList) -> Vec<ResolvedColor> {
    fn walk(items: &[Item], out: &mut Vec<ResolvedColor>) {
        for item in items {
            match item {
                Item::Glyphs(run) => {
                    if let Some(Paint::Solid(c)) = run.fill.as_ref().map(|f| &f.paint) {
                        out.push(*c);
                    }
                }
                Item::Group(group) => walk(&group.items, out),
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    walk(&list.items, &mut out);
    out
}

/// A line break of the notes stays one: the notes text holds it as `\u{b}`,
/// the pane breaks the line there, and a search does not run across it.
#[test]
fn a_line_break_in_the_notes_breaks_the_panes_line_and_stops_a_search() {
    let br =
        r#"</a:t></a:r><a:br/><a:r><a:rPr lang="en-US"><a:latin typeface="Arial"/></a:rPr><a:t>"#;
    let deck = deck_with(&format!("first al{br}pha second"));
    let notes = &deck.slides[0].notes.as_ref().expect("notes").notes;
    assert_eq!(
        notes_text(notes).as_deref(),
        Some("first al\u{b}pha second")
    );
    let pane = pane_of(&deck, 900.0);
    let text = SlideText::new(&pane.list, &pane.text);
    assert!(text.search("alpha").is_empty());
    let al = text.search("first al");
    let pha = text.search("pha second");
    assert_eq!((al.len(), pha.len()), (1, 1));
    assert!(
        pha[0].boxes[0].y > al[0].boxes[0].y,
        "the words after the break stand on the next line: {al:?} {pha:?}"
    );
    // A page of the notes text draws its number and every word, the break none.
    let pages = pages_of(&deck);
    assert_eq!(inked(&pages[0]), "1firstalphasecond");
}
