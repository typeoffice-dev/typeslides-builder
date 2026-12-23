//! The memoized build's evaluation equals the full evaluation after every edit, and runs
//! again only the modules the edit reaches (`typeslides_script::Evaluator`).

use std::collections::BTreeSet;
use std::path::Path;

use typecore_doc::Changed;
use typecore_doc::Files;
use typecore_doc::Work;
use typeslides_doc::{ENTRY, Memo, build, evaluate, read_folder};

fn deck(folder: &str) -> Files {
    read_folder(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../testing")
            .join(folder),
    )
    .expect("the deck reads")
}

/// `files` with `from` replaced by `to` in `path`, once.
fn edit(files: &mut Files, path: &str, from: &str, to: &str) {
    let text = String::from_utf8(files[path].clone()).unwrap();
    assert!(text.contains(from), "{path} has no {from:?}");
    files.insert(path.into(), text.replacen(from, to, 1).into_bytes());
}

/// `paths` told changed.
fn told(paths: &[&str]) -> Changed {
    Changed::Files(paths.iter().map(|p| p.to_string()).collect::<BTreeSet<_>>())
}

/// What is checked of a memoized build beside its evaluated tree.
#[derive(Clone, Copy, PartialEq)]
enum Check {
    /// It equals the full build.
    Build,
    /// It evaluates; what it builds is not checked.
    Evaluation,
}

/// Builds `files` through `memo`, checks its evaluated tree is the full evaluation's (and its
/// build the full build's when `check` says so), and answers how many evaluations ran every
/// module and how many modules the others ran again.
fn same(memo: &mut Memo, files: &Files, changed: &[&str], check: Check) -> (u64, u64) {
    let before = memo.work();
    let built = memo.build(files, ENTRY, None, &told(changed));
    let full = evaluate(files, ENTRY).expect("the deck evaluates");
    assert!(
        memo.evaluated() == Some(&full),
        "the kept evaluation is the full one, provenance included"
    );
    if check == Check::Build {
        assert!(
            built.unwrap() == build(files, ENTRY, None).unwrap(),
            "the builds differ"
        );
    }
    let after: Work = memo.work();
    (
        after.full_evaluations - before.full_evaluations,
        after.modules_rerun - before.modules_rerun,
    )
}

#[test]
fn every_edit_evaluates_as_the_full_evaluation_on_the_quarterly_deck() {
    let mut files = deck("decks/quarterly");
    let mut memo = Memo::default();
    memo.build(&files, ENTRY, None, &Changed::All).unwrap();
    assert_eq!(memo.work().full_evaluations, 1);

    // A slide module the deck writes only as an element type: the slide alone runs again.
    edit(
        &mut files,
        "slides/summary.tsx",
        "요약</Title>",
        "요약 정리</Title>",
    );
    assert_eq!(
        same(&mut memo, &files, &["slides/summary.tsx"], Check::Build),
        (0, 1)
    );

    // A shared module: every module importing it, transitively.
    let theme = String::from_utf8(files["theme.ts"].clone()).unwrap();
    files.insert(
        "theme.ts".into(),
        format!("{theme}\nexport const unusedMark = 1;\n").into_bytes(),
    );
    let (full, rerun) = same(&mut memo, &files, &["theme.ts"], Check::Build);
    assert_eq!(full, 0);
    assert!(rerun > 2, "the theme's importers ran again: {rerun}");

    // The deck module alone.
    edit(
        &mut files,
        "deck.tsx",
        "<Section name=\"개요\">",
        "<Section name=\"개요 \">",
    );
    assert_eq!(same(&mut memo, &files, &["deck.tsx"], Check::Build), (0, 1));

    // A module added and imported, then removed with its import.
    let original_deck = files["deck.tsx"].clone();
    files.insert(
        "slides/extra.tsx".into(),
        b"import { Slide, Title } from \"@typeslides/components\";\nexport default function Extra() { return <Slide key=\"extra\" layout=\"title-only\"><Title>Extra</Title></Slide>; }\n".to_vec(),
    );
    edit(
        &mut files,
        "deck.tsx",
        "import Summary from \"./slides/summary\";",
        "import Summary from \"./slides/summary\";\nimport Extra from \"./slides/extra\";",
    );
    edit(
        &mut files,
        "deck.tsx",
        "<Summary />",
        "<Summary />\n      <Extra />",
    );
    assert_eq!(
        same(
            &mut memo,
            &files,
            &["slides/extra.tsx", "deck.tsx"],
            Check::Evaluation
        ),
        (0, 1),
        "the deck runs again and loads the new module"
    );
    files.remove("slides/extra.tsx");
    files.insert("deck.tsx".into(), original_deck);
    assert_eq!(
        same(
            &mut memo,
            &files,
            &["slides/extra.tsx", "deck.tsx"],
            Check::Build
        ),
        (0, 2)
    );

    // Nothing that evaluates changed: the kept engine answers with every module kept.
    assert_eq!(same(&mut memo, &files, &[], Check::Build), (0, 0));
}

