//! One edit's work through the memoized build does not grow with the deck: a deck of many
//! slides, one slide's text edited, builds again that slide alone and walks with the lint
//! rules only what the edit wrote, and the memoized build equals the full build.

use crate::common;

use std::collections::BTreeSet;
use std::path::Path;
use std::slice;
use std::sync::Arc;
use std::time::{Duration, Instant};

use typecore_doc::Changed;
use typecore_doc::PartWork;
use typecore_doc::Work;
use typecore_doc::{Files, write_by_rename};
use typecore_font::AppFonts;
use typecore_model::ink::{InkBrush, InkPoint, InkTrace};
use typecore_package::ReadLimits;
use typeslides_doc::{
    DeckModel, ENTRY, ImportForm, ImportOptions, InkEdit, Memo, SlidesWork, build, export_pptx,
    import_pptx_with_options, read_folder, slide_ink_edit, slides_hidden_patches,
};
use typeslides_pptx::set_slides_hidden;

/// A deck of `count` slides on the quarterly deck's master, each in its own module, in
/// sections of ten when `sections` is set.
fn synthetic(count: usize, sections: bool) -> Files {
    let base =
        read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
            .expect("the quarterly deck reads");
    let mut files: Files = base
        .into_iter()
        .filter(|(path, _)| !path.starts_with("slides/") && path != ENTRY)
        .collect();
    let mut imports = String::new();
    let mut calls = String::new();
    for i in 0..count {
        imports.push_str(&format!("import Slide{i} from \"./slides/s{i}\";\n"));
        if sections && i % 10 == 0 {
            if i > 0 {
                calls.push_str("    </Section>\n");
            }
            calls.push_str(&format!("    <Section name=\"Part {}\">\n", i / 10));
        }
        calls.push_str(&format!("    <Slide{i} />\n"));
        files.insert(format!("slides/s{i}.tsx"), slide(i, "text").into_bytes());
    }
    if sections && count > 0 {
        calls.push_str("    </Section>\n");
    }
    let deck = format!(
        "import {{ Presentation, Section }} from \"@typeslides/components\";\n\
         import {{ CorporateMaster }} from \"./masters/corporate\";\n{imports}\n\
         export default (\n  <Presentation slideSize={{{{ width: \"33.867cm\", height: \"19.05cm\" }}}}>\n    <CorporateMaster />\n{calls}  </Presentation>\n);\n"
    );
    files.insert(ENTRY.into(), deck.into_bytes());
    files
}

fn slide(i: usize, word: &str) -> String {
    format!(
        r#"import {{ P, Placeholder, R, Shape, Slide, Title }} from "@typeslides/components";

export default function Slide{i}() {{
  return (
    <Slide layout="title-content" key="s{i}">
      <Title>Slide {i}</Title>
      <Placeholder key="body" type="body" idx={{1}}>
        <P>First point of slide {i} with <R bold>{word}</R></P>
        <P level={{1}}>Second point</P>
      </Placeholder>
      <Shape key="a" geometry="rect" frame={{{{ x: "2cm", y: "12cm", width: "8cm", height: "3cm" }}}}>
        <P><R>Box A {i}</R></P>
      </Shape>
      <Shape key="b" geometry="ellipse" frame={{{{ x: "12cm", y: "12cm", width: "8cm", height: "3cm" }}}}>
        <P><R>Box B {i}</R></P>
      </Shape>
    </Slide>
  );
}}
"#
    )
}

/// What one edit cost: the time of the memoized build and the work it counted.
struct Edit {
    took: Duration,
    work: EditWork,
}

/// Builds `count` slides once, then edits the middle slide's text `rounds` times, checking
/// the last edit's build equals the full build.
fn edits(count: usize, sections: bool, rounds: usize, fonts: &Arc<AppFonts>) -> Vec<Edit> {
    let mut files = synthetic(count, sections);
    let mut memo = Memo::default();
    memo.build(&files, ENTRY, Some(fonts), &Changed::All)
        .expect("the synthetic deck builds");
    let path = format!("slides/s{}.tsx", count / 2);
    let mut out = Vec::new();
    for round in 0..rounds {
        files.insert(
            path.clone(),
            slide(count / 2, &format!("edit{round}")).into_bytes(),
        );
        let changed = Changed::Files(BTreeSet::from([path.clone()]));
        let before = common::counts(&memo);
        let start = Instant::now();
        let kept = memo.build(&files, ENTRY, Some(fonts), &changed);
        let took = start.elapsed();
        let after = common::counts(&memo);
        if round + 1 == rounds {
            let full = build(&files, ENTRY, Some(fonts));
            assert!(
                matches!((&kept, &full), (Ok(a), Ok(b)) if a == b),
                "the memoized build differs from the full build"
            );
        }
        out.push(Edit {
            took,
            work: delta(before, after),
        });
    }
    out
}

