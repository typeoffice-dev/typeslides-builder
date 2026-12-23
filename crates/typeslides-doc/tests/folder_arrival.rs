//! A font arriving in, or leaving, the deck folder's `fonts/` lays out again only the slides
//! whose text asked for a family the font carries, and every build equals the full build of
//! the same files.

use crate::common;

use std::sync::Arc;

use common::plan_deck::{
    FACE, IN_ANOTHER_FACE, IN_HANGUL, IN_THE_FACE, changed, quarterly, with_cover, with_plan,
    with_summary,
};
use typecore_doc::Built;
use typecore_doc::DocError;
use typecore_doc::Files;
use typecore_font::AppFonts;
use typeslides_doc::{DeckModel, ENTRY, Memo, build};

/// How many times a font arrives and leaves.
const K: usize = 8;

/// The memoized build and the full build of `files` are the same deck.
fn assert_same(memo: &Result<Built, DocError>, files: &Files, fonts: &Arc<AppFonts>) {
    let full = build(files, ENTRY, Some(fonts)).expect("the full build");
    assert!(
        memo.as_ref().expect("the memoized build") == &full,
        "the builds differ"
    );
}

/// A font entering `fonts/` lays out again the one slide that asked for its family and takes
/// the layout of every other slide from the build before.
#[test]
fn an_arriving_font_lays_out_again_only_the_slide_that_asked_for_its_family() {
    let fonts = common::app_fonts();
    let mut files = with_summary(with_plan("// plan", IN_THE_FACE), IN_ANOTHER_FACE);
    let mut memo = Memo::default();
    let before = memo
        .build(&files, ENTRY, Some(&fonts), &typecore_doc::Changed::All)
        .unwrap();
    let work = memo.work();
    let slides_work = common::slides_work(&memo);
    // The slides the plan lays out: the two that hold a text box sized by its words.
    let planned = work.parts.parts_laid_out;
    assert_eq!(planned, 2);

    files.insert(FACE.into(), common::test_face());
    let after = memo.build(&files, ENTRY, Some(&fonts), &changed(&[FACE]));
    assert_same(&after, &files, &fonts);
    assert!(
        after.as_ref().unwrap() != &before,
        "the arrived face measures the words otherwise"
    );
    let now = memo.work();
    let slides_now = common::slides_work(&memo);
    assert_eq!(
        (
            now.parts.parts_laid_out - work.parts.parts_laid_out,
            slides_now.slides_layout_reused - slides_work.slides_layout_reused
        ),
        (1, planned - 1),
        "only the slide whose text names the family is laid out again"
    );
}

/// The font arriving and leaving K times costs one slide's layout each time and holds no more
/// than the one face.
#[test]
fn a_font_arriving_and_leaving_k_times_costs_one_slide_each_and_holds_one_face() {
    let fonts = common::app_fonts();
    let mut files = with_summary(with_plan("// plan", IN_THE_FACE), IN_ANOTHER_FACE);
    let mut memo = Memo::default();
    let first = memo
        .build(&files, ENTRY, Some(&fonts), &typecore_doc::Changed::All)
        .unwrap();
    let planned = memo.work().parts.parts_laid_out;
    let first_model = DeckModel::of(&first);
    assert_eq!(planned, 2, "{:?}", first_model.deck.slides.len());
    let mut held = Vec::new();
    for i in 0..K {
        let work = memo.work();
        let slides_work = common::slides_work(&memo);
        if i % 2 == 0 {
            files.insert(FACE.into(), common::test_face());
        } else {
            files.remove(FACE);
        }
        let built = memo.build(&files, ENTRY, Some(&fonts), &changed(&[FACE]));
        assert_same(&built, &files, &fonts);
        let now = memo.work();
        let slides_now = common::slides_work(&memo);
        assert_eq!(
            (
                now.parts.parts_laid_out - work.parts.parts_laid_out,
                slides_now.slides_layout_reused - slides_work.slides_layout_reused
            ),
            (1, planned - 1),
            "arrival {i}"
        );
        held.push((memo.held_faces(), memo.held_slides(), memo.held_layouts()));
    }
    assert!(
        (2..K).all(|i| held[i] == held[i - 2]),
        "what the memo holds grows with repetition: {held:?}"
    );
    assert_eq!(held[0].0, 1, "the arrived font is the one face held");
    assert_eq!(held[1].0, 0, "the font that left is let go");
}

/// A text that looks for a glyph its own face lacks reads every face of the deck's folder:
/// a font arriving there lays out again the slide that made the lookup, whatever family the
/// font carries, and not the slide whose text its own face covers.
#[test]
fn an_arriving_font_lays_out_again_the_slide_that_looked_for_a_glyph_in_the_decks_faces() {
    let fonts = common::app_fonts();
    let mut files = with_cover(with_summary(quarterly(), IN_ANOTHER_FACE), IN_HANGUL);
    let mut memo = Memo::default();
    let before = memo
        .build(&files, ENTRY, Some(&fonts), &typecore_doc::Changed::All)
        .unwrap();
    let work = memo.work();
    let slides_work = common::slides_work(&memo);
    assert_eq!(work.parts.parts_laid_out, 2);

    files.insert(
        "fonts/TypecoreTest-FallbackC.otf".into(),
        common::fixture_face("TypecoreTest-FallbackC.otf"),
    );
    let after = memo.build(
        &files,
        ENTRY,
        Some(&fonts),
        &changed(&["fonts/TypecoreTest-FallbackC.otf"]),
    );
    assert_same(&after, &files, &fonts);
    assert!(
        after.as_ref().unwrap() != &before,
        "the arrived face draws the Hangul the family lacks"
    );
    let now = memo.work();
    let slides_now = common::slides_work(&memo);
    assert_eq!(
        (
            now.parts.parts_laid_out - work.parts.parts_laid_out,
            slides_now.slides_layout_reused - slides_work.slides_layout_reused
        ),
        (1, 1),
        "only the slide that looked for a glyph in the deck's faces is laid out again"
    );
}
