//! A `Checker` run in steps: at every pace the check it gives is the one the check run at once
//! gives, with the same work, and a check let go at any step keeps what it read, so the next
//! check, of the same build or of an edited one, reads only the rest and answers as a checker
//! that never stopped does. Measured with the app font set the same holds, the families another
//! face answered among the findings; and a placing let go keeps the places it made.

use crate::common;

use std::num::NonZeroUsize;
use std::path::Path;
use std::sync::Arc;

use typecore_doc::Built;
use typecore_doc::Changed;
use typecore_doc::DocError;
use typecore_doc::Files;
use typecore_doc::PlacedDiagnostic;
use typecore_font::AppFonts;
use typecore_lang::Outcome;
use typecore_lang::Wants;
use typecore_registry::Node;
use typecore_registry::diagnostic::Code;
use typecore_registry::steps::{Pace, step};
use typeslides_doc::{
    DeckModel, ENTRY, KeptPlaces, Memo, VariantSelection, place_diagnostics, read_folder,
};
use typeslides_lang::{Checked, Checker};

const GLOSSARY: &str = ".typeslides/glossary.json";
const CONFIG: &str = ".typeslides/config.json";
const SUMMARY: &str = "slides/summary.tsx";

/// One slide a step: the smallest step a check takes.
const ONE: Pace = Pace::Parts(NonZeroUsize::MIN);

fn folder(path: &str) -> Files {
    read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join(path)).expect("the deck reads")
}

fn text(files: &Files, path: &str) -> String {
    String::from_utf8(files[path].clone()).expect("UTF-8")
}

/// The quarterly deck with findings of every kind a check gives: a text box its text
/// overflows (the slide's own), a width written as an expression (the build's own), and a
/// glossary whose avoided spelling the deck writes.
fn with_errors() -> Files {
    let mut files = folder("../../testing/decks/quarterly");
    let summary = text(&files, SUMMARY)
        .replacen("import { ", "import { Shape, TextBox, ", 1)
        .replacen(
            "      <DateTime key=\"date\" />",
            "      <TextBox key=\"note\" frame={{ x: \"1cm\", y: \"15cm\", width: \"2cm\", height: \"0.6cm\" }}>분기 실적은 계획보다 높았고 다음 분기에도 같은 흐름이 이어진다</TextBox>\n      <Shape key=\"doubled\" geometry=\"rect\" frame={{ x: \"4cm\", y: \"15cm\", width: `${2 * 3}cm`, height: \"1cm\" }} />\n      <DateTime key=\"date\" />",
            1,
        );
    files.insert(SUMMARY.into(), summary.into_bytes());
    files.insert(
        GLOSSARY.into(),
        r#"{ "terms": [ { "use": "실적", "avoid": ["매출"] } ] }"#
            .as_bytes()
            .to_vec(),
    );
    files
}

/// A build of some files, as a check reads it.
struct Deck {
    files: Files,
    /// The app font set its texts are measured with, where they are.
    fonts: Option<Arc<AppFonts>>,
    built: Result<Built, DocError>,
    tree: Option<Node>,
}

impl Deck {
    /// `files` built by `memo`, told `changed`, measured by estimate.
    fn build(memo: &mut Memo, files: &Files, changed: &Changed) -> Deck {
        Deck::build_with(memo, files, changed, None)
    }

    /// `files` built by `memo`, told `changed`, measured with `fonts`.
    fn build_with(
        memo: &mut Memo,
        files: &Files,
        changed: &Changed,
        fonts: Option<Arc<AppFonts>>,
    ) -> Deck {
        let selection = VariantSelection::default();
        let built = memo.build_variant(files, ENTRY, fonts.as_ref(), changed, &selection);
        Deck {
            files: files.clone(),
            fonts,
            built,
            tree: memo.evaluated().map(|e| e.root.clone()),
        }
    }

