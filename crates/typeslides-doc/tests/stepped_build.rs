//! A build run in steps (`Memo::build_stepping`) makes what the build run at once makes, does
//! the same work, and reports its slides one step after another, so an owner running it between
//! frames shows the count moving.

use crate::common;

use std::collections::BTreeSet;
use std::path::Path;
use std::pin::pin;
use std::sync::Arc;

use typecore_doc::Built;
use typecore_doc::Changed;
use typecore_doc::DocError;
use typecore_doc::Files;
use typecore_font::AppFonts;
use typeslides_doc::steps::step;
use typeslides_doc::{BuildPhase, BuildProgress, DeckModel, ENTRY, Memo, build, read_folder};

fn quarterly() -> Files {
    read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
        .expect("the quarterly deck reads")
}

/// How many times a repeated edit is made.
const K: usize = 10;

/// `memo`'s build of `files` with `fonts` run a step at a time, with `between` called after
/// every step that did not end it; and how many steps it took.
fn stepped(
    memo: &mut Memo,
    files: &Files,
    fonts: &Arc<AppFonts>,
    changed: &Changed,
    mut between: impl FnMut(),
) -> (Result<Built, DocError>, usize) {
    let mut build = pin!(memo.build_stepping(files, ENTRY, Some(fonts), changed));
    let mut steps = 0;
    loop {
        steps += 1;
        if let Some(out) = step(build.as_mut()) {
            return (out, steps);
        }
        between();
    }
}

fn changed(paths: &[&str]) -> Changed {
    Changed::Files(
        paths
            .iter()
            .map(|p| (*p).to_string())
            .collect::<BTreeSet<_>>(),
    )
}

/// `files` with `from` replaced by `to` in `path`, once.
fn edit(files: &mut Files, path: &str, from: &str, to: &str) {
    let text = String::from_utf8(files[path].clone()).unwrap();
    assert!(text.contains(from), "{path} has no {from:?}");
    files.insert(path.into(), text.replacen(from, to, 1).into_bytes());
}

#[test]
fn a_build_run_in_steps_makes_and_keeps_what_the_build_at_once_does() {
    let fonts = common::app_fonts();
    let mut files = quarterly();
    let mut at_once = Memo::default();
    let mut in_steps = Memo::default();
    let whole = at_once
        .build(&files, ENTRY, Some(&fonts), &Changed::All)
        .unwrap();
    let (first, steps) = stepped(&mut in_steps, &files, &fonts, &Changed::All, || {});
    let first = first.unwrap();
    assert!(first == whole, "the stepped build differs");
    assert!(first == build(&files, ENTRY, Some(&fonts)).unwrap());
    let whole_model = DeckModel::of(&whole);
    // At least one step a slide built, one as the layout starts and the last, beside those of the
    // evaluation and of the other stages.
    assert!(steps > whole_model.deck.slides.len() + 2, "{steps} steps");
    assert_eq!(in_steps.work(), at_once.work(), "stepping changes no work");

    for k in 0..K {
        let (from, to) = match k % 2 {
            0 => ("요약</Title>", "요약 정리</Title>"),
            _ => ("요약 정리</Title>", "요약</Title>"),
        };
        edit(&mut files, "slides/summary.tsx", from, to);
        let edited = changed(&["slides/summary.tsx"]);
        let a = at_once.build(&files, ENTRY, Some(&fonts), &edited).unwrap();
        let (b, _) = stepped(&mut in_steps, &files, &fonts, &edited, || {});
        assert!(a == b.unwrap(), "edit {k}");
        assert!(a == build(&files, ENTRY, Some(&fonts)).unwrap(), "edit {k}");
    }
    assert_eq!(
        in_steps.work(),
        at_once.work(),
        "edits in steps do the same work"
    );
}

