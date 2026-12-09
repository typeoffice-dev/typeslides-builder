//! Where each slide's comments were written ([`DeckModel::comments`]), on the full build and on
//! the incremental path: a slide taken from the build before keeps its record, and a slide
//! whose comment moved in its module, or whose call of the component writing the comment moved,
//! holds the record a full build makes. The index of the slides each comment element yields
//! comments on ([`DeckModel::comment_index`]) is the one a full build makes after every edit,
//! and so is the tally of the slides holding comments and ink ([`DeckModel::tally`]), which
//! counts the slides the deck holds.

use std::collections::BTreeSet;
use std::path::Path;

use typecore_doc::Built;
use typecore_doc::Changed;
use typecore_doc::Files;
use typecore_registry::diagnostic::Site;
use typeslides_doc::{DeckModel, ENTRY, Memo, build, read_folder};
use typeslides_registry::SlideTally;

fn quarterly() -> Files {
    read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
        .expect("the quarterly deck reads")
}

fn edit(files: &mut Files, path: &str, from: &str, to: &str) {
    let text = String::from_utf8(files[path].clone()).expect("UTF-8");
    assert!(text.contains(from), "{path} has no {from:?}");
    files.insert(path.into(), text.replacen(from, to, 1).into_bytes());
}

fn changed(path: &str) -> Changed {
    Changed::Files(BTreeSet::from([path.to_string()]))
}

/// The comment sites of the slide keyed `key`.
fn sites<'b>(built: &'b Built, key: &str) -> &'b [Option<Site>] {
    let model = DeckModel::of(built);
    let at = model
        .deck
        .slides
        .iter()
        .position(|s| s.key == key)
        .expect("the slide is built");
    &model.comments[at]
}

/// The one comment site of the slide keyed `key`: its source's file and line, and the files
/// and lines of the calls it was built through, innermost first.
fn written(built: &Built, key: &str) -> ((String, u32), Vec<(String, u32)>) {
    let [Some(site)] = sites(built, key) else {
        panic!("slide {key} has one comment written as an element of its own");
    };
    let source = site.source.as_ref().expect("the comment has a source");
    (
        (source.file.clone(), source.line),
        site.call_stack
            .iter()
            .map(|s| (s.file.clone(), s.line))
            .collect(),
    )
}

/// A memoized build of `files` beside the full build: how many slides it took from the build
/// before, and a check that the two builds are one, comment sites included.
fn step(memo: &mut Memo, files: &Files, changed: &Changed) -> (Built, u64) {
    let before = memo.work();
    let kept = memo
        .build(files, ENTRY, None, changed)
        .expect("the deck builds");
    let reused = memo.work().parts.parts_reused - before.parts.parts_reused;
    let full = build(files, ENTRY, None).expect("the deck builds");
    assert_eq!(
        DeckModel::of(&kept).comments,
        DeckModel::of(&full).comments,
        "the memoized build's comment sites differ from the full build's"
    );
    assert_eq!(
        DeckModel::of(&kept).comment_index,
        DeckModel::of(&full).comment_index,
        "the memoized build's comment index differs from the full build's"
    );
    let model = DeckModel::of(&kept);
    assert_eq!(
        model.tally,
        SlideTally::of(model.deck.slides.iter().map(AsRef::as_ref)),
        "the memoized build's tally does not count its slides"
    );
    assert_eq!(kept, full, "the memoized build differs from the full build");
    (kept, reused)
}

#[test]
fn a_comment_is_sited_where_it_is_written_and_through_the_calls_that_built_it() {
    let built = build(&quarterly(), ENTRY, None).expect("the deck builds");
    let model = DeckModel::of(&built);
    assert_eq!(model.comments.len(), model.deck.slides.len());
    for (slide, sites) in model.deck.slides.iter().zip(model.comments.iter()) {
        assert_eq!(
            sites.len(),
            slide.comments.len() + slide.legacy_comments.len(),
            "slide {}",
            slide.key
        );
    }
    let ((file, line), calls) = written(&built, "results");
    assert_eq!((file.as_str(), line), ("slides/results.tsx", 11));
    assert!(calls.iter().all(|(f, _)| f == "deck.tsx"), "{calls:?}");
    // The legacy comment of the plan slide is written in the component the slide calls.
    let ((file, line), calls) = written(&built, "plan");
    assert_eq!((file.as_str(), line), ("slides/plan-comment.tsx", 8));
    assert_eq!(calls.first(), Some(&("slides/plan.tsx".to_string(), 23)));
}

