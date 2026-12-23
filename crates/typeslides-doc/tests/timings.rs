//! The times a rehearsal records, written on a slide (`timings_edit`): the slide's `advTm` and its
//! `TIMING` tag, in an authored deck and in an imported one, played back as recorded.

use std::path::Path;

use typecore_author::edit::Patch;
use typecore_doc::Files;
use typeslides_doc::{
    DeckModel, ENTRY, Narration, NarrationAudio, RecordedTimes, build, export_pptx, has_narration,
    import_pptx, narration_edit, read_folder, timings_edit,
};
use typeslides_playback::SlideSummary;

fn quarterly() -> Files {
    read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
        .expect("the deck reads")
}

fn applied(files: &Files, patches: &[Patch]) -> Files {
    let mut out = files.clone();
    for p in patches {
        let mut text = String::from_utf8(out[&p.file].clone()).unwrap();
        text.replace_range(p.range.clone(), &p.text);
        out.insert(p.file.clone(), text.into_bytes());
    }
    out
}

/// The slide keyed `key`'s place and its summary as `files` build.
fn summary(files: &Files, key: &str) -> (usize, SlideSummary) {
    let built = build(files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let deck = &DeckModel::of(&built).deck;
    let at = deck.slides.iter().position(|s| s.key == key).unwrap();
    (at, SlideSummary::of(deck, at).unwrap())
}

/// Writes `times` on the slide keyed `key` and returns the files and the slide's summary.
fn rehearsed(files: &Files, key: &str, times: &RecordedTimes) -> (Files, SlideSummary) {
    let built = build(files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let (at, _) = summary(files, key);
    let patches = timings_edit(&built, files, at, times).unwrap();
    let out = applied(files, &patches);
    let (_, s) = summary(&out, key);
    (out, s)
}

fn times(shown_ms: u32, clicks_ms: &[u32]) -> RecordedTimes {
    RecordedTimes {
        shown_ms,
        clicks_ms: clicks_ms.to_vec(),
    }
}

#[test]
fn a_rehearsed_slide_takes_its_time_and_its_clicks() {
    let files = quarterly();
    let (_, before) = summary(&files, "motion");
    assert!(before.step_ends.len() > 1, "the slide has click steps");
    let (out, after) = rehearsed(&files, "motion", &times(17205, &[8100, 11600]));
    assert_eq!(after.advance_after, Some(17205));
    assert_eq!(after.recorded, vec![8100, 11600]);
    assert_eq!(after.step_ends.len(), before.step_ends.len());
    let text = String::from_utf8(out["slides/motion.tsx"].clone()).unwrap();
    assert!(text.contains("transition={{ advTm: \"17205\" }}"), "{text}");
    assert!(text.contains("TIMING: \"|8.1|3.5\""), "{text}");
}

#[test]
fn rehearsing_again_replaces_the_times_and_a_slide_without_clicks_keeps_no_tag() {
    let files = quarterly();
    let (out, _) = rehearsed(&files, "motion", &times(17205, &[8100, 11600]));
    let (out, again) = rehearsed(&out, "motion", &times(9000, &[]));
    assert_eq!(again.advance_after, Some(9000));
    assert!(again.recorded.is_empty());
    let text = String::from_utf8(out["slides/motion.tsx"].clone()).unwrap();
    assert!(!text.contains("TIMING"), "{text}");
    assert_eq!(text.matches("advTm").count(), 1, "{text}");
}

/// A narration states the time and the clicks of its recording; those of a later rehearsal take
/// their place, and the narration stays.
#[test]
fn a_rehearsal_over_a_recorded_slide_replaces_its_recorded_times() {
    let files = quarterly();
    let (at, _) = summary(&files, "motion");
    let take = Narration {
        audio: b"RIFF....WAVEfmt take".to_vec(),
        format: NarrationAudio::Wav,
        duration_ms: 4200,
        clicks_ms: vec![1500, 3100],
        ink: Vec::new(),
    };
    let first = build(&files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let edit = narration_edit(&first, &files, at, Some(&take)).unwrap();
    let mut recorded = applied(&files, &edit.patches);
    recorded.extend(edit.files);
    let (_, before) = summary(&recorded, "motion");
    assert_eq!(before.advance_after, Some(4200));
    assert_eq!(before.recorded, vec![1500, 3100]);

    let (out, after) = rehearsed(&recorded, "motion", &times(17205, &[8100, 11600]));
    assert_eq!(after.advance_after, Some(17205));
    assert_eq!(after.recorded, vec![8100, 11600]);
    let again = build(&out, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    assert!(has_narration(&again, at));
}

#[test]
fn a_slide_with_its_own_tags_keeps_the_timing_among_them() {
    let mut files = quarterly();
    let path = "slides/cover.tsx";
    let text = String::from_utf8(files[path].clone()).unwrap().replacen(
        "<Slide layout=\"title-content\" key=\"cover\">",
        "<Slide layout=\"title-content\" key=\"cover\" tags={{ owner: \"finance\" }}>",
        1,
    );
    files.insert(path.to_string(), text.into_bytes());
    let (out, after) = rehearsed(&files, "cover", &times(4000, &[1200]));
    assert_eq!(after.advance_after, Some(4000));
    let text = String::from_utf8(out[path].clone()).unwrap();
    assert!(
        text.contains("tags={{ TIMING: \"|1.2\", owner: \"finance\" }}"),
        "{text}"
    );
    assert!(!text.contains("cSld"), "{text}");
}

#[test]
fn an_imported_slide_takes_the_times_in_the_form_it_is_written_in() {
    // The slide's place, as the imported deck keys its slides its own way.
    let (at, before) = summary(&quarterly(), "motion");
    let exported = export_pptx(&quarterly(), ENTRY, None).unwrap();
    let files = import_pptx(&exported).unwrap().files;
    let built = build(&files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let patches = timings_edit(&built, &files, at, &times(6844, &[3300])).unwrap();
    let out = applied(&files, &patches);
    let built = build(&out, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let s = SlideSummary::of(&DeckModel::of(&built).deck, at).unwrap();
    assert_eq!(s.advance_after, Some(6844));
    assert_eq!(s.recorded, vec![3300]);
    assert_eq!(s.step_ends.len(), before.step_ends.len());
}
