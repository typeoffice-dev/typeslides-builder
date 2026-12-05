//! A deck's files held as an owner holds them: module sources whole, every other file in a
//! store its builds share, released past a budget by one clock.

mod common;

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

use typecore_doc::Built;
use typecore_doc::Changed;
use typecore_doc::{Files, Sources};
use typecore_model::assets::AssetSource;
use typeslides_doc::{DeckModel, ENTRY, Memo, build, export_pptx, read_folder, write_pptx};

fn quarterly_root() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly")
}

/// A deck's files read again from a copy of them, counting the reads.
struct Copy {
    files: Files,
    reads: std::sync::Mutex<usize>,
}

impl AssetSource for Copy {
    fn read(&self, path: &str) -> Result<Vec<u8>, String> {
        *self.reads.lock().unwrap() += 1;
        self.files
            .get(path)
            .cloned()
            .ok_or_else(|| format!("no {path}"))
    }
}

/// Two builds are the same deck, layout and diagnostics, compared by their debug forms.
fn assert_same(a: &Built, b: &Built) {
    assert!(format!("{a:?}") == format!("{b:?}"), "the builds differ");
}

#[test]
fn a_build_from_released_sources_equals_the_build_from_files_and_reads_nothing_to_share() {
    let files = read_folder(&quarterly_root()).unwrap();
    let source = Arc::new(Copy {
        files: files.clone(),
        reads: Default::default(),
    });
    let mut sources = Sources::with_source(source.clone(), 0);
    for (path, bytes) in files.clone() {
        sources.insert(&path, bytes).unwrap();
    }
    sources.release();
    assert_eq!(sources.files().store_held().1, 0, "every file released");
    assert_eq!(sources.to_files().unwrap(), files);
    let reads = *source.reads.lock().unwrap();
    sources.release();
    let from_sources = build(&sources, ENTRY, None).unwrap();
    assert_same(&from_sources, &build(&files, ENTRY, None).unwrap());
    let from_sources_model = DeckModel::of(&from_sources);
    assert!(from_sources_model.deck.assets.shares_store(sources.files()));
    // The build reads the files it opens (the config, the pictures it sizes), never to put a
    // file into the deck: the media it names and does not open stay released.
    let opened = *source.reads.lock().unwrap() - reads;
    assert!(
        opened < from_sources_model.deck.assets.len(),
        "{opened} reads"
    );
    assert!(
        from_sources_model
            .deck
            .assets
            .get("media/clip.mp4")
            .is_none()
    );
    // Writing reads the released files again: the package is the one the files write.
    assert_eq!(
        write_pptx(&from_sources).unwrap().bytes,
        export_pptx(&files, ENTRY, None).unwrap()
    );
}

#[test]
fn the_memo_copy_the_returned_copy_and_the_sources_release_by_one_clock() {
    let files = read_folder(&quarterly_root()).unwrap();
    let mut sources = Sources::with_source(
        Arc::new(Copy {
            files: files.clone(),
            reads: Default::default(),
        }),
        usize::MAX,
    );
    for (path, bytes) in files.clone() {
        sources.insert(&path, bytes).unwrap();
    }
    let mut memo = Memo::default();
    let shown = memo.build(&sources, ENTRY, None, &Changed::All).unwrap();
    let kept = memo.kept().unwrap();
    let kept_model = DeckModel::of(kept);
    let shown_model = DeckModel::of(&shown);
    assert!(
        kept_model
            .deck
            .assets
            .shares_store(&shown_model.deck.assets)
    );
    assert!(shown_model.deck.assets.shares_store(sources.files()));
    // A load through the copy shown is the latest for the memo's copy; a release through the
    // sources lets go of the rest in all three.
    let logo = shown_model.deck.assets.load("img/logo.png").unwrap();
    sources.set_budget(logo.len());
    assert!(kept_model.deck.assets.get("img/logo.png").is_some());
    assert_eq!(kept_model.deck.assets.retained_bytes(), logo.len());
    assert_eq!(shown_model.deck.assets.retained_bytes(), logo.len());
    assert_eq!(sources.files().store_held().1, logo.len());
}

#[test]
fn repeating_a_picture_edit_k_times_keeps_the_store_flat() {
    let files = read_folder(&quarterly_root()).unwrap();
    let mut sources = Sources::with_source(
        Arc::new(Copy {
            files: files.clone(),
            reads: Default::default(),
        }),
        1024,
    );
    for (path, bytes) in files.clone() {
        sources.insert(&path, bytes).unwrap();
    }
    let mut memo = Memo::default();
    memo.build(&sources, ENTRY, None, &Changed::All).unwrap();
    let logo = files["img/logo.png"].clone();
    let mut held = Vec::new();
    for i in 0..20u32 {
        // A new picture each time: the old one leaves the store with the last copy naming it.
        let mut picture = logo.clone();
        picture.extend_from_slice(&i.to_le_bytes());
        sources.replace("img/logo.png", picture);
        let built = memo
            .build(
                &sources,
                ENTRY,
                None,
                &Changed::Files(BTreeSet::from(["img/logo.png".to_string()])),
            )
            .unwrap();
        let deck_model = DeckModel::of(&built);
        sources.release();
        held.push((
            sources.files().store_held(),
            deck_model.deck.assets.distinct(),
        ));
        drop(built);
    }
    assert!(held.iter().all(|h| h.0.1 <= 1024), "{held:?}");
    assert!(
        held.iter()
            .all(|h| h.0.0 == held[0].0.0 && h.1 == held[0].1),
        "the store grows with repetition: {held:?}"
    );
}
