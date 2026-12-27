use typecore_package::limits::ReadLimits;

use super::*;
use crate::binary::test_records::{atom, container, record, tagged};

/// A PNG blip of the bytes `picture`, and the atom that gives it the number `number`.
fn bullet(number: u16, picture: &[u8]) -> Vec<u8> {
    let blip = record(0, 0x6E0, 0xF01E, &[&[0; 17], picture].concat());
    record(
        0,
        number,
        kind::BLIP_ENTITY_9_ATOM,
        &[&[6, 0], blip.as_slice()].concat(),
    )
}

fn document(bullets: &[Vec<u8>]) -> Vec<u8> {
    let tag = tagged("___PPT9", &[container(kind::BLIP_COLLECTION_9, bullets)]);
    container(kind::DOCUMENT, &[container(kind::DOC_INFO_LIST, &[tag])])
}

fn read(doc: &[u8], limits: &ReadLimits) -> Result<Stored, PptxError> {
    Bullets::read(&Record::read(doc).unwrap().0, 3, &Held::new(limits, 0))
}

#[test]
fn a_picture_is_a_part_after_the_others_and_is_named_by_its_number() {
    let doc = document(&[
        bullet(4, b"four"),
        atom(kind::BLIP_ENTITY_9_ATOM, &[6, 0, 1, 2]),
        bullet(4, b"again"),
        bullet(7, b"seven"),
    ]);
    let Stored {
        bullets,
        parts,
        unread,
    } = read(&doc, &ReadLimits::default()).unwrap();
    assert_eq!(
        parts,
        [
            ("ppt/media/image3.png".to_string(), b"four".to_vec()),
            ("ppt/media/image4.png".to_string(), b"seven".to_vec()),
        ]
    );
    assert_eq!(unread, 1);
    let named = [4, 7, 0, 5].map(|number| bullets.part(number));
    assert_eq!(
        named,
        [
            Some("ppt/media/image3.png"),
            Some("ppt/media/image4.png"),
            None,
            None
        ]
    );
}

#[test]
fn pictures_past_what_a_package_may_hold_are_refused() {
    let doc = document(&[bullet(0, &[1; 600]), bullet(1, &[2; 600])]);
    for limits in [
        ReadLimits {
            part_bytes: 599,
            ..ReadLimits::default()
        },
        ReadLimits {
            total_bytes: 1199,
            ..ReadLimits::default()
        },
    ] {
        assert!(matches!(read(&doc, &limits), Err(PptxError::Limit(_))));
    }
}
