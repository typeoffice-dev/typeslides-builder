//! A deck laid out with the faces a host supplies as an index: a family a slide names is
//! measured and drawn in the hosted face as it is in the installed face of the same file, a
//! face whose file has not arrived lays out again when it does, and an index that changes lays
//! out again only the slides that asked for a family it touched.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use sha2::{Digest, Sha256};
use typecore_doc::Changed;
use typecore_doc::DocumentFaces;
use typecore_font::{
    AppFonts, CjkPlatform, DirectorySource, FontReport, HostedFace, HostedFonts, InstalledFonts,
    default_font_mapping,
};
use typeslides_doc::Memo;
use typeslides_doc::{DeckModel, ENTRY, build, text_resolver_reporting};
use typeslides_render::{RenderOptions, TextFonts, render_slide};

use crate::common;

use common::named_slides::{Did, deck, step, uses};

/// The fixture faces the named slides ask for.
const REGULAR: &str = "TypecoreTest-Regular.ttf";
const PAIR: &str = "TypecoreTest-PairRegular.otf";
const OTHER: &str = "TypecoreTest-FallbackA.ttf";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn fixture(file: &str) -> Arc<Vec<u8>> {
    Arc::new(common::fixture_face(file))
}

fn digest(file: &str) -> [u8; 32] {
    Sha256::digest(fixture(file).as_slice()).into()
}

fn app() -> AppFonts {
    let dir = typecore_font::env::FONTS
        .get()
        .map_or_else(|| root().join("target/fonts"), PathBuf::from);
    AppFonts::checked(DirectorySource::new(dir))
        .expect("the app font set reads a face; run TypeCORE's scripts/fetch-fonts.py")
}

/// The entries of `files`, each file named by its fixture name.
fn entries(files: &[&str]) -> Vec<HostedFace> {
    files
        .iter()
        .flat_map(|file| HostedFace::from_font_bytes(&fixture(file), *file).expect("parses"))
        .collect()
}

/// Supplies every file of `files` to `hosted`.
fn supply(hosted: &HostedFonts, files: &[&str]) {
    for file in files {
        hosted.supply(*file, fixture(file));
    }
}

/// A folder standing in for the machine's font folder, emptied first and removed after.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "typeslides-hosted-fonts-{}-{name}",
            std::process::id()
        ));
        // A folder an earlier run left holds nothing this one reads.
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("the folder is made");
        Self(dir)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Every slide of the quarterly deck with the named slides drawn through `fonts`: the display
