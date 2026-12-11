//! A slide's notes are related after every relationship the slide's own XML names, so adding
//! or taking out the notes renumbers none of them: the slide part is written byte for byte the
//! same with and without notes.

use std::path::Path;
use std::sync::Arc;

use typecore_package::package_parts;
use typeslides_model::deck::{Deck, Notes};
use typeslides_pptx::{assemble, disassemble, read};

/// The deck has a modern comment list on its first slide, which the slide's XML names by its
/// relationship identifier, and no notes.
const DECK: &str = "../../testing/corpus/decks/powerpoint/comments-modern.pptx";
/// A deck whose notes master the first deck takes when its slide gains notes.
const NOTES_DECK: &str = "../../testing/corpus/decks/poi/prProps.pptx";

fn deck(path: &str) -> Deck {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(path);
    disassemble(&read(&std::fs::read(path).unwrap()).unwrap())
        .unwrap()
        .deck
}

/// The bytes of the part `name` in the package written from `deck`.
fn part(deck: &Deck, name: &str) -> Vec<u8> {
    let parts = package_parts(&assemble(deck).expect("the deck assembles"));
    parts
        .get(name)
        .unwrap_or_else(|| panic!("the package holds {name}"))
        .clone()
}

#[test]
fn a_slide_naming_its_comment_list_is_written_the_same_with_and_without_notes() {
    let mut deck = deck(DECK);
    assert!(
        !deck.slides[0].comments.is_empty(),
        "the slide has comments"
    );
    assert!(deck.slides[0].notes.is_none(), "the slide has no notes");
    let without = part(&deck, "ppt/slides/slide1.xml");
    // A notes page needs a notes master, which the deck lacks.
    deck.notes_master = self::deck(NOTES_DECK).notes_master;
    assert!(
        deck.notes_master.is_some(),
        "the notes deck has a notes master"
    );
    Arc::make_mut(&mut deck.slides[0]).notes = Some(Notes::default());
    let with = part(&deck, "ppt/slides/slide1.xml");
    assert_eq!(
        String::from_utf8_lossy(&with),
        String::from_utf8_lossy(&without)
    );
}
