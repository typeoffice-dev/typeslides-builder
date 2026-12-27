//! A slide's `Narration` written by its author lowers into the form PowerPoint for Mac saves a
//! recorded narration (`docs/design/playback.md` 「PowerPoint 녹음의 저장 형태」): the picture
//! in the lower right corner playing the recording, a step-0 `playFrom(0.0)` and a narration
//! audio node, the recorded time as the transition's `advTm`, the clicks as the `TIMING` tag.

use crate::common;

use std::io::{Cursor, Read};

use common::plan_deck::{PLAN, SUMMARY, quarterly, with_plan};
use typecore_author::edit::Patch;
use typecore_doc::Files;
use typeslides_doc::{
    DeckModel, ENTRY, Narration, NarrationAudio, NarrationEdit, build, export_pptx, has_narration,
    narration_edit, recording_clear_edit, timing_clear_edit,
};
use typeslides_model::deck::Deck;
use typeslides_playback::{At, NextChange, SlideTimeline};

fn entry(bytes: &[u8], name: &str) -> String {
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut f = z.by_name(name).unwrap();
    let mut s = String::new();
    f.read_to_string(&mut s).unwrap();
    s
}

/// The quarterly deck with the plan slide narrated by `narration`, its files beside it.
fn narrated(narration: &str) -> Files {
    let mut files = with_plan("", narration);
    files.insert(
        "media/narration/plan.m4a".into(),
        b"....ftypM4A take".to_vec(),
    );
    files.insert(
        "media/narration/icon.png".into(),
        include_bytes!("../../../testing/decks/quarterly/img/logo.png").to_vec(),
    );
    files
}

/// The place of the plan slide among the deck's slides.
fn plan_index(files: &Files) -> usize {
    slide_index(files, "plan")
}