/// A step breaks one module and changes another; the builds after it are told of other files.
#[test]
fn a_module_left_broken_fails_every_build_and_its_repair_takes_in_what_changed_meanwhile() {
    let mut files = deck("decks/quarterly");
    let mut memo = Memo::default();
    memo.build(&files, ENTRY, None, &Changed::All).unwrap();
    let summary = files["slides/summary.tsx"].clone();
    edit(
        &mut files,
        "slides/summary.tsx",
        "요약</Title>",
        "요약</Title",
    );
    edit(
        &mut files,
        "slides/results.tsx",
        "분기 실적</Title>",
        "연간 실적</Title>",
    );
    let mut fails = |files: &Files, paths: &[&str]| {
        let built = memo.build(files, ENTRY, None, &told(paths));
        assert!(
            built.is_err(),
            "told of {paths:?}, a module does not transform"
        );
    };
    fails(&files, &["slides/summary.tsx", "slides/results.tsx"]);
    fails(&files, &[]);
    fails(&files, &[".typeslides/plan.json"]);
    edit(
        &mut files,
        "slides/cover.tsx",
        "분기 보고</Title>",
        "연간 보고</Title>",
    );
    fails(&files, &["slides/cover.tsx"]);
    let mut fork = memo.fork();
    files.insert("slides/summary.tsx".into(), summary);
    let (full, _) = same(&mut fork, &files, &["slides/summary.tsx"], Check::Build);
    assert_eq!(full, 1, "a fork's first build runs every module");
    assert_eq!(
        same(&mut memo, &files, &["slides/summary.tsx"], Check::Build),
        (0, 2),
        "the two modules changed while it was broken run again"
    );
    assert_eq!(same(&mut memo, &files, &[], Check::Build), (0, 0));
}

#[test]
fn a_deck_with_state_across_modules_evaluates_every_module_anew() {
    let mut files = deck("decks/quarterly");
    files.insert(
        "count.ts".into(),
        b"let n = 0;\nexport function next(): number { n += 1; return n; }\n".to_vec(),
    );
    edit(
        &mut files,
        "slides/summary.tsx",
        "요약</Title>",
        "요약 {next()}</Title>",
    );
    let summary = String::from_utf8(files["slides/summary.tsx"].clone()).unwrap();
    files.insert(
        "slides/summary.tsx".into(),
        format!("import {{ next }} from \"../count\";\n{summary}").into_bytes(),
    );
    let mut memo = Memo::default();
    let _ = memo.build(&files, ENTRY, None, &Changed::All);
    edit(
        &mut files,
        "slides/summary.tsx",
        "요약 {next()}",
        "정리 {next()}",
    );
    assert_eq!(
        same(
            &mut memo,
            &files,
            &["slides/summary.tsx"],
            Check::Evaluation
        ),
        (1, 0)
    );
}

#[test]
fn edits_to_the_feature_deck_evaluate_as_the_full_evaluation() {
    let mut files = deck("feature-deck/deck");
    let mut memo = Memo::default();
    memo.build(&files, ENTRY, None, &Changed::All).unwrap();

    // A slide module, through its section and the deck.
    edit(
        &mut files,
        "sections/text/runs.tsx",
        "title=\"Run formatting\"",
        "title=\"Run formatting edited\"",
    );
    assert_eq!(
        same(
            &mut memo,
            &files,
            &["sections/text/runs.tsx"],
            Check::Evaluation
        ),
        (0, 3)
    );

    // The component every slide is written with: every slide module runs again.
    let check = String::from_utf8(files["check.tsx"].clone()).unwrap();
    files.insert(
        "check.tsx".into(),
        format!("{check}\nexport const unusedMark = 1;\n").into_bytes(),
    );
    let (full, rerun) = same(&mut memo, &files, &["check.tsx"], Check::Evaluation);
    assert_eq!(full, 0);
    assert!(rerun > 200, "every slide module ran again: {rerun}");

    // The deck module.
    edit(
        &mut files,
        "deck.tsx",
        "const sections = [",
        "const sections = [\n  ",
    );
    assert_eq!(
        same(&mut memo, &files, &["deck.tsx"], Check::Evaluation),
        (0, 1)
    );
}
