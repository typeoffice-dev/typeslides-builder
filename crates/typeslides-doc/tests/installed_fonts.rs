//! A deck laid out with the faces installed on the machine: a family a slide names is
//! measured in the installed face and reported with its slides and file, and a font
//! installed or removed lays out again only the slides that asked for its family.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use sha2::{Digest, Sha256};
use typecore_doc::Changed;
use typecore_doc::DocumentFaces;
use typecore_font::{
    AppFonts, CjkPlatform, DirectorySource, FontReport, InstalledFonts, default_font_mapping,
};
use typecore_text::math_measurer::equation_source;
use typeslides_doc::{
    DeckModel, ENTRY, InstalledUses, Inventory, InventoryCache, Memo, ReviewMemo, build,
    read_folder, review, review_of, slide_records_of, text_resolver_reporting,
};
use typeslides_render::{RenderOptions, TextFonts, render_slide};

use crate::common;

use common::named_slides::{Did, deck, did, step, uses};

/// A folder standing in for the machine's font folder, emptied first and removed after.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "typeslides-installed-fonts-{}-{name}",
            std::process::id()
        ));
        // A folder an earlier run left holds nothing this one reads.
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("the folder is made");
        Self(dir)
    }

    /// Copies the fixture face `file` in, answering its SHA-256.
    fn put(&self, file: &str) -> [u8; 32] {
        let bytes = common::fixture_face(file);
        fs::write(self.0.join(file), &bytes).expect("the face is copied");
        Sha256::digest(&bytes).into()
    }

    fn remove(&self, file: &str) {
        fs::remove_file(self.0.join(file)).expect("the face is removed");
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn app() -> AppFonts {
    let dir = typecore_font::env::FONTS
        .get()
        .map_or_else(|| root().join("target/fonts"), PathBuf::from);
    AppFonts::checked(DirectorySource::new(dir))
        .expect("the app font set reads a face; run TypeCORE's scripts/fetch-fonts.py")
}

#[test]
fn a_font_installed_or_removed_lays_out_only_the_slides_that_name_its_family() {
    let folder = Folder::new("memo");
    let installed = Arc::new(InstalledFonts::in_directories(vec![folder.0.clone()]));
    let fonts = Arc::new(app().with_installed(Arc::clone(&installed)));
    let files = deck();
    let mut memo = Memo::default();
    let before = common::counts(&memo);
    memo.build(&files, ENTRY, Some(&fonts), &Changed::All)
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(did(&before, &common::counts(&memo)), Did(3, 0, 2, 0));

    // Installed: the slide naming it is laid out again, the others and the diagrams kept.
    let test = folder.put("TypecoreTest-Regular.ttf");
    assert!(installed.refresh());
    assert_eq!(
        step(&mut memo, &files, &fonts),
        (Did(1, 2, 0, 2), vec![uses("Typecore Test", test, &[7])])
    );

    // A second family reaches its own slide alone.
    let pair = folder.put("TypecoreTest-PairRegular.otf");
    assert!(installed.refresh());
    assert_eq!(
        step(&mut memo, &files, &fonts),
        (
            Did(1, 2, 0, 2),
            vec![
                uses("Typecore Test", test, &[7]),
                uses("Typecore Test Pair", pair, &[8]),
            ]
        )
    );

    // A family no slide names lays out nothing.
    folder.put("TypecoreTest-FallbackA.ttf");
    assert!(installed.refresh());
    assert_eq!(step(&mut memo, &files, &fonts).0, Did(0, 3, 0, 2));

    // Removed: the slide naming it is laid out again and no longer reported.
    folder.remove("TypecoreTest-Regular.ttf");
    assert!(installed.refresh());
    assert_eq!(
        step(&mut memo, &files, &fonts),
        (
            Did(1, 2, 0, 2),
            vec![uses("Typecore Test Pair", pair, &[8])]
        )
    );

    // No change to the folder: the last build stands.
    assert!(!installed.refresh());
    let before = memo.work();
    memo.build(
        &files,
        ENTRY,
        Some(&fonts),
        &Changed::Files(BTreeSet::new()),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(memo.work().builds, before.builds);
}

/// With the faces installed off, and with them on and none of the deck's families among
/// them, the build is the one the app set alone makes.
#[test]
fn installed_faces_that_answer_nothing_leave_the_build_as_it_was() {
    let folder = Folder::new("none");
    folder.put("TypecoreTest-FallbackA.ttf");
    let files = deck();
    let off = build(&files, ENTRY, Some(&Arc::new(app()))).unwrap_or_else(|e| panic!("{e}"));
    let on = Arc::new(
        app().with_installed(Arc::new(InstalledFonts::in_directories(vec![
            folder.0.clone(),
        ]))),
    );
    let on = build(&files, ENTRY, Some(&on)).unwrap_or_else(|e| panic!("{e}"));
    let off_model = DeckModel::of(&off);
    assert!(off_model.layout.installed.is_empty());
    assert!(
        off_model
            .layout
            .substitutions
            .iter()
            .any(|s| s.requested == "Typecore Test")
    );
    assert!(on == off, "the builds differ");
}

/// A family that is installed is laid out in the installed face, as the deck's own
/// `fonts/` folder holding the same file lays it out.
#[test]
fn an_installed_family_lays_out_as_the_decks_own_folder_lays_it_out() {
    let folder = Folder::new("folder");
    folder.put("TypecoreTest-Regular.ttf");
    let mut files = deck();
    let on = Arc::new(
        app().with_installed(Arc::new(InstalledFonts::in_directories(vec![
            folder.0.clone(),
        ]))),
    );
    let installed = build(&files, ENTRY, Some(&on)).unwrap_or_else(|e| panic!("{e}"));
    files.insert(
        "fonts/TypecoreTest-Regular.ttf".into(),
        common::fixture_face("TypecoreTest-Regular.ttf"),
    );
    let own = build(&files, ENTRY, Some(&Arc::new(app()))).unwrap_or_else(|e| panic!("{e}"));
    let installed_model = DeckModel::of(&installed);
    let own_model = DeckModel::of(&own);
    assert_eq!(installed_model.layout.parts, own_model.layout.parts);
    assert!(
        !installed_model
            .layout
            .substitutions
            .iter()
            .any(|s| s.requested == "Typecore Test"),
        "{:?}",
        installed_model.layout.substitutions
    );
}

/// The review's reading of the slides measures again, on an installed font change, only the
/// slides whose texts asked for its family, and reads as a fresh reading does.
#[test]
fn the_review_reading_measures_again_only_the_slides_that_name_an_installed_family() {
    let folder = Folder::new("review");
    let installed = Arc::new(InstalledFonts::in_directories(vec![folder.0.clone()]));
    let fonts = Arc::new(app().with_installed(Arc::clone(&installed)));
    let files = deck();
    let read = |cache: &mut InventoryCache| {
        let built = build(&files, ENTRY, Some(&fonts)).unwrap_or_else(|e| panic!("{e}"));
        let cached = Inventory::read_cached(
            &built,
            &files,
            Some(&fonts),
            &mut DocumentFaces::default(),
            cache,
        );
        let fresh = Inventory::read(&built, &files, Some(&fonts));
        assert_eq!(review_of(&cached), review_of(&fresh));
        assert_eq!(slide_records_of(&cached), slide_records_of(&fresh));
        DeckModel::of(&built).deck.slides.len() as u64
    };
    let mut cache = InventoryCache::default();
    let slides = read(&mut cache);
    assert_eq!(cache.measured(), slides);
    folder.put("TypecoreTest-Regular.ttf");
    assert!(installed.refresh());
    read(&mut cache);
    assert_eq!(
        cache.measured(),
        slides + 1,
        "the slide naming the family alone"
    );
    folder.put("TypecoreTest-FallbackA.ttf");
    assert!(installed.refresh());
    read(&mut cache);
    assert_eq!(cache.measured(), slides + 1, "no slide names the family");
}

/// The review kept between builds reads again, on an installed font change, only the slides
/// whose texts asked for a family it touched, and gives the full review.
#[test]
fn the_kept_review_reads_again_only_the_slides_that_name_an_installed_family() {
    let folder = Folder::new("review-memo");
    let installed = Arc::new(InstalledFonts::in_directories(vec![folder.0.clone()]));
    let fonts = Arc::new(app().with_installed(Arc::clone(&installed)));
    let files = deck();
    let mut memo = Memo::default();
    let mut kept = ReviewMemo::default();
    let mut cache = InventoryCache::default();
    let mut step = |changed: &Changed| -> u64 {
        let built = memo
            .build(&files, ENTRY, Some(&fonts), changed)
            .unwrap_or_else(|e| panic!("{e}"));
        let before = kept.read();
        let incremental = kept.review(
            &built,
            &files,
            Some(&fonts),
            memo.document_faces(),
            &mut cache,
        );
        let incremental: Vec<_> = incremental.into_iter().map(Arc::unwrap_or_clone).collect();
        assert_eq!(incremental, review(&built, &files, Some(&fonts)));
        kept.read() - before
    };
    let slides = step(&Changed::All);
    assert!(slides > 3, "{slides}");
    assert_eq!(step(&Changed::Files(BTreeSet::new())), 0);
    folder.put("TypecoreTest-Regular.ttf");
    assert!(installed.refresh());
    assert_eq!(
        step(&Changed::Files(BTreeSet::new())),
        1,
        "the slide naming the family alone"
    );
    folder.put("TypecoreTest-FallbackA.ttf");
    assert!(installed.refresh());
    assert_eq!(
        step(&Changed::Files(BTreeSet::new())),
        0,
        "no slide names the family"
    );
}

/// `bytes`, a face naming itself `from` in its `name` table, renamed `to` (no longer than
/// `from`) in every record that spells `from` or starts with it: a fixture standing for a
/// family the renderer chooses itself.
fn renamed(mut bytes: Vec<u8>, from: &str, to: &str) -> Vec<u8> {
    let u16_at = |b: &[u8], at: usize| usize::from(u16::from_be_bytes([b[at], b[at + 1]]));
    let tables = u16_at(&bytes, 4);
    let record = (0..tables)
        .map(|i| 12 + 16 * i)
        .find(|at| &bytes[*at..*at + 4] == b"name")
        .expect("the face has a name table");
    let table = u32::from_be_bytes([
        bytes[record + 8],
        bytes[record + 9],
        bytes[record + 10],
        bytes[record + 11],
    ]) as usize;
    let count = u16_at(&bytes, table + 2);
    let strings = table + u16_at(&bytes, table + 4);
    // Records may share one string, so every record is read from the bytes as they were.
    let original = bytes.clone();
    for i in 0..count {
        let at = table + 6 + 12 * i;
        let wide = u16_at(&bytes, at) != 1;
        let (length, offset) = (u16_at(&original, at + 8), u16_at(&original, at + 10));
        let raw = &original[strings + offset..strings + offset + length];
        let text = if wide {
            String::from_utf16_lossy(
                &raw.chunks(2)
                    .map(|c| u16::from_be_bytes([c[0], c[1]]))
                    .collect::<Vec<_>>(),
            )
        } else {
            raw.iter().map(|b| char::from(*b)).collect()
        };
        let Some(rest) = text.strip_prefix(from) else {
            continue;
        };
        let new = format!("{to}{rest}");
        let encoded: Vec<u8> = if wide {
            new.encode_utf16().flat_map(u16::to_be_bytes).collect()
        } else {
            new.bytes().collect()
        };
        bytes[strings + offset..strings + offset + encoded.len()].copy_from_slice(&encoded);
        let new_length = u16::try_from(encoded.len()).expect("a short name");
        bytes[at + 8..at + 10].copy_from_slice(&new_length.to_be_bytes());
    }
    bytes
}

/// A face the renderer chooses itself (the Arial a chart's unstated title is set in) is never
/// drawn from the machine, though a face of that name is installed; a family the text styles
/// name still is: the summary slide's bullets, which the library writes in Arial, and the
/// results slide's, which PowerPoint's built-in body style sets in Arial under a master stating
/// no body style.
#[test]
fn a_face_the_renderer_chooses_is_not_taken_from_the_machine() {
    let folder = Folder::new("chosen");
    let bytes = common::fixture_face("TypecoreTest-Regular.ttf");
    fs::write(
        folder.0.join("arial.ttf"),
        renamed(bytes, "Typecore Test", "Arial"),
    )
    .expect("written");
    let installed = Arc::new(InstalledFonts::in_directories(vec![folder.0.clone()]));
    assert!(
        installed.index().face("Arial").is_some(),
        "the fixture answers to Arial"
    );
    let fonts = Arc::new(app().with_installed(installed));
    let files = read_folder(&root().join("testing/decks/quarterly")).expect("the deck reads");
    let built = build(&files, ENTRY, Some(&fonts)).unwrap_or_else(|e| panic!("{e}"));
    let report = Arc::new(FontReport::new());
    let deck_model = DeckModel::of(&built);
    let resolver = text_resolver_reporting(
        &deck_model.deck,
        &files,
        &fonts,
        &mut DocumentFaces::default(),
        &report,
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let mapping = default_font_mapping();
    let options = RenderOptions {
        text: Some(TextFonts {
            resolver: resolver.as_ref(),
            mapping: &mapping,
            platform: CjkPlatform::MacOs,
        }),
        ..RenderOptions::default()
    };
    report.take_installed();
    let mut uses = InstalledUses::default();
    for index in 0..deck_model.deck.slides.len() {
        render_slide(&deck_model.deck, index, &options).unwrap_or_else(|e| panic!("{e}"));
        uses.add(index, &report.take_installed());
    }
    let charts = deck_model
        .deck
        .slides
        .iter()
        .position(|s| s.key == "charts");
    let results = deck_model
        .deck
        .slides
        .iter()
        .position(|s| s.key == "results");
    let summary = deck_model
        .deck
        .slides
        .iter()
        .position(|s| s.key == "summary");
    let slides: Vec<Vec<usize>> = uses.into_list().into_iter().map(|u| u.slides).collect();
    assert_eq!(
        slides,
        vec![results.into_iter().chain(summary).collect::<Vec<_>>()],
        "charts at {charts:?}"
    );
    // The face every equation is set in is PowerPoint's choice too: not asked of the machine.
    let _source = equation_source(Some(resolver.as_ref()));
    let asked = report.take_installed().asked;
    assert!(!asked.contains("cambriamath"), "{asked:?}");
}
