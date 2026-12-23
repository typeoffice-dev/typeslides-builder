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
    // One step after the evaluation, one a slide built, one as the layout starts, one a part a
    // plan lays out, and the last.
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
    let counts: Vec<usize> = seen
        .iter()
        .filter(|(phase, _)| *phase == BuildPhase::BuildingParts)
        .map(|(_, done)| *done)
        .collect();
    // Every count from the first slide to the last is seen between two steps, in order.
    assert_eq!(counts, (1..=slides).collect::<Vec<_>>());
    assert!(
        seen.iter()
            .any(|(phase, _)| *phase == BuildPhase::LayingOut),
        "the layout is a step of its own"
    );
    assert_eq!(progress.phase(), BuildPhase::Idle, "finished");
}

/// A stepped build its owner drops halfway leaves the memo able to build: the next build of
/// every file makes what a new memo makes.
#[test]
fn a_build_dropped_halfway_leaves_the_memo_building_what_a_new_one_builds() {
    let fonts = common::app_fonts();
    let mut files = quarterly();
    let mut memo = Memo::default();
    memo.build(&files, ENTRY, Some(&fonts), &Changed::All)
        .unwrap();
    edit(
        &mut files,
        "slides/summary.tsx",
        "요약</Title>",
        "요약 정리</Title>",
    );
    let slides = quarterly_slides(&files);
    for cut in [1, 2, slides, 2 * slides] {
        {
            let edited = changed(&["slides/summary.tsx"]);
            let mut build = pin!(memo.build_stepping(&files, ENTRY, Some(&fonts), &edited));
            for _ in 0..cut {
                if step(build.as_mut()).is_some() {
                    break;
                }
            }
        }
        let again = memo
            .build(&files, ENTRY, Some(&fonts), &Changed::All)
            .unwrap();
        let fresh = Memo::default()
            .build(&files, ENTRY, Some(&fonts), &Changed::All)
            .unwrap();
        assert!(again == fresh, "dropped after {cut} steps");
    }
}

fn quarterly_slides(files: &Files) -> usize {
    let built = build(files, ENTRY, Some(&common::app_fonts())).unwrap();
    DeckModel::of(&built).deck.slides.len()
}