    fn outcome(&self) -> Outcome<'_> {
        match (&self.built, &self.tree) {
            (Ok(built), Some(tree)) => Outcome::Built { tree, built },
            (Ok(_), None) => panic!("a build keeps its tree"),
            (Err(error), tree) => Outcome::Failed {
                tree: tree.as_ref(),
                error,
            },
        }
    }

    fn slides(&self) -> usize {
        self.built
            .as_ref()
            .map_or(0, |built| DeckModel::of(built).deck.slides.len())
    }

    /// Where the slide keyed `key` stands.
    fn slide(&self, key: &str) -> usize {
        let built = self.built.as_ref().expect("the deck builds");
        DeckModel::of(built)
            .deck
            .slides
            .iter()
            .position(|s| s.key == key)
            .expect("the deck holds the slide")
    }
}

/// The check of `deck` run at once.
fn at_once(checker: &mut Checker, deck: &Deck) -> Checked {
    let selection = VariantSelection::default();
    checker.check(
        &deck.files,
        &selection,
        deck.outcome(),
        deck.fonts.as_ref(),
        Wants::default(),
    )
}

/// The check of `deck` run at `pace`, at most `stop` steps of it: the check where it ended
/// within them, and the steps run. A check that did not end is let go.
fn in_steps(
    checker: &mut Checker,
    deck: &Deck,
    pace: Pace,
    stop: usize,
) -> (Option<Checked>, usize) {
    let selection = VariantSelection::default();
    let mut check = Box::pin(checker.check_stepping(
        &deck.files,
        &selection,
        deck.outcome(),
        deck.fonts.as_ref(),
        Wants::default(),
        pace,
    ));
    let mut steps = 0;
    while steps < stop {
        steps += 1;
        if let Some(done) = step(check.as_mut()) {
            return (Some(done), steps);
        }
    }
    (None, steps)
}

/// The work a checker has done.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Work {
    reviewed: u64,
    measured: u64,
    terms_read: u64,
    judged: u64,
    placed: u64,
    fixes_made: u64,
    digested: u64,
}

fn work(checker: &Checker) -> Work {
    Work {
        reviewed: checker.slides_reviewed(),
        measured: checker.slides_measured(),
        terms_read: checker.term_slides_read(),
        judged: checker.deck_codes_judged(),
        placed: checker.findings_placed(),
        fixes_made: checker.fixes_made(),
        digested: checker.files_digested(),
    }
}

fn assert_same(a: &Checked, b: &Checked, what: &str) {
    assert_eq!(a.report, b.report, "{what}");
    assert_eq!(a.layout, b.layout, "{what}");
    assert_eq!(a.context, b.context, "{what}");
}

#[test]
fn a_check_run_in_steps_is_the_check_run_at_once_with_the_same_work() {
    let mut broken = folder("../../testing/decks/quarterly");
    let plan = text(&broken, "slides/plan.tsx").replacen("</Slide>", "", 1);
    broken.insert("slides/plan.tsx".into(), plan.into_bytes());
    let decks = [
        (
            "the feature deck",
            folder("../../testing/feature-deck/deck"),
        ),
        ("a deck with errors", with_errors()),
        ("a deck that does not build", broken),
    ];
    for (name, files) in decks {
        let deck = Deck::build(&mut Memo::default(), &files, &Changed::All);
        let mut once = Checker::default();
        let expected = at_once(&mut once, &deck);
        if deck.built.is_ok() {
            assert!(expected.report.diagnostics.len() > 1, "{name} has findings");
        }
        for pace in [ONE, Pace::Parts(NonZeroUsize::new(3).unwrap()), Pace::Whole] {
            let mut stepped = Checker::default();
            let (checked, steps) = in_steps(&mut stepped, &deck, pace, usize::MAX);
            let checked = checked.expect("a check run to its end ends");
            assert_same(&checked, &expected, name);
            assert_eq!(work(&stepped), work(&once), "{name} at {pace:?}");
            if pace == ONE {
                assert!(
                    steps > deck.slides(),
                    "{name}: {steps} steps for {} slides",
                    deck.slides()
                );
            }
            // The check after it, of the same build, reads nothing again at any pace.
            let before = work(&stepped);
            let (again, _) = in_steps(&mut stepped, &deck, pace, usize::MAX);
            assert_same(&again.expect("ends"), &expected, name);
            let after = work(&stepped);
            assert_eq!(
                (after.reviewed, after.measured, after.terms_read),
                (before.reviewed, before.measured, before.terms_read),
                "{name} at {pace:?}"
            );
        }
    }
}

