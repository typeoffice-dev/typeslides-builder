//! Pattern application on a real deck (`docs/design/deck-inputs.md`, 「패턴 적용」): the
//! quarterly deck's results slide, a title over two paragraphs, reads as its units, the
//! library's slide patterns that take them come back placed on the deck's layouts, and the
//! best one's mapping fills the slide into a call the deck builds.

use crate::common;

use std::path::Path;
use typeslides_lang::SLIDES_LANG;

use typecore_doc::Files;
use typecore_lang::ast::lower;
use typeslides_doc::{DeckModel, ENTRY, read_folder};
use typeslides_lang::{
    FillRequest, UnitKind, built, describe_deck, pattern_candidates, pattern_fill, run,
    slide_content_units,
};
use typeslides_registry::Registry;
use typeslides_registry::contract::Level;

fn quarterly() -> Files {
    read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
        .expect("the quarterly deck reads")
}

#[test]
fn the_library_slide_patterns_take_the_results_slide_and_the_best_fills_it() {
    let files = quarterly();
    let (deck, tree) = built(run(&files, ENTRY, None)).expect("the deck builds");
    // The slide's element path, as the build recorded it.
    let index = DeckModel::of(&deck)
        .deck
        .slides
        .iter()
        .position(|s| s.key == "results")
        .expect("the results slide");
    let slide = deck.sites.units[index]
        .element
        .as_ref()
        .expect("the slide's element")
        .path
        .to_string();
    let units = slide_content_units(&files, &tree, &slide).expect("the units");
    let kinds: Vec<UnitKind> = units.iter().map(|u| u.kind).collect();
    assert_eq!(
        kinds,
        [UnitKind::Title, UnitKind::TextItem, UnitKind::TextItem],
        "{units:#?}"
    );

    let registry = Registry::shared();
    let context = describe_deck(&deck, &tree, &files, None);
    let found = pattern_candidates(registry, &files, &deck, &tree, &context, &slide)
        .expect("the candidates");
    assert!(
        !found.is_empty(),
        "the library's slide patterns take the slide"
    );
    for c in &found {
        let contract = registry.contract(&c.pattern).expect("a library contract");
        assert_eq!(contract.level, Level::Slide, "{c:#?}");
    }
    let best = &found[0];
    assert_eq!(best.moved, units.len(), "{found:#?}");
    assert!(
        best.layout.is_some(),
        "placed on a layout of the deck: {best:#?}"
    );
    // The patterns a required role of which nothing on the slide fills are left out.
    assert!(
        found
            .iter()
            .all(|c| c.pattern != "QuoteSlide" && c.pattern != "ChartCommentary"),
        "{found:#?}"
    );

    let fill = pattern_fill(
        registry,
        &files,
        &deck,
        &tree,
        &FillRequest {
            slide: slide.clone(),
            pattern: best.pattern.clone(),
            design: Some(best.design.clone()),
            units: best.mapping.clone(),
        },
    )
    .expect("the best candidate's mapping fills the slide");
    assert_eq!(Some(&fill.layout), best.layout.as_ref());
    let edits = lower(&SLIDES_LANG, &files, Some(&tree), &fill.edits).expect("the edits lower");
    let after = common::applied(&files, &edits);
    built(run(&after, ENTRY, None)).expect("the filled deck builds");
}