/// The counts of one edit both steps keep, by the names the tests read: the core memo's
/// (`Memo::work`) and the presentation's (`SlidesMemo::work`).
#[derive(Debug, Clone, Copy, Default)]
struct EditWork {
    parts: PartWork,
    subtrees_walked: u64,
    subtrees_visited: u64,
    subtrees_expanded: u64,
    subtrees_linted: u64,
    elements_read: u64,
    elements_made: u64,
    modules_rerun: u64,
    modules_linted: u64,
    modules_compared: u64,
    children_compared: u64,
    subtrees_repointed: u64,
    children_sought: u64,
    modules_handed: u64,
    elements_walked: u64,
    full_evaluations: u64,
}

fn delta((a, a_slides): (Work, SlidesWork), (b, b_slides): (Work, SlidesWork)) -> EditWork {
    EditWork {
        parts: PartWork {
            parts_built: b.parts.parts_built - a.parts.parts_built,
            parts_reused: b.parts.parts_reused - a.parts.parts_reused,
            parts_compared: b.parts.parts_compared - a.parts.parts_compared,
            parts_laid_out: b.parts.parts_laid_out - a.parts.parts_laid_out,
            parts_hashed: b.parts.parts_hashed - a.parts.parts_hashed,
            ..PartWork::default()
        },
        subtrees_walked: b_slides.subtrees_walked - a_slides.subtrees_walked,
        subtrees_visited: b_slides.subtrees_visited - a_slides.subtrees_visited,
        subtrees_expanded: b_slides.subtrees_expanded - a_slides.subtrees_expanded,
        subtrees_linted: b_slides.subtrees_linted - a_slides.subtrees_linted,
        elements_read: b.elements_read - a.elements_read,
        elements_made: b.elements_made - a.elements_made,
        modules_rerun: b.modules_rerun - a.modules_rerun,
        modules_linted: b_slides.modules_linted - a_slides.modules_linted,
        modules_compared: b.modules_compared - a.modules_compared,
        children_compared: b_slides.children_compared - a_slides.children_compared,
        subtrees_repointed: b_slides.subtrees_repointed - a_slides.subtrees_repointed,
        children_sought: b_slides.children_sought - a_slides.children_sought,
        modules_handed: b.modules_handed - a.modules_handed,
        elements_walked: b.elements_walked - a.elements_walked,
        full_evaluations: b.full_evaluations - a.full_evaluations,
    }
}

/// The work of one edit that names what it visited again: modules run again, root
/// grandchildren the registry visited one by one, slides it compared with the build before,
/// modules linted, elements the JSX runtime made and elements read from the engine, slides
/// built, root grandchildren expanded, walked by the registry's lint rules and read by
/// `library-first`, and slides laid out.
fn visited(w: &EditWork) -> [u64; 11] {
    [
        w.modules_rerun,
        w.subtrees_visited,
        w.parts.parts_compared,
        w.modules_linted,
        w.elements_made,
        w.elements_read,
        w.parts.parts_built,
        w.subtrees_expanded,
        w.subtrees_walked,
        w.subtrees_linted,
        w.parts.parts_laid_out,
    ]
}

#[test]
fn one_edit_visits_the_same_slides_in_a_deck_ten_times_larger() {
    let fonts = common::app_fonts();
    let small = edits(50, false, 1, &fonts);
    let large = edits(500, false, 1, &fonts);
    let (small, large) = (&small[0].work, &large[0].work);
    assert_eq!(visited(small), visited(large), "{small:?}\n{large:?}");
    assert_eq!(small.parts.parts_built, 1);
    // The edited slide's module runs again, and the deck module that writes it as an element
    // type does not.
    assert_eq!(small.modules_rerun, 1);
    // The edit wrote the body placeholder of one slide, a grandchild of the root.
    assert_eq!(small.subtrees_expanded, 1);
    assert_eq!(small.subtrees_walked, 1);
    assert_eq!(small.subtrees_linted, 1);
    assert_eq!(large.parts.parts_reused, 499);
}

#[test]
fn one_edit_in_a_section_visits_the_same_slides_in_a_deck_ten_times_larger() {
    let fonts = common::app_fonts();
    let small = edits(50, true, 1, &fonts);
    let large = edits(500, true, 1, &fonts);
    let (small, large) = (&small[0].work, &large[0].work);
    assert_eq!(visited(small), visited(large), "{small:?}\n{large:?}");
    assert_eq!(small.parts.parts_built, 1);
    // The edited slide's module runs again, and the deck module that writes it as an element
    // type does not.
    assert_eq!(small.modules_rerun, 1);
    // A slide in a section is a grandchild of the root.
    assert_eq!(small.subtrees_expanded, 1);
    assert_eq!(small.subtrees_walked, 1);
    assert_eq!(small.subtrees_linted, 1);
    assert_eq!(large.parts.parts_reused, 499);
}

