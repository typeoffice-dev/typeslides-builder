//! Writing an edited deck back into the package it was imported from: an unedited deck writes
//! the original file, and an edit of a text box's text or of a slide's notes writes only the
//! parts it changes, every shape keeping its identifier. Runs over every corpus deck.

use std::collections::BTreeSet;
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};
use typeslides_doc::DeckError;
use zip::write::SimpleFileOptions;

use typecore_doc::Built;
use typecore_doc::Files;
use typecore_ooxml::write_fragment;
use typecore_package::ReadLimits;
use typeslides_doc::{
    DeckModel, ENTRY, Narration, NarrationAudio, NarrationEdit, WriteBack, build, export_pptx,
    has_narration, import_pptx, narration_edit, timing_clear_edit,
};
use typeslides_playback::{Input, Position, ShowPlan, SlideSummary};
use typeslides_pptx::{Merge, MergeError};

#[path = "common/merged.rs"]
mod merged;

use merged::touched_by_edit;

fn decks() -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing");
    let mut out = Vec::new();
    let mut stack = vec![root.join("corpus/decks"), root.join("consistency/decks")];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|x| x == "pptx") {
                out.push(p);
            }
        }
    }
    out.sort();
    out
}

fn entry(bytes: &[u8], name: &str) -> Option<Vec<u8>> {
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).ok()?;
    let mut f = z.by_name(name).ok()?;
    let mut v = Vec::new();
    f.read_to_end(&mut v).ok()?;
    Some(v)
}

/// The shape identifiers (`cNvPr@id`) a part names, sorted.
fn shape_ids(xml: &[u8]) -> Vec<String> {
    let text = String::from_utf8_lossy(xml);
    let mut ids: Vec<String> = text
        .match_indices(":cNvPr ")
        .filter_map(|(at, _)| {
            let tag = &text[at..text[at..].find('>').map_or(text.len(), |e| at + e)];
            let start = tag.find(" id=\"")? + 5;
            let end = tag[start..].find('"')? + start;
            Some(tag[start..end].to_string())
        })
        .collect();
    ids.sort();
    ids
}

/// The slide sources in `files`.
fn slide_files(files: &Files) -> Vec<String> {
    files
        .keys()
        .filter(|p| p.starts_with("slides/") && p.ends_with(".tsx"))
        .cloned()
        .collect()
}

/// `text` with the first text run value (`t: "…"`) of a shape's text body (a `Shape` line with
/// `txBody`) in `range` replaced, if any.
fn edit_run(text: &str, range: std::ops::Range<usize>, value: &str) -> Option<String> {
    let mut start = range.start;
    let at = loop {
        let line_end = text[start..range.end]
            .find('\n')
            .map_or(range.end, |e| start + e);
        let line = &text[start..line_end];
        if line.trim_start().starts_with("<Shape ")
            && let Some(body) = line.find("txBody={{")
            && let Some(t) = line[body..].find("t: \"")
        {
            break start + body + t + 4;
        }
        if line_end >= range.end {
            return None;
        }
        start = line_end + 1;
    };
    let end = text[at..].find('"')? + at;
    let mut out = text.to_string();
    out.replace_range(at..end, value);
    Some(out)
}

fn with(files: &Files, path: &str, text: String) -> Files {
    let mut out = files.clone();
    out.insert(path.to_string(), text.into_bytes());
    out
}

fn ids_kept(deck: &Path, original: &[u8], merge: &Merge, failures: &mut Vec<String>) {
    for part in &merge.written {
        if !part.ends_with(".xml") {
            continue;
        }
        let (Some(a), Some(b)) = (entry(original, part), entry(&merge.bytes, part)) else {
            continue;
        };
        let (before, after) = (shape_ids(&a), shape_ids(&b));
        if before != after {
            failures.push(format!(
                "{}: {part} shape identifiers {before:?} -> {after:?}",
                deck.display()
            ));
        }
    }
}