#[test]
fn a_check_let_go_at_any_step_keeps_the_slides_it_read() {
    let files = with_errors();
    let deck = Deck::build(&mut Memo::default(), &files, &Changed::All);
    let mut once = Checker::default();
    let expected = at_once(&mut once, &deck);
    let whole = work(&once);
    let (_, steps) = in_steps(&mut Checker::default(), &deck, ONE, usize::MAX);
    for stop in 1..steps {
        let mut checker = Checker::default();
        let (ended, _) = in_steps(&mut checker, &deck, ONE, stop);
        assert!(
            ended.is_none(),
            "the check ends at step {steps}, not {stop}"
        );
        let checked = at_once(&mut checker, &deck);
        assert_same(&checked, &expected, &format!("let go at step {stop}"));
        let done = work(&checker);
        // Each slide is read, measured and held against the glossary once over both checks.
        assert_eq!(
            (done.reviewed, done.measured, done.terms_read),
            (whole.reviewed, whole.measured, whole.terms_read),
            "let go at step {stop}"
        );
    }
}

#[test]
fn a_check_let_go_then_an_edit_is_checked_as_a_checker_that_never_stopped_checks_it() {
    let files = with_errors();
    // The edits a check can meet after it was let go: a slide's text, a file the texts are
    // not measured with (the glossary), and one they are (the deck config).
    let mut slide_edited = files.clone();
    let summary = text(&files, SUMMARY).replacen("재고 회전 개선", "재고 회전", 1);
    slide_edited.insert(SUMMARY.into(), summary.into_bytes());
    let mut glossary_edited = files.clone();
    glossary_edited.insert(
        GLOSSARY.into(),
        r#"{ "terms": [ { "use": "실적", "avoid": ["매출"] }, { "use": "고객사", "avoid": ["고객"] } ] }"#
            .as_bytes()
            .to_vec(),
    );
    let mut config_edited = files.clone();
    let config = text(&files, CONFIG).replacen("\"AreaChart\": 3", "\"AreaChart\": 4", 1);
    assert_ne!(config, text(&files, CONFIG));
    config_edited.insert(CONFIG.into(), config.into_bytes());
    let edits = [
        ("a slide", slide_edited, SUMMARY),
        ("the glossary", glossary_edited, GLOSSARY),
        ("the deck config", config_edited, CONFIG),
    ];
    let mut memo = Memo::default();
    let deck = Deck::build(&mut memo, &files, &Changed::All);
    let slides = deck.slides() as u64;
    let (_, steps) = in_steps(&mut Checker::default(), &deck, ONE, usize::MAX);
    for (name, edited, path) in edits {
        // Each edit is built from the first build, as a session builds it.
        let changed = Changed::Files([path.to_string()].into());
        let after = Deck::build(&mut memo, &edited, &changed);
        let mut fresh = Checker::default();
        let expected = at_once(&mut fresh, &after);
        for stop in 1..steps {
            let mut checker = Checker::default();
            let (ended, _) = in_steps(&mut checker, &deck, ONE, stop);
            assert!(ended.is_none());
            let read_before = checker.slides_reviewed();
            let checked = at_once(&mut checker, &after);
            assert_same(&checked, &expected, &format!("{name} after step {stop}"));
            if path == SUMMARY {
                // The slides not read yet are read, and the edited slide again where the
                // check let go had read it.
                let again = u64::from(read_before > deck.slide("summary") as u64);
                assert_eq!(
                    checker.slides_reviewed(),
                    slides + again,
                    "{name} after step {stop}"
                );
            }
        }
        memo.build_variant(&files, ENTRY, None, &changed, &VariantSelection::default())
            .expect("the first files build again");
    }
}

