use super::*;
use crate::binary::test_records::{container, string};
use typecore_package::limits::ReadLimits;

fn tag(name: &str, value: Option<&str>) -> Vec<u8> {
    let mut held = vec![string(0, name)];
    held.extend(value.map(|value| string(1, value)));
    container(kind::PROG_STRING_TAG, &held)
}

/// The tags of a page that holds `tags`.
fn stated(tags: &[Vec<u8>]) -> Named {
    let page = container(kind::SLIDE, &[container(kind::PROG_TAGS, tags)]);
    read(&Record::read(&page).unwrap().0)
}

#[test]
fn the_tags_of_a_page_stand_in_a_part_of_their_own() {
    let named = stated(&[
        tag("CLIENT", Some("Example & Co")),
        container(kind::PROG_BINARY_TAG, &[string(0, "___PPT10")]),
        tag("EMPTY", None),
        tag("", Some("nameless")),
    ]);
    let tags = Tags::default();
    let mut rels = Rels::default();
    assert_eq!(tags.list(&Named::new(), true, &mut rels), "");
    let list = tags.list(&named, true, &mut rels);
    assert_eq!(
        list,
        "<p:custDataLst><p:tags r:id=\"rId1\"/></p:custDataLst>"
    );
    tags.list(&named, false, &mut rels);
    let rels = rels.xml();
    assert!(rels.contains("Target=\"../tags/tag1.xml\""), "{rels}");
    assert!(rels.contains("Target=\"tags/tag2.xml\""), "{rels}");
    let parts = tags.take().unwrap();
    let [(name, xml), (second, _)] = parts.as_slice() else {
        panic!("{} parts", parts.len());
    };
    assert_eq!(
        (name.as_str(), second.as_str()),
        ("ppt/tags/tag1.xml", "ppt/tags/tag2.xml")
    );
    let xml = String::from_utf8(xml.clone()).unwrap();
    assert!(
        xml.ends_with("><p:tag name=\"CLIENT\" val=\"Example &amp; Co\"/><p:tag name=\"EMPTY\" val=\"\"/></p:tagLst>"),
        "{xml}"
    );
}

#[test]
fn tags_stated_again_and_again_stop_at_what_the_conversion_may_hold() {
    let named = stated(&[tag("NOTE", Some(&"x".repeat(10_000)))]);
    let limits = ReadLimits {
        loaded_bytes: 100_000,
        ..ReadLimits::default()
    };
    let held = Rc::new(Held::new(&limits, 0));
    let tags = Tags::new(Rc::clone(&held));
    let mut rels = Rels::default();
    let written = (0..1_000).filter(|_| !tags.list(&named, true, &mut rels).is_empty());
    assert_eq!(written.count(), 9);
    assert_eq!(tags.parts.borrow().len(), 9);
    assert!(tags.take().is_err());
}