/// One edit finds what the build before kept of every child of the root (the written-tree
/// walk's findings, the expansions taken whole, the lint rules' findings) where the child
/// stands, none by its path, in a deck ten times larger as in a small one; a slide added
/// makes the next build seek the children by path once, and the build after finds them
/// where they stand again.
#[test]
fn one_edit_seeks_no_child_of_the_root_by_its_path() {
    let fonts = common::app_fonts();
    for sections in [false, true] {
        for count in [50, 500] {
            for edit in edits(count, sections, 3, &fonts) {
                assert_eq!(
                    edit.work.children_sought, 0,
                    "{count} slides: {:?}",
                    edit.work
                );
            }
        }
    }
    let count = 50;
    let mut files = synthetic(count, false);
    let mut memo = Memo::default();
    memo.build(&files, ENTRY, Some(&fonts), &Changed::All)
        .expect("the synthetic deck builds");
    let deck = String::from_utf8(files[ENTRY].clone()).expect("the entry is text");
    let added = deck
        .replace(
            "import Slide0 from",
            "import Added from \"./slides/added\";\nimport Slide0 from",
        )
        .replace("    <Slide0 />\n", "    <Added />\n    <Slide0 />\n");
    files.insert(ENTRY.into(), added.into_bytes());
    files.insert(
        "slides/added.tsx".into(),
        slide(count, "added")
            .replace(&format!("Slide{count}"), "Added")
            .into_bytes(),
    );
    let mut edit = |files: &Files, changed: Changed| {
        let before = common::counts(&memo);
        memo.build(files, ENTRY, Some(&fonts), &changed)
            .expect("the edited deck builds");
        delta(before, common::counts(&memo))
    };
    let structural = edit(
        &files,
        Changed::Files(BTreeSet::from([
            ENTRY.to_string(),
            "slides/added.tsx".into(),
        ])),
    );
    // The master and every slide, the one added among them, are sought by path.
    assert_eq!(
        structural.children_sought,
        count as u64 + 2,
        "{structural:?}"
    );
    let path = format!("slides/s{}.tsx", count / 2);
    files.insert(path.clone(), slide(count / 2, "again").into_bytes());
    let after = edit(&files, Changed::Files(BTreeSet::from([path])));
    assert_eq!(after.children_sought, 0, "{after:?}");
    let full = build(&files, ENTRY, Some(&fonts));
    assert!(
        matches!((memo.kept(), &full), (Some(a), Ok(b)) if a == b),
        "the memoized build differs from the full build"
    );
}

/// One edit hands the evaluation the module it changed alone, transformed and linked, with the
/// deck components' runtime table the link writes for every build: the engine kept on holds
/// every other module as the last evaluation read it, in a deck ten times larger as in a small
/// one.
#[test]
fn one_edit_hands_the_evaluation_the_module_it_changed_alone() {
    let fonts = common::app_fonts();
    for sections in [false, true] {
        for count in [50, 500] {
            for edit in edits(count, sections, 3, &fonts) {
                assert_eq!(
                    edit.work.modules_handed, 2,
                    "{count} slides: {:?}",
                    edit.work
                );
                assert_eq!(
                    edit.work.modules_compared, 1,
                    "{count} slides: {:?}",
                    edit.work
                );
            }
        }
    }
}

/// A slide's module taken out of the deck with its call, and an edit that does not parse
/// followed by its fix, each build as the full build: the edited path hands the evaluation the
/// module taken out, and after a build that ended before it evaluated, the next hands every
/// module again.
#[test]
fn a_module_taken_out_and_an_edit_that_does_not_parse_build_as_the_full_build() {
    let fonts = common::app_fonts();
    let count = 20;
    let mut files = synthetic(count, false);
    let mut memo = Memo::default();
    memo.build(&files, ENTRY, Some(&fonts), &Changed::All)
        .expect("the synthetic deck builds");
    let same_as_full = |memo: &Memo, files: &Files| {
        let full = build(files, ENTRY, Some(&fonts));
        assert!(
            matches!((memo.kept(), &full), (Some(a), Ok(b)) if a == b),
            "the memoized build differs from the full build"
        );
    };
    // The last slide and its module taken out.
    let gone = format!("slides/s{}.tsx", count - 1);
    let deck = String::from_utf8(files[ENTRY].clone()).expect("the entry is text");
    let without = deck
        .replace(
            &format!("import Slide{0} from \"./slides/s{0}\";\n", count - 1),
            "",
        )
        .replace(&format!("    <Slide{} />\n", count - 1), "");
    files.insert(ENTRY.into(), without.into_bytes());
    files.remove(&gone);
    let before = common::counts(&memo);
    memo.build(
        &files,
        ENTRY,
        Some(&fonts),
        &Changed::Files(BTreeSet::from([ENTRY.to_string(), gone])),
    )
    .expect("the deck without its last slide builds");
    // The entry, the module taken out and the runtime table the link writes.
    assert_eq!(delta(before, common::counts(&memo)).modules_handed, 3);
    same_as_full(&memo, &files);
    // An edit that does not parse fails, and its fix builds as the full build.
    let path = format!("slides/s{}.tsx", count / 2);
    let written = slide(count / 2, "broken");
    files.insert(
        path.clone(),
        written.replace("</Slide>", "</Slid>").into_bytes(),
    );
    let changed = Changed::Files(BTreeSet::from([path.clone()]));
    assert!(memo.build(&files, ENTRY, Some(&fonts), &changed).is_err());
    files.insert(path, slide(count / 2, "fixed").into_bytes());
    let before = common::counts(&memo);
    memo.build(&files, ENTRY, Some(&fonts), &changed)
        .expect("the fixed deck builds");
    let after = delta(before, common::counts(&memo));
    assert!(after.modules_handed > 2, "{after:?}");
    same_as_full(&memo, &files);
}

