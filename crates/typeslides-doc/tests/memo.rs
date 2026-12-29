//! The memoized build equals the full build, and writes again only the slides an edit
//! reaches.

use crate::common;

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

use serde_json::{Value, json};
use typecore_doc::Built;
use typecore_doc::Changed;
use typecore_doc::DocError;
use typecore_doc::Files;
use typecore_model::assets::AssetSource;
use typecore_ooxml::write_fragment;
use typeslides_doc::{CONFIG, DeckModel, ENTRY, Memo, PLAN, build, read_folder};

fn quarterly() -> Files {
    read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
        .expect("the quarterly deck reads")
}

/// `files` with `from` replaced by `to` in `path`, once.
fn edit(files: &mut Files, path: &str, from: &str, to: &str) {
    let text = String::from_utf8(files[path].clone()).unwrap();
    assert!(text.contains(from), "{path} has no {from:?}");
    files.insert(path.into(), text.replacen(from, to, 1).into_bytes());
}

/// Two builds are the same deck, layout and diagnostics.
fn assert_same(a: &Built, b: &Built) {
    assert!(a == b, "the builds differ");
}

/// How many times a repeated edit is made.
const K: usize = 20;

fn changed(paths: &[&str]) -> Changed {
    Changed::Files(
        paths
            .iter()
            .map(|p| (*p).to_string())
            .collect::<BTreeSet<_>>(),
    )
}

/// The slides of `after` that are not the very slides of `before` at the same place.
fn copied(before: &Built, after: &Built) -> Vec<usize> {
    let after_model = DeckModel::of(after);
    let before_model = DeckModel::of(before);
    (0..after_model.deck.slides.len())
        .filter(|&s| {
            before_model
                .deck
                .slides
                .get(s)
                .is_none_or(|b| !Arc::ptr_eq(b, &after_model.deck.slides[s]))
        })
        .collect()
}

/// A build after an edit to one slide holds the other slides of the build before as they
/// were, not copies of them, laid out or not; the edited slide alone is new. A build with no
/// edit shares every slide, and both still equal the full build.
/// The deck a build's model reads is the build's own deck, in a full build and in the memo's
/// builds before and after an edit.
#[test]
fn the_model_of_a_build_is_its_deck() {
    let fonts = common::app_fonts();
    let mut files = quarterly();
    let the_deck = |built: &Built| {
        assert!(
            built.model.as_any().downcast_ref::<DeckModel>().is_some(),
            "the model is the deck"
        );
    };
    the_deck(&build(&files, ENTRY, Some(&fonts)).unwrap());
    let mut memo = Memo::default();
    the_deck(
        &memo
            .build(&files, ENTRY, Some(&fonts), &Changed::All)
            .unwrap(),
    );
    edit(
        &mut files,
        "slides/summary.tsx",
        "요약</Title>",
        "요약 정리</Title>",
    );
    the_deck(
        &memo
            .build(
                &files,
                ENTRY,
                Some(&fonts),
                &changed(&["slides/summary.tsx"]),
            )
            .unwrap(),
    );
}

#[test]
fn an_edit_to_one_slide_copies_that_slide_alone() {
    let fonts = common::app_fonts();
    let mut files = quarterly();
    let mut memo = Memo::default();
    let first = memo
        .build(&files, ENTRY, Some(&fonts), &Changed::All)
        .unwrap();
    let again = memo
        .build(&files, ENTRY, Some(&fonts), &changed(&[]))
        .unwrap();
    assert_eq!(
        copied(&first, &again),
        Vec::<usize>::new(),
        "nothing changed"
    );
    let summary = DeckModel::of(&first)
        .deck
        .slides
        .iter()
        .position(|s| s.key == "summary")
        .expect("the quarterly deck has its summary slide");
    for k in 0..K {
        let before = memo
            .build(&files, ENTRY, Some(&fonts), &changed(&[]))
            .unwrap();
        let (from, to) = match k % 2 {
            0 => ("요약</Title>", "요약 정리</Title>"),
            _ => ("요약 정리</Title>", "요약</Title>"),
        };
        edit(&mut files, "slides/summary.tsx", from, to);
        let after = memo
            .build(
                &files,
                ENTRY,
                Some(&fonts),
                &changed(&["slides/summary.tsx"]),
            )
            .unwrap();
        assert_eq!(copied(&before, &after), vec![summary], "edit {k}");
        assert_same(&after, &build(&files, ENTRY, Some(&fonts)).unwrap());
    }
}

