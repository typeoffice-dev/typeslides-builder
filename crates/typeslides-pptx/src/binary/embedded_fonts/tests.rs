use super::*;
use crate::binary::test_records::{container, font, record};

/// A face for the slot `slot` that ends with `mark`.
fn face(slot: u16, mark: u8) -> Vec<u8> {
    let mut data = vec![0; 40];
    data[34..36].copy_from_slice(&0x504Cu16.to_le_bytes());
    data.push(mark);
    record(0, slot, kind::FONT_EMBED_DATA_BLOB, &data)
}

fn read(lists: &[Vec<Vec<u8>>]) -> (EmbeddedFonts, String) {
    let lists: Vec<Vec<u8>> = (lists.iter())
        .map(|records| container(kind::FONT_COLLECTION, records))
        .collect();
    let lists: Vec<_> = (lists.iter())
        .map(|list| Record::read(list).map(|(r, _)| r))
        .collect();
    let mut rels = Rels::default();
    let read = EmbeddedFonts::read(&lists, &mut rels);
    (read, rels.xml())
}

/// The name of each part with the last byte of its face.
fn marks(read: &EmbeddedFonts) -> Vec<(&str, u8)> {
    (read.parts.iter())
        .map(|(name, face)| (name.as_str(), *face.last().unwrap()))
        .collect()
}

#[test]
fn a_face_stands_in_the_slot_its_number_names() {
    let (read, rels) = read(&[
        vec![
            font(0, "Arial", 0, 34),
            font(1, "Crimson Text", 0, 18),
            face(0, 1),
            face(3, 2),
        ],
        vec![font(0, "Gowun Dodum", 129, 0), face(0, 3)],
    ]);
    assert_eq!(
        read.list,
        "<p:embeddedFontLst><p:embeddedFont><p:font typeface=\"Crimson Text\" pitchFamily=\"18\" charset=\"0\"/>\
         <p:regular r:id=\"rId1\"/><p:boldItalic r:id=\"rId2\"/></p:embeddedFont>\
         <p:embeddedFont><p:font typeface=\"Gowun Dodum\" charset=\"-127\"/><p:regular r:id=\"rId3\"/></p:embeddedFont></p:embeddedFontLst>"
    );
    assert_eq!(
        marks(&read),
        [
            ("ppt/fonts/font1.fntdata", 1),
            ("ppt/fonts/font2.fntdata", 2),
            ("ppt/fonts/font3.fntdata", 3)
        ]
    );
    assert!(rels.contains("relationships/font\" Target=\"fonts/font3.fntdata\""));
    assert_eq!(read.unread, 0);
}

#[test]
fn a_typeface_has_one_entry_and_one_face_for_a_slot() {
    let (read, _) = read(&[
        vec![font(0, "Crimson Text", 0, 18), face(0, 1), face(0, 2)],
        vec![font(4, "Crimson Text", 0, 18), face(0, 3), face(1, 4)],
    ]);
    assert_eq!(read.list.matches("<p:embeddedFont>").count(), 1);
    assert_eq!(
        marks(&read),
        [
            ("ppt/fonts/font1.fntdata", 1),
            ("ppt/fonts/font2.fntdata", 4)
        ]
    );
}

#[test]
fn a_face_without_a_font_a_slot_or_a_container_is_counted_as_unread() {
    let no_container = record(0, 0, kind::FONT_EMBED_DATA_BLOB, &[0; 60]);
    let short = record(0, 0, kind::FONT_EMBED_DATA_BLOB, &[0; 35]);
    let (read, rels) = read(&[vec![
        face(0, 1),
        font(0, "", 0, 0),
        face(0, 2),
        font(1, "Crimson Text", 0, 18),
        face(4, 3),
        no_container,
        short,
    ]]);
    assert_eq!((read.unread, read.parts.len()), (5, 0));
    assert_eq!(read.list, "");
    assert!(!rels.contains("fonts/"));
}