/// One edit walks, to make the edited module's calls again in the tree the engine kept, the
/// elements on the way to those calls alone: as many in a deck ten times larger, the first
/// edit of a slide (whose call the entry's evaluation made among every other) included.
#[test]
fn one_edit_walks_the_elements_on_the_way_to_the_calls_it_makes_again() {
    let fonts = common::app_fonts();
    for sections in [false, true] {
        let small = edits(50, sections, 3, &fonts);
        let large = edits(500, sections, 3, &fonts);
        for (s, l) in small.iter().zip(&large) {
            assert_eq!(
                s.work.elements_walked, l.work.elements_walked,
                "sections {sections}: {:?}\n{:?}",
                s.work, l.work
            );
        }
    }
}

/// An evaluation that makes the deck's tree anew (the engine started again once the module
/// instances edits set aside pass their bound) gives every slide a new node; one more edit
/// then compares with the build before only the slide it wrote: each slide written the same
/// is kept as the node the new tree holds, not compared again edit after edit.
#[test]
fn an_edit_after_the_tree_is_evaluated_anew_compares_only_the_slide_it_wrote() {
    let fonts = common::app_fonts();
    let count = 20;
    let mut files = synthetic(count, false);
    let mut memo = Memo::default();
    memo.build(&files, ENTRY, Some(&fonts), &Changed::All)
        .expect("the synthetic deck builds");
    let path = format!("slides/s{}.tsx", count / 2);
    let edit = |files: &mut Files, memo: &mut Memo, round: usize| -> EditWork {
        files.insert(
            path.clone(),
            slide(count / 2, &format!("edit{round}")).into_bytes(),
        );
        let before = common::counts(memo);
        memo.build(
            files,
            ENTRY,
            Some(&fonts),
            &Changed::Files(BTreeSet::from([path.clone()])),
        )
        .expect("the edited deck builds");
        delta(before, common::counts(memo))
    };
    let mut round = 0;
    loop {
        assert!(round < 5000, "no evaluation anew in 5000 edits");
        let work = edit(&mut files, &mut memo, round);
        round += 1;
        if work.full_evaluations > 0 {
            break;
        }
    }
    for _ in 0..2 {
        let work = edit(&mut files, &mut memo, round);
        round += 1;
        assert_eq!(work.children_compared, 1, "{work:?}");
    }
    let full = build(&files, ENTRY, Some(&fonts));
    assert!(
        matches!((memo.kept(), &full), (Some(a), Ok(b)) if a == b),
        "the memoized build differs from the full build"
    );
}

/// An evaluation that makes the deck's tree anew gives every grandchild of its root a new
/// node: the build that meets it gives the expansions kept under the slides written the same
/// the nodes of the new tree, so they hold that tree alone, and an ordinary edit after it gives
/// new nodes only to what is kept under the slide it wrote, as many at 20 slides as at 200.
#[test]
fn after_the_tree_is_evaluated_anew_the_kept_expansions_take_its_nodes() {
    let fonts = common::app_fonts();
    let mut repointed: Vec<(u64, u64)> = Vec::new();
    for count in [20, 200] {
        let mut files = synthetic(count, false);
        let mut memo = Memo::default();
        memo.build(&files, ENTRY, Some(&fonts), &Changed::All)
            .expect("the synthetic deck builds");
        let path = format!("slides/s{}.tsx", count / 2);
        let edit = |files: &mut Files, memo: &mut Memo, round: usize| -> EditWork {
            files.insert(
                path.clone(),
                slide(count / 2, &format!("edit{round}")).into_bytes(),
            );
            let before = common::counts(memo);
            memo.build(
                files,
                ENTRY,
                Some(&fonts),
                &Changed::Files(BTreeSet::from([path.clone()])),
            )
            .expect("the edited deck builds");
            delta(before, common::counts(memo))
        };
        let ordinary = edit(&mut files, &mut memo, 0);
        let mut round = 1;
        let anew = loop {
            assert!(round < 5000, "no evaluation anew in 5000 edits");
            let work = edit(&mut files, &mut memo, round);
            round += 1;
            if work.full_evaluations > 0 {
                break work;
            }
        };
        let after = edit(&mut files, &mut memo, round);
        // Every expansion kept but the one of the grandchild the edit wrote, expanded anew.
        let (_, held) = memo.held_registry();
        assert_eq!(anew.subtrees_repointed, held as u64 - 1, "{anew:?}");
        repointed.push((ordinary.subtrees_repointed, after.subtrees_repointed));
    }
    // The edited slide's other grandchildren, before and after the evaluation anew, at either
    // size: nothing kept under the slides the edit did not write takes a node.
    assert_eq!(repointed[0], repointed[1]);
    assert_eq!(repointed[0].0, repointed[0].1);
    assert!(repointed[0].0 < 5, "{repointed:?}");
}

