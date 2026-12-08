//! A `Checker` over a run of edits: after each edit its report is the one a full analysis of the
//! same files gives, and one edit costs it the same work in a deck of 20 slides and of 200. The
//! places of its findings kept from one check to the next are the places a whole placing gives,
//! and one edit places only the edited slide's findings.

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use typecore_doc::Changed;
use typecore_doc::Files;
use typecore_doc::PlacedDiagnostic;
use typecore_lang::Outcome;
use typecore_lang::Wants;
use typeslides_doc::{ENTRY, KeptPlaces, Memo, VariantSelection, place_diagnostics, read_folder};
use typeslides_lang::{Checker, analyse};

const PLAN: &str = ".typeslides/plan.json";
const GLOSSARY: &str = ".typeslides/glossary.json";
const CONFIG: &str = ".typeslides/config.json";
const MASTER: &str = "masters/corporate.tsx";
const FONT: &str = "fonts/extra.ttf";

/// The quarterly deck's master, theme and media with `count` copies of its summary slide,
/// each in a module of its own (`slides/s<i>.tsx`, keyed `s<i>`) in the order `order` gives,
/// a plan that names every copy, and a glossary whose avoided spelling every copy writes.
struct Copies {
    files: Files,
    order: Vec<usize>,
}

impl Copies {
    fn new(count: usize) -> Copies {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly");
        let deck = read_folder(&root).expect("the quarterly deck reads");
        // Each copy also holds a text box its text overflows, a finding of the slide's own, and
        // a width written as an expression, a finding of the build's own.
        let slide = text(&deck, "slides/summary.tsx")
            .replacen("import { ", "import { Shape, TextBox, ", 1)
            .replacen(
                "      <DateTime key=\"date\" />",
                "      <TextBox key=\"note\" frame={{ x: \"1cm\", y: \"15cm\", width: \"2cm\", height: \"0.6cm\" }}>분기 실적은 계획보다 높았고 다음 분기에도 같은 흐름이 이어진다</TextBox>\n      <Shape key=\"doubled\" geometry=\"rect\" frame={{ x: \"4cm\", y: \"15cm\", width: `${2 * 3}cm`, height: \"1cm\" }} />\n      <DateTime key=\"date\" />",
                1,
            );
        let mut files: Files = deck
            .into_iter()
            .filter(|(path, _)| !path.starts_with("slides/") && path.as_str() != ENTRY)
            .collect();
        for i in 0..count {
            let copy = slide.replace("key=\"summary\"", &format!("key=\"s{i}\""));
            files.insert(module(i), copy.into_bytes());
        }
        let planned: Vec<String> = (0..count)
            .map(|i| format!(r#"{{ "key": "s{i}", "title": "요약", "coreMessage": "매출" }}"#))
            .collect();
        files.insert(
            PLAN.into(),
            format!(
                r#"{{ "audience": "board", "purpose": "report", "outcome": "o", "coreMessage": "c", "delivery": "presented", "readingMode": "balanced", "slides": [
{}
] }}"#,
                planned.join(",\n")
            )
            .into_bytes(),
        );
        files.insert(
            GLOSSARY.into(),
            r#"{ "terms": [ { "use": "실적", "avoid": ["매출"] } ] }"#
                .as_bytes()
                .to_vec(),
        );
        let mut copies = Copies {
            files,
            order: (0..count).collect(),
        };
        copies.write_entry();
        copies
    }

    fn write_entry(&mut self) {
        let imports: String = self
            .order
            .iter()
            .map(|i| format!("import S{i} from \"./slides/s{i}\";\n"))
            .collect();
        let list: String = self
            .order
            .iter()
            .map(|i| format!("    <S{i} />\n"))
            .collect();
        self.files.insert(
            ENTRY.to_string(),
            format!(
                "import {{ Presentation }} from \"@typeslides/components\";\nimport {{ CorporateMaster }} from \"./masters/corporate\";\n{imports}\nexport default (\n  <Presentation slideSize={{{{ width: \"33.867cm\", height: \"19.05cm\" }}}}>\n    <CorporateMaster />\n{list}  </Presentation>\n);\n"
            )
            .into_bytes(),
        );
    }

    /// Replaces the first `from` in the file at `path` with `to`.
    fn replace(&mut self, path: &str, from: &str, to: &str) {
        let before = text(&self.files, path);
        assert!(before.contains(from), "{path} holds {from:?}");
        self.files
            .insert(path.into(), before.replacen(from, to, 1).into_bytes());
    }
}

