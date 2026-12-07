//! A picture whose file does not read past its header, or at all, is written to the PPTX file
//! byte for byte and read back the same, as PowerPoint 16.114 saves such a part unchanged
//! (measured).

use std::io::{Cursor, Read};
use std::path::Path;

use typecore_doc::Files;
use typecore_image::corrections::encode_png;
use typeslides_doc::{ENTRY, export_pptx, import_pptx, read_folder};
use zip::ZipArchive;

/// The quarterly deck with its logo replaced by `bytes`.
fn deck_with_logo(bytes: &[u8]) -> Files {
    let mut files =
        read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
            .expect("the quarterly deck reads");
    files.insert("img/logo.png".into(), bytes.to_vec());
    files
}

/// The bytes of every media part of the PPTX file `pptx`.
fn media(pptx: &[u8]) -> Vec<Vec<u8>> {
    let mut archive = ZipArchive::new(Cursor::new(pptx)).expect("a zip");
    let mut out = Vec::new();
    for i in 0..archive.len() {
        let mut part = archive.by_index(i).expect("a part");
        if part.name().expect("a name").starts_with("ppt/media/") {
            let mut bytes = Vec::new();
            part.read_to_end(&mut bytes).expect("the part reads");
            out.push(bytes);
        }
    }
    out
}

#[test]
fn a_picture_that_does_not_read_is_written_and_read_back_unchanged() {
    let rgba: Vec<u8> = (0..40 * 30)
        .flat_map(|i| [(i % 251) as u8, 90, 160, 255])
        .collect();
    let whole = encode_png(40, 30, &rgba).expect("a PNG");
    for (name, bytes) in [("header", whole[..40].to_vec()), ("junk", vec![7u8; 64])] {
        let pptx = export_pptx(&deck_with_logo(&bytes), ENTRY, None)
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(
            media(&pptx).contains(&bytes),
            "{name}: the part is written as it is"
        );
        let imported = import_pptx(&pptx).unwrap_or_else(|e| panic!("{name}: {e}"));
        let again =
            export_pptx(&imported.files, ENTRY, None).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(
            media(&again).contains(&bytes),
            "{name}: read back and written again unchanged"
        );
    }
}