/// Retitles slide `i` of the synthetic deck `files` to `title`, as one change of its module.
fn retitle(files: &mut Files, i: usize, title: &str) -> Changed {
    let path = format!("slides/s{i}.tsx");
    let text = String::from_utf8(files[&path].clone()).expect("a module is text");
    let from = text.find("<Title>").expect("the slide has a title") + "<Title>".len();
    let to = text.find("</Title>").expect("the title closes");
    let mut text = text;
    text.replace_range(from..to, title);
    files.insert(path.clone(), text.into_bytes());
    Changed::Files(BTreeSet::from([path]))
}

/// The work of retitling the middle slide of a synthetic deck of `count` slides, after one
/// retitle that warms the memo, with the memoized build checked against the full build.
fn retitled(count: usize, sections: bool, fonts: &Arc<AppFonts>) -> EditWork {
    let mut files = synthetic(count, sections);
    let mut memo = Memo::default();
    memo.build(&files, ENTRY, Some(fonts), &Changed::All)
        .expect("the synthetic deck builds");
    let changed = retitle(&mut files, count / 2, "warm");
    memo.build(&files, ENTRY, Some(fonts), &changed)
        .expect("the retitled deck builds");
    let changed = retitle(&mut files, count / 2, "Edited");
    let before = common::counts(&memo);
    let kept = memo.build(&files, ENTRY, Some(fonts), &changed);
    let work = delta(before, common::counts(&memo));
    let full = build(&files, ENTRY, Some(fonts));
    assert!(
        matches!((&kept, &full), (Ok(a), Ok(b)) if a == b),
        "the memoized build differs from the full build"
    );
    work
}

/// One title edit compares one slide with the build before, at 20 slides and at 200: the
/// slides the edit did not touch are taken where they stand, without the comparison, with
/// their layouts and hashes.
#[test]
fn one_title_edit_compares_one_slide_at_20_slides_and_at_200() {
    let fonts = common::app_fonts();
    for sections in [false, true] {
        let small = retitled(20, sections, &fonts);
        let large = retitled(200, sections, &fonts);
        assert_eq!(visited(&small), visited(&large), "{small:?}\n{large:?}");
        assert_eq!(small.parts.parts_compared, 1, "{small:?}");
        assert_eq!(small.parts.parts_built, 1, "{small:?}");
        assert_eq!(large.parts.parts_reused, 199, "{large:?}");
        // The slides taken keep their layouts and hashes: the edited slide alone is hashed.
        assert_eq!((small.parts.parts_hashed, large.parts.parts_hashed), (1, 1));
    }
}

/// The time of one slide edit on decks of 220 and 364 slides; run with `--ignored`.
#[test]
#[ignore = "a measurement, printed"]
fn one_edit_takes() {
    let fonts = common::app_fonts();
    let rounds = std::env::var("EDIT_ROUNDS")
        .ok()
        .and_then(|r| r.parse().ok())
        .unwrap_or(5);
    let counts: Vec<usize> = std::env::var("EDIT_COUNTS")
        .ok()
        .map(|c| c.split(',').filter_map(|n| n.parse().ok()).collect())
        .unwrap_or(vec![220, 364]);
    for count in counts {
        let runs = edits(count, false, rounds, &fonts);
        let times: Vec<String> = runs
            .iter()
            .map(|e| format!("{:.1}ms", e.took.as_secs_f64() * 1000.0))
            .collect();
        println!(
            "{count} slides: {}  {:?}",
            times.join(" "),
            visited(&runs[rounds - 1].work)
        );
    }
}

/// A stroke across the middle of a slide.
fn stroke() -> Vec<InkTrace> {
    let points = (0..8)
        .map(|i| InkPoint {
            x: 2_000_000.0 + f64::from(i) * 360_000.0,
            y: 3_000_000.0 + f64::from(i % 3) * 360_000.0,
            pressure: Some(0.75),
        })
        .collect();
    vec![InkTrace {
        brush: InkBrush::default(),
        points,
        at: None,
    }]
}