#[test]
fn a_check_run_in_steps_with_the_app_font_set_is_the_check_run_at_once() {
    let fonts = common::app_fonts();
    let decks = [
        (
            "the feature deck",
            folder("../../testing/feature-deck/deck"),
        ),
        ("a deck with errors", with_errors()),
    ];
    for (name, files) in decks {
        let deck = Deck::build_with(
            &mut Memo::default(),
            &files,
            &Changed::All,
            Some(Arc::clone(&fonts)),
        );
        let mut once = Checker::default();
        let expected = at_once(&mut once, &deck);
        for pace in [ONE, Pace::Parts(NonZeroUsize::new(3).unwrap())] {
            let mut stepped = Checker::default();
            let (checked, _) = in_steps(&mut stepped, &deck, pace, usize::MAX);
            let checked = checked.expect("a check run to its end ends");
            assert_same(&checked, &expected, name);
            assert_eq!(work(&stepped), work(&once), "{name} at {pace:?}");
        }
    }
    // The quarterly deck names families the app font set holds no face of: the answers each
    // text's measuring asked for are among what a check let go at any step has to keep.
    let deck = Deck::build_with(
        &mut Memo::default(),
        &with_errors(),
        &Changed::All,
        Some(Arc::clone(&fonts)),
    );
    let mut once = Checker::default();
    let expected = at_once(&mut once, &deck);
    assert!(
        expected
            .report
            .diagnostics
            .iter()
            .any(|d| d.code == Code::FontSubstituted),
        "a family is substituted"
    );
    let whole = work(&once);
    let (_, steps) = in_steps(&mut Checker::default(), &deck, ONE, usize::MAX);
    for stop in 1..steps {
        let mut checker = Checker::default();
        let (ended, _) = in_steps(&mut checker, &deck, ONE, stop);
        assert!(ended.is_none());
        let checked = at_once(&mut checker, &deck);
        assert_same(&checked, &expected, &format!("let go at step {stop}"));
        let done = work(&checker);
        assert_eq!(
            (done.reviewed, done.measured, done.terms_read),
            (whole.reviewed, whole.measured, whole.terms_read),
            "let go at step {stop}"
        );
    }
}

#[test]
fn a_placing_let_go_at_any_step_keeps_the_places_it_made() {
    let deck = Deck::build(
        &mut Memo::default(),
        &folder("../../testing/feature-deck/deck"),
        &Changed::All,
    );
    let checked = at_once(&mut Checker::default(), &deck);
    let diagnostics = &checked.report.diagnostics;
    let root = deck.tree.as_ref().expect("the deck evaluates");
    let whole = place_diagnostics(root, diagnostics);
    // A placing run to its end, for its steps and the places it keeps.
    let mut fresh = KeptPlaces::default();
    let steps = {
        let mut placing =
            Box::pin(fresh.place_stepping(root, diagnostics, PlacedDiagnostic::clone));
        let mut steps = 1;
        while step(placing.as_mut()).is_none() {
            steps += 1;
        }
        steps
    };
    assert!(steps > 2, "the placing yields: {steps} steps");
    assert_eq!(fresh.placed(), diagnostics.len() as u64);
    for stop in 1..steps {
        let mut places = KeptPlaces::default();
        {
            let mut placing =
                Box::pin(places.place_stepping(root, diagnostics, PlacedDiagnostic::clone));
            for _ in 0..stop {
                assert!(step(placing.as_mut()).is_none(), "ends at step {steps}");
            }
        }
        // The places made until then are handed on; the rest are placed.
        let (made, held) = (places.placed(), places.held() as u64);
        assert!(held > 0, "let go at step {stop}");
        let placed: Vec<PlacedDiagnostic> = places
            .place(root, diagnostics, PlacedDiagnostic::clone)
            .into_iter()
            .map(Arc::unwrap_or_clone)
            .collect();
        assert_eq!(placed, whole, "let go at step {stop}");
        assert_eq!(
            places.placed() - made,
            diagnostics.len() as u64 - held,
            "let go at step {stop}"
        );
        assert_eq!(places.held(), fresh.held(), "let go at step {stop}");
    }
}