#[test]
fn a_kept_slide_keeps_its_comment_sites_and_a_moved_comment_is_sited_where_it_stands() {
    let mut files = quarterly();
    let mut memo = Memo::default();
    let (first, _) = step(&mut memo, &files, &Changed::All);
    let slides = DeckModel::of(&first).deck.slides.len() as u64;

    // An edit of another slide takes the commented slides as they were.
    edit(&mut files, "slides/cover.tsx", "분기 보고", "분기 보고서");
    let (built, reused) = step(&mut memo, &files, &changed("slides/cover.tsx"));
    assert_eq!(reused, slides - 1);
    assert_eq!(written(&built, "plan"), written(&first, "plan"));

    // A line added above the comment in the component's module moves its source.
    edit(
        &mut files,
        "slides/plan-comment.tsx",
        "  return (\n",
        "  // The cycle's names.\n  return (\n",
    );
    let (built, reused) = step(&mut memo, &files, &changed("slides/plan-comment.tsx"));
    assert_eq!(
        reused, slides,
        "the plan slide is taken with its sites moved"
    );
    let ((_, line), _) = written(&built, "plan");
    assert_eq!(line, 9);

    // A line added above the call in the slide's module moves the call it was built through.
    edit(
        &mut files,
        "slides/plan.tsx",
        "      <PlanComment />",
        "      {/* The open question. */}\n      <PlanComment />",
    );
    let (built, _) = step(&mut memo, &files, &changed("slides/plan.tsx"));
    let (_, calls) = written(&built, "plan");
    assert_eq!(calls.first(), Some(&("slides/plan.tsx".to_string(), 24)));
}

/// The slides the comment element of the slide keyed `key` yields comments on, with how many.
fn yielded_on(built: &Built, key: &str) -> Vec<(String, u32)> {
    let [Some(site)] = sites(built, key) else {
        panic!("slide {key} has one comment written as an element of its own");
    };
    let source = site.source.as_ref().expect("the comment has a source");
    DeckModel::of(built)
        .comment_index
        .slides(source)
        .map(|(k, n)| (k.to_string(), n))
        .collect()
}

#[test]
fn the_comment_index_follows_a_call_added_moved_and_taken_away() {
    let mut files = quarterly();
    let mut memo = Memo::default();
    let (first, _) = step(&mut memo, &files, &Changed::All);
    let plan = |n| vec![("plan".to_string(), n)];
    assert_eq!(yielded_on(&first, "plan"), plan(1));
    assert_eq!(
        yielded_on(&first, "results"),
        vec![("results".to_string(), 1)]
    );

    // The component's comment called on a second slide counts there too.
    edit(
        &mut files,
        "slides/results.tsx",
        "import { Comment,",
        "import { PlanComment } from \"./plan-comment\";\nimport { Comment,",
    );
    edit(
        &mut files,
        "slides/results.tsx",
        "      <Notes>",
        "      <PlanComment />\n      <Notes>",
    );
    let (built, _) = step(&mut memo, &files, &changed("slides/results.tsx"));
    assert_eq!(
        yielded_on(&built, "plan"),
        vec![("plan".to_string(), 1), ("results".to_string(), 1)]
    );

    // Moved in its module, it counts under its new source on both slides.
    edit(
        &mut files,
        "slides/plan-comment.tsx",
        "  return (\n",
        "  // The cycle's names.\n  return (\n",
    );
    let (built, _) = step(&mut memo, &files, &changed("slides/plan-comment.tsx"));
    assert_eq!(
        yielded_on(&built, "plan"),
        vec![("plan".to_string(), 1), ("results".to_string(), 1)]
    );

    // The second call taken away, the element counts on the plan slide alone.
    edit(
        &mut files,
        "slides/results.tsx",
        "      <PlanComment />\n",
        "",
    );
    let (built, _) = step(&mut memo, &files, &changed("slides/results.tsx"));
    assert_eq!(yielded_on(&built, "plan"), plan(1));

    // A slide taken out of the deck takes its counts with it.
    edit(&mut files, "deck.tsx", "      <Plan />\n", "");
    let (built, _) = step(&mut memo, &files, &changed("deck.tsx"));
    let model = DeckModel::of(&built);
    assert!(model.deck.slides.iter().all(|s| s.key != "plan"));
    let full = build(&files, ENTRY, None).expect("the deck builds");
    assert_eq!(model.comment_index, DeckModel::of(&full).comment_index);
    assert!(
        !format!("{:?}", model.comment_index).contains("plan-comment.tsx"),
        "{:?}",
        model.comment_index
    );
}

#[test]
fn the_tally_counts_a_slide_that_takes_a_comment_and_lets_it_go() {
    let mut files = quarterly();
    let mut memo = Memo::default();
    let (first, _) = step(&mut memo, &files, &Changed::All);
    let at_first = DeckModel::of(&first).tally;
    assert_eq!(at_first.commented, 2, "plan and results hold comments");
    assert_eq!(at_first.inked, 0);

    let source = String::from_utf8(files["slides/summary.tsx"].clone()).expect("UTF-8");
    edit(
        &mut files,
        "slides/summary.tsx",
        "import { BulletList,",
        "import { PlanComment } from \"./plan-comment\";\nimport { BulletList,",
    );
    edit(
        &mut files,
        "slides/summary.tsx",
        "    </Slide>",
        "      <PlanComment />\n    </Slide>",
    );
    let (built, reused) = step(&mut memo, &files, &changed("slides/summary.tsx"));
    assert_eq!(DeckModel::of(&built).tally.commented, 3);
    assert!(
        reused > 0,
        "the other slides are taken from the build before"
    );

    files.insert("slides/summary.tsx".into(), source.into_bytes());
    let (built, _) = step(&mut memo, &files, &changed("slides/summary.tsx"));
    assert_eq!(DeckModel::of(&built).tally, at_first);
}