#[test]
fn an_edit_to_one_slide_writes_that_slide_alone() {
    let fonts = common::app_fonts();
    let mut files = quarterly();
    let mut memo = Memo::default();
    let first = memo
        .build(&files, ENTRY, Some(&fonts), &Changed::All)
        .unwrap();
    assert_same(&first, &build(&files, ENTRY, Some(&fonts)).unwrap());
    let first_model = DeckModel::of(&first);
    let slides = first_model.deck.slides.len() as u64;
    let work = memo.work();
    assert_eq!(
        (work.parts.parts_built, work.parts.parts_reused),
        (slides, 0)
    );
    // The slides with charts, diagrams, tags and comments are kept with what they add.
    assert_eq!(memo.held_slides() as u64, slides);

    edit(
        &mut files,
        "slides/summary.tsx",
        "요약</Title>",
        "요약 정리</Title>",
    );
    let second = memo
        .build(
            &files,
            ENTRY,
            Some(&fonts),
            &changed(&["slides/summary.tsx"]),
        )
        .unwrap();
    assert_same(&second, &build(&files, ENTRY, Some(&fonts)).unwrap());
    let work = memo.work();
    assert_eq!(
        (work.parts.parts_built - slides, work.parts.parts_reused),
        (1, slides - 1),
        "only the edited slide is written again"
    );
}

