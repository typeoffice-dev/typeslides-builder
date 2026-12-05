//! The deck glossary through the analyses: `typeslides check` reports its diagnostics with their
//! fixes, `describe_deck` returns it whole, and an analyser that keeps its readings revises
//! only the slides a change of the glossary or of a slide reaches.

use std::path::Path;

use typecore_doc::Changed;
use typecore_doc::Files;
use typecore_lang::Wants;
use typeslides_doc::dictionary_state;
use typeslides_doc::{Applicability, Code, ENTRY, GLOSSARY, read_folder};
use typeslides_lang::{Analyser, describe_deck, run};

fn quarterly() -> Files {
    read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
        .expect("the quarterly deck reads")
}

const WANTS: Wants = Wants {
    layout: false,
    context: false,
};

fn with_glossary(text: &str) -> Files {
    let mut files = quarterly();
    files.insert(GLOSSARY.into(), text.as_bytes().to_vec());
    files
}

const AVOIDING_SALES: &str = r#"{ "terms": [ { "use": "실적", "avoid": ["매출"] } ] }"#;

#[test]
fn a_check_reports_the_avoided_spellings_with_a_fix_that_writes_the_used_one() {
    let files = with_glossary(AVOIDING_SALES);
    let report = run(&files, ENTRY, None).report;
    let variants: Vec<_> = report
        .diagnostics
        .iter()
        .filter(|d| d.code == Code::TermVariant)
        .collect();
    assert_eq!(variants.len(), 3, "{variants:#?}");
    let title = variants
        .iter()
        .find(|d| {
            d.source
                .as_ref()
                .is_some_and(|s| s.file == "slides/charts.tsx")
        })
        .expect("the chart slide's title");
    assert_eq!(title.fixes.len(), 1, "{title:#?}");
    assert_eq!(title.fixes[0].applicability, Applicability::MaybeIncorrect);
    assert_eq!(title.fixes[0].edits[0].text, "실적");
    assert!(report.passes(), "a warning keeps the deck buildable");
}

