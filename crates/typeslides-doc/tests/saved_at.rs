//! The time an exported file says it was saved at: the one the writer is given, whatever the deck's
//! own properties say, and with none given the bytes a build always writes.

use std::io::{Cursor, Read, Write};
use std::path::Path;

use typeslides_doc::{
    DeckModel, ENTRY, EmbedFonts, Properties, SavedAt, build, import_pptx, read_folder, write_pptx,
    write_pptx_at, write_pptx_embedding,
};
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

const CORE: &str = "docProps/core.xml";
const AT: &str = "2026-01-02T03:04:05Z";

fn at() -> Option<SavedAt> {
    SavedAt::new((2026, 1, 2), (3, 4, 5))
}

/// A presentation made on 2020-01-02 and saved last on 2021-02-03.
fn old_file() -> Vec<u8> {
    let original = std::fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/fixtures/embedded-objects.pptx"),
    )
    .unwrap();
    let mut zip = ZipArchive::new(Cursor::new(original)).unwrap();
    let mut out = ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).unwrap();
        let name = entry.name().unwrap().into_owned();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        if name == CORE {
            bytes = String::from_utf8(bytes)
                .unwrap()
                .replace("2013-01-27T09:14:16Z", "2020-01-02T00:00:00Z")
                .replace("2013-01-27T09:15:58Z", "2021-02-03T00:00:00Z")
                .into_bytes();
        }
        out.start_file(name.as_str(), SimpleFileOptions::default())
            .unwrap();
        out.write_all(&bytes).unwrap();
    }
    out.finish().unwrap().into_inner()
}

/// The core properties part of `package`, as it is written.
fn core(package: &[u8]) -> String {
    let mut zip = ZipArchive::new(Cursor::new(package)).unwrap();
    let mut text = String::new();
    zip.by_name(CORE)
        .unwrap()
        .read_to_string(&mut text)
        .unwrap();
    text
}

/// What `package` states of itself, read as any reader of it does.
fn stated(package: &[u8]) -> Properties {
    let files = import_pptx(package).unwrap().files;
    let built = build(&files, ENTRY, None).unwrap();
    Properties::of(&DeckModel::of(&built).deck).unwrap_or_default()
}

#[test]
fn an_imported_deck_is_exported_with_the_time_it_is_exported_at() {
    let old = old_file();
    let files = import_pptx(&old).unwrap().files;
    let built = build(&files, ENTRY, None).unwrap();
    let undated = write_pptx(&built).unwrap().bytes;
    assert_eq!(core(&undated), core(&old), "no time given, none written");
    assert_eq!(write_pptx_at(&built, None).unwrap().bytes, undated);

    let dated = write_pptx_at(&built, at()).unwrap().bytes;
    assert_eq!(
        core(&dated),
        core(&old).replace("2021-02-03T00:00:00Z", AT),
        "the time of the save moves, and nothing else"
    );
    let (embedded, _) = write_pptx_embedding(&built, &files, None, EmbedFonts::Used, at()).unwrap();
    assert_eq!(core(&embedded.bytes), core(&dated));
}

/// A deck written by hand, which states nothing of itself.
#[test]
fn a_new_deck_states_when_it_was_made_and_saved() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly");
    let built = build(&read_folder(&root).unwrap(), ENTRY, None).unwrap();
    let deck = &DeckModel::of(&built).deck;
    assert_eq!(Properties::of(deck), None);
    let expected = Properties {
        created: Some(AT.to_owned()),
        modified: Some(AT.to_owned()),
        ..Properties::default()
    };
    let dated = write_pptx_at(&built, at()).unwrap().bytes;
    assert_eq!(stated(&dated), expected);
}