/// Applies `edit` to the ink of the middle slide of the imported `files` the way a session
/// does (the patches of the slide's source and the InkML file it adds or takes out), builds
/// again through `memo`, checks the memoized build equals the full build and answers the
/// work the build counted and the ink file the edit added.
fn ink_edit_build(
    files: &mut Files,
    memo: &mut Memo,
    fonts: &Arc<AppFonts>,
    edit: &InkEdit,
) -> (EditWork, Vec<String>) {
    let built = memo
        .kept()
        .cloned()
        .expect("the deck was built before the edit");
    let deck_model = DeckModel::of(&built);
    let middle = deck_model.deck.slides.len() / 2;
    let root = &memo.evaluated().expect("the build keeps its tree").root;
    let change = slide_ink_edit(
        &built,
        root,
        &*files,
        middle,
        slice::from_ref(edit),
        &|_| false,
    )
    .expect("the middle slide takes the ink edit");
    let mut changed = BTreeSet::new();
    for p in &change.patches {
        let mut text = String::from_utf8(files[&p.file].clone()).expect("a source is text");
        text.replace_range(p.range.clone(), &p.text);
        files.insert(p.file.clone(), text.into_bytes());
        changed.insert(p.file.clone());
    }
    for (path, bytes) in &change.files {
        match bytes {
            Some(bytes) => files.insert(path.clone(), bytes.clone()),
            None => files.remove(path),
        };
        changed.insert(path.clone());
    }
    let before = common::counts(memo);
    let kept = memo
        .build(files, ENTRY, Some(fonts), &Changed::Files(changed))
        .expect("the deck builds again");
    let work = delta(before, common::counts(memo));
    let full = build(files, ENTRY, Some(fonts)).expect("the full build succeeds");
    assert!(
        kept == full,
        "the memoized build differs from the full build"
    );
    (work, change.added)
}

/// Adding a stroke to a slide and taking it out again hashes the slide the edit wrote and no
/// other, however many slides the imported deck has: the file the edit adds or removes is
/// no input of any other slide's layout, and the slides the build before held are the basis
/// the hashes of the unchanged ones are taken from.
#[test]
fn one_ink_edit_hashes_one_slide_in_a_deck_ten_times_larger() {
    let fonts = common::app_fonts();
    let options = ImportOptions {
        form: ImportForm::Literal,
        ..ImportOptions::default()
    };
    for count in [10, 100] {
        let package = export_pptx(&synthetic(count, false), ENTRY, Some(&fonts)).expect("exports");
        let mut files = import_pptx_with_options(&package, &options)
            .expect("imports")
            .files;
        let mut memo = Memo::default();
        memo.build(&files, ENTRY, Some(&fonts), &Changed::All)
            .expect("the imported deck builds");
        let (added, ink) = ink_edit_build(
            &mut files,
            &mut memo,
            &fonts,
            &InkEdit::Add { traces: stroke() },
        );
        assert_eq!(
            added.parts.parts_hashed, 1,
            "{count} slides, one stroke added"
        );
        assert_eq!(
            added.modules_compared, 1,
            "{count} slides: no module but the one the edit changed was read"
        );
        assert_eq!(
            added.modules_rerun, 1,
            "{count} slides: the slide's module alone ran, its element put in the tree"
        );
        let [asset] = ink.as_slice() else {
            panic!("the edit adds one ink file: {ink:?}");
        };
        let (removed, _) = ink_edit_build(
            &mut files,
            &mut memo,
            &fonts,
            &InkEdit::Remove {
                asset: asset.clone(),
            },
        );
        assert_eq!(
            removed.parts.parts_hashed, 1,
            "{count} slides, the stroke taken out"
        );
        assert_eq!(
            removed.modules_compared, 1,
            "{count} slides, the stroke taken out"
        );
        assert_eq!(
            removed.modules_rerun, 1,
            "{count} slides, the stroke taken out"
        );
    }
}

/// Hides the middle slide of `files` and shows it again, `rounds` times by turns, through the
/// patches the session applies and the memoized build; answers each edit's time.
fn hides(
    files: &mut Files,
    memo: &mut Memo,
    fonts: &Arc<AppFonts>,
    rounds: usize,
) -> Vec<Duration> {
    let built = memo
        .build(files, ENTRY, Some(fonts), &Changed::All)
        .expect("the deck builds");
    let middle = DeckModel::of(&built).deck.slides.len() / 2;
    let mut built = built;
    let mut out = Vec::new();
    for round in 0..rounds {
        let start = Instant::now();
        let patches =
            slides_hidden_patches(&built, &*files, &BTreeSet::from([middle]), round % 2 == 0)
                .expect("the slide's state is written on its element");
        let mut changed = BTreeSet::new();
        for p in patches {
            let mut text = String::from_utf8(files[&p.file].clone()).expect("a source is text");
            text.replace_range(p.range.clone(), &p.text);
            files.insert(p.file.clone(), text.into_bytes());
            changed.insert(p.file);
        }
        built = memo
            .build(files, ENTRY, Some(fonts), &Changed::Files(changed))
            .expect("the deck builds");
        out.push(start.elapsed());
        assert_eq!(
            DeckModel::of(&built).deck.slides[middle].slide.show == Some(false),
            round % 2 == 0
        );
    }
    out
}

