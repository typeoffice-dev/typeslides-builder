//! A build an owner follows reports its step and counts its slides, one count a slide, and the
//! builds after it, once the owner takes the progress back, report nothing and do the same work.

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

use typecore_doc::Changed;
use typecore_doc::Files;
use typeslides_doc::{BuildPhase, BuildProgress, DeckModel, ENTRY, Memo, read_folder};

fn deck() -> Files {
    read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
        .expect("the deck reads")
}

#[test]
fn a_followed_build_counts_its_slides_and_the_next_builds_report_nothing() {
    let files = deck();
    let progress = Arc::new(BuildProgress::default());
    let mut followed = Memo::default();
    followed.set_progress(Some(Arc::clone(&progress)));
    let built = followed
        .build(&files, ENTRY, None, &Changed::All)
        .expect("the deck builds");
    let deck_model = DeckModel::of(&built);
    let slides = deck_model.deck.slides.len();
    assert!(slides > 1);
    assert_eq!(progress.parts(), (slides, slides), "one count a slide");
    assert_eq!(progress.phase(), BuildPhase::Idle, "finished");
    followed.set_progress(None);

    let mut plain = Memo::default();
    plain.build(&files, ENTRY, None, &Changed::All).unwrap();
    assert_eq!(followed.work(), plain.work(), "following adds no work");
    for _ in 0..3 {
        let changed = Changed::Files(BTreeSet::from([ENTRY.to_string()]));
        let a = followed.build(&files, ENTRY, None, &changed).unwrap();
        let b = plain.build(&files, ENTRY, None, &changed).unwrap();
        assert!(a == b);
    }
    assert_eq!(followed.work(), plain.work(), "an edit's work is unchanged");
    assert_eq!(progress.parts(), (slides, slides), "edits report nothing");
}
