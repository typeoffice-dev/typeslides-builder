//! A layout reports the faces its text was measured in instead of the ones the deck
//! names, so a caller can tell a deck measured in its own faces from one measured in
//! fallbacks.

use crate::common;

use common::{eot, files, font_deck, lay_out_in_app_fonts, test_face};
use typecore_doc::Built;
use typecore_doc::Files;
use typecore_font::{FontStep, FontSubstitution};
use typeslides_doc::{DeckModel, lay_out};
use typeslides_registry::PRESENTATION_COMPONENTS;
use typeslides_registry::{Registry, build_deck};

/// The rows that ask for `family`.
fn rows<'a>(built: &'a Built, family: &str) -> Vec<&'a FontSubstitution> {
    let deck_model = DeckModel::of(built);
    deck_model
        .layout
        .substitutions
        .iter()
        .filter(|row| row.requested == family)
        .collect()
}

#[test]
fn a_family_nothing_supplies_is_reported_with_the_face_it_was_measured_in() {
    let built = lay_out_in_app_fonts(&font_deck("Nowhere Sans", None), &Files::new());
    let asked = rows(&built, "Nowhere Sans");
    let deck_model = DeckModel::of(&built);
    assert!(!asked.is_empty(), "{:?}", deck_model.layout.substitutions);
    for row in asked {
        assert!(row.step.is_substitution(), "{row:?}");
        assert_eq!(row.used.as_deref(), Some("Carlito"), "{row:?}");
    }
}

#[test]
fn calibri_is_reported_as_measured_in_carlito() {
    let built = lay_out_in_app_fonts(&font_deck("Calibri", None), &Files::new());
    assert_eq!(
        rows(&built, "Calibri"),
        vec![&FontSubstitution {
            requested: "Calibri".to_owned(),
            step: FontStep::Mapped,
            used: Some("Carlito".to_owned()),
            file: None,
        }]
    );
}

#[test]
fn a_family_the_deck_supplies_is_not_a_substitution() {
    let part = "fonts/brand.fntdata";
    let embedded = lay_out_in_app_fonts(
        &font_deck("Typecore Test", Some(part)),
        &files([(part, eot(&test_face()))]),
    );
    let in_folder = lay_out_in_app_fonts(
        &font_deck("Typecore Test", None),
        &files([("fonts/TypecoreTest-Regular.ttf", test_face())]),
    );
    let neither = lay_out_in_app_fonts(&font_deck("Typecore Test", None), &Files::new());
    assert!(rows(&embedded, "Typecore Test").is_empty());
    assert!(rows(&in_folder, "Typecore Test").is_empty());
    assert!(
        !rows(&neither, "Typecore Test").is_empty(),
        "the same family is a substitution where nothing supplies it"
    );
}

#[test]
fn a_family_the_app_font_set_has_is_not_a_substitution() {
    let built = lay_out_in_app_fonts(&font_deck("Carlito", None), &Files::new());
    let deck_model = DeckModel::of(&built);
    assert!(
        rows(&built, "Carlito").is_empty(),
        "{:?}",
        deck_model.layout.substitutions
    );
}

#[test]
fn a_layout_by_estimate_asks_for_no_family() {
    let root = font_deck("Calibri", None);
    let files = Files::new();
    let built = build_deck(&Registry::new(&PRESENTATION_COMPONENTS), &root, &files)
        .unwrap_or_else(|f| panic!("{f:?}"));
    let estimated = lay_out(built, &files, None).unwrap_or_else(|e| panic!("{e}"));
    let estimated_model = DeckModel::of(&estimated);
    assert!(estimated_model.layout.estimated);
    assert!(estimated_model.layout.substitutions.is_empty());
}