#[test]
fn every_corpus_deck_writes_back_only_the_parts_an_edit_changes() {
    let mut checked = 0;
    let mut text_edits = 0;
    let mut notes_edits = 0;
    let mut skipped: Vec<String> = Vec::new();
    let mut strict: BTreeSet<String> = BTreeSet::new();
    let mut failures: Vec<String> = Vec::new();
    for deck in decks() {
        let original = std::fs::read(&deck).unwrap();
        let Ok(imported) = import_pptx(&original) else {
            skipped.push(format!("{}: import", deck.display()));
            continue;
        };
        let files = imported.files;
        let back =
            match WriteBack::new(original.clone(), &files, ENTRY, None, ReadLimits::default()) {
                Ok(b) => b,
                Err(e) => {
                    skipped.push(format!("{}: export {e}", deck.display()));
                    continue;
                }
            };
        checked += 1;
        let unedited = back.write(&files, ENTRY, None).unwrap();
        assert!(unedited.bytes == original, "{}: unedited", deck.display());

        // A text box's text: that slide part only.
        for path in slide_files(&files) {
            let text = String::from_utf8(files[&path].clone()).unwrap();
            let end = text.find("<Notes").unwrap_or(text.len());
            let Some(edited) = edit_run(&text, 0..end, "Edited text") else {
                continue;
            };
            match back.write(&with(&files, &path, edited), ENTRY, None) {
                Ok(m) => {
                    let touched = touched_by_edit(&m);
                    if touched.len() != 1
                        || !touched.iter().all(|p| p.starts_with("ppt/slides/slide"))
                    {
                        failures.push(format!(
                            "{} {path} text: {touched:?} added {:?} removed {:?}",
                            deck.display(),
                            m.added,
                            m.removed
                        ));
                    }
                    ids_kept(&deck, &original, &m, &mut failures);
                    text_edits += 1;
                }
                Err(e)
                    if matches!(
                        e.product::<DeckError>(),
                        Some(DeckError::Merge(MergeError::Strict))
                    ) =>
                {
                    strict.insert(deck.display().to_string());
                }
                Err(e) => failures.push(format!("{} {path} text: {e}", deck.display())),
            }
            break;
        }

        // A slide's notes: that notes part, and its relationships and the content types
        // when it is new (with the notes master the deck lacked).
        if let Some(path) = slide_files(&files).first() {
            let text = String::from_utf8(files[path].clone()).unwrap();
            let had_notes = text.contains("<Notes");
            let edited = match text.find("<Notes") {
                Some(at) => edit_run(&text, at..text.len(), "Edited note"),
                None => {
                    let close = text.rfind("</Slide>");
                    close.map(|c| {
                        // Bound under names of their own: the module may bind `P` to another
                        // component.
                        let mut t = text.clone();
                        t.insert_str(
                            c,
                            "<AddedNotes><AddedP><AddedR>Added note</AddedR></AddedP></AddedNotes>\n",
                        );
                        // After the import marker, which stays the module's first line.
                        let first = t.find('\n').map_or(0, |e| e + 1);
                        t.insert_str(
                            first,
                            "import { Notes as AddedNotes, P as AddedP, R as AddedR } from \"@typeslides/components\";\n",
                        );
                        t
                    })
                }
            };
            let Some(edited) = edited else { continue };
            match back.write(&with(&files, path, edited), ENTRY, None) {
                Ok(m) => {
                    let touched = touched_by_edit(&m);
                    let notes: BTreeSet<&String> = touched
                        .iter()
                        .filter(|p| p.starts_with("ppt/notesSlides/notesSlide"))
                        .collect();
                    let allowed = |p: &String| {
                        p.starts_with("ppt/notesSlides/")
                            || (!had_notes
                                && (p.starts_with("ppt/slides/_rels/")
                                    || p == "[Content_Types].xml"
                                    || p.starts_with("ppt/notesMasters/")
                                    || p.starts_with("ppt/theme/")
                                    || p == "ppt/presentation.xml"
                                    || p == "ppt/_rels/presentation.xml.rels"))
                    };
                    if notes.len() != 1 || !touched.iter().all(allowed) {
                        failures.push(format!("{} {path} notes: {touched:?}", deck.display()));
                    }
                    ids_kept(&deck, &original, &m, &mut failures);
                    notes_edits += 1;
                }
                Err(e)
                    if matches!(
                        e.product::<DeckError>(),
                        Some(DeckError::Merge(MergeError::Strict))
                    ) =>
                {
                    strict.insert(deck.display().to_string());
                }
                Err(e) => failures.push(format!("{} {path} notes: {e}", deck.display())),
            }
        }
    }
    eprintln!(
        "{checked} deck(s) written back, {text_edits} text and {notes_edits} notes edits; {} skipped, {} Strict refused",
        skipped.len(),
        strict.len()
    );
    for s in &skipped {
        eprintln!("skipped {s}");
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// `files` with a narration edit applied.
fn narrated(files: &Files, edit: &NarrationEdit) -> Files {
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

/// What a narration may touch: the slide part and its relationships, the recording and its
/// icon, the content types, the slide's tags part and the presentation's properties.
fn narration_part(p: &str) -> bool {
    p.starts_with("ppt/slides/")
        || p.starts_with("ppt/media/")
        || p.starts_with("ppt/tags/")
        || p == "[Content_Types].xml"
        || p == "ppt/presProps.xml"
}

/// How many narration audio nodes the first slide's timing holds.
fn narrations(built: &Built) -> usize {
    let deck_model = DeckModel::of(built);
    deck_model.deck.slides[0]
        .slide
        .timing
        .as_deref()
        .map_or(0, |t| {
            write_fragment(t, "p:timing")
                .matches("isNarration=\"1\"")
                .count()
        })
}

/// What in `package` a reader would refuse: two part names equal but for case, or a
/// relationship identifier a written part names that its relationships part lacks.
fn broken(package: &[u8], written: &BTreeSet<String>) -> Vec<String> {
    let mut z = zip::ZipArchive::new(Cursor::new(package)).unwrap();
    let names: Vec<String> = z.file_names().map(|n| n.unwrap().into_owned()).collect();
    let mut out = Vec::new();
    let mut lower = BTreeSet::new();
    for n in &names {
        if !lower.insert(n.to_ascii_lowercase()) {
            out.push(format!("{n}: a second part of this name"));
        }
    }
    for part in written
        .iter()
        .filter(|p| p.ends_with(".xml") && !p.contains("_rels/"))
    {
        let (dir, file) = part.rsplit_once('/').unwrap_or(("", part));
        let rels_name = format!("{dir}/_rels/{file}.rels");
        let mut xml = String::new();
        let Ok(mut f) = z.by_name(part) else { continue };
        f.read_to_string(&mut xml).unwrap();
        drop(f);
        let mut rels = String::new();
        if let Ok(mut f) = z.by_name(&rels_name) {
            f.read_to_string(&mut rels).unwrap();
        }
        for attr in ["r:id=\"", "r:embed=\"", "r:link=\"", "r:pict=\""] {
            for (at, _) in xml.match_indices(attr) {
                let start = at + attr.len();
                let id = &xml[start..start + xml[start..].find('"').unwrap_or(0)];
                if !id.is_empty() && !rels.contains(&format!("Id=\"{id}\"")) {
                    out.push(format!("{part}: {attr}{id} names no relationship"));
                }
            }
        }
    }
    out
}

/// The identifiers `ids` holds more than once.
fn repeated(ids: &[String]) -> BTreeSet<String> {
    let mut seen = BTreeSet::new();
    ids.iter().filter(|id| !seen.insert(*id)).cloned().collect()
}

/// Whether every shape identifier of `before` is still in `after`.
fn ids_kept_in(before: &[String], after: &[String]) -> bool {
    before.iter().all(|id| after.contains(id))
}

#[test]
fn every_corpus_deck_writes_a_narration_into_its_slide_only() {
    let audio = b"narration audio".to_vec();
    let mut narrated_decks = 0;
    let mut strict = 0;
    let mut failures: Vec<String> = Vec::new();
    for deck in decks() {
        let original = std::fs::read(&deck).unwrap();
        let Ok(imported) = import_pptx(&original) else {
            continue;
        };
        let files = imported.files;
        let Ok(built) = build(&files, ENTRY, None) else {
            continue;
        };
        let Ok(back) = WriteBack::new(original.clone(), &files, ENTRY, None, ReadLimits::default())
        else {
            continue;
        };
        let narration = Narration {
            audio: audio.clone(),
            format: NarrationAudio::M4a,
            duration_ms: 4200,
            clicks_ms: vec![1500, 3100],
        };
        let edit = match narration_edit(&built, &files, 0, Some(&narration)) {
            Ok(e) => e,
            Err(e) => {
                failures.push(format!("{} add: {e}", deck.display()));
                continue;
            }
        };
        let added = narrated(&files, &edit);
        let built_added = match build(&added, ENTRY, None) {
            Ok(b) => b,
            Err(e) => {
                failures.push(format!("{} add builds: {e}", deck.display()));
                continue;
            }
        };
        let merge = match back.write(&added, ENTRY, None) {
            Ok(m) => m,
            Err(e)
                if matches!(
                    e.product::<DeckError>(),
                    Some(DeckError::Merge(MergeError::Strict))
                ) =>
            {
                strict += 1;
                continue;
            }
            Err(e) => {
                failures.push(format!("{} add write: {e}", deck.display()));
                continue;
            }
        };
        let touched = touched_by_edit(&merge);
        if !touched.iter().all(|p| narration_part(p)) {
            failures.push(format!("{} add: {touched:?}", deck.display()));
        }
        for b in broken(&merge.bytes, &touched) {
            failures.push(format!("{} add: {b}", deck.display()));
        }
        for part in &merge.written {
            if let (Some(a), Some(b)) = (entry(&original, part), entry(&merge.bytes, part))
                && part.ends_with(".xml")
                && !ids_kept_in(&shape_ids(&a), &shape_ids(&b))
            {
                failures.push(format!(
                    "{} add: {part} loses shape identifiers",
                    deck.display()
                ));
            }
            // PowerPoint asks to repair a slide two of whose shapes share an identifier: the
            // edit adds no repeat the original does not hold.
            if let Some(b) = entry(&merge.bytes, part)
                && part.starts_with("ppt/slides/slide")
            {
                let before = entry(&original, part).map(|a| repeated(&shape_ids(&a)));
                let added: Vec<String> = repeated(&shape_ids(&b))
                    .into_iter()
                    .filter(|id| !before.as_ref().is_some_and(|r| r.contains(id)))
                    .collect();
                if !added.is_empty() {
                    failures.push(format!(
                        "{} add: {part} repeats shape identifiers {added:?}",
                        deck.display()
                    ));
                }
            }
        }
        // Replacing keeps one narration; removing leaves none.
        let replaced = narration_edit(
            &built_added,
            &added,
            0,
            Some(&Narration {
                audio: b"second take".to_vec(),
                format: NarrationAudio::M4a,
                duration_ms: 3000,
                clicks_ms: vec![800],
            }),
        )
        .map(|e| narrated(&added, &e));
        let replaced = match replaced {
            Ok(r) => r,
            Err(e) => {
                failures.push(format!("{} replace: {e}", deck.display()));
                continue;
            }
        };
        let built_replaced = match build(&replaced, ENTRY, None) {
            Ok(b) => b,
            Err(e) => {
                failures.push(format!("{} replace builds: {e}", deck.display()));
                continue;
            }
        };
        if narrations(&built_replaced) != 1 {
            failures.push(format!(
                "{} replace: {} narrations",
                deck.display(),
                narrations(&built_replaced)
            ));
        }
        let removed =
            narration_edit(&built_replaced, &replaced, 0, None).map(|e| narrated(&replaced, &e));
        match removed.map(|r| build(&r, ENTRY, None)) {
            Ok(Ok(b)) if narrations(&b) == 0 => {}
            Ok(Ok(_)) => failures.push(format!("{} remove: a narration is left", deck.display())),
            Ok(Err(e)) => failures.push(format!("{} remove builds: {e}", deck.display())),
            Err(e) => failures.push(format!("{} remove: {e}", deck.display())),
        }
        narrated_decks += 1;
    }
    eprintln!("{narrated_decks} deck(s) narrated, replaced and cleared; {strict} Strict refused");
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// A 0.5 s fade entrance of `spid` on a click, its time nodes numbered from `id`.
fn click_fade(id: u32, spid: u32) -> String {
    format!(
        r#"<p:par><p:cTn id="{id}" fill="hold"><p:stCondLst><p:cond delay="indefinite"/></p:stCondLst><p:childTnLst><p:par><p:cTn id="{}" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst><p:par><p:cTn id="{}" presetID="10" presetClass="entr" presetSubtype="0" fill="hold" nodeType="clickEffect"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst><p:set><p:cBhvr><p:cTn id="{}" dur="1" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst></p:cTn><p:tgtEl><p:spTgt spid="{spid}"/></p:tgtEl><p:attrNameLst><p:attrName>style.visibility</p:attrName></p:attrNameLst></p:cBhvr><p:to><p:strVal val="visible"/></p:to></p:set><p:animEffect transition="in" filter="fade"><p:cBhvr><p:cTn id="{}" dur="500"/><p:tgtEl><p:spTgt spid="{spid}"/></p:tgtEl></p:cBhvr></p:animEffect></p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn></p:par>"#,
        id + 1,
        id + 2,
        id + 3,
        id + 4
    )
}

/// `latin-bullets.pptx` with its first slide's two shapes faded in on two clicks.
fn two_click_deck() -> Vec<u8> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../testing/corpus/decks/generated/latin-bullets.pptx");
    let bytes = std::fs::read(path).unwrap();
    let mut archive = zip::ZipArchive::new(Cursor::new(&bytes)).unwrap();
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let timing = format!(
        r#"<p:timing><p:tnLst><p:par><p:cTn id="1" dur="indefinite" restart="never" nodeType="tmRoot"><p:childTnLst><p:seq concurrent="1" nextAc="seek"><p:cTn id="2" dur="indefinite" nodeType="mainSeq"><p:childTnLst>{}{}</p:childTnLst></p:cTn><p:prevCondLst><p:cond evt="onPrev" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:prevCondLst><p:nextCondLst><p:cond evt="onNext" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:nextCondLst></p:seq></p:childTnLst></p:cTn></p:par></p:tnLst></p:timing>"#,
        click_fade(3, 2),
        click_fade(8, 3)
    );
    for i in 0..archive.len() {
        let mut f = archive.by_index(i).unwrap();
        let name = f.name().unwrap().into_owned();
        let mut data = Vec::new();
        f.read_to_end(&mut data).unwrap();
        if name == "ppt/slides/slide1.xml" {
            data = String::from_utf8(data)
                .unwrap()
                .replace("</p:sld>", &format!("{timing}</p:sld>"))
                .into_bytes();
        }
        out.start_file(name, SimpleFileOptions::default()).unwrap();
        out.write_all(&data).unwrap();
    }
    out.finish().unwrap().into_inner()
}

#[test]
fn a_narrated_slide_plays_its_recorded_clicks_and_moves_on_at_its_recorded_time() {
    let original = two_click_deck();
    let files = import_pptx(&original).unwrap().files;
    let built = build(&files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let deck_model = DeckModel::of(&built);
    let before = SlideSummary::of(&deck_model.deck, 0).unwrap();
    let narration = Narration {
        audio: b"narration audio".to_vec(),
        format: NarrationAudio::M4a,
        duration_ms: 5000,
        clicks_ms: vec![1500, 3100],
    };
    let edit = narration_edit(&built, &files, 0, Some(&narration)).unwrap();
    let narrated = narrated(&files, &edit);
    let built = build(&narrated, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let deck_model = DeckModel::of(&built);
    let summary = SlideSummary::of(&deck_model.deck, 0).unwrap();
    assert_eq!(
        summary.step_ends.len(),
        before.step_ends.len(),
        "no click step is added"
    );
    assert_eq!(summary.recorded, vec![1500, 3100]);
    assert_eq!(summary.advance_after, Some(5000));

    let plan = ShowPlan::new(&deck_model.deck);
    let step_at = |ms: u32| match plan.next(&plan.start(), Input::Elapsed(ms)) {
        Position::Step { slide, step, .. } => (slide, step),
        Position::Transition { slide, .. } => (slide, usize::MAX),
        Position::End => (usize::MAX, usize::MAX),
    };
    assert_eq!(step_at(1499), (0, 0));
    assert_eq!(step_at(1500), (0, 1));
    assert_eq!(step_at(3099), (0, 1));
    assert_eq!(step_at(3100), (0, 2));
    assert_eq!(step_at(4999).0, 0);
    assert_ne!(
        step_at(5001).0,
        0,
        "the slide moves on at its recorded time"
    );
}

/// Clearing an imported slide's narration leaves its recorded time and clicks, and clearing its
/// timing leaves its narration and clicks, as PowerPoint 16.114's 「현재 슬라이드의 설명
/// 지우기」 and 「현재 슬라이드의 타이밍 지우기」 do (measured).
#[test]
fn clearing_an_imported_narration_or_its_timing_keeps_the_other_and_the_clicks() {
    let original = two_click_deck();
    let files = import_pptx(&original).unwrap().files;
    let built = build(&files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let narration = Narration {
        audio: b"narration audio".to_vec(),
        format: NarrationAudio::M4a,
        duration_ms: 5000,
        clicks_ms: vec![1500, 3100],
    };
    let edit = narration_edit(&built, &files, 0, Some(&narration)).unwrap();
    let narrated_files = narrated(&files, &edit);
    let built = build(&narrated_files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));

    let cleared = narrated(
        &narrated_files,
        &narration_edit(&built, &narrated_files, 0, None).unwrap(),
    );
    let after = build(&cleared, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    assert!(!has_narration(&after, 0));
    let model = DeckModel::of(&after);
    let summary = SlideSummary::of(&model.deck, 0).unwrap();
    assert_eq!(summary.advance_after, Some(5000));
    assert_eq!(summary.recorded, vec![1500, 3100]);

    let patches = timing_clear_edit(&built, &narrated_files, 0).unwrap();
    let untimed = narrated(
        &narrated_files,
        &NarrationEdit {
            patches,
            files: Vec::new(),
        },
    );
    let after = build(&untimed, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    assert!(has_narration(&after, 0));
    let model = DeckModel::of(&after);
    let summary = SlideSummary::of(&model.deck, 0).unwrap();
    assert_eq!(summary.advance_after, None);
    assert_eq!(summary.recorded, vec![1500, 3100]);
}

/// An imported slide's laser traces go with its narration and its show events with its
/// timing (PowerPoint 16.114's 「설명 지우기」 and 「타이밍 지우기」, measured).
#[test]
fn an_imported_narrations_traces_go_with_it_and_its_events_with_the_timing() {
    let original = two_click_deck();
    let files = import_pptx(&original).unwrap().files;
    let built = build(&files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let narration = Narration {
        audio: b"narration audio".to_vec(),
        format: NarrationAudio::M4a,
        duration_ms: 5000,
        clicks_ms: vec![1500],
    };
    let edit = narration_edit(&built, &files, 0, Some(&narration)).unwrap();
    let mut recorded = narrated(&files, &edit);
    // The slide's recorded events and traces, as the import writes them.
    let module = edit.patches[0].file.clone();
    let text = String::from_utf8(recorded[&module].clone()).unwrap();
    let at = text.find("<Slide ").expect("the slide element") + "<Slide ".len();
    let ext = r#"extLst={{ ext: [{ laserTraceLst: { tracePtLst: [{ tracePt: [{ t: "200", x: 1000000, y: 1000000 }] }] }, uri: "{3A86A75C-4F4B-4683-9AE1-C65F6400EC91}" }, { showEvtLst: { choice: [{ triggerEvt: { objId: 2, time: "1500", type: "onNext" } }] }, uri: "{E180D4A7-C9FB-4DFB-919C-405C955672EB}" }] }} "#;
    let mut text = text;
    text.insert_str(at, ext);
    recorded.insert(module, text.into_bytes());
    let built = build(&recorded, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));

    let cleared = narrated(
        &recorded,
        &narration_edit(&built, &recorded, 0, None).unwrap(),
    );
    let bytes = export_pptx(&cleared, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let slide = String::from_utf8(entry(&bytes, "ppt/slides/slide1.xml").unwrap()).unwrap();
    assert!(!slide.contains("laserTraceLst"), "{slide}");
    assert!(
        slide.contains(r#"<p14:triggerEvt type="onNext" time="1500" objId="2"/>"#),
        "{slide}"
    );

    let untimed = narrated(
        &recorded,
        &NarrationEdit {
            patches: timing_clear_edit(&built, &recorded, 0).unwrap(),
            files: Vec::new(),
        },
    );
    let bytes = export_pptx(&untimed, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let slide = String::from_utf8(entry(&bytes, "ppt/slides/slide1.xml").unwrap()).unwrap();
    assert!(!slide.contains("showEvtLst"), "{slide}");
    assert!(slide.contains("laserTraceLst"), "{slide}");
}

#[test]
fn a_wav_narration_is_kept_as_a_wav_file_the_deck_writes() {
    let original = two_click_deck();
    let files = import_pptx(&original).unwrap().files;
    let built = build(&files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let narration = Narration {
        audio: b"RIFF....WAVEfmt ".to_vec(),
        format: NarrationAudio::Wav,
        duration_ms: 5000,
        clicks_ms: vec![1500],
    };
    assert!(!has_narration(&built, 0), "no narration before");
    let edit = narration_edit(&built, &files, 0, Some(&narration)).unwrap();
    let recordings: Vec<&str> = edit
        .files
        .iter()
        .map(|(path, _)| path.as_str())
        .filter(|path| !path.ends_with(".png"))
        .collect();
    assert_eq!(recordings.len(), 1);
    assert!(recordings[0].ends_with(".wav"), "{recordings:?}");
    let narrated_files = narrated(&files, &edit);
    let after = build(&narrated_files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    assert!(has_narration(&after, 0), "the slide plays a narration");
    let bytes = export_pptx(&narrated_files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let types = String::from_utf8(entry(&bytes, "[Content_Types].xml").unwrap()).unwrap();
    assert!(
        types.contains(r#"Extension="wav" ContentType="audio/x-wav""#),
        "{types}"
    );
    let z = zip::ZipArchive::new(Cursor::new(&bytes)).unwrap();
    let media: Vec<String> = z
        .file_names()
        .filter_map(Result::ok)
        .map(|n| n.into_owned())
        .filter(|n| n.starts_with("ppt/media/") && n.ends_with(".wav"))
        .collect();
    assert_eq!(media.len(), 1, "the recording is the deck's one wav part");
    assert_eq!(entry(&bytes, &media[0]).unwrap(), narration.audio);
}

/// Two slides given the same recording write one media part, as PowerPoint 16.114 keeps one
/// file for two narrations of the same bytes when it saves (measured).
#[test]
fn the_same_recording_on_two_slides_is_one_media_part() {
    let original = two_click_deck();
    let mut files = import_pptx(&original).unwrap().files;
    let narration = Narration {
        audio: b"RIFF....WAVEfmt same take".to_vec(),
        format: NarrationAudio::Wav,
        duration_ms: 3000,
        clicks_ms: Vec::new(),
    };
    for slide in 0..2 {
        let built = build(&files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
        let edit = narration_edit(&built, &files, slide, Some(&narration)).unwrap();
        files = narrated(&files, &edit);
    }
    let bytes = export_pptx(&files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let z = zip::ZipArchive::new(Cursor::new(&bytes)).unwrap();
    let media: Vec<String> = z
        .file_names()
        .filter_map(Result::ok)
        .map(|n| n.into_owned())
        .filter(|n| n.starts_with("ppt/media/") && n.ends_with(".wav"))
        .collect();
    assert_eq!(media.len(), 1, "{media:?}");
    for slide in [
        "ppt/slides/_rels/slide1.xml.rels",
        "ppt/slides/_rels/slide2.xml.rels",
    ] {
        let rels = String::from_utf8(entry(&bytes, slide).unwrap()).unwrap();
        let name = media[0].trim_start_matches("ppt/");
        assert!(rels.contains(&format!("../{name}")), "{slide}: {rels}");
    }
}