fn ms(times: &[Duration]) -> String {
    times
        .iter()
        .map(|t| format!("{:.1}ms", t.as_secs_f64() * 1000.0))
        .collect::<Vec<_>>()
        .join(" ")
}

/// The time of hiding one slide and showing it again on decks of 220 and 364 slides, from a
/// deck folder and from a PPTX file (the package written again beside the imported sources'
/// patch and build); run with `--ignored`.
#[test]
#[ignore = "a measurement, printed"]
fn one_hide_takes() {
    let fonts = common::app_fonts();
    let rounds = std::env::var("EDIT_ROUNDS")
        .ok()
        .and_then(|r| r.parse().ok())
        .unwrap_or(6);
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("one-hide");
    std::fs::create_dir_all(&dir).expect("a scratch folder");
    let counts: Vec<usize> = std::env::var("EDIT_COUNTS")
        .ok()
        .map(|c| c.split(',').filter_map(|n| n.parse().ok()).collect())
        .unwrap_or(vec![220, 364]);
    for count in counts {
        let mut files = synthetic(count, false);
        let folder = hides(&mut files, &mut Memo::default(), &fonts, rounds);
        println!("{count} slides, folder: {}", ms(&folder));

        let package = export_pptx(&synthetic(count, false), ENTRY, Some(&fonts)).expect("exports");
        let file = dir.join(format!("deck-{count}.pptx"));
        std::fs::write(&file, &package).expect("written");
        let options = ImportOptions {
            form: ImportForm::Literal,
            ..ImportOptions::default()
        };
        let mut imported = import_pptx_with_options(&package, &options)
            .expect("imports")
            .files;
        let mut memo = Memo::default();
        let middle = count / 2;
        let id = common::slide_at(&package, middle);
        let mut rewrites = Vec::new();
        for round in 0..rounds {
            let start = Instant::now();
            let bytes = std::fs::read(&file).expect("read");
            let written = set_slides_hidden(
                &bytes,
                &BTreeSet::from([id]),
                round % 2 == 0,
                &ReadLimits::default(),
                None,
            )
            .expect("rewritten")
            .bytes;
            write_by_rename(&file, &written).expect("written");
            rewrites.push(start.elapsed());
        }
        let sources = hides(&mut imported, &mut memo, &fonts, rounds);
        let both: Vec<Duration> = rewrites
            .iter()
            .zip(&sources)
            .map(|(a, b)| *a + *b)
            .collect();
        println!(
            "{count} slides, pptx ({} KiB): package {} | sources {} | together {}",
            package.len() / 1024,
            ms(&rewrites),
            ms(&sources),
            ms(&both)
        );
    }
}

/// The time of the edit whose evaluation starts the engine anew (the module instances edits
/// set aside past their bound), beside the ordinary edits before and after it, at the slide
/// counts `EDIT_COUNTS` names; run with `--ignored`.
#[test]
#[ignore = "a measurement, printed"]
fn one_restart_takes() {
    let fonts = common::app_fonts();
    let counts: Vec<usize> = std::env::var("EDIT_COUNTS")
        .ok()
        .map(|c| c.split(',').filter_map(|n| n.parse().ok()).collect())
        .unwrap_or(vec![20, 200, 400]);
    for count in counts {
        let mut files = synthetic(count, false);
        let mut memo = Memo::default();
        memo.build(&files, ENTRY, Some(&fonts), &Changed::All)
            .expect("the synthetic deck builds");
        let path = format!("slides/s{}.tsx", count / 2);
        let mut ordinary = Vec::new();
        let mut round = 0;
        let mut restarts = Vec::new();
        while restarts.len() < 2 && round < 5000 {
            files.insert(
                path.clone(),
                slide(count / 2, &format!("edit{round}")).into_bytes(),
            );
            let before = common::counts(&memo);
            let start = Instant::now();
            memo.build(
                &files,
                ENTRY,
                Some(&fonts),
                &Changed::Files(BTreeSet::from([path.clone()])),
            )
            .expect("the edited deck builds");
            let took = start.elapsed();
            if delta(before, common::counts(&memo)).full_evaluations > 0 {
                restarts.push((round, took));
            } else {
                ordinary.push(took);
            }
            round += 1;
        }
        ordinary.sort();
        let median = ordinary
            .get(ordinary.len() / 2)
            .copied()
            .unwrap_or_default();
        println!(
            "{count} slides: restarts {}  ordinary median {:.1}ms",
            restarts
                .iter()
                .map(|(r, t)| format!("round {r} {:.1}ms", t.as_secs_f64() * 1000.0))
                .collect::<Vec<_>>()
                .join(", "),
            median.as_secs_f64() * 1000.0
        );
    }
}