/// list's pixels, slide by slide, and the family rows the drawing was reported with.
fn pixels(fonts: &Arc<AppFonts>) -> Vec<Vec<u8>> {
    let files = deck();
    let built = build(&files, ENTRY, Some(fonts)).unwrap_or_else(|e| panic!("{e}"));
    let report = Arc::new(FontReport::new());
    let deck_model = DeckModel::of(&built);
    let resolver = text_resolver_reporting(
        &deck_model.deck,
        &files,
        fonts,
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
    (0..deck_model.deck.slides.len())
        .map(|index| {
            let rendered =
                render_slide(&deck_model.deck, index, &options).unwrap_or_else(|e| panic!("{e}"));
            typecore_raster::render(&rendered.list, rendered.faces.as_slice(), 0.5)
                .unwrap_or_else(|e| panic!("{e}"))
                .premultiplied()
                .to_vec()
        })
        .collect()
}

/// Hosted faces built from the files of a folder lay a deck out and draw it exactly as the
/// installed faces of that folder do: the same layout, the same report and the same pixels.
#[test]
fn hosted_faces_lay_out_and_draw_a_deck_as_the_installed_faces_of_the_same_files() {
    let files = [OTHER, PAIR, REGULAR];
    let folder = Folder::new("differential");
    for file in files {
        fs::write(folder.0.join(file), &*fixture(file)).expect("copied");
    }
    let installed = Arc::new(
        app().with_installed(Arc::new(InstalledFonts::in_directories(vec![
            folder.0.clone(),
        ]))),
    );
    let hosted = Arc::new(HostedFonts::new(entries(&files)));
    supply(&hosted, &files);
    let hosted = Arc::new(app().with_hosted(hosted));
    let off = Arc::new(app());

    let (a, b) = (
        build(&deck(), ENTRY, Some(&installed)).unwrap_or_else(|e| panic!("{e}")),
        build(&deck(), ENTRY, Some(&hosted)).unwrap_or_else(|e| panic!("{e}")),
    );
    let a_model = DeckModel::of(&a);
    let b_model = DeckModel::of(&b);
    assert!(
        a_model.layout == b_model.layout,
        "{:#?}\n{:#?}",
        a_model.layout.installed,
        b_model.layout.installed
    );
    assert!(a == b, "the builds differ");
    assert!(
        !b_model.layout.installed.is_empty(),
        "the named slides are laid out in hosted faces"
    );
    let plain = build(&deck(), ENTRY, Some(&off)).unwrap_or_else(|e| panic!("{e}"));
    assert!(plain != b, "the hosted faces change the layout");

    let (a, b, plain) = (pixels(&installed), pixels(&hosted), pixels(&off));
    assert_eq!(a, b, "the pixels differ");
    assert_ne!(plain, b, "the hosted faces change the pixels");
}

/// A face asked for before its file arrived is laid out in the face that stood in, and again in
/// its own once the file is supplied; a slide that asked for nothing hosted is not touched.
#[test]
fn a_hosted_file_that_arrives_lays_out_only_the_slides_that_waited_for_it() {
    let hosted = Arc::new(HostedFonts::new(entries(&[PAIR, REGULAR])));
    let fonts = Arc::new(app().with_hosted(Arc::clone(&hosted)));
    let files = deck();
    let mut memo = Memo::default();
    let before = common::counts(&memo);
    memo.build(&files, ENTRY, Some(&fonts), &Changed::All)
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        common::named_slides::did(&before, &common::counts(&memo)),
        Did(3, 0, 2, 0)
    );
    assert_eq!(hosted.pending(), vec![PAIR, REGULAR]);

    hosted.supply(REGULAR, fixture(REGULAR));
    assert_eq!(
        step(&mut memo, &files, &fonts),
        (
            Did(1, 2, 0, 2),
            vec![uses("Typecore Test", digest(REGULAR), &[7])]
        )
    );
    hosted.supply(PAIR, fixture(PAIR));
    assert_eq!(
        step(&mut memo, &files, &fonts),
        (
            Did(1, 2, 0, 2),
            vec![
                uses("Typecore Test", digest(REGULAR), &[7]),
                uses("Typecore Test Pair", digest(PAIR), &[8]),
            ]
        )
    );
    assert!(hosted.pending().is_empty());

    // Nothing arrived since: the last build stands.
    let before = memo.work();
    memo.build(
        &files,
        ENTRY,
        Some(&fonts),
        &Changed::Files(Default::default()),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(memo.work().builds, before.builds);
}

/// A file the host could not fetch lays the slides that waited for it out again without it.
#[test]
fn a_hosted_file_given_up_lays_out_the_waiting_slide_in_the_face_that_stood_in() {
    let hosted = Arc::new(HostedFonts::new(entries(&[REGULAR])));
    let fonts = Arc::new(app().with_hosted(Arc::clone(&hosted)));
    let files = deck();
    let mut memo = Memo::default();
    memo.build(&files, ENTRY, Some(&fonts), &Changed::All)
        .unwrap_or_else(|e| panic!("{e}"));
    hosted.fail(REGULAR, "404");
    let (did, installed) = step(&mut memo, &files, &fonts);
    assert_eq!(did, Did(1, 2, 0, 2));
    assert!(installed.is_empty(), "{installed:?}");
}

/// An index the host replaces lays out again the slides that asked for a family it touched and
/// no other, and reads again the faces already supplied without fetching them.
#[test]
fn a_replaced_index_lays_out_only_the_slides_that_name_a_family_it_touched() {
    let hosted = Arc::new(HostedFonts::new(Vec::new()));
    let fonts = Arc::new(app().with_hosted(Arc::clone(&hosted)));
    let files = deck();
    let mut memo = Memo::default();
    let before = common::counts(&memo);
    memo.build(&files, ENTRY, Some(&fonts), &Changed::All)
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        common::named_slides::did(&before, &common::counts(&memo)),
        Did(3, 0, 2, 0)
    );

    let regular = [REGULAR];
    supply(&hosted, &regular);
    assert!(hosted.set_faces(entries(&regular)));
    assert_eq!(
        step(&mut memo, &files, &fonts),
        (
            Did(1, 2, 0, 2),
            vec![uses("Typecore Test", digest(REGULAR), &[7])]
        )
    );

    // A family no slide names lays out nothing.
    let more = [OTHER, REGULAR];
    supply(&hosted, &more);
    assert!(hosted.set_faces(entries(&more)));
    assert_eq!(step(&mut memo, &files, &fonts).0, Did(0, 3, 0, 2));

    // Removed: the slide naming it is laid out again and no longer reported.
    assert!(hosted.set_faces(entries(&[OTHER])));
    let (did, installed) = step(&mut memo, &files, &fonts);
    assert_eq!(did, Did(1, 2, 0, 2));
    assert!(installed.is_empty(), "{installed:?}");

    // The same index again changes nothing.
    assert!(!hosted.set_faces(entries(&[OTHER])));
    let before = memo.work();
    memo.build(
        &files,
        ENTRY,
        Some(&fonts),
        &Changed::Files(Default::default()),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(memo.work().builds, before.builds);
}

/// With hosted faces that answer none of the deck's families the build is the one the app set
/// alone makes.
#[test]
fn hosted_faces_that_answer_nothing_leave_the_build_as_it_was() {
    let hosted = Arc::new(HostedFonts::new(entries(&[OTHER])));
    supply(&hosted, &[OTHER]);
    let on = Arc::new(app().with_hosted(hosted));
    let off = Arc::new(app());
    let on = build(&deck(), ENTRY, Some(&on)).unwrap_or_else(|e| panic!("{e}"));
    let off = build(&deck(), ENTRY, Some(&off)).unwrap_or_else(|e| panic!("{e}"));
    let off_model = DeckModel::of(&off);
    assert!(off_model.layout.installed.is_empty());
    assert!(on == off, "the builds differ");
}