#[test]
fn a_followed_build_in_steps_counts_its_slides_one_step_after_another() {
    let files = quarterly();
    let progress = Arc::new(BuildProgress::default());
    let mut memo = Memo::default();
    memo.set_progress(Some(Arc::clone(&progress)));
    let mut seen = Vec::new();
    let fonts = common::app_fonts();
    let (built, _) = stepped(&mut memo, &files, &fonts, &Changed::All, || {
        seen.push((progress.phase(), progress.parts().0));
    });
    let slides = DeckModel::of(&built.unwrap()).deck.slides.len();
    let mut counts: Vec<usize> = seen
        .iter()
        .filter(|(phase, _)| *phase == BuildPhase::BuildingParts)
        .map(|(_, done)| *done)
        .collect();
    // The checks over the slides built are steps of the same phase.
    counts.dedup();
    // Every count from the first slide to the last is seen between two steps, in order.
    assert_eq!(counts, (1..=slides).collect::<Vec<_>>());
    assert!(
        seen.iter()
            .any(|(phase, _)| *phase == BuildPhase::LayingOut),
        "the layout is a step of its own"
    );
    assert_eq!(progress.phase(), BuildPhase::Idle, "finished");
}

/// A followed build counts the slides it takes over as done, so what is read of it is a slide of
/// the deck's, also where it builds one slide alone or none.
#[test]
fn a_followed_build_counts_the_slides_it_takes_over_as_done() {
    let fonts = common::app_fonts();
    let mut files = quarterly();
    let mut memo = Memo::default();
    let first = memo
        .build(&files, ENTRY, Some(&fonts), &Changed::All)
        .unwrap();
    let slides = DeckModel::of(&first).deck.slides.len();
    let summary = changed(&["slides/summary.tsx"]);

    let progress = Arc::new(BuildProgress::default());
    memo.set_progress(Some(Arc::clone(&progress)));
    edit(
        &mut files,
        "slides/summary.tsx",
        "요약</Title>",
        "요약 정리</Title>",
    );
    let patched = common::slides_work(&memo).builds_patched;
    let mut counts = Vec::new();
    let (edited, _) = stepped(&mut memo, &files, &fonts, &summary, || {
        if progress.phase() == BuildPhase::BuildingParts {
            counts.push(progress.parts());
        }
    });
    edited.unwrap();
    assert_eq!(common::slides_work(&memo).builds_patched, patched + 1);
    assert!(!counts.is_empty(), "the slide built is a step");
    assert!(
        counts.iter().all(|count| *count == (slides, slides)),
        "{counts:?}"
    );
    assert_eq!(progress.parts(), (slides, slides), "one slide built");

    // The same text again gives the build before.
    let progress = Arc::new(BuildProgress::default());
    memo.set_progress(Some(Arc::clone(&progress)));
    memo.build(&files, ENTRY, Some(&fonts), &summary).unwrap();
    assert_eq!(progress.parts(), (slides, slides), "no slide built");
    assert_eq!(progress.phase(), BuildPhase::Idle, "finished");
}

/// A stepped build of an edit its owner drops after any of its steps leaves the memo able to
/// build: the next build of every file makes what a new memo makes.
#[test]
fn a_build_dropped_halfway_leaves_the_memo_building_what_a_new_one_builds() {
    let fonts = common::app_fonts();
    let mut files = quarterly();
    let (before, after) = ("요약</Title>", "요약 정리</Title>");
    edit(&mut files, "slides/summary.tsx", before, after);
    let fresh = build(&files, ENTRY, Some(&fonts)).unwrap();
    let mut memo = Memo::default();
    for cut in 1.. {
        edit(&mut files, "slides/summary.tsx", after, before);
        memo.build(&files, ENTRY, Some(&fonts), &Changed::All)
            .unwrap();
        edit(&mut files, "slides/summary.tsx", before, after);
        let ended = {
            let edited = changed(&["slides/summary.tsx"]);
            let mut build = pin!(memo.build_stepping(&files, ENTRY, Some(&fonts), &edited));
            (0..cut).any(|_| step(build.as_mut()).is_some())
        };
        let again = memo
            .build(&files, ENTRY, Some(&fonts), &Changed::All)
            .unwrap();
        assert!(again == fresh, "dropped after {cut} steps");
        if ended {
            break;
        }
    }
}