/// The cover with a chart, a diagram, a comment by a new author, a legacy comment by a new
/// author and tags: every part the slides after it share moves by one.
fn add_shared_parts_to_the_cover(files: &mut Files, chart_key: bool) {
    let key = if chart_key { r#"key="extra" "# } else { "" };
    files.insert(
        "slides/cover.tsx".into(),
        format!(
            r#"import {{ BarChart, Comment, Placeholder, P, SmartArt, Slide, Title }} from "@typeslides/components";
import {{ CoverComment }} from "./plan-comment";

export default function Cover() {{
  return (
    <Slide layout="title-content" key="cover">
      <Title>SlideGlance 2 분기 보고</Title>
      <Placeholder key="body" type="body" idx={{1}} tags={{{{ source: "cover" }}}}>
        <P>표지</P>
      </Placeholder>
      <BarChart
        {key}frame={{{{ x: "1.27cm", y: "4.45cm", width: "10cm", height: "8cm" }}}}
        categories={{["가", "나"]}}
        series={{[{{ name: "값", values: [1, 2] }}]}}
      />
      <SmartArt
        key="extra-steps"
        frame={{{{ x: "12cm", y: "4.45cm", width: "10cm", height: "6cm" }}}}
        layout="process"
        items={{["하나", "둘"]}}
      />
      <Comment key="cover-note" author="최민" initials="CM" created="2026-10-02T09:00:00.000">
        표지 확인
      </Comment>
      <CoverComment />
    </Slide>
  );
}}
"#
        )
        .into_bytes(),
    );
    // In the module that already holds the plan's legacy comment, so the modules' lint
    // profiles, which every kept slide depends on, stay the same.
    let plan_comment = String::from_utf8(files["slides/plan-comment.tsx"].clone()).unwrap();
    files.insert(
        "slides/plan-comment.tsx".into(),
        format!(
            r#"{plan_comment}
export function CoverComment() {{
  return (
    <LegacyComment author="정하늘" created="2026-09-29T15:00:00.000" pos={{{{ x: 20, y: 20 }}}}>
      표지 문구
    </LegacyComment>
  );
}}
"#
        )
        .into_bytes(),
    );
}

#[test]
fn slides_after_a_change_to_the_shared_parts_are_taken_with_their_parts_renumbered() {
    let fonts = common::app_fonts();
    let mut files = quarterly();
    let original = files.clone();
    let mut memo = Memo::default();
    let first = memo
        .build(&files, ENTRY, Some(&fonts), &Changed::All)
        .unwrap();
    let first_model = DeckModel::of(&first);
    let slides = first_model.deck.slides.len() as u64;
    add_shared_parts_to_the_cover(&mut files, true);
    let paths = ["slides/cover.tsx", "slides/plan-comment.tsx"];
    let moved = memo
        .build(&files, ENTRY, Some(&fonts), &changed(&paths))
        .unwrap();
    let full = build(&files, ENTRY, Some(&fonts)).unwrap();
    let full_model = DeckModel::of(&full);
    assert!(full_model.deck.charts.len() > first_model.deck.charts.len());
    assert!(full_model.deck.legacy_authors.len() > first_model.deck.legacy_authors.len());
    assert_same(&moved, &full);
    let work = memo.work();
    assert_eq!(
        (work.parts.parts_built - slides, work.parts.parts_reused),
        (1, slides - 1),
        "the cover is written, the slides after it are taken"
    );
    // Back: every part moves back by one.
    let restored = memo
        .build(&original, ENTRY, Some(&fonts), &changed(&paths))
        .unwrap();
    assert_same(&restored, &build(&original, ENTRY, Some(&fonts)).unwrap());
    assert_eq!(memo.work().parts.parts_reused, 2 * (slides - 1));
}

#[test]
fn a_moved_slide_that_names_its_own_part_by_number_is_written_again() {
    let fonts = common::app_fonts();
    let mut files = quarterly();
    // `chart:0` names the slide's own first chart while no slide before it has one.
    edit(
        &mut files,
        "slides/charts.tsx",
        "      <PieChart",
        "      <Picture key=\"odd\" src=\"chart:0\" geometry=\"rect\"\n               frame={{ x: \"1cm\", y: \"1cm\", width: \"1cm\", height: \"1cm\" }} />\n      <PieChart",
    );
    edit(
        &mut files,
        "slides/charts.tsx",
        "import { BarChart, PieChart,",
        "import { BarChart, PieChart, Picture,",
    );
    let mut memo = Memo::default();
    let first = memo
        .build(&files, ENTRY, Some(&fonts), &Changed::All)
        .unwrap();
    let first_model = DeckModel::of(&first);
    let slides = first_model.deck.slides.len() as u64;
    add_shared_parts_to_the_cover(&mut files, true);
    let paths = ["slides/cover.tsx", "slides/plan-comment.tsx"];
    let built = memo
        .build(&files, ENTRY, Some(&fonts), &changed(&paths))
        .unwrap();
    assert_same(&built, &build(&files, ENTRY, Some(&fonts)).unwrap());
    let work = memo.work();
    assert_eq!(
        (work.parts.parts_built - slides, work.parts.parts_reused),
        (2, slides - 2),
        "the cover and the slide naming a chart by number are written"
    );
}

#[test]
fn a_moved_slide_with_findings_is_written_again() {
    let fonts = common::app_fonts();
    let mut files = quarterly();
    // A SmartArt with no key is `diagram:1` in its finding, and `diagram:2` once the cover
    // adds a diagram.
    edit(
        &mut files,
        "slides/plan.tsx",
        "        key=\"loop\"\n",
        "        bogus=\"x\"\n",
    );
    let mut memo = Memo::default();
    let first = memo.build(&files, ENTRY, Some(&fonts), &Changed::All);
    let full = build(&files, ENTRY, Some(&fonts));
    let diagnostics = |r: &Result<Built, DocError>| match r {
        Ok(_) => panic!("the deck builds"),
        Err(e) => format!("{:?}", e.diagnostics()),
    };
    assert_eq!(diagnostics(&first), diagnostics(&full));
    assert!(diagnostics(&first).contains("diagram:1"));
    add_shared_parts_to_the_cover(&mut files, true);
    let paths = ["slides/cover.tsx", "slides/plan-comment.tsx"];
    let moved = memo.build(&files, ENTRY, Some(&fonts), &changed(&paths));
    let full = build(&files, ENTRY, Some(&fonts));
    assert!(diagnostics(&full).contains("diagram:2"));
    assert_eq!(diagnostics(&moved), diagnostics(&full));
}

#[test]
fn repeating_an_edit_k_times_keeps_the_kept_slides_and_their_parts_flat() {
    let fonts = common::app_fonts();
    let mut files = quarterly();
    let original = files.clone();
    let mut with_parts = files.clone();
    add_shared_parts_to_the_cover(&mut with_parts, true);
    let paths = ["slides/cover.tsx", "slides/plan-comment.tsx"];
    let mut memo = Memo::default();
    memo.build(&files, ENTRY, Some(&fonts), &Changed::All)
        .unwrap();
    let mut held = Vec::new();
    for i in 0..K {
        files = if i % 2 == 0 {
            with_parts.clone()
        } else {
            original.clone()
        };
        let built = memo
            .build(&files, ENTRY, Some(&fonts), &changed(&paths))
            .unwrap();
        let deck_model = DeckModel::of(&built);
        held.push((
            memo.held(),
            memo.held_slides(),
            deck_model.deck.charts.len(),
            deck_model.deck.diagrams.len(),
            deck_model.deck.authors.len(),
            deck_model.deck.tags.len(),
        ));
    }
    // The edits alternate, so what the memo keeps repeats every second edit.
    assert!(
        (2..K).all(|i| held[i] == held[i - 2]),
        "what the memo holds grows with repetition: {held:?}"
    );
    assert_eq!(
        memo.work().parts.parts_reused,
        K as u64 * (held[0].1 as u64 - 1)
    );
}

#[test]
fn a_change_to_the_container_props_of_a_slides_layout_writes_the_slide_again() {
    let fonts = common::app_fonts();
    let mut files = quarterly();
    let mut memo = Memo::default();
    let first = memo
        .build(&files, ENTRY, Some(&fonts), &Changed::All)
        .unwrap();
    let first_model = DeckModel::of(&first);
    let slides = first_model.deck.slides.len() as u64;
    // Every slide names this layout, so every one takes its slide-root props.
    edit(
        &mut files,
        "masters/corporate.tsx",
        r#"type="obj">"#,
        r#"type="obj" flexDirection="column">"#,
    );
    let built = memo
        .build(
            &files,
            ENTRY,
            Some(&fonts),
            &changed(&["masters/corporate.tsx"]),
        )
        .unwrap();
    assert_same(&built, &build(&files, ENTRY, Some(&fonts)).unwrap());
    let work = memo.work();
    assert_eq!(
        (work.parts.parts_built, work.parts.parts_reused),
        (2 * slides, 0)
    );
}

#[test]
fn a_change_to_a_file_that_is_not_a_module_builds_again() {
    let fonts = common::app_fonts();
    let mut files = quarterly();
    let mut memo = Memo::default();
    memo.build(&files, ENTRY, Some(&fonts), &Changed::All)
        .unwrap();
    let logo = files["img/logo.png"].clone();
    let blue = std::fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../testing/feature-deck/deck/media/pictures-swatch.png"),
    )
    .expect("the swatch reads");
    assert_ne!(logo, blue);
    files.insert("img/logo.png".into(), blue);
    let built = memo
        .build(&files, ENTRY, Some(&fonts), &changed(&["img/logo.png"]))
        .unwrap();
    assert_same(&built, &build(&files, ENTRY, Some(&fonts)).unwrap());
    assert_eq!(
        memo.work().builds,
        2,
        "the tree is the same, a picture is not"
    );
}

