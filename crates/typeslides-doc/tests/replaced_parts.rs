//! What a build replaces is not freed where the build before is dropped: the memo holds it until
//! its owner frees it between other work, a few parts at a time. A typed letter leaves as few
//! parts to free whatever the deck holds.

use crate::common;
use crate::edit_patched::{EDITED, changed, edit, first, many};

use std::sync::{Arc, Weak};

use typecore_doc::{Built, Changed, Files};
use typecore_font::AppFonts;
use typecore_registry::sites::ShapeSite;
use typeslides_doc::{DeckModel, ENTRY, Memo};
use typeslides_model::deck::Slide;

/// The module every slide but the middle one is a call of.
const PLAIN: &str = "slides/plain.tsx";

/// The slides of a build and the sites of their shapes, watched without holding them.
struct Watched {
    slides: Vec<Weak<Slide>>,
    sites: Vec<Weak<[ShapeSite]>>,
}

impl Watched {
    fn of(built: &Built) -> Self {
        let deck = &DeckModel::of(built).deck;
        Watched {
            slides: deck.slides.iter().map(Arc::downgrade).collect(),
            sites: built.sites.parts.units.iter().map(Arc::downgrade).collect(),
        }
    }

    /// How many of each are held by anyone.
    fn alive(&self) -> (usize, usize) {
        (
            self.slides.iter().filter(|s| s.strong_count() > 0).count(),
            self.sites.iter().filter(|s| s.strong_count() > 0).count(),
        )
    }
}

/// The build after an edit of `edited`, with the font set of the builds before: a layout is taken
/// again with the very set it was measured with alone.
fn built(memo: &mut Memo, files: &Files, fonts: &Arc<AppFonts>, edited: &str) -> Built {
    memo.build(files, ENTRY, Some(fonts), &changed(&[edited]))
        .expect("the edited deck builds")
}

/// A deck of 60 slides whose every slide but one an edit replaced, with the build before.
fn replaced(sections: bool, fonts: &Arc<AppFonts>) -> (Files, Memo, Built, Watched) {
    let mut files = many(60, sections);
    let mut memo = Memo::default();
    let before = memo
        .build(&files, ENTRY, Some(fonts), &Changed::All)
        .expect("the deck builds");
    let watched = Watched::of(&before);
    edit(&mut files, PLAIN, "<Title>Slide", "<Title>Page");
    built(&mut memo, &files, fonts, PLAIN);
    (files, memo, before, watched)
}

#[test]
fn an_edit_of_every_slide_is_freed_between_other_work() {
    let fonts = common::app_fonts();
    for sections in [false, true] {
        let (_, mut memo, before, watched) = replaced(sections, &fonts);
        // No build shows the tree a build was made of, so its elements are freed at once.
        while memo.free_replaced(8) > 0 {}
        // Whoever shows the build before keeps its parts, and frees none as it lets go of it.
        assert!(memo.held_replaced() >= 118, "sections {sections}");
        assert_eq!(watched.alive(), (60, 60), "sections {sections}");
        drop(before);
        assert_eq!(watched.alive(), (60, 60), "sections {sections}");
        assert_eq!(memo.free_replaced(8), 8, "sections {sections}");
        while memo.free_replaced(8) > 0 {}
        assert_eq!(memo.held_replaced(), 0, "sections {sections}");
        assert_eq!(watched.alive(), (1, 1), "sections {sections}");
    }
}

/// What the build before kept of its slides to take them again, the slide and what its element
/// expanded to, is freed after the build that takes nothing from it, beside the slide's element.
#[test]
fn what_the_build_before_kept_of_a_slide_is_freed_after_the_next_build() {
    let fonts = common::app_fonts();
    for sections in [false, true] {
        let (_, mut memo, before, watched) = replaced(sections, &fonts);
        // While the build before is shown, only what nobody shows is let go of: the elements of
        // its tree beside what was kept.
        let mut freed = 0;
        loop {
            match memo.free_replaced(8) {
                0 => break,
                some => freed += some,
            }
        }
        assert!(
            freed > 2 * 59,
            "{freed} parts were freed, sections {sections}"
        );
        assert_eq!(watched.alive(), (60, 60), "sections {sections}");
        drop(before);
    }
}

/// The builds that follow free a share each, so an owner that frees nothing itself holds only
/// what the last builds replaced.
#[test]
fn the_builds_that_follow_free_a_share_each() {
    let fonts = common::app_fonts();
    let (mut files, mut memo, before, watched) = replaced(true, &fonts);
    drop(before);
    let mut held = memo.held_replaced();
    assert!(held > 120, "{held} parts are held");
    let mut letters = 0;
    // The letters are typed in the middle slide, so the first of them replaces that one too.
    while watched.alive() != (0, 0) {
        edit(&mut files, EDITED, "One typed letter", "One typed letters");
        built(&mut memo, &files, &fonts, EDITED);
        assert!(memo.held_replaced() < held, "{held} parts were held");
        held = memo.held_replaced();
        letters += 1;
    }
    assert!((2..12).contains(&letters), "{letters} letters freed them");
}

#[test]
fn a_letter_leaves_as_many_parts_in_a_deck_five_times_larger() {
    let fonts = common::app_fonts();
    let left = [100, 500].map(|count| {
        let mut files = many(count, true);
        let mut memo = first(&files, &fonts);
        edit(&mut files, EDITED, "One typed letter", "One typed letters");
        built(&mut memo, &files, &fonts, EDITED);
        memo.held_replaced()
    });
    assert_eq!(left[0], left[1]);
    assert!(left[0] <= 8, "{} parts", left[0]);
}
