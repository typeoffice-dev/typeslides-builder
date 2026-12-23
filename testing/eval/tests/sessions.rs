//! The committed sessions (`testing/eval/sessions`) replayed through `apply_edit`: the same
//! kept and refused edits as recorded and a last deck with no mistake the starting deck did not
//! have; and every state they pass through built incrementally equals the full build. The
//! states of a session differ in modules only, and the memo finds a changed module by its
//! hash whatever it is told, so a deck whose picture alone changes carries the proof that the
//! memo rebuilds what the telling names. The starting decks keep their slides in a section, so
//! each slide is one expansion the registry takes from the build before, and the counters of
//! a replay show an edit expanding the slide it changes and taking the others.

use crate::common;

use std::collections::BTreeSet;

use common::app_fonts;
use typecore_doc::Changed;
use typecore_doc::Files;
use typecore_lang::Edits;
use typecore_registry::Child;
use typeslides_doc::{ENTRY, Memo, SlidesMemo, SlidesWork, build};
use typeslides_eval::mistakes::starting_deck;
use typeslides_eval::session::{
    incremental_against_full, replay, replay_work, sessions, states_incremental_against_full,
    truthfully,
};
use typeslides_lang::run;

/// The work the presentation's own step of `memo` did so far.
fn slides_work(memo: &Memo) -> SlidesWork {
    memo.part_memo::<SlidesMemo>()
        .expect("the memo keeps the presentation's step")
        .work()
}

#[test]
fn every_session_replays_as_recorded() {
    let fonts = app_fonts();
    let all = sessions().expect("the sessions read");
    assert!(!all.is_empty(), "no session to replay");
    for (name, session) in &all {
        let departures = replay(session, Some(&fonts)).expect("the session replays");
        assert!(departures.is_empty(), "{name}: {departures:#?}");
    }
}

#[test]
fn every_state_of_every_session_builds_incrementally_as_in_full() {
    let fonts = app_fonts();
    for (name, session) in &sessions().expect("the sessions read") {
        let divergences = incremental_against_full(session, Some(&fonts)).expect("it builds");
        assert!(divergences.is_empty(), "{name}: {divergences:#?}");
    }
}

/// A one-pixel red PNG.
const RED: &[u8] = &[
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x02, 0x00, 0x00, 0x00, 0x90, 0x77, 0x53,
    0xde, 0x00, 0x00, 0x00, 0x0c, 0x49, 0x44, 0x41, 0x54, 0x78, 0xda, 0x63, 0x38, 0x21, 0x27, 0x07,
    0x00, 0x02, 0xb6, 0x01, 0x05, 0x0a, 0x5b, 0xa6, 0x06, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4e,
    0x44, 0xae, 0x42, 0x60, 0x82,
];

/// A one-pixel blue PNG.
const BLUE: &[u8] = &[
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x02, 0x00, 0x00, 0x00, 0x90, 0x77, 0x53,
    0xde, 0x00, 0x00, 0x00, 0x0c, 0x49, 0x44, 0x41, 0x54, 0x78, 0xda, 0x63, 0x90, 0x93, 0x3b, 0x01,
    0x00, 0x01, 0x62, 0x01, 0x05, 0x2f, 0xe6, 0x70, 0x8d, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4e,
    0x44, 0xae, 0x42, 0x60, 0x82,
];

const PICTURE: &str = "      <Picture key=\"photo\" frame={{ x: \"2cm\", y: \"14cm\", width: \"8cm\", height: \"2cm\" }} src=\"media/photo.png\" />\n";

/// The `new` deck, then the deck with its cover showing `media/photo.png` as a red picture,
/// then the same modules with the picture replaced by a blue one, then the cover without the
/// picture: the second step changes a file that is no module, and no other.
fn picture_states() -> Vec<Files> {
    let start = starting_deck("new").expect("the new deck reads");
    let cover = String::from_utf8(start["slides/cover.tsx"].clone()).expect("the cover is text");
    let with_picture = cover
        .replacen(
            "import { CenteredTitle, Slide, Subtitle }",
            "import { CenteredTitle, Picture, Slide, Subtitle }",
            1,
        )
        .replacen("    </Slide>", &format!("{PICTURE}    </Slide>"), 1);
    assert_ne!(with_picture, cover, "the cover takes the picture");
    let mut shown = start.clone();
    shown.insert("slides/cover.tsx".into(), with_picture.into_bytes());
    shown.insert("media/photo.png".into(), RED.to_vec());
    let mut replaced = shown.clone();
    replaced.insert("media/photo.png".into(), BLUE.to_vec());
    let mut removed = replaced.clone();
    removed.insert("slides/cover.tsx".into(), cover.into_bytes());
    vec![start, shown, replaced, removed]
}

#[test]
fn a_picture_replaced_alone_builds_incrementally_as_in_full() {
    let fonts = app_fonts();
    let states = picture_states();
    let changed = truthfully(&states[1], &states[2]);
    assert_eq!(
        changed,
        Changed::Files(BTreeSet::from(["media/photo.png".to_string()])),
        "the step changes the picture and no module"
    );
    let divergences = states_incremental_against_full(&states, Some(&fonts), &truthfully);
    assert!(divergences.is_empty(), "{divergences:#?}");
}

