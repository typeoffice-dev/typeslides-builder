//! A slide's ink kept, changed and taken out: the sources take the content part and its file,
//! the package takes the same change in only the slide part, its relationships, the content
//! types and the ink part, and the deck written back from the edited sources touches the same
//! parts. Runs over every corpus deck.

use std::collections::BTreeSet;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use typeslides_doc::DeckError;

use typecore_doc::Files;
use typecore_model::ink::{InkBrush, InkPoint, InkRasterOp, InkTip, InkTrace, read_inkml};
use typecore_package::ReadLimits;
use typeslides_doc::{
    DeckModel, ENTRY, InkEdit, WriteBack, build, evaluate, import_pptx, ink_part, slide_ink_edit,
};
use typeslides_pptx::{MergeError, set_slide_ink};

use crate::common::slide_at;
use crate::merged;

use merged::{touched_by_edit, without_signature};
use typeslides_doc::InkChange;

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

fn entries(bytes: &[u8]) -> std::collections::BTreeMap<String, Vec<u8>> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut out = std::collections::BTreeMap::new();
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).unwrap();
        let mut v = Vec::new();
        f.read_to_end(&mut v).unwrap();
        out.insert(f.name().unwrap().into_owned(), v);
    }
    out
}

fn differing(a: &[u8], b: &[u8]) -> BTreeSet<String> {
    let (a, b) = (entries(a), entries(b));
    a.keys()
        .chain(b.keys())
        .filter(|k| a.get(*k) != b.get(*k))
        .cloned()
        .collect()
}

fn strokes() -> Vec<InkTrace> {
    let pen = InkBrush {
        color: [0xD1, 0x34, 0x38],
        width: 19_080.0,
        height: 19_080.0,
        ..InkBrush::default()
    };
    let highlighter = InkBrush {
        color: [0xFF, 0xFF, 0x00],
        width: 36_000.0,
        height: 154_440.0,
        tip: InkTip::Rectangle,
        transparency: 128,
        raster_op: InkRasterOp::MaskPen,
        ignore_pressure: true,
        fit_to_curve: false,
        effect: None,
    };
    let at = |x: f64, y: f64| InkPoint {
        x,
        y,
        pressure: None,
    };
    vec![
        InkTrace {
            brush: pen,
            points: vec![
                at(2_540_160.0, 2_540_160.0),
                at(3_810_240.0, 3_810_240.0),
                at(5_080_320.0, 2_540_160.0),
            ],
            at: None,
        },
        InkTrace {
            brush: highlighter,
            points: vec![at(6_350_040.0, 3_175_200.0), at(10_160_280.0, 3_175_200.0)],
            at: None,
        },
    ]
}

fn apply(files: &Files, change: &InkChange) -> Files {
    let mut out = files.clone();
    for p in &change.patches {
        let mut text = String::from_utf8(out[&p.file].clone()).unwrap();
        text.replace_range(p.range.clone(), &p.text);
        out.insert(p.file.clone(), text.into_bytes());
    }
    for (path, bytes) in &change.files {
        match bytes {
            Some(b) => out.insert(path.clone(), b.clone()),
            None => out.remove(path),
        };
    }
    out
}

/// The slide part of the presentation's first slide, read from the package's relationships.
fn first_slide(package: &[u8]) -> String {
    let e = entries(package);
    let rels = String::from_utf8_lossy(&e["ppt/_rels/presentation.xml.rels"]).into_owned();
    let pres = String::from_utf8_lossy(&e["ppt/presentation.xml"]).into_owned();
    let at = pres.find("<p:sldId ").unwrap();
    let tag = &pres[at..pres[at..].find('>').unwrap() + at];
    let id = tag
        .split("r:id=\"")
        .nth(1)
        .unwrap()
        .split('"')
        .next()
        .unwrap();
    let rel = rels
        .split("<Relationship ")
        .find(|r| r.contains(&format!("Id=\"{id}\"")))
        .unwrap();
    let target = rel
        .split("Target=\"")
        .nth(1)
        .unwrap()
        .split('"')
        .next()
        .unwrap();
    format!("ppt/{}", target.trim_start_matches("/ppt/"))
}

fn rels_of(part: &str) -> String {
    let (dir, file) = part.rsplit_once('/').unwrap();
    format!("{dir}/_rels/{file}.rels")
}

#[derive(Default)]
struct Tally {
    checked: usize,
    written_back: usize,
    skipped: Vec<String>,
    failures: Vec<String>,
}