fn module(i: usize) -> String {
    format!("slides/s{i}.tsx")
}

fn text(files: &Files, path: &str) -> String {
    String::from_utf8(files[path].clone()).expect("UTF-8")
}

/// The files of `before` and `after` whose bytes differ.
fn changed(before: &Files, after: &Files) -> Changed {
    let paths: BTreeSet<String> = before
        .keys()
        .chain(after.keys())
        .filter(|p| before.get(*p) != after.get(*p))
        .cloned()
        .collect();
    Changed::Files(paths)
}

/// Builds `files` in `memo` and checks the build with `checker`.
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
    let started = Instant::now();
    let checked = checker.check(files, &selection, outcome, None, Wants::default());
    eprintln!(
        "one check of {} files: {:?}",
        files.len(),
        started.elapsed()
    );
    checked
}

/// An edit of the copies, by what it does.
type Edit = (&'static str, fn(&mut Copies));

/// Edits of every kind a check reads again: titles, words, lines, slides inserted, deleted and
/// moved, the plan, the glossary, the config, a font file and the master.
fn run_of_edits() -> [Edit; 16] {
    [
        ("one title unique", |d| {
            d.replace(&module(2), "요약", "처음")
        }),
        ("a second slide on that title", |d| {
            d.replace(&module(3), "요약", "처음")
        }),
        ("the second back", |d| d.replace(&module(3), "처음", "요약")),
        ("the avoided spelling taken out", |d| {
            d.replace(&module(1), "매출 12% 증가", "실적 12% 증가")
        }),
        // The build and the review read the same slide; the fix's range moves by one byte.
        ("a space before an avoided spelling", |d| {
            d.replace(&module(0), "items={[\"매출", "items={[ \"매출")
        }),
        ("lines added above an element", |d| {
            d.replace(&module(1), "      <Title>", "\n\n      <Title>")
        }),
        ("a slide inserted", |d| {
            let copy = text(&d.files, &module(0)).replace("key=\"s0\"", "key=\"s9\"");
            d.files.insert(module(9), copy.into_bytes());
            d.order.insert(1, 9);
            d.write_entry();
        }),
        ("a slide deleted", |d| {
            d.files.remove(&module(4));
            d.order.retain(|i| *i != 4);
            d.write_entry();
        }),
        ("a slide moved", |d| {
            d.order.retain(|i| *i != 5);
            d.order.insert(0, 5);
            d.write_entry();
        }),
        ("a planned title changed", |d| {
            d.replace(
                PLAN,
                r#""key": "s0", "title": "요약""#,
                r#""key": "s0", "title": "처음""#,
            )
        }),
        ("a planned slide dropped", |d| {
            d.replace(
                PLAN,
                r#"{ "key": "s1", "title": "요약", "coreMessage": "매출" },"#,
                "",
            )
        }),
        ("a glossary term added", |d| {
            d.replace(
                GLOSSARY,
                "] } ] }",
                r#"] }, { "use": "고객사", "avoid": ["고객"] } ] }"#,
            )
        }),
        ("a finding kept by the config", |d| {
            d.replace(
                CONFIG,
                "\n}",
                ",\n  \"review\": { \"kept\": [ { \"code\": \"term-variant\", \"file\": \"slides/s2.tsx\", \"reason\": \"quoted\" } ] }\n}",
            )
        }),
        ("a font file added", |d| {
            d.files.insert(FONT.into(), b"not a font".to_vec());
        }),
        ("the font file changed", |d| {
            d.files.insert(FONT.into(), b"still not a font".to_vec());
        }),
        ("the master's title size", |d| {
            d.replace(MASTER, "40pt", "36pt")
        }),
    ]
}

#[test]
fn every_check_of_a_run_of_edits_answers_what_a_full_analysis_answers() {
    let mut deck = Copies::new(6);
    let mut memo = Memo::default();
    let mut checker = Checker::default();
    let first = checked(&mut memo, &mut checker, &Changed::All, &deck.files);
    assert_eq!(
        first.report,
        analyse(&deck.files, ENTRY, None, Wants::default())
            .run
            .report
    );
    let codes: BTreeSet<String> = first
        .report
        .diagnostics
        .iter()
        .map(|d| d.code.to_string())
        .collect();
    for code in ["term-variant", "slide-title-duplicate", "layout-overflow"] {
        assert!(codes.contains(code), "the copies give {code}: {codes:?}");
    }

    for (name, edit) in run_of_edits() {
        let before = deck.files.clone();
        edit(&mut deck);
        let changed = changed(&before, &deck.files);
        let check = checked(&mut memo, &mut checker, &changed, &deck.files);
        let full = analyse(&deck.files, ENTRY, None, Wants::default());
        assert_eq!(check.report, full.run.report, "after {name}");
    }
}

/// The work of one check after one title edit of the middle slide of `count` copies, after
/// the checks of two such edits read the deck and the edited slide.
struct Work {
    reviewed: u64,
    term_slides_read: u64,
    titled: u64,
    fixes_made: u64,
    digested: u64,
    judged: u64,
    calls_indexed: u64,
    placed: u64,
    fixes_compared: u64,
    copied: u64,
}

fn one_edit(count: usize) -> Work {
    let mut deck = Copies::new(count);
    let mut memo = Memo::default();
    let mut checker = Checker::default();
    checked(&mut memo, &mut checker, &Changed::All, &deck.files);
    let file = module(count / 2);
    let mut title = "요약";
    let mut last = Work {
        reviewed: 0,
        term_slides_read: 0,
        titled: 0,
        fixes_made: 0,
        digested: 0,
        judged: 0,
        calls_indexed: 0,
        placed: 0,
        fixes_compared: 0,
        copied: 0,
    };
    for word in ["처음", "둘째", "셋째"] {
        let before = deck.files.clone();
        deck.replace(&file, &format!("<Title>{title}"), &format!("<Title>{word}"));
        title = word;
        let changed = changed(&before, &deck.files);
        let at = (
            checker.slides_reviewed(),
            checker.term_slides_read(),
            checker.plan_slides_titled(),
            checker.fixes_made(),
            checker.files_digested(),
            checker.deck_codes_judged(),
            checker.calls_indexed(),
            checker.findings_placed(),
            checker.fixes_compared(),
            checker.build_diagnostics_copied(),
        );
        checked(&mut memo, &mut checker, &changed, &deck.files);
        last = Work {
            reviewed: checker.slides_reviewed() - at.0,
            term_slides_read: checker.term_slides_read() - at.1,
            titled: checker.plan_slides_titled() - at.2,
            fixes_made: checker.fixes_made() - at.3,
            digested: checker.files_digested() - at.4,
            judged: checker.deck_codes_judged() - at.5,
            calls_indexed: checker.calls_indexed() - at.6,
            placed: checker.findings_placed() - at.7,
            fixes_compared: checker.fixes_compared() - at.8,
            copied: checker.build_diagnostics_copied() - at.9,
        };
    }
    last
}

#[test]
fn one_edit_costs_a_check_the_same_work_in_a_deck_of_20_and_of_200() {
    let small = one_edit(20);
    let large = one_edit(200);
    assert_eq!((small.reviewed, large.reviewed), (1, 1), "slides reviewed");
    assert_eq!(
        (small.term_slides_read, large.term_slides_read),
        (1, 1),
        "slides read for the glossary"
    );
    assert_eq!(
        (small.titled, large.titled),
        (1, 1),
        "titles read for the plan"
    );
    assert!(
        small.fixes_made > 0,
        "the edited slide's fixes are made again"
    );
    assert_eq!(small.fixes_made, large.fixes_made, "fixes made");
    assert_eq!(small.digested, large.digested, "files digested");
    // A title edit moves what the title code reads of the slide and nothing the other codes
    // that compare the slides read.
    assert_eq!(
        (small.judged, large.judged),
        (1, 1),
        "codes that compare the slides judged"
    );
    // The report is made of the last check's diagnostics but the edited slide's: the library
    // calls indexed, the findings placed, the diagnostics compared for their fixes and the
    // build's diagnostics copied are the edited slide's alone.
    assert_eq!(
        small.calls_indexed, large.calls_indexed,
        "library calls indexed"
    );
    assert!(
        small.placed > 0,
        "the edited slide's findings are placed again"
    );
    assert_eq!(small.placed, large.placed, "findings placed");
    assert_eq!(
        small.fixes_compared, large.fixes_compared,
        "diagnostics compared for their fixes"
    );
    assert_eq!(small.copied, large.copied, "build diagnostics copied");
}

#[test]
fn what_a_checker_holds_stays_flat_over_repeated_edits() {
    let mut deck = Copies::new(20);
    let mut memo = Memo::default();
    let mut checker = Checker::default();
    checked(&mut memo, &mut checker, &Changed::All, &deck.files);
    let file = module(10);
    let mut held = Vec::new();
    // Each round writes the title away and back and edits another slide's list, so every
    // kept pass is read again: reviews, judgings, titles and fixes.
    for round in 0..8 {
        for (from, to) in [
            ("<Title>요약", "<Title>처음"),
            ("<Title>처음", "<Title>요약"),
        ] {
            let before = deck.files.clone();
            deck.replace(&file, from, to);
            let other = module(round % 5);
            deck.replace(&other, "재고 회전 개선", "재고 회전 개선 ");
            let changed = changed(&before, &deck.files);
            checked(&mut memo, &mut checker, &changed, &deck.files);
        }
        held.push(checker.held());
    }
    assert!(
        held.windows(2).all(|w| w[0] == w[1]),
        "what the checker holds grows: {held:?}"
    );
}

/// The diagnostics of `check` placed in the tree `memo` keeps, kept by `places` from the
/// placing before.
fn kept_places(
    places: &mut KeptPlaces<PlacedDiagnostic>,
    memo: &Memo,
    check: &typeslides_lang::Checked,
) -> Vec<PlacedDiagnostic> {
    let root = &memo.evaluated().expect("a tree is kept").root;
    places
        .place(root, &check.report.diagnostics, PlacedDiagnostic::clone)
        .into_iter()
        .map(Arc::unwrap_or_clone)
        .collect()
}

#[test]
fn places_kept_over_a_run_of_edits_are_the_places_a_whole_placing_gives() {
    let mut deck = Copies::new(6);
    let mut memo = Memo::default();
    let mut checker = Checker::default();
    let mut places = KeptPlaces::default();
    let first = checked(&mut memo, &mut checker, &Changed::All, &deck.files);
    kept_places(&mut places, &memo, &first);
    let mut handed_on = 0;
    for (name, edit) in run_of_edits() {
        let before = deck.files.clone();
        edit(&mut deck);
        let changed = changed(&before, &deck.files);
        let check = checked(&mut memo, &mut checker, &changed, &deck.files);
        let at = places.placed();
        let kept = kept_places(&mut places, &memo, &check);
        let root = &memo.evaluated().expect("a tree is kept").root;
        assert_eq!(
            kept,
            place_diagnostics(root, &check.report.diagnostics),
            "after {name}"
        );
        let placed = usize::try_from(places.placed() - at).expect("a count");
        handed_on += kept.len() - placed;
    }
    assert!(handed_on > 0, "no place was handed on");
}

/// How many diagnostics one title edit of the middle slide of `count` copies places, after
/// two such edits.
fn placed_by_one_edit(count: usize) -> u64 {
    let mut deck = Copies::new(count);
    let mut memo = Memo::default();
    let mut checker = Checker::default();
    let mut places = KeptPlaces::default();
    let first = checked(&mut memo, &mut checker, &Changed::All, &deck.files);
    kept_places(&mut places, &memo, &first);
    let file = module(count / 2);
    let mut title = "요약";
    let mut placed = 0;
    for word in ["처음", "둘째", "셋째"] {
        let before = deck.files.clone();
        deck.replace(&file, &format!("<Title>{title}"), &format!("<Title>{word}"));
        title = word;
        let changed = changed(&before, &deck.files);
        let check = checked(&mut memo, &mut checker, &changed, &deck.files);
        let at = places.placed();
        kept_places(&mut places, &memo, &check);
        placed = places.placed() - at;
    }
    placed
}

#[test]
fn one_edit_places_the_same_findings_in_a_deck_of_20_and_of_200() {
    let small = placed_by_one_edit(20);
    let large = placed_by_one_edit(200);
    assert!(small > 0, "the edited slide's findings are placed again");
    assert_eq!(small, large, "findings placed");
}