/// Telling the analyser nothing changed stands for a memo that reuses what it must rebuild.
/// A changed module is found by its hash whatever the telling, so only a state that changes
/// no module can show it: the picture is a file the memo knows changed only when told.
#[test]
fn an_analyser_told_nothing_changed_is_caught_when_only_a_picture_changed() {
    let fonts = app_fonts();
    let told_nothing = |_: &Files, _: &Files| Changed::Files(BTreeSet::new());
    let divergences =
        states_incremental_against_full(&picture_states(), Some(&fonts), &told_nothing);
    assert!(
        divergences.contains(&(2, "model")),
        "the replaced picture is stale in the model of state 2: {divergences:#?}"
    );
}

/// A slide stands under a section for the registry to keep its expansion: only the
/// grandchildren of the root are kept, and a slide directly under the `Presentation` is not
/// one, so its library calls are expanded again by every build.
#[test]
fn the_slides_of_the_starting_decks_stand_in_a_section() {
    for deck in ["new", "standard"] {
        let files = starting_deck(deck).expect("the deck reads");
        let tree = run(&files, ENTRY, None).tree.expect("the deck evaluates");
        let mut in_sections = 0;
        for child in &tree.children {
            let Child::Node(node) = child else { continue };
            assert_ne!(
                node.component, "Slide",
                "{deck}: a slide stands outside a section"
            );
            if node.component == "Section" {
                in_sections += node
                    .children
                    .iter()
                    .filter(|c| matches!(c, Child::Node(n) if n.component == "Slide"))
                    .count();
            }
        }
        assert!(in_sections > 0, "{deck}: no slide stands in a section");
    }
}

/// A line written on top of `deck.tsx` (a comment, as the import of an added slide is) moves
/// every call under it: the build takes every expansion of the starting deck where it stands
/// now, expands none, and equals the full build.
#[test]
fn a_line_on_top_of_the_entry_moves_every_expansion_and_expands_none() {
    let fonts = app_fonts();
    let mut files = starting_deck("new").expect("the starting deck reads");
    let mut memo = Memo::default();
    memo.build(&files, ENTRY, Some(&fonts), &Changed::All)
        .expect("the starting deck builds");
    let before = slides_work(&memo);
    let units = before.subtrees_expanded;
    assert!(units > 1, "the starting deck has units: {units}");
    let text = String::from_utf8(files[ENTRY].clone()).expect("the entry is text");
    files.insert(ENTRY.into(), format!("// The deck.\n{text}").into_bytes());
    let kept = memo
        .build(
            &files,
            ENTRY,
            Some(&fonts),
            &truthfully(&starting_deck("new").unwrap(), &files),
        )
        .expect("the deck builds");
    let full = build(&files, ENTRY, Some(&fonts)).expect("the deck builds in full");
    assert!(kept == full, "the memoized build equals the full build");
    let after = slides_work(&memo);
    assert_eq!(
        (
            after.subtrees_expanded - before.subtrees_expanded,
            after.subtrees_reused - before.subtrees_reused,
            after.subtrees_moved - before.subtrees_moved,
        ),
        (0, units, units)
    );
}

/// What one edit of a session does through the registry. The first step adds a slide module
/// to the deck, as a run adds its slide; it writes a line of `deck.tsx` above every call
/// that follows, which moves the position of every node the registry holds, so every
/// expansion of the starting deck is taken where it stands now and the added slide is the
/// one expanded. Each later step that leaves `deck.tsx` alone changes one slide: every build
/// expands that slide and takes the expansion of every other grandchild of the root (the
/// master's shapes and layouts, the slides it leaves).
#[test]
fn an_edit_of_a_session_expands_the_slide_it_changes_and_takes_the_other_expansions() {
    let fonts = app_fonts();
    for (name, session) in &sessions().expect("the sessions read") {
        let first = &session.steps[0];
        assert!(
            first.accepted && first.creates.len() == 1,
            "{name}: a session starts with the step that adds its slide"
        );
        let work = replay_work(session, Some(&fonts)).expect("the session replays");
        // The grandchildren of the starting deck's root, and the slide the first step adds.
        let units = work[0].1.subtrees_expanded + 1;
        let ((before, slides_before), (after, slides_after)) = (work[0], work[1]);
        assert_eq!(
            (
                after.builds - before.builds,
                slides_after.subtrees_expanded - slides_before.subtrees_expanded,
                slides_after.subtrees_reused - slides_before.subtrees_reused,
                slides_after.subtrees_moved - slides_before.subtrees_moved,
            ),
            (1, 1, units - 1, units - 1),
            "{name}: the step that adds the slide expands it alone and moves every other"
        );
        let mut measured = 0;
        for (i, step) in session.steps.iter().enumerate().skip(1) {
            let ((before, slides_before), (after, slides_after)) = (work[i], work[i + 1]);
            let builds = after.builds - before.builds;
            let edits_entry = match &step.request.edits {
                Edits::Source(edits) => edits.iter().any(|e| e.file == ENTRY),
                Edits::Ast(_) => true,
            };
            if builds == 0 || edits_entry {
                continue;
            }
            measured += 1;
            assert_eq!(
                slides_after.subtrees_expanded - slides_before.subtrees_expanded,
                builds,
                "{name}, step {i}: each build expands the one slide the step changes"
            );
            assert_eq!(
                slides_after.subtrees_reused - slides_before.subtrees_reused,
                builds * (units - 1),
                "{name}, step {i}: each build takes every other expansion from the build before"
            );
        }
        assert!(measured > 0, "{name}: no step measured");
    }
}
