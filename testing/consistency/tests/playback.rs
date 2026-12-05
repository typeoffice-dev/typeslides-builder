//! The playback stages: which positions of a show are hashed, and that the hashes repeat.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use typeslides_consistency::playback::{Position, has_playback, positions};
use typeslides_model::deck::Deck;

fn deck_path(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(name)
}

fn read(path: &Path) -> (Vec<u8>, Deck) {
    let bytes = std::fs::read(path).expect("the deck reads");
    let package = typeslides_pptx::read(&bytes).expect("a package");
    let deck = typeslides_pptx::disassemble(&package)
        .expect("a deck")
        .deck;
    (bytes, deck)
}

fn stages(bytes: &[u8]) -> BTreeMap<String, String> {
    typeslides_consistency::hashes(bytes, None)
        .into_iter()
        .collect()
}

#[test]
fn every_step_and_every_transition_of_the_authoring_deck_is_a_position() {
    let (_, deck) = read(&deck_path("vrt/cases/playback-authoring/deck.pptx"));
    let all = positions(&deck).expect("the positions read");
    // Slide 1 fades a box in on its second click, over a second.
    for t in [0, 500, 1000] {
        assert!(
            all.contains(&Position::Step {
                slide: 0,
                step: 2,
                t
            }),
            "step 2 at {t}"
        );
    }
    // Slide 2 is entered by a one-second transition; the first slide has none to draw.
    for t in [0, 250, 500, 750, 1000] {
        assert!(
            all.contains(&Position::Change { slide: 1, t }),
            "change at {t}"
        );
    }
    assert!(
        all.iter()
            .all(|p| !matches!(p, Position::Change { slide: 0, .. }))
    );
    // Slide 21 is a cut: it takes no time, so one position.
    let cut: Vec<_> = all
        .iter()
        .filter(|p| matches!(p, Position::Change { slide: 20, .. }))
        .collect();
    assert_eq!(cut, [&Position::Change { slide: 20, t: 0 }]);
}

#[test]
fn a_deck_without_timing_or_transitions_has_no_playback_stage() {
    let path = deck_path("consistency/decks/auto-numbering.pptx");
    let (bytes, deck) = read(&path);
    assert!(!has_playback(&deck));
    assert!(
        stages(&bytes)
            .keys()
            .all(|stage| !stage.starts_with("playback"))
    );
}

#[test]
fn the_playback_stages_repeat_and_follow_the_deck() {
    let (filters, _) = read(&deck_path("vrt/cases/playback-filters/deck.pptx"));
    let first = stages(&filters);
    for stage in [
        "playback-display-list",
        "playback-raster",
        "playback-next-change",
    ] {
        assert!(first.contains_key(stage), "{stage}");
    }
    assert_eq!(
        first,
        stages(&filters),
        "a second run gives the same hashes"
    );
    let (authoring, _) = read(&deck_path("vrt/cases/playback-authoring/deck.pptx"));
    assert_ne!(
        first["playback-display-list"],
        stages(&authoring)["playback-display-list"]
    );
}
