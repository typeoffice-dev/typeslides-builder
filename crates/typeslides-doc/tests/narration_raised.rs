//! R15 (`docs/design/import-restructuring.md`): a recorded narration comes back from a file as the
//! one `Narration` call that writes it. The deck it builds is the deck the literal form builds, the
//! call states what the file holds of the recording, and the slide takes later recordings, clears
//! and rehearsals to the same deck as the literal form does.

use crate::{common, narrated};

use common::plan_deck::with_plan;
use common::rewrite_slides;
use narrated::{export, narrated, narration, parts, recorded, slide_module, two_click_deck};
use typecore_author::edit::Patch;
use typecore_doc::{Built, Files, Tier};
use typecore_model::ink::{InkBrush, InkPoint, InkTrace};
use typeslides_doc::{
    ENTRY, ImportForm, ImportOptions, Imported, NarrationEdit, RecordedStroke, RecordedTimes,
    build, has_narration, import_pptx, import_pptx_with_options, recording_clear_edit, same_deck,
    timing_clear_edit, timings_edit,
};

fn built(files: &Files) -> Built {
    build(files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"))
}

/// `pptx` imported in `form`, which builds the deck the literal form builds and sends nothing back
/// to it.
fn restructured(pptx: &[u8], form: ImportForm) -> Imported {
    let literal = import_pptx(pptx).expect("imports");
    let options = ImportOptions {
        form,
        ..ImportOptions::default()
    };
    let imported = import_pptx_with_options(pptx, &options).expect("imports");
    let tier = form.tier().expect("a restructured form");
    assert_eq!(
        same_deck(&built(&literal.files), &built(&imported.files), &tier),
        Ok(())
    );
    assert!(imported.report.reverted.is_empty(), "{}", imported.report);
    imported
}

/// How many narrations came back as calls, and why the others did not.
fn raised(imported: &Imported) -> (usize, Vec<&str>) {
    let count = &imported.report.rewrites["R15"];
    (
        count.applied,
        count.reasons.keys().map(String::as_str).collect(),
    )
}

/// The generated deck with a narration recorded on its first slide, as a file.
fn recorded_deck() -> Vec<u8> {
    let files = import_pptx(&two_click_deck()).expect("imports").files;
    export(&recorded(&files, Some(&narration())))
}

/// The first slide's part and every tag list of the package `files` build.
fn first_slide(files: &Files) -> (String, String) {
    let package = parts(&export(files));
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
    let tags = package
        .iter()
        .filter(|(n, _)| n.starts_with("ppt/tags/"))
        .map(|(_, b)| text(b))
        .collect();
    (text(&package["ppt/slides/slide1.xml"]), tags)
}

#[test]
fn a_recorded_slide_comes_back_as_one_call() {
    let imported = restructured(&recorded_deck(), ImportForm::Identity);
    assert_eq!(raised(&imported), (1, Vec::new()));
    let module = slide_module(&imported.files);
    assert_eq!(module.matches("<Narration ").count(), 1, "{module}");
    for stated in ["recorded={5}", "clicks={[1.5, 3.1]}", "src=\"media/"] {
        assert!(module.contains(stated), "{stated}: {module}");
    }
    for literal in ["isNarration", "playFrom", "advTm", "TIMING", "<Picture"] {
        assert!(!module.contains(literal), "{literal}: {module}");
    }
}

#[test]
fn the_strict_form_keeps_the_number_of_the_narrations_picture() {
    let imported = restructured(&recorded_deck(), ImportForm::Package);
    assert_eq!(raised(&imported), (1, Vec::new()));
    let module = slide_module(&imported.files);
    assert!(
        module.contains("shape={{ nvPicPr: { cNvPr: {"),
        "the number stands in the residue: {module}"
    );
}

/// What a file holds of a recording is a prop of the call, each as the narration it was written
/// from states it.
#[test]
fn every_part_of_a_narration_comes_back_as_its_prop() {
    let mut files = with_plan(
        "",
        r#"      <SG.Narration src="media/narration/plan.m4a" name="Take" recorded={4.2} clicks={[1.5, 3.1]} length={2} volume={0.5} muted trim={{ start: 0.2, end: "0.3s" }} frame={{ x: "1cm", y: "2cm", width: "3cm", height: "3cm" }} events={[{ kind: "play", at: 0.1, target: 4 }, { kind: "trigger", event: "onNext", at: 1.5, target: "steps" }, { kind: "seek", at: 2, target: 4, to: "750" }]} laser={[[{ at: 0.2, x: "1cm", y: "1cm" }, { at: "0.4s", x: "2cm", y: "1cm" }]]} />"#,
    );
    files.insert(
        "media/narration/plan.m4a".into(),
        b"....ftypM4A take".to_vec(),
    );
    files.insert(
        "media/narration/icon.png".into(),
        include_bytes!("../../../testing/decks/quarterly/img/logo.png").to_vec(),
    );
    let imported = restructured(&export(&files), ImportForm::Identity);
    assert_eq!(raised(&imported), (1, Vec::new()));
    let module = slide_module(&imported.files);
    for stated in [
        r#"name="Take""#,
        "recorded={4.2}",
        "clicks={[1.5, 3.1]}",
        "length={2}",
        "volume={0.5}",
        "muted={true}",
        r#"trim={{ end: "0.3s", start: 0.2 }}"#,
        r#"frame={{ height: "3cm", width: "3cm", x: "1cm", y: "2cm" }}"#,
        r#"{ at: 0.1, kind: "play", target: 4 }"#,
        r#"{ at: 1.5, event: "onNext", kind: "trigger", target: "diagram-1" }"#,
        r#"{ at: 2, kind: "seek", target: 4, to: 0.75 }"#,
        r#"laser={[[{ at: 0.2, x: "1cm", y: "1cm" }, { at: "0.4s", x: "2cm", y: "1cm" }]]}"#,
    ] {
        assert!(module.contains(stated), "{stated}: {module}");
    }
}

/// A recording's strokes stand in the file as a content part of their own with an entrance for
/// each; the call holds them as its `ink`.
#[test]
fn the_strokes_drawn_while_recording_come_back_as_the_narrations_ink() {
    let point = |x: f64, y: f64| InkPoint {
        x,
        y,
        pressure: None,
    };
    let mut take = narration();
    take.ink = vec![RecordedStroke {
        at_ms: 1800,
        trace: InkTrace {
            points: vec![point(360_000.0, 360_000.0), point(1_080_000.0, 720_000.0)],
            at: None,
            brush: InkBrush::default(),
        },
        times: vec![0, 240],
    }];
    let files = import_pptx(&two_click_deck()).expect("imports").files;
    let pptx = export(&recorded(&files, Some(&take)));
    let imported = restructured(&pptx, ImportForm::Identity);
    assert_eq!(raised(&imported), (1, Vec::new()));
    let module = slide_module(&imported.files);
    assert!(
        module.contains(
            r#"ink={{ frame: { height: "1cm", width: "2cm", x: "1cm", y: "1cm" }, src: "ink/"#
        ),
        "{module}"
    );
    assert!(!module.contains("ContentPart"), "{module}");
}

/// PowerPoint names a recording's picture 「오디오 7」 after its number, 8: the name and the number
/// both stay, the number in the residue.
#[test]
fn a_picture_named_after_its_number_keeps_both() {
    let pptx = rewrite_slides(&recorded_deck(), |slide| {
        let Some(at) = slide.find(r#"" name="Audio""#) else {
            return slide.to_string();
        };
        let start = slide[..at].rfind('"').expect("the picture's number") + 1;
        let number = &slide[start..at];
        slide
            .replace(
                &format!(r#"id="{number}" name="Audio""#),
                r#"id="8" name="오디오 7""#,
            )
            .replace(&format!(r#"spid="{number}""#), r#"spid="8""#)
    });
    let imported = restructured(&pptx, ImportForm::Identity);
    assert_eq!(raised(&imported), (1, Vec::new()));
    let module = slide_module(&imported.files);
    assert!(module.contains(r#"name="오디오 7""#), "{module}");
    assert!(
        module.contains("shape={{ nvPicPr: { cNvPr: { id: 8 } } }}"),
        "{module}"
    );
}

/// A narration whose nodes say what the call does not write stays as the file holds it, and gives
/// way to a new recording like any other.
#[test]
fn a_narration_in_another_form_stays_and_gives_way_to_a_new_recording() {
    let pptx = rewrite_slides(&recorded_deck(), |slide| {
        slide.replace(r#"showWhenStopped="0""#, r#"showWhenStopped="1""#)
    });
    let imported = restructured(&pptx, ImportForm::Identity);
    assert_eq!(raised(&imported), (0, vec!["P1"]));
    assert_eq!(slide_module(&imported.files), "");
    let again = recorded(&imported.files, Some(&narration()));
    let (slide, _) = first_slide(&again);
    assert_eq!(slide.matches("isNarration").count(), 1, "{slide}");
    assert_eq!(slide.matches("<a:audioFile").count(), 1, "{slide}");
    assert!(slide.contains(r#"showWhenStopped="0""#), "{slide}");
}

/// An edit of the first slide's narration or its times.
type SlideEdit = fn(&Files) -> Files;

/// The edits a show and the recording view make on a recorded slide.
const EDITS: &[(&str, SlideEdit)] = &[
    ("recorded again", |files| {
        let mut take = narration();
        take.duration_ms = 7000;
        take.clicks_ms = vec![2000];
        recorded(files, Some(&take))
    }),
    ("recorded again with no click", |files| {
        let mut take = narration();
        take.duration_ms = 7000;
        take.clicks_ms.clear();
        recorded(files, Some(&take))
    }),
    ("narration cleared", |files| recorded(files, None)),
    ("rehearsed", |files| {
        let times = RecordedTimes {
            shown_ms: 9000,
            clicks_ms: vec![4000],
        };
        patched(
            files,
            timings_edit(&built(files), files, 0, &times).unwrap(),
        )
    }),
    ("timing cleared", |files| {
        patched(files, timing_clear_edit(&built(files), files, 0).unwrap())
    }),
    ("cleared in the recording view", |files| {
        patched(
            files,
            recording_clear_edit(&built(files), files, 0).unwrap(),
        )
    }),
];

fn patched(files: &Files, patches: Vec<Patch>) -> Files {
    narrated(
        files,
        &NarrationEdit {
            patches,
            files: Vec::new(),
        },
    )
}

/// Every edit of a recorded slide leaves the deck it leaves when the narration stands in the
/// literal form.
#[test]
fn an_edit_of_a_narration_that_came_back_gives_what_it_gives_in_the_literal_form() {
    let pptx = recorded_deck();
    let literal = import_pptx(&pptx).expect("imports").files;
    let call = restructured(&pptx, ImportForm::Identity).files;
    for (name, edit) in EDITS {
        assert_eq!(
            same_deck(
                &built(&edit(&literal)),
                &built(&edit(&call)),
                &Tier::Identity
            ),
            Ok(()),
            "{name}"
        );
    }
}

#[test]
fn a_slide_whose_narration_came_back_takes_new_times_and_clears() {
    let call = restructured(&recorded_deck(), ImportForm::Identity).files;
    let after = |name: &str| {
        let (_, edit) = EDITS.iter().find(|(n, _)| *n == name).expect("an edit");
        let files = edit(&call);
        let (slide, tags) = first_slide(&files);
        (has_narration(&built(&files), 0), slide, tags)
    };
    // What each edit leaves: the narration, the time the slide is shown and the clicks.
    for (name, narrated, shown, clicks) in [
        ("recorded again", true, Some(r#"advTm="7000""#), "|2"),
        (
            "recorded again with no click",
            true,
            Some(r#"advTm="7000""#),
            "|1.5|1.6",
        ),
        (
            "narration cleared",
            false,
            Some(r#"advTm="5000""#),
            "|1.5|1.6",
        ),
        ("rehearsed", true, Some(r#"advTm="9000""#), "|4"),
        ("timing cleared", true, None, "|1.5|1.6"),
        ("cleared in the recording view", false, None, "|1.5|1.6"),
    ] {
        let (plays, slide, tags) = after(name);
        assert_eq!(plays, narrated, "{name}: {slide}");
        assert_eq!(
            slide.matches("isNarration").count(),
            usize::from(narrated),
            "{name}: {slide}"
        );
        match shown {
            Some(time) => assert!(slide.contains(time), "{name}: {slide}"),
            None => assert!(!slide.contains("advTm"), "{name}: {slide}"),
        }
        assert!(
            tags.contains(&format!(r#"val="{clicks}""#)),
            "{name}: {tags}"
        );
    }
}