/// The deck of `count` slides edited until its engine nears the bound past which an edit starts a
/// new one; then a spare engine is started on another thread (as a session runs it on its long
/// jobs), `lag` more edits are made while it starts, and it is taken. Answers the memo, the files,
/// the round reached, the time of the edit that took the spare and its work, and the median of
/// the ordinary edits.
fn swap(
    count: usize,
    lag: usize,
    fonts: &Arc<AppFonts>,
) -> (Memo, Files, usize, Duration, EditWork, Duration) {
    let mut files = synthetic(count, false);
    let mut memo = Memo::default();
    memo.build(&files, ENTRY, Some(fonts), &Changed::All)
        .expect("the synthetic deck builds");
    let path = format!("slides/s{}.tsx", count / 2);
    let mut ordinary = Vec::new();
    let mut round = 0;
    let edit = |memo: &mut Memo, files: &mut Files, round: usize| {
        files.insert(
            path.clone(),
            slide(count / 2, &format!("edit{round}")).into_bytes(),
        );
        let before = common::counts(memo);
        let start = Instant::now();
        memo.build(
            files,
            ENTRY,
            Some(fonts),
            &Changed::Files(BTreeSet::from([path.clone()])),
        )
        .expect("the edited deck builds");
        (start.elapsed(), delta(before, common::counts(memo)))
    };
    while !memo.wants_spare(ENTRY) {
        assert!(round < 5000, "no spare asked for in 5000 edits");
        let (took, work) = edit(&mut memo, &mut files, round);
        assert_eq!(
            work.full_evaluations, 0,
            "round {round}: started anew before a spare"
        );
        ordinary.push(took);
        round += 1;
    }
    let request = memo
        .spare_request(&files, ENTRY)
        .expect("the modules transform");
    let started = std::thread::spawn(move || request.start());
    for _ in 0..lag {
        let (took, _) = edit(&mut memo, &mut files, round);
        ordinary.push(took);
        round += 1;
    }
    let spare = started
        .join()
        .expect("the spare's thread ends")
        .expect("the spare starts");
    memo.take_spare(spare);
    let (took, work) = edit(&mut memo, &mut files, round);
    round += 1;
    ordinary.sort();
    let median = ordinary[ordinary.len() / 2];
    (memo, files, round, took, work, median)
}

/// A spare engine started on another thread while edits go on and taken before the bound keeps
/// every edit from starting the engine itself: the edit that takes it runs again only the
/// module the edits changed, and it and the edits after it build as the full build.
#[test]
fn a_spare_engine_taken_before_the_bound_keeps_every_edit_from_starting_one() {
    let fonts = common::app_fonts();
    let count = 20;
    let (mut memo, mut files, round, _, work, _) = swap(count, 3, &fonts);
    assert_eq!(work.full_evaluations, 0, "{work:?}");
    assert_eq!(memo.work().spares_taken, 1);
    let same_as_full = |memo: &Memo, files: &Files| {
        let full = build(files, ENTRY, Some(&fonts));
        assert!(
            matches!((memo.kept(), &full), (Some(a), Ok(b)) if a == b),
            "the memoized build differs from the full build"
        );
    };
    same_as_full(&memo, &files);
    // As many edits again as brought the old engine to its bound: the spare holds them.
    let path = format!("slides/s{}.tsx", count / 2);
    for r in round..round + 100 {
        files.insert(
            path.clone(),
            slide(count / 2, &format!("after{r}")).into_bytes(),
        );
        let before = common::counts(&memo);
        memo.build(
            &files,
            ENTRY,
            Some(&fonts),
            &Changed::Files(BTreeSet::from([path.clone()])),
        )
        .expect("the edited deck builds");
        let work = delta(before, common::counts(&memo));
        assert_eq!(work.full_evaluations, 0, "{work:?}");
        assert_eq!(work.modules_handed, 2, "{work:?}");
    }
    same_as_full(&memo, &files);
}

/// The time of the edit that takes a spare engine (its slides compared with the ones kept, as
/// after any evaluation anew) beside the ordinary edits, at the slide counts `EDIT_COUNTS` names;
/// run with `--ignored`.
#[test]
#[ignore = "a measurement, printed"]
fn one_swap_takes() {
    let fonts = common::app_fonts();
    let counts: Vec<usize> = std::env::var("EDIT_COUNTS")
        .ok()
        .map(|c| c.split(',').filter_map(|n| n.parse().ok()).collect())
        .unwrap_or(vec![20, 200, 400]);
    for count in counts {
        let (_, _, round, took, work, median) = swap(count, 3, &fonts);
        println!(
            "{count} slides: swap at round {round} {:.1}ms (children compared {}, repointed {})  ordinary median {:.1}ms",
            took.as_secs_f64() * 1000.0,
            work.children_compared,
            work.subtrees_repointed,
            median.as_secs_f64() * 1000.0
        );
    }
}
