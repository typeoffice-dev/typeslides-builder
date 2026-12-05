//! The `tsx-deck` hash covers the deck model a build made and nothing derived from it.

use std::path::Path;

use typeslides_consistency::tsx_deck_hash;
use typeslides_doc::{ENTRY, evaluate, read_folder};
use typeslides_registry::PRESENTATION_COMPONENTS;
use typeslides_registry::{Built, Registry, build_deck};

fn built() -> Built {
    let files =
        read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
            .expect("the quarterly deck reads");
    let tree = evaluate(&files, ENTRY).expect("the deck evaluates").root;
    build_deck(&Registry::new(&PRESENTATION_COMPONENTS), &tree, &files).expect("the deck builds")
}

#[test]
fn derived_structures_do_not_move_the_hash() {
    let a = built();
    let mut b = a.clone();
    b.sites = Default::default();
    b.diagnostics.clear();
    assert_ne!(
        format!("{:?}", a.sites),
        format!("{:?}", b.sites),
        "the sites differ"
    );
    assert_eq!(tsx_deck_hash(&a), tsx_deck_hash(&b));
}

#[test]
fn a_model_change_moves_the_hash() {
    let a = built();
    let mut b = a.clone();
    assert!(!b.deck.slides.is_empty());
    b.deck.slides.pop();
    assert_ne!(tsx_deck_hash(&a), tsx_deck_hash(&b));
}