/// Keeps ink on the first slide of `deck`, takes it out again and writes the deck back, adding
/// what it finds to `t`.
fn check(deck: &Path, limits: ReadLimits, t: &mut Tally) {
    let original = std::fs::read(deck).unwrap();
    let Ok(imported) = import_pptx(&original) else {
        t.skipped.push(format!("{}: import", deck.display()));
        return;
    };
    let files = imported.files;
    let Ok(built) = build(&files, ENTRY, None) else {
        t.skipped.push(format!("{}: build", deck.display()));
        return;
    };
    let deck_model = DeckModel::of(&built);
    if deck_model.deck.slides.is_empty() {
        return;
    }
    let names = entries(&original);
    let taken = |asset: &str| names.contains_key(&ink_part(asset));
    let root = evaluate(&files, ENTRY).unwrap().root;
    let change = match slide_ink_edit(
        &built,
        &root,
        &files,
        0,
        &[InkEdit::Add { traces: strokes() }],
        &taken,
    ) {
        Ok(c) => c,
        Err(e) => {
            t.skipped.push(format!("{}: {e}", deck.display()));
            return;
        }
    };
    t.checked += 1;
    let asset = change.added[0].clone();
    let part = ink_part(&asset);

    let id = slide_at(&original, 0);
    // The package: the slide part, its relationships, the content types and the ink part.
    let (package, signed) = match set_slide_ink(&original, id, &change.package, &limits, None) {
        Ok(p) => (p.bytes, !p.warnings.is_empty()),
        Err(e) => {
            t.failures.push(format!("{}: package {e}", deck.display()));
            return;
        }
    };
    let slide = first_slide(&original);
    let expected: BTreeSet<String> = [
        slide.clone(),
        rels_of(&slide),
        "[Content_Types].xml".to_string(),
        part.clone(),
    ]
    .into();
    let changed = without_signature(differing(&original, &package), signed);
    let expected = without_signature(expected, signed);
    if changed != expected {
        t.failures
            .push(format!("{}: package touched {changed:?}", deck.display()));
    }
    // The written package imports again and holds the strokes as kept.
    match import_pptx(&package) {
        Ok(again) => {
            let read = again.files.get(&asset).map(|b| read_inkml(b, 100_000));
            if read.as_ref().map(Vec::len) != Some(2) {
                t.failures.push(format!(
                    "{}: reimported ink {:?}",
                    deck.display(),
                    read.map(|r| r.len())
                ));
            }
        }
        Err(e) => t.failures.push(format!("{}: reimport {e}", deck.display())),
    }

    // The sources: they build, and the slide holds a content part naming the file.
    let edited = apply(&files, &change);
    let built_edited = match build(&edited, ENTRY, None) {
        Ok(b) => b,
        Err(e) => {
            t.failures
                .push(format!("{}: edited build {e}", deck.display()));
            return;
        }
    };
    let built_edited_model = DeckModel::of(&built_edited);
    let xml = typecore_ooxml::write_fragment(&built_edited_model.deck.slides[0].slide, "p:sld");
    if !xml.contains("contentPart") {
        t.failures
            .push(format!("{}: no content part built", deck.display()));
    }

    // Taking it out again writes the package back as it was.
    let root = evaluate(&edited, ENTRY).unwrap().root;
    let removal = match slide_ink_edit(
        &built_edited,
        &root,
        &edited,
        0,
        &[InkEdit::Remove {
            asset: asset.clone(),
        }],
        &|_| false,
    ) {
        Ok(r) => r,
        Err(e) => {
            t.failures.push(format!("{}: removal {e}", deck.display()));
            return;
        }
    };
    let back = match set_slide_ink(&package, id, &removal.package, &limits, None) {
        Ok(b) => b.bytes,
        Err(e) => {
            t.failures
                .push(format!("{}: package removal {e}", deck.display()));
            return;
        }
    };
    let left = without_signature(differing(&original, &back), signed);
    if !left.is_empty() {
        t.failures
            .push(format!("{}: removal left {left:?}", deck.display()));
    }
    let restored = apply(&edited, &removal);
    if restored.contains_key(&asset) {
        t.failures
            .push(format!("{}: the ink file stayed", deck.display()));
    }

    // Written back from the edited sources, the deck touches the same parts.
    if let Ok(writer) = WriteBack::new(original.clone(), &files, ENTRY, None, limits) {
        match writer.write(&edited, ENTRY, None) {
            Ok(m) => {
                let touched = touched_by_edit(&m);
                let allowed = |p: &String| expected.contains(p) || p.starts_with("ppt/ink/");
                if !touched.iter().all(allowed) || !touched.contains(&slide) {
                    t.failures
                        .push(format!("{}: written back {touched:?}", deck.display()));
                }
                t.written_back += 1;
            }
            Err(e)
                if matches!(
                    e.product::<DeckError>(),
                    Some(DeckError::Merge(MergeError::Strict))
                ) => {}
            Err(e) => t
                .failures
                .push(format!("{}: write back {e}", deck.display())),
        }
    }
}

#[test]
fn every_corpus_deck_keeps_changes_and_takes_out_ink_in_only_its_parts() {
    let limits = ReadLimits::default();
    let decks = decks();
    let next = AtomicUsize::new(0);
    let tallies: Vec<Tally> = std::thread::scope(|s| {
        let workers: Vec<_> = (0..4)
            .map(|_| {
                s.spawn(|| {
                    let mut t = Tally::default();
                    while let Some(deck) = decks.get(next.fetch_add(1, Ordering::Relaxed)) {
                        check(deck, limits, &mut t);
                    }
                    t
                })
            })
            .collect();
        workers.into_iter().map(|w| w.join().unwrap()).collect()
    });
    let checked: usize = tallies.iter().map(|t| t.checked).sum();
    let written_back: usize = tallies.iter().map(|t| t.written_back).sum();
    let skipped: Vec<&String> = tallies.iter().flat_map(|t| &t.skipped).collect();
    let failures: Vec<&String> = tallies.iter().flat_map(|t| &t.failures).collect();
    eprintln!(
        "checked {checked}, written back {written_back}, skipped {}: {skipped:#?}",
        skipped.len()
    );
    assert!(checked > 100, "{checked} decks checked");
    assert!(failures.is_empty(), "{failures:#?}");
}
