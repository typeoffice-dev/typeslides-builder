//! The tally of the slides holding ink ([`DeckModel::tally`]) on the incremental path: a slide
//! given ink and a slide whose ink is taken out are counted again as they are rebuilt, the
//! others are taken from the build before, and the tally is the one the slides give.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use typecore_doc::{Changed, Files};
use typecore_model::ink::{InkBrush, InkPoint, InkTrace};
use typeslides_doc::{
    DeckModel, ENTRY, InkChange, InkEdit, Memo, build, evaluate, import_pptx, slide_ink_edit,
};
use typeslides_registry::SlideTally;

/// One pen stroke across the slide.
fn stroke() -> Vec<InkTrace> {
    let at = |x: f64, y: f64| InkPoint {
        x,
        y,
        pressure: None,
    };
    vec![InkTrace {
        brush: InkBrush {
            color: [0, 0, 0],
            width: 25_400.0,
            height: 25_400.0,
            ..InkBrush::default()
        },
        points: vec![at(1_000_000.0, 1_000_000.0), at(3_000_000.0, 2_000_000.0)],
        at: None,
    }]
}

/// `files` with `change` applied, and the paths it touched.
fn apply(files: &Files, change: &InkChange) -> (Files, BTreeSet<String>) {
    let mut out = files.clone();
    let mut touched = BTreeSet::new();
    for p in &change.patches {
        let mut text = String::from_utf8(out[&p.file].clone()).unwrap();
        text.replace_range(p.range.clone(), &p.text);
        out.insert(p.file.clone(), text.into_bytes());
        touched.insert(p.file.clone());
    }
    for (path, bytes) in &change.files {
        match bytes {
            Some(b) => out.insert(path.clone(), b.clone()),
            None => out.remove(path),
        };
        touched.insert(path.clone());
    }
    (out, touched)
}

/// The memoized build of `files` after the change to `touched`, checked against the full build
/// and against the tally its slides give.
fn step(memo: &mut Memo, files: &Files, changed: &Changed) -> SlideTally {
    let kept = memo
        .build(files, ENTRY, None, changed)
        .expect("the deck builds");
    let full = build(files, ENTRY, None).expect("the deck builds");
    let model = DeckModel::of(&kept);
    assert_eq!(
        model.tally,
        SlideTally::of(model.deck.slides.iter().map(AsRef::as_ref)),
        "the memoized build's tally does not count its slides"
    );
    assert_eq!(model.tally, DeckModel::of(&full).tally);
    model.tally
}

#[test]
fn ink_given_and_taken_out_is_counted_on_the_slide_rebuilt() {
    let bytes = fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/fixtures/embedded-objects.pptx"),
    )
    .unwrap();
    let mut files = import_pptx(&bytes).unwrap().files;
    let mut memo = Memo::default();
    let before = step(&mut memo, &files, &Changed::All);
    assert_eq!(before.inked, 0);

    let built = build(&files, ENTRY, None).unwrap();
    let root = evaluate(&files, ENTRY).unwrap().root;
    let added = slide_ink_edit(
        &built,
        &root,
        &files,
        0,
        &[InkEdit::Add { traces: stroke() }],
        &|_| false,
    )
    .expect("ink is added");
    let asset = added.added[0].clone();
    let (with_ink, touched) = apply(&files, &added);
    files = with_ink;
    assert_eq!(step(&mut memo, &files, &Changed::Files(touched)).inked, 1);

    let built = build(&files, ENTRY, None).unwrap();
    let root = evaluate(&files, ENTRY).unwrap().root;
    let removed = slide_ink_edit(
        &built,
        &root,
        &files,
        0,
        &[InkEdit::Remove { asset }],
        &|_| false,
    )
    .expect("ink is taken out");
    let (without, touched) = apply(&files, &removed);
    files = without;
    assert_eq!(step(&mut memo, &files, &Changed::Files(touched)), before);
}