/// A deck's files read again from a copy of them.
struct Copy(Files);

impl AssetSource for Copy {
    fn read(&self, path: &str) -> Result<Vec<u8>, String> {
        self.0
            .get(path)
            .cloned()
            .ok_or_else(|| format!("no {path}"))
    }
}

#[test]
fn a_build_with_a_source_releases_its_assets_to_the_budget_in_every_copy() {
    let files = quarterly();
    let mut memo = Memo::default();
    let full = memo.build(&files, ENTRY, None, &Changed::All).unwrap();
    let full_model = DeckModel::of(&full);
    let held = full_model.deck.assets.retained_bytes();
    let largest = full_model
        .deck
        .assets
        .iter()
        .map(|(_, bytes)| bytes.len())
        .max()
        .unwrap();
    assert!(held > largest, "the deck has more than one asset: {held}");
    let budget = held - largest;
    memo.release_assets(Arc::new(Copy(files.clone())), budget);
    // The tree is unchanged: the kept build is returned, released when the source came.
    let kept = memo
        .build(&files, ENTRY, None, &Changed::Files(BTreeSet::new()))
        .unwrap();
    assert_eq!(memo.work().builds, 1);
    let kept_model = DeckModel::of(&kept);
    assert!(kept_model.deck.assets.retained_bytes() <= budget);
    // A new build releases too, and a released asset loads again through the source.
    let built = memo.build(&files, ENTRY, None, &Changed::All).unwrap();
    assert_eq!(memo.work().builds, 2);
    let deck_model = DeckModel::of(&built);
    assert!(deck_model.deck.assets.retained_bytes() <= budget);
    let released: Vec<String> = deck_model
        .deck
        .assets
        .paths()
        .filter(|p| deck_model.deck.assets.get(p).is_none())
        .map(str::to_string)
        .collect();
    assert!(!released.is_empty());
    for path in released {
        assert_eq!(
            &*deck_model.deck.assets.load(&path).unwrap(),
            files[&path].as_slice()
        );
    }
}

