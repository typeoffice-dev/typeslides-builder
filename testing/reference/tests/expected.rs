//! A pair the corpus data expects `PowerPoint` to repair: its classification, and the data
//! it is read from.

use std::collections::BTreeMap;

use serde_json::{Value, json};
use typeslides_reference::compare::{classify, record_failure};
use typeslides_reference::powerpoint::{DIALOG_MESSAGE, ExportError};
use typeslides_reference::render::DeckFailure;
use typeslides_reference::report::expected_repairs;

const MM: &str = "testing/corpus/decks/first-product/ink-units-mm.pptx";
const MM_WRITTEN: &str = "roundtrip-out/testing__corpus__decks__first-product__ink-units-mm.pptx";

fn row(path: &str, written: &str, result: &str, dialog: bool) -> Value {
    let mut row = json!({ "path": path, "written": written, "result": result, "detail": "" });
    if dialog {
        row["stopped_at"] = Value::from("dialog");
    }
    row
}

fn marked() -> BTreeMap<String, String> {
    BTreeMap::from([(MM.to_owned(), "units in mm".to_owned())])
}

#[test]
fn an_expected_deck_stopped_at_a_dialog_is_expected_repair_with_its_reason() {
    let mut rows = [row(MM, MM_WRITTEN, "ERROR", true)];
    let opened = classify(&mut rows, &marked());
    assert_eq!(rows[0]["result"], "EXPECTED_REPAIR");
    assert_eq!(rows[0]["expected_repair"], "units in mm");
    assert!(opened.is_empty(), "{opened:?}");
}

#[test]
fn the_written_copy_alone_being_named_is_enough() {
    let expected = BTreeMap::from([(MM_WRITTEN.to_owned(), "units in mm".to_owned())]);
    let mut rows = [row(MM, MM_WRITTEN, "ERROR", true)];
    classify(&mut rows, &expected);
    assert_eq!(rows[0]["result"], "EXPECTED_REPAIR");
}

#[test]
fn an_expected_deck_failing_otherwise_stays_an_error() {
    let mut rows = [row(MM, MM_WRITTEN, "ERROR", false)];
    classify(&mut rows, &marked());
    assert_eq!(rows[0]["result"], "ERROR");
    assert_eq!(rows[0]["expected_repair"], "units in mm");
}

#[test]
fn a_dialog_on_a_deck_nobody_expects_stays_an_error() {
    let other = "testing/corpus/decks/first-product/ink.pptx";
    let mut rows = [row(other, "roundtrip-out/x.pptx", "ERROR", true)];
    classify(&mut rows, &marked());
    assert_eq!(rows[0]["result"], "ERROR");
    assert!(rows[0].get("expected_repair").is_none());
}

#[test]
fn an_expected_deck_that_opened_is_kept_and_listed() {
    let mut rows = [row(MM, MM_WRITTEN, "ok", false)];
    let opened = classify(&mut rows, &marked());
    assert_eq!(rows[0]["result"], "ok");
    assert_eq!(opened, [MM]);
}

#[test]
fn the_corpus_data_marks_the_mm_ink_deck_and_its_written_copy() {
    let ink = "testing/corpus/decks/first-product/ink.pptx".to_owned();
    let found = expected_repairs(&[MM.to_owned(), MM_WRITTEN.to_owned(), ink.clone()])
        .expect("report.py expected runs");
    assert!(found[MM].contains("units=\"mm\""), "{found:?}");
    assert_eq!(found[MM], found[MM_WRITTEN]);
    assert!(!found.contains_key(&ink));
}

#[test]
fn a_dialog_is_recorded_as_where_the_export_stopped_and_other_failures_are_not() {
    let mut dialog = row(MM, MM_WRITTEN, "", false);
    let failure = DeckFailure::Export(ExportError::Dialog {
        text: "EMBEDDED".into(),
        cleared: true,
    });
    record_failure(&mut dialog, &failure);
    assert_eq!(dialog["result"], "ERROR");
    assert_eq!(dialog["stopped_at"], "dialog");
    let mut other = row(MM, MM_WRITTEN, "", false);
    record_failure(&mut other, &DeckFailure::Export(ExportError::NoPdf));
    assert!(other.get("stopped_at").is_none());
    let mut rows = [dialog, other];
    classify(&mut rows, &marked());
    assert_eq!(rows[0]["result"], "EXPECTED_REPAIR");
    assert_eq!(rows[1]["result"], "ERROR");
}

/// The export runs in a locked session of its own, whose failure comes back as its
/// message, prefixed `stop: ` when the run must stop.
#[test]
fn a_dialog_the_locked_session_reports_is_where_the_export_stopped() {
    let dialog = ExportError::Dialog {
        text: "EMBEDDED".into(),
        cleared: false,
    };
    assert!(dialog.to_string().starts_with(DIALOG_MESSAGE));
    for (text, stopped) in [
        (dialog.to_string(), true),
        (format!("stop: {dialog}"), true),
        (ExportError::NoPdf.to_string(), false),
        (
            "stop: a dialog was already up before the open".to_owned(),
            false,
        ),
    ] {
        let mut row = row(MM, MM_WRITTEN, "", false);
        record_failure(
            &mut row,
            &DeckFailure::Export(ExportError::Session(text.clone())),
        );
        assert_eq!(row["stopped_at"] == "dialog", stopped, "{text}");
    }
}
