//! A deck an owner builds itself is checked with a `Checker`: the same report, layout report
//! and deck context an analysis of the same files gives, reading again only the slides an edit
//! changed, and the failed build's report when the files do not build.

use std::path::Path;

use typecore_doc::Changed;
use typecore_doc::Files;
use typecore_lang::Outcome;
use typecore_lang::Wants;
use typeslides_doc::{ENTRY, Memo, VariantSelection, read_folder};
use typeslides_lang::{Checker, analyse};

fn quarterly() -> Files {
    read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
        .expect("the quarterly deck reads")
}

const ALL: Wants = Wants {
    layout: true,
    context: true,
};

/// The check of `files` built by `memo`, told `changed`.
fn checked(
    memo: &mut Memo,
    checker: &mut Checker,
    changed: &Changed,
    files: &Files,
) -> typeslides_lang::Checked {
    let selection = VariantSelection::default();
    let built = memo.build_variant(files, ENTRY, None, changed, &selection);
    let tree = memo.evaluated().map(|e| e.root.clone());
    let outcome = match (&built, &tree) {
        (Ok(built), Some(tree)) => Outcome::Built { tree, built },
        (Ok(_), None) => panic!("a build keeps its tree"),
        (Err(error), tree) => Outcome::Failed {
            tree: tree.as_ref(),
            error,
        },
    };
    checker.check(files, &selection, outcome, None, ALL)
}

#[test]
fn a_checked_build_answers_what_an_analysis_of_its_files_answers() {
    let mut files = quarterly();
    let mut memo = Memo::default();
    let mut checker = Checker::default();
    let first = checked(&mut memo, &mut checker, &Changed::All, &files);
    let full = analyse(&files, ENTRY, None, ALL);
    assert_eq!(first.report, full.run.report);
    assert_eq!(first.layout, full.layout);
    assert_eq!(first.context, full.context);
    let reviewed = checker.slides_reviewed();
    assert!(reviewed > 1, "the first check reads every slide");

    // One slide's text: the next check reads that slide alone and still answers as a full
    // analysis does.
    let plan = "slides/plan.tsx";
    let text = String::from_utf8(files[plan].clone()).unwrap();
    files.insert(
        plan.into(),
        text.replacen("다음 분기 계획", "다음 계획", 1).into_bytes(),
    );
    let changed = Changed::Files([plan.to_string()].into());
    let second = checked(&mut memo, &mut checker, &changed, &files);
    assert_eq!(
        checker.slides_reviewed() - reviewed,
        1,
        "one slide read again"
    );
    let full = analyse(&files, ENTRY, None, ALL);
    assert_eq!(second.report, full.run.report);
    assert_eq!(second.layout, full.layout);
    assert_eq!(second.context, full.context);
}

#[test]
fn files_that_do_not_build_are_checked_as_an_analysis_checks_them() {
    let mut files = quarterly();
    let mut memo = Memo::default();
    let mut checker = Checker::default();
    checked(&mut memo, &mut checker, &Changed::All, &files);
    let plan = "slides/plan.tsx";
    let text = String::from_utf8(files[plan].clone()).unwrap();
    files.insert(plan.into(), text.replacen("</Slide>", "", 1).into_bytes());
    let changed = Changed::Files([plan.to_string()].into());
    let broken = checked(&mut memo, &mut checker, &changed, &files);
    let full = analyse(&files, ENTRY, None, ALL);
    assert!(broken.report.errors > 0 || broken.report.failure.is_some());
    assert_eq!(broken.report, full.run.report);
    assert!(broken.layout.is_none() && broken.context.is_none());
}