/// The place among the deck's slides of the one whose key holds `key`.
fn slide_index(files: &Files, key: &str) -> usize {
    let built = build(files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    DeckModel::of(&built)
        .deck
        .slides
        .iter()
        .position(|s| s.key.contains(key))
        .unwrap_or_else(|| panic!("the slide {key}"))
}

#[test]
fn an_authored_narration_writes_the_form_powerpoint_saves() {
    let files = narrated(
        r#"      <SG.Narration src="media/narration/plan.m4a" recorded={4.2} clicks={[1.5, 3.1]} />"#,
    );
    let built = build(&files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let index = plan_index(&files);
    assert!(has_narration(&built, index), "the slide plays a narration");
    let bytes = export_pptx(&files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let slide = entry(&bytes, &format!("ppt/slides/slide{}.xml", index + 1));
    assert!(slide.contains(r#"isNarration="1""#), "{slide}");
    assert!(slide.contains(r#"cmd="playFrom(0.0)""#), "{slide}");
    assert!(slide.contains(r#"advTm="4200""#), "{slide}");
    assert!(slide.contains(r#"showWhenStopped="0""#), "{slide}");
    assert!(slide.contains("<a:audioFile"), "{slide}");
    // An 812800 EMU square 215900 in from the slide's right and bottom edges.
    let presentation = entry(&bytes, "ppt/presentation.xml");
    let size = |name: &str| -> i64 {
        let at = presentation.find("<p:sldSz").unwrap();
        presentation[at..]
            .split(&format!("{name}=\""))
            .nth(1)
            .and_then(|rest| rest.split('"').next())
            .and_then(|v| v.parse().ok())
            .unwrap()
    };
    let (x, y) = (size("cx") - 1_028_700, size("cy") - 1_028_700);
    assert!(
        slide.contains(&format!(r#"<a:off x="{x}" y="{y}"/>"#)),
        "{slide}"
    );
    let rels = entry(
        &bytes,
        &format!("ppt/slides/_rels/slide{}.xml.rels", index + 1),
    );
    let tag_rel = rels
        .split("<Relationship ")
        .find(|r| r.contains("/tags\""))
        .unwrap_or_else(|| panic!("no tags relationship: {rels}"));
    let target = tag_rel
        .split("Target=\"../")
        .nth(1)
        .unwrap()
        .split('"')
        .next()
        .unwrap();
    let tags = entry(&bytes, &format!("ppt/{target}"));
    assert!(tags.contains(r#"name="TIMING" val="|1.5|1.6""#), "{tags}");
}

#[test]
fn a_narration_plays_beside_the_slides_effects_and_its_transition() {
    let plan = String::from_utf8(narrated("")[PLAN].clone()).unwrap();
    let has_transition = plan.contains("transition=");
    let files = narrated(r#"      <SG.Narration src="media/narration/plan.m4a" recorded={6} />"#);
    let index = plan_index(&files);
    let bytes = export_pptx(&files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let slide = entry(&bytes, &format!("ppt/slides/slide{}.xml", index + 1));
    assert!(slide.contains(r#"advTm="6000""#), "{slide}");
    assert_eq!(
        slide.matches("nodeType=\"mainSeq\"").count(),
        1,
        "one main sequence: {slide}"
    );
    if !has_transition {
        assert!(
            slide.contains(r#"spd="slow""#),
            "a recorded slide's transition: {slide}"
        );
    }
}

/// The effects keep the shapes they act on and the narration plays before them all, its picture
/// named by the play command and the audio node. The time nodes are numbered in the order they
/// stand, as PowerPoint numbers every timing it saves (measured with PowerPoint 16.114).
#[test]
fn a_recording_over_a_slide_with_effects_plays_beside_them() {
    let files = quarterly();
    let index = slide_index(&files, "motion");
    let part = format!("ppt/slides/slide{}.xml", index + 1);
    let written = |files: &Files| {
        entry(
            &export_pptx(files, ENTRY, None).unwrap_or_else(|e| panic!("{e}")),
            &part,
        )
    };
    let before = written(&files);
    let built = build(&files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let take = Narration {
        audio: b"RIFF....WAVEfmt take".to_vec(),
        format: NarrationAudio::Wav,
        duration_ms: 4200,
        clicks_ms: vec![1500],
        ink: Vec::new(),
    };
    let edit = narration_edit(&built, &files, index, Some(&take)).unwrap_or_else(|e| panic!("{e}"));
    let slide = written(&edited(&files, &edit));

    let picture = values(&slide, "<p:cNvPr ", "id").pop().expect("a shape");
    let targets = values(&slide, "<p:spTgt ", "spid");
    let (narrated, kept): (Vec<&str>, Vec<&str>) = targets.iter().partition(|t| **t == picture);
    assert_eq!(kept, values(&before, "<p:spTgt ", "spid"), "{slide}");
    assert_eq!(narrated.len(), 2, "the play command and the audio: {slide}");
    assert_eq!(targets.first(), Some(&picture), "{slide}");
    assert_eq!(
        values(&slide, "<p:bldP ", "spid"),
        values(&before, "<p:bldP ", "spid"),
        "{slide}"
    );
    let numbers = values(&slide, "<p:cTn ", "id");
    let in_order: Vec<String> = (1..=numbers.len()).map(|n| n.to_string()).collect();
    assert_eq!(numbers, in_order, "{slide}");
    // What starts with the slide waits for the main sequence, the second node.
    assert!(!values(&slide, "<p:tn ", "val").is_empty(), "{slide}");
    assert!(
        values(&slide, "<p:tn ", "val").iter().all(|n| *n == "2"),
        "{slide}"
    );
}

/// The value of `attribute` on each element of `xml` that `open` starts, in the order they stand.
fn values<'x>(xml: &'x str, open: &str, attribute: &str) -> Vec<&'x str> {
    let named = format!("{attribute}=\"");
    xml.split(open)
        .skip(1)
        .filter_map(|rest| {
            let tag = rest.split('>').next()?;
            tag.split(&named).nth(1)?.split('"').next()
        })
        .collect()
}

#[test]
fn a_narration_without_its_recording_says_so() {
    let files = with_plan("", r#"      <SG.Narration recorded={2} />"#);
    let err = build(&files, ENTRY, None).expect_err("a narration with no recording is refused");
    let said = format!("{err} {:?}", err.diagnostics());
    assert!(said.contains("src"), "{said}");
}

/// `files` with a narration edit applied.
fn edited(files: &Files, edit: &NarrationEdit) -> Files {
    let mut out = files.clone();
    for p in &edit.patches {
        let mut text = String::from_utf8(out[&p.file].clone()).unwrap();
        text.replace_range(p.range.clone(), &p.text);
        out.insert(p.file.clone(), text.into_bytes());
    }
    for (path, bytes) in &edit.files {
        out.insert(path.clone(), bytes.clone());
    }
    out
}

#[test]
fn recording_an_authored_slide_writes_its_narration_and_clearing_takes_it_out() {
    let files = quarterly();
    let index = plan_index(&files);
    let built = build(&files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let take = Narration {
        audio: b"RIFF....WAVEfmt take".to_vec(),
        format: NarrationAudio::Wav,
        duration_ms: 4200,
        clicks_ms: vec![1500, 3100],
        ink: Vec::new(),
    };
    let edit = narration_edit(&built, &files, index, Some(&take)).unwrap_or_else(|e| panic!("{e}"));
    let recorded = edited(&files, &edit);
    let source = String::from_utf8(recorded[PLAN].clone()).unwrap();
    assert!(
        source.contains(
            r#"<Narration src="media/narration/plan.wav" recorded={4.2} clicks={[1.5, 3.1]} />"#
        ),
        "{source}"
    );
    let built = build(&recorded, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    assert!(has_narration(&built, index));
    let bytes = export_pptx(&recorded, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let slide = entry(&bytes, &format!("ppt/slides/slide{}.xml", index + 1));
    assert!(slide.contains(r#"advTm="4200""#), "{slide}");
    // Recording again replaces the narration; clearing takes it out and builds as before.
    let again = narration_edit(&built, &recorded, index, Some(&take)).unwrap();
    let twice = edited(&recorded, &again);
    let source = String::from_utf8(twice[PLAN].clone()).unwrap();
    assert_eq!(source.matches("<Narration ").count(), 1, "{source}");
    let cleared = edited(
        &recorded,
        &narration_edit(&built, &recorded, index, None).unwrap(),
    );
    let cleared = String::from_utf8(cleared[PLAN].clone()).unwrap();
    assert!(!cleared.contains("<Narration"), "{cleared}");
    let cleared = edited(
        &recorded,
        &narration_edit(&built, &recorded, index, None).unwrap(),
    );
    let built = build(&cleared, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    assert!(!has_narration(&built, index));
    // The recorded time and clicks stay, as PowerPoint's 「현재 슬라이드의 설명 지우기」 leaves them.
    let bytes = export_pptx(&cleared, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let slide = entry(&bytes, &format!("ppt/slides/slide{}.xml", index + 1));
    assert!(slide.contains(r#"advTm="4200""#), "{slide}");
    assert!(!slide.contains("isNarration"), "{slide}");
    let tags = all_tags(&bytes);
    assert!(tags.contains(r#"name="TIMING" val="|1.5|1.6""#), "{tags}");
}

/// Keys the slide of `file` keyed `old` as `key`.
fn rekeyed(files: &mut Files, file: &str, old: &str, key: &str) {
    let source = String::from_utf8(files[file].clone()).unwrap();
    let stated = format!("key=\"{old}\"");
    assert!(source.contains(&stated), "{source}");
    let keyed = source.replace(&stated, &format!("key={{{key:?}}}"));
    files.insert(file.into(), keyed.into_bytes());
}

/// Records the slide at `index`: the deck after it, which builds and plays the recording, and the
/// recording's path. Every file written lies in the narration folder.
fn recorded_at(files: &Files, index: usize) -> (Files, String) {
    let built = build(files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let take = Narration {
        audio: b"RIFF....WAVEfmt take".to_vec(),
        format: NarrationAudio::Wav,
        duration_ms: 4200,
        clicks_ms: Vec::new(),
        ink: Vec::new(),
    };
    let edit = narration_edit(&built, files, index, Some(&take)).unwrap_or_else(|e| panic!("{e}"));
    for (path, _) in &edit.files {
        let name = path
            .strip_prefix("media/narration/")
            .unwrap_or_else(|| panic!("{path}"));
        assert!(
            !name.contains(['/', '\\', ':']) && !name.starts_with('.'),
            "{path}"
        );
    }
    let path = edit
        .files
        .iter()
        .map(|(p, _)| p)
        .find(|p| p.ends_with(".wav"));
    let path = path.expect("the recording is written").clone();
    let recorded = edited(files, &edit);
    let built = build(&recorded, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    assert!(has_narration(&built, index), "{path}");
    (recorded, path)
}

/// The recording's file is named by the slide's key, which may come from an opened file: whatever
/// the key holds, the file is one of the narration folder and the module builds.
#[test]
fn a_recording_of_any_key_lies_in_the_narration_folder() {
    for (key, name) in [
        ("a\"b\\c{d<e&f", "a-b-c-d-e-f"),
        ("../../x", "------x"),
        ("/x", "-x"),
        ("a (1) & <2>", "a--1-----2-"),
        ("CON", "CON_"),
        ("계획", "계획"),
    ] {
        let mut files = quarterly();
        let index = plan_index(&files);
        rekeyed(&mut files, PLAN, "plan", key);
        let (recorded, path) = recorded_at(&files, index);
        assert_eq!(path, format!("media/narration/{name}.wav"), "{key:?}");
        // Recorded again, the slide keeps its file.
        assert_eq!(recorded_at(&recorded, index).1, path, "{key:?}");
    }
}

/// Two keys that give one file name record to two files.
#[test]
fn two_keys_of_one_file_name_record_to_two_files() {
    let mut files = quarterly();
    let plan = plan_index(&files);
    let summary = slide_index(&files, "summary");
    rekeyed(&mut files, PLAN, "plan", "a b");
    rekeyed(&mut files, SUMMARY, "summary", "a.b");
    let (files, first) = recorded_at(&files, plan);
    let (_, second) = recorded_at(&files, summary);
    assert_eq!(first, "media/narration/a-b.wav");
    assert_eq!(second, "media/narration/a-b-2.wav");
}

/// A key that is its own file name keeps it from a slide whose key only becomes it.
#[test]
fn a_plain_keys_file_name_is_left_to_its_slide() {
    let mut files = quarterly();
    let plan = plan_index(&files);
    let summary = slide_index(&files, "summary");
    rekeyed(&mut files, PLAN, "plan", "a b");
    rekeyed(&mut files, SUMMARY, "summary", "a-b");
    let (files, first) = recorded_at(&files, plan);
    let (_, second) = recorded_at(&files, summary);
    assert_eq!(first, "media/narration/a-b-2.wav");
    assert_eq!(second, "media/narration/a-b.wav");
}

/// Every tags part of the package `bytes`, one after another.
fn all_tags(bytes: &[u8]) -> String {
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let names: Vec<String> = z
        .file_names()
        .filter_map(Result::ok)
        .map(|n| n.into_owned())
        .filter(|n| n.starts_with("ppt/tags/"))
        .collect();
    names
        .iter()
        .map(|n| {
            let mut s = String::new();
            z.by_name(n).unwrap().read_to_string(&mut s).unwrap();
            s
        })
        .collect()
}

/// `files` with `patches` applied, each file's from its end back.
fn patched(files: &Files, patches: &[Patch]) -> Files {
    edited(
        files,
        &NarrationEdit {
            patches: patches.to_vec(),
            files: Vec::new(),
        },
    )
}

#[test]
fn clearing_an_authored_narrated_slides_timing_keeps_its_narration_and_clicks() {
    let files = narrated(
        r#"      <SG.Narration src="media/narration/plan.m4a" recorded={4.2} clicks={[1.5, 3.1]} />"#,
    );
    let index = plan_index(&files);
    let built = build(&files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let patches = timing_clear_edit(&built, &files, index).unwrap_or_else(|e| panic!("{e}"));
    let cleared = patched(&files, &patches);
    let source = String::from_utf8(cleared[PLAN].clone()).unwrap();
    assert!(!source.contains("recorded="), "{source}");
    let bytes = export_pptx(&cleared, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let slide = entry(&bytes, &format!("ppt/slides/slide{}.xml", index + 1));
    assert!(!slide.contains("advTm"), "{slide}");
    assert!(slide.contains(r#"isNarration="1""#), "{slide}");
    assert!(all_tags(&bytes).contains(r#"val="|1.5|1.6""#));
}

/// The quarterly deck with the plan slide's transition written as `transition`.
fn with_transition(transition: &str) -> Files {
    let mut files = with_plan("", "");
    let plan = String::from_utf8(files[PLAN].clone()).unwrap();
    let plan = plan.replace(
        r#"key="plan">"#,
        &format!(r#"key="plan" transition={{{transition}}}>"#),
    );
    files.insert(PLAN.into(), plan.into_bytes());
    files
}

#[test]
fn clearing_a_slides_timing_takes_a_bare_transition_whole_and_an_effects_time_alone() {
    // A recorded transition holds no effect: it goes whole, as PowerPoint 16.114 drops it.
    let files = with_transition(r#"{ advTm: "5000", dur: "2000", spd: "slow" }"#);
    let index = plan_index(&files);
    let built = build(&files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let cleared = patched(&files, &timing_clear_edit(&built, &files, index).unwrap());
    let source = String::from_utf8(cleared[PLAN].clone()).unwrap();
    assert!(
        source.contains(r#"<Slide layout="title-content" key="plan">"#),
        "{source}"
    );
    // A fade keeps its effect and speed and loses its time.
    let files = with_transition(r#"{ advTm: "5000", fade: true, spd: "med" }"#);
    let built = build(&files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let cleared = patched(&files, &timing_clear_edit(&built, &files, index).unwrap());
    let source = String::from_utf8(cleared[PLAN].clone()).unwrap();
    assert!(
        source.contains(r#"transition={{ fade: true, spd: "med" }}"#),
        "{source}"
    );
    let bytes = export_pptx(&cleared, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let slide = entry(&bytes, &format!("ppt/slides/slide{}.xml", index + 1));
    assert!(!slide.contains("advTm"), "{slide}");
    assert!(slide.contains("<p:fade"), "{slide}");
}

/// A recording with no click leaves the clicks the slide holds, as PowerPoint 16.114 keeps a
/// slide's `TIMING` tag through a take with none (measured).
#[test]
fn recording_again_without_clicks_after_a_clear_keeps_the_clicks_the_slide_holds() {
    let files = quarterly();
    let index = plan_index(&files);
    let take = |clicks_ms: Vec<u32>| Narration {
        audio: b"RIFF....WAVEfmt take".to_vec(),
        format: NarrationAudio::Wav,
        duration_ms: 4200,
        clicks_ms,
        ink: Vec::new(),
    };
    let mut at = files;
    for narration in [Some(take(vec![1500, 3100])), None, Some(take(Vec::new()))] {
        let built = build(&at, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
        let edit = narration_edit(&built, &at, index, narration.as_ref()).unwrap();
        at = edited(&at, &edit);
    }
    let source = String::from_utf8(at[PLAN].clone()).unwrap();
    assert_eq!(source.matches("TIMING").count(), 1, "{source}");
    let bytes = export_pptx(&at, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    assert!(
        all_tags(&bytes).contains("|1.5|1.6"),
        "{}",
        all_tags(&bytes)
    );
}

/// The clicks of the narration a take with none replaces stay with the new one.
#[test]
fn recording_again_without_clicks_keeps_the_clicks_of_the_narration_it_replaces() {
    let files = narrated(
        r#"      <SG.Narration src="media/narration/plan.m4a" recorded={4.2} clicks={[1.5, 3.1]} />"#,
    );
    let index = plan_index(&files);
    let built = build(&files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let take = Narration {
        audio: b"RIFF....WAVEfmt take".to_vec(),
        format: NarrationAudio::Wav,
        duration_ms: 6000,
        clicks_ms: Vec::new(),
        ink: Vec::new(),
    };
    let again = edited(
        &files,
        &narration_edit(&built, &files, index, Some(&take)).unwrap(),
    );
    let source = String::from_utf8(again[PLAN].clone()).unwrap();
    assert!(
        source.contains("recorded={6} clicks={[1.5, 3.1]}"),
        "{source}"
    );
    let bytes = export_pptx(&again, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    assert!(
        all_tags(&bytes).contains("|1.5|1.6"),
        "{}",
        all_tags(&bytes)
    );
}

/// The recording view's clear takes the narration, its show events and its recorded time; the
/// clicks stay as the slide's `TIMING` tag (PowerPoint 16.114, measured).
#[test]
fn the_recording_views_clear_keeps_only_the_clicks() {
    let files = quarterly();
    let index = plan_index(&files);
    let take = Narration {
        audio: b"RIFF....WAVEfmt take".to_vec(),
        format: NarrationAudio::Wav,
        duration_ms: 4200,
        clicks_ms: vec![1500, 3100],
        ink: Vec::new(),
    };
    let built = build(&files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let recorded = edited(
        &files,
        &narration_edit(&built, &files, index, Some(&take)).unwrap(),
    );
    let built = build(&recorded, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let cleared = edited(
        &recorded,
        &NarrationEdit {
            patches: recording_clear_edit(&built, &recorded, index).unwrap(),
            files: Vec::new(),
        },
    );
    let source = String::from_utf8(cleared[PLAN].clone()).unwrap();
    assert!(!source.contains("<Narration"), "{source}");
    assert!(!source.contains("advTm"), "{source}");
    let bytes = export_pptx(&cleared, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    assert!(
        all_tags(&bytes).contains("|1.5|1.6"),
        "{}",
        all_tags(&bytes)
    );
}

/// The contract's other parts lower where the file holds them, as the narration probe's
/// recorded deck writes them (testing/powerpoint-probes/narration, make_deck.py): the trim on
/// the media, the length on the play command, the events and the laser traces in the slide's
/// extension list, a time given as the file writes it kept as written and an event's shape
/// named by its key turned into its id.
#[test]
fn a_narrations_trim_length_events_and_laser_lower_as_the_file_holds_them() {
    let files = narrated(
        r#"      <SG.Narration src="media/narration/plan.m4a" recorded={4} length={2} trim={{ start: 0.2, end: "0.3s" }} events={[{ kind: "play", at: 0.1, target: 4 }, { kind: "trigger", event: "onNext", at: 1.5, target: "steps" }, { kind: "seek", at: 2, target: 4, to: "750" }]} laser={[[{ at: 0.2, x: 1000000, y: "1cm" }, { at: "0.4s", x: 2000000, y: 1500000 }]]} />"#,
    );
    let index = plan_index(&files);
    let bytes = export_pptx(&files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let slide = entry(&bytes, &format!("ppt/slides/slide{}.xml", index + 1));
    assert!(
        slide.contains(r#"<p14:trim st="200" end="0.3s"/>"#),
        "{slide}"
    );
    assert!(
        slide.contains(r#"cmd="playFrom(0.0)"><p:cBhvr><p:cTn id="#),
        "{slide}"
    );
    assert!(
        slide.contains(r#"dur="2000" fill="hold"/><p:tgtEl><p:spTgt"#),
        "{slide}"
    );
    assert!(
        slide.contains(r#"<p:ext uri="{3A86A75C-4F4B-4683-9AE1-C65F6400EC91}"><p14:laserTraceLst><p14:tracePtLst><p14:tracePt t="200" x="1000000" y="360000"/><p14:tracePt t="0.4s" x="2000000" y="1500000"/></p14:tracePtLst></p14:laserTraceLst></p:ext>"#),
        "{slide}"
    );
    let steps = id_of(&slide, "steps");
    assert!(
        slide.contains(&format!(
            r#"<p14:showEvtLst><p14:playEvt time="100" objId="4"/><p14:triggerEvt type="onNext" time="1500" objId="{steps}"/><p14:seekEvt time="2000" objId="4" seek="750"/></p14:showEvtLst>"#
        )),
        "{slide}"
    );
}

/// The id the shape written with `key` has in `slide`: its `cNvPr` named by the key's shape.
fn id_of(slide: &str, key: &str) -> String {
    let _ = key;
    // The SmartArt `steps` is the slide's graphic frame.
    let at = slide.find("<p:graphicFrame>").expect("the graphic frame");
    let rest = &slide[at..];
    let id = rest.find(r#"<p:cNvPr id=""#).expect("its cNvPr") + r#"<p:cNvPr id=""#.len();
    rest[id..].split('"').next().unwrap_or_default().to_string()
}

/// Clearing an authored slide's narration keeps its show events on the slide and lets its
/// laser traces go; clearing its timing takes the events and the recorded time away and keeps
/// the narration and its traces (PowerPoint 16.114's 「설명 지우기」 and 「타이밍 지우기」, measured).
#[test]
fn clearing_a_narration_keeps_its_events_and_clearing_the_timing_takes_them() {
    let files = narrated(
        r#"      <SG.Narration src="media/narration/plan.m4a" recorded={4} events={[{ kind: "trigger", event: "onNext", at: 1.5, target: "steps" }]} laser={[[{ at: 0.2, x: 1000000, y: 1000000 }]]} />"#,
    );
    let index = plan_index(&files);
    let built = build(&files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));

    let cleared = edited(
        &files,
        &narration_edit(&built, &files, index, None).unwrap(),
    );
    let source = String::from_utf8(cleared[PLAN].clone()).unwrap();
    assert!(!source.contains("Narration src"), "{source}");
    let bytes = export_pptx(&cleared, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let slide = entry(&bytes, &format!("ppt/slides/slide{}.xml", index + 1));
    assert!(
        slide.contains(r#"<p14:triggerEvt type="onNext" time="1500" objId=""#),
        "{slide}"
    );
    assert!(!slide.contains("laserTraceLst"), "{slide}");
    assert!(slide.contains(r#"advTm="4000""#), "{slide}");

    let untimed = patched(&files, &timing_clear_edit(&built, &files, index).unwrap());
    let bytes = export_pptx(&untimed, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let slide = entry(&bytes, &format!("ppt/slides/slide{}.xml", index + 1));
    assert!(!slide.contains("showEvtLst"), "{slide}");
    assert!(!slide.contains("advTm"), "{slide}");
    assert!(slide.contains("laserTraceLst"), "{slide}");
    assert!(slide.contains(r#"isNarration="1""#), "{slide}");

    // The events a clear left on the slide go when the slide is recorded again.
    let built = build(&cleared, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let take = Narration {
        audio: b"RIFF....WAVEfmt take".to_vec(),
        format: NarrationAudio::Wav,
        duration_ms: 3000,
        clicks_ms: Vec::new(),
        ink: Vec::new(),
    };
    let again = edited(
        &cleared,
        &narration_edit(&built, &cleared, index, Some(&take)).unwrap(),
    );
    let bytes = export_pptx(&again, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let slide = entry(&bytes, &format!("ppt/slides/slide{}.xml", index + 1));
    assert!(!slide.contains("showEvtLst"), "{slide}");
}

#[test]
fn a_narrations_trim_longer_than_its_length_is_refused() {
    let files = narrated(
        r#"      <SG.Narration src="media/narration/plan.m4a" length={1} trim={{ start: 0.6, end: 0.5 }} />"#,
    );
    let err = build(&files, ENTRY, None).expect_err("a trim past the length is refused");
    assert!(err.to_string().contains("trim"), "{err}");
}

#[test]
fn a_narration_without_its_recorded_time_waits_for_a_click() {
    let files = narrated(r#"      <SG.Narration src="media/narration/plan.m4a" />"#);
    let index = plan_index(&files);
    let bytes = export_pptx(&files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let slide = entry(&bytes, &format!("ppt/slides/slide{}.xml", index + 1));
    assert!(slide.contains(r#"isNarration="1""#), "{slide}");
    assert!(!slide.contains("advTm"), "{slide}");
}

/// The strokes drawn while recording lower as PowerPoint 16.114 saves them (playback.md
/// 「녹음한 잉크」): the content part in a branch requiring `p14` and `iact`, marked as narration,
/// related to the ink action file by the inkAction type, and shown by an entrance in the step
/// that starts with the slide; a show reads the time its stroke starts.
#[test]
fn a_narrations_ink_lowers_as_the_content_part_powerpoint_saves() {
    const ACTIONS: &[u8] = br##"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<iact:actions xmlns:iact="http://schemas.microsoft.com/office/powerpoint/2014/inkAction" lengthUnit="cm" timeUnit="ms"><inkml:definitions xmlns:inkml="http://www.w3.org/2003/InkML"><inkml:context xml:id="ctx0"><inkml:inkSource xml:id="inkSrc0"><inkml:traceFormat><inkml:channel name="X" type="integer" units="cm"/><inkml:channel name="Y" type="integer" units="cm"/></inkml:traceFormat></inkml:inkSource></inkml:context><inkml:brush xml:id="br0"><inkml:brushProperty name="width" value="0.05292" units="cm"/><inkml:brushProperty name="height" value="0.05292" units="cm"/><inkml:brushProperty name="color" value="#FF0000"/></inkml:brush></inkml:definitions><iact:action type="add" startTime="1200"><iact:property name="dataType"/><iact:actionData xml:id="d0"><inkml:trace xmlns:inkml="http://www.w3.org/2003/InkML" xml:id="stk0" contextRef="#ctx0" brushRef="#br0">1000 1000, 3000 2000</inkml:trace></iact:actionData></iact:action></iact:actions>"##;
    let mut files = narrated(
        r#"      <SG.Narration src="media/narration/plan.m4a" recorded={4} ink={{ src: "media/narration/plan-ink.xml", frame: { x: "1cm", y: "1cm", width: "2cm", height: "1cm" } }} />"#,
    );
    files.insert("media/narration/plan-ink.xml".into(), ACTIONS.to_vec());
    let index = plan_index(&files);
    let bytes = export_pptx(&files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let slide = entry(&bytes, &format!("ppt/slides/slide{}.xml", index + 1));
    let rels = entry(
        &bytes,
        &format!("ppt/slides/_rels/slide{}.xml.rels", index + 1),
    );
    assert!(
        slide.contains(r#"<mc:Choice xmlns:iact="http://schemas.microsoft.com/office/powerpoint/2014/inkAction" Requires="p14 iact"><p:contentPart p14:bwMode="auto" r:id=""#),
        "{slide}"
    );
    assert!(slide.contains("<p15:isNarration"), "{slide}");
    assert!(
        slide.contains(
            r#"<a:off x="360000" y="360000"/><a:ext cx="720000" cy="360000"/></p14:xfrm>"#
        ),
        "{slide}"
    );
    let id = slide
        .split(r#"Requires="p14 iact"><p:contentPart p14:bwMode="auto" r:id=""#)
        .nth(1)
        .and_then(|r| r.split('"').next())
        .expect("the part's relationship");
    assert!(
        rels.contains(&format!(
            r#"Id="{id}" Type="http://schemas.microsoft.com/office/2011/relationships/inkAction""#
        )),
        "{rels}"
    );
    let part_id = slide
        .split(r#"Requires="p14 iact">"#)
        .nth(1)
        .and_then(|r| r.split(r#"<p14:cNvPr id=""#).nth(1))
        .and_then(|r| r.split('"').next())
        .expect("the part's id");
    assert!(
        slide.contains(r#"presetID="59" presetClass="entr""#)
            && slide.contains(&format!(r#"<p:spTgt spid="{part_id}"/></p:tgtEl><p:attrNameLst><p:attrName>style.visibility"#)),
        "{slide}"
    );
    let ink_file = rels
        .split(&format!(r#"Id="{id}""#))
        .nth(1)
        .and_then(|r| r.split(r#"Target="../"#).nth(1))
        .and_then(|r| r.split('"').next())
        .expect("its file");
    let mut z = zip::ZipArchive::new(Cursor::new(&bytes)).unwrap();
    let mut kept = Vec::new();
    z.by_name(&format!("ppt/{ink_file}"))
        .unwrap()
        .read_to_end(&mut kept)
        .unwrap();
    assert_eq!(kept, ACTIONS, "the file is written as it stands");
    let built = build(&files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let deck = &DeckModel::of(&built).deck;
    assert_eq!(next_stroke(deck, index, 0), NextChange::At(1200));
}

/// When more of the strokes recorded on the slide at `index` of `deck` is drawn after `at` ms.
fn next_stroke(deck: &Deck, index: usize, at: u32) -> NextChange {
    SlideTimeline::read(deck, index)
        .unwrap()
        .with_recorded_ink(deck, index)
        .next_stroke(&At::step(0, at).with_recorded(at))
}

/// A recording with strokes writes them on an authored slide as the narration's `ink`: the ink
/// action file beside the recording and the box around the strokes, which the deck lowers to the
/// content part a show draws point by point from the stroke's time.
#[test]
fn a_recording_with_strokes_writes_them_as_the_narrations_ink() {
    use typecore_model::ink::{InkBrush, InkPoint, InkTrace};
    use typeslides_doc::RecordedStroke;
    let files = quarterly();
    let index = plan_index(&files);
    let point = |x: f64, y: f64| InkPoint {
        x,
        y,
        pressure: None,
    };
    let take = Narration {
        audio: b"RIFF....WAVEfmt take".to_vec(),
        format: NarrationAudio::Wav,
        duration_ms: 4200,
        clicks_ms: Vec::new(),
        ink: vec![RecordedStroke {
            at_ms: 1800,
            trace: InkTrace {
                points: vec![point(360_000.0, 360_000.0), point(1_080_000.0, 720_000.0)],
                at: None,
                brush: InkBrush::default(),
            },
            times: vec![0, 240],
        }],
    };
    let built = build(&files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let written = edited(
        &files,
        &narration_edit(&built, &files, index, Some(&take)).unwrap(),
    );
    let module = String::from_utf8(written[PLAN].clone()).unwrap();
    assert!(
        module.contains(r#"ink={{ src: "media/narration/plan-ink.xml", frame: { x: 360000, y: 360000, width: 720000, height: 360000 } }}"#),
        "{module}"
    );
    let file = String::from_utf8(written["media/narration/plan-ink.xml"].clone()).unwrap();
    assert!(file.contains(r#"startTime="1800""#), "{file}");
    let built = build(&written, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let deck = &DeckModel::of(&built).deck;
    assert_eq!(next_stroke(deck, index, 0), NextChange::At(1800));
    assert_eq!(next_stroke(deck, index, 1800), NextChange::At(2040));
    assert_eq!(next_stroke(deck, index, 2040), NextChange::Settled);
}