/// The rules the review checks by are no input of a build: an edit of them writes no slide
/// again, and one that leaves the config unreadable is reported, as the full build reports it.
#[test]
fn an_edit_of_the_format_rules_writes_no_slide_again() {
    let fonts = common::app_fonts();
    let mut files = quarterly();
    let mut memo = Memo::default();
    let before = memo
        .build(&files, ENTRY, Some(&fonts), &Changed::All)
        .unwrap();
    let mut config: Value = serde_json::from_slice(&files[CONFIG]).unwrap();
    config["policy"]["minFontSize"] = json!("13pt");
    config["review"] = json!({ "kept": [] });
    files.insert(CONFIG.into(), serde_json::to_vec(&config).unwrap());
    let after = memo
        .build(&files, ENTRY, Some(&fonts), &changed(&[CONFIG]))
        .unwrap();
    assert_eq!(copied(&before, &after), Vec::<usize>::new());
    assert_same(&after, &build(&files, ENTRY, Some(&fonts)).unwrap());

    config["policy"]["minFontSize"] = json!("13");
    files.insert(CONFIG.into(), serde_json::to_vec(&config).unwrap());
    let told = |built: Result<Built, DocError>| built.err().map(|e| e.to_string());
    let unread = told(memo.build(&files, ENTRY, Some(&fonts), &changed(&[CONFIG])));
    assert!(unread.is_some());
    assert_eq!(unread, told(build(&files, ENTRY, Some(&fonts))));
}

#[test]
fn a_plan_file_edit_keeps_the_build() {
    let mut files = quarterly();
    let mut memo = Memo::default();
    let first = memo.build(&files, ENTRY, None, &Changed::All).unwrap();
    files.insert(PLAN.into(), b"{}".to_vec());
    let kept = memo.build(&files, ENTRY, None, &changed(&[PLAN])).unwrap();
    assert_eq!(memo.work().builds, 1);
    assert_same(&first, &kept);
    // Any other file that is not a module builds again.
    files.insert("img/extra.png".into(), b"png".to_vec());
    memo.build(&files, ENTRY, None, &changed(&["img/extra.png"]))
        .unwrap();
    assert_eq!(memo.work().builds, 2);
}

/// The quarterly deck holds a SmartArt diagram, whose layout rules state `NaN` factors: a
/// build of it equals itself and another build of the same files.
#[test]
fn a_build_holding_nan_rule_factors_equals_itself() {
    let fonts = common::app_fonts();
    let files = quarterly();
    let built = build(&files, ENTRY, Some(&fonts)).unwrap();
    let written: Vec<String> = DeckModel::of(&built)
        .deck
        .diagrams
        .iter()
        .filter_map(|d| d.layout.as_ref())
        .map(|layout| write_fragment(layout, "dgm:layoutDef"))
        .collect();
    assert!(
        written.iter().any(|xml| xml.contains(r#"fact="NaN""#)),
        "the deck holds no layout rule with a NaN factor"
    );
    assert!(built == built.clone(), "a build differs from its copy");
    assert_same(&built, &build(&files, ENTRY, Some(&fonts)).unwrap());
}

/// A memo first built on a worker and handed to another thread, as the editor opens a deck,
/// builds an edit there as the full build does, reusing the slides the worker built.
#[test]
fn a_memo_built_on_a_worker_builds_an_edit_on_another_thread_as_the_full_build_does() {
    let fonts = common::app_fonts();
    let files = quarterly();
    let worker_fonts = Arc::clone(&fonts);
    let (mut memo, mut files, first) = std::thread::spawn(move || {
        let mut memo = Memo::default();
        let first = memo
            .build(&files, ENTRY, Some(&worker_fonts), &Changed::All)
            .unwrap();
        (memo, files, first)
    })
    .join()
    .unwrap();
    edit(
        &mut files,
        "slides/summary.tsx",
        "요약</Title>",
        "요약 정리</Title>",
    );
    let after = memo
        .build(
            &files,
            ENTRY,
            Some(&fonts),
            &changed(&["slides/summary.tsx"]),
        )
        .unwrap();
    let summary = DeckModel::of(&first)
        .deck
        .slides
        .iter()
        .position(|s| s.key == "summary")
        .expect("the quarterly deck has its summary slide");
    assert_eq!(copied(&first, &after), vec![summary]);
    assert_same(&after, &build(&files, ENTRY, Some(&fonts)).unwrap());
}