#[test]
fn a_glossary_that_does_not_read_is_an_error_and_the_deck_is_still_compared() {
    let files = with_glossary(r#"{ "terms": [ { "use": "a", "colour": 1 } ] }"#);
    let report = run(&files, ENTRY, None).report;
    let invalid: Vec<_> = report
        .diagnostics
        .iter()
        .filter(|d| d.code == Code::GlossaryInvalid)
        .collect();
    assert_eq!(invalid.len(), 1, "{:#?}", report.diagnostics);
    assert_eq!(
        invalid[0].source.as_ref().map(|s| s.file.as_str()),
        Some(GLOSSARY)
    );
    assert!(!report.passes());
}

#[test]
fn the_deck_context_returns_the_whole_glossary() {
    let files = with_glossary(AVOIDING_SALES);
    let analysis = typeslides_lang::analyse(
        &files,
        ENTRY,
        None,
        Wants {
            layout: false,
            context: true,
        },
    );
    let context = analysis.context.expect("the deck builds");
    let built = analysis.run.built.expect("built");
    let tree = analysis.run.tree.expect("tree");
    let glossary = context.glossary.as_ref().expect("the glossary");
    assert_eq!(glossary.terms.len(), 1);
    assert_eq!(glossary.terms[0].avoid, ["매출"]);
    assert_eq!(context, describe_deck(&built, &tree, &files, None));
    assert!(
        describe_deck(&built, &tree, &quarterly(), None)
            .glossary
            .is_none()
    );
}

/// A glossary edit reaches the slides that read the term, builds and measures nothing, and
/// the analysis is the one a fresh analyser gives; a slide edit reads that slide alone.
#[test]
fn a_glossary_edit_revises_only_the_slides_that_read_it() {
    let mut files = with_glossary(r#"{ "terms": [ { "use": "실적", "avoid": ["수익"] } ] }"#);
    let mut analyser = Analyser::default();
    analyser.analyse(&Changed::All, &files, ENTRY, None, WANTS);
    let slides = analyser.term_slides_read();
    assert!(
        slides >= 6,
        "the quarterly deck has several slides: {slides}"
    );
    assert_eq!(analyser.term_slides_reviewed(), slides);
    let (builds, measured) = (analyser.work().builds, analyser.slides_measured());

    // The term gains an avoided spelling three slides write.
    files.insert(GLOSSARY.into(), AVOIDING_SALES.as_bytes().to_vec());
    let changed = Changed::Files([GLOSSARY.to_string()].into());
    let after = analyser.analyse(&changed, &files, ENTRY, None, WANTS);
    assert_eq!(
        analyser.work().builds,
        builds,
        "the glossary is not a build input"
    );
    assert_eq!(
        analyser.slides_measured(),
        measured,
        "nothing is measured again"
    );
    assert_eq!(
        analyser.term_slides_read(),
        slides,
        "no slide's text is read again"
    );
    assert_eq!(
        analyser.term_slides_reviewed(),
        slides + 3,
        "three slides write `매출`"
    );
    let fresh = Analyser::default().analyse(&Changed::All, &files, ENTRY, None, WANTS);
    assert_eq!(after.run.report, fresh.run.report);

    // A term no slide writes is added: no slide is revised.
    files.insert(
        GLOSSARY.into(),
        r#"{ "terms": [ { "use": "실적", "avoid": ["매출"] }, { "use": "x1", "avoid": ["x2"] } ] }"#
            .as_bytes()
            .to_vec(),
    );
    analyser.analyse(&changed, &files, ENTRY, None, WANTS);
    assert_eq!(analyser.term_slides_reviewed(), slides + 3);

    // One slide's text changes: that slide is read and measured again, and no other.
    let plan = "slides/plan.tsx";
    let text = String::from_utf8(files[plan].clone()).unwrap();
    files.insert(
        plan.into(),
        text.replacen("다음 분기 계획", "다음 매출 계획", 1)
            .into_bytes(),
    );
    let changed = Changed::Files([plan.to_string()].into());
    let edited = analyser.analyse(&changed, &files, ENTRY, None, WANTS);
    assert_eq!(analyser.term_slides_read(), slides + 1);
    assert_eq!(analyser.term_slides_reviewed(), slides + 4);
    assert_eq!(analyser.slides_measured(), measured + 1);
    let fresh = Analyser::default().analyse(&Changed::All, &files, ENTRY, None, WANTS);
    assert_eq!(edited.run.report, fresh.run.report);
    assert_eq!(
        edited
            .run
            .report
            .diagnostics
            .iter()
            .filter(|d| d.code == Code::TermVariant)
            .count(),
        4
    );
}

#[test]
fn a_glossary_term_in_kana_is_pending_until_the_dictionary_is_there() {
    // Another test target of the workspace may compile the dictionary into this build, which
    // then has nothing to wait for; the pending path is tested in typeslides-doc without it.
    if dictionary_state() != typeslides_doc::DictionaryState::Missing {
        return;
    }
    let kana = r#"{ "terms": [ { "use": "売上", "avoid": ["収益"] } ] }"#;
    let files = with_glossary(kana);
    let analysis = typeslides_lang::analyse(
        &files,
        ENTRY,
        None,
        Wants {
            layout: false,
            context: true,
        },
    );
    assert!(analysis.run.report.glossary_pending);
    assert!(analysis.context.expect("context").glossary_pending);
    let json = serde_json::to_value(&analysis.run.report).unwrap();
    assert_eq!(json["glossary_pending"], true);
    // A glossary the dictionary is not needed for is never pending, and says nothing of it.
    let files = with_glossary(AVOIDING_SALES);
    let report = run(&files, ENTRY, None).report;
    assert!(!report.glossary_pending);
    assert!(
        serde_json::to_value(&report)
            .unwrap()
            .get("glossary_pending")
            .is_none()
    );
}
