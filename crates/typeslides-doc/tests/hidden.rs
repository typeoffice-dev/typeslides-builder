//! Hiding slides in the sources: the slide's element found by its site gets the `hidden` prop
//! or loses it, the deck built again holds `show="0"` for exactly those slides, and showing
//! them again gives the sources back as written.

use crate::common::slide_at;

use std::collections::BTreeSet;
use std::path::Path;

use typecore_doc::Built;
use typecore_doc::Files;
use typecore_package::ReadLimits;
use typeslides_doc::{
    DeckModel, ENTRY, HiddenError, ImportForm, ImportOptions, build, import_pptx_with_options,
    read_folder, slides_hidden_patches,
};
use typeslides_pptx::set_slides_hidden;

fn quarterly() -> Files {
    read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
        .unwrap()
}

fn built(files: &Files) -> Built {
    build(files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"))
}

fn hidden(built: &Built) -> Vec<usize> {
    let deck_model = DeckModel::of(built);
    (0..deck_model.deck.slides.len())
        .filter(|i| deck_model.deck.slides[*i].slide.show == Some(false))
        .collect()
}

/// `files` with the hidden state of `slides` set, built again.
fn set(files: &Files, slides: &[usize], hide: bool) -> Files {
    let patches = slides_hidden_patches(
        &built(files),
        files,
        &slides.iter().copied().collect(),
        hide,
    )
    .unwrap();
    let mut out = files.clone();
    for p in patches {
        let mut text = String::from_utf8(out[&p.file].clone()).unwrap();
        text.replace_range(p.range.clone(), &p.text);
        out.insert(p.file.clone(), text.into_bytes());
    }
    out
}

#[test]
fn hiding_slides_written_by_components_hides_those_slides_and_showing_gives_the_sources_back() {
    let files = quarterly();
    assert_eq!(hidden(&built(&files)), Vec::<usize>::new());
    let hid = set(&files, &[1, 3], true);
    assert_eq!(hidden(&built(&hid)), vec![1, 3]);
    assert_eq!(set(&hid, &[1, 3], true), hid, "already hidden: no patch");
    let back = set(&hid, &[1, 3], false);
    assert!(
        back == files,
        "showing again gives the sources back as written"
    );
}

#[test]
fn a_slide_out_of_the_deck_is_refused() {
    let files = quarterly();
    let err =
        slides_hidden_patches(&built(&files), &files, &BTreeSet::from([99]), true).unwrap_err();
    assert_eq!(err, HiddenError::NoSlide(99));
}

#[test]
fn one_element_mapped_to_several_slides_is_refused() {
    let mut files = quarterly();
    let deck = String::from_utf8(files[ENTRY].clone()).unwrap().replace(
        "      <Cover />\n",
        "      <Cover />\n      {[\"x\", \"y\"].map((k) => <Slide layout=\"title-content\" key={k} />)}\n",
    );
    let deck = deck.replace("import { CustomShow,", "import { CustomShow, Slide,");
    files.insert(ENTRY.into(), deck.into_bytes());
    let err =
        slides_hidden_patches(&built(&files), &files, &BTreeSet::from([2]), true).unwrap_err();
    assert_eq!(err, HiddenError::Shared(2));
}

#[test]
fn an_imported_slide_hidden_in_its_source_builds_as_the_package_hidden_in_place_imports() {
    let package = std::fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/fixtures/embedded-objects.pptx"),
    )
    .unwrap();
    let options = ImportOptions {
        form: ImportForm::Literal,
        ..ImportOptions::default()
    };
    let imported = import_pptx_with_options(&package, &options).unwrap().files;
    let patched = set(&imported, &[1], true);
    let in_source = built(&patched);
    let second = BTreeSet::from([slide_at(&package, 1)]);
    let rewritten = set_slides_hidden(&package, &second, true, &ReadLimits::default(), None)
        .unwrap()
        .bytes;
    let reimported_files = import_pptx_with_options(&rewritten, &options)
        .unwrap()
        .files;
    let reimported = built(&reimported_files);
    assert_eq!(hidden(&in_source), vec![1]);
    assert_eq!(hidden(&reimported), vec![1]);
    let in_source_model = DeckModel::of(&in_source);
    let reimported_model = DeckModel::of(&reimported);
    for (a, b) in in_source_model
        .deck
        .slides
        .iter()
        .zip(&reimported_model.deck.slides)
    {
        assert_eq!(a.slide, b.slide);
    }
}
