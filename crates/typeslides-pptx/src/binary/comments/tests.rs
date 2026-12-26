use super::{Authors, comments_xml};
use crate::binary::record::{Record, kind};
use crate::binary::test_records::{Listed, atom, container, string, words};

/// A comment of `author` with the number `index`, made at `date` (year, month, weekday, day, hour,
/// minute, second, millisecond).
fn comment(author: &str, index: i32, date: [u16; 8]) -> Vec<u8> {
    let mut data = index.to_le_bytes().to_vec();
    data.extend(date.iter().flat_map(|v| v.to_le_bytes()));
    data.extend([10i32, 20].iter().flat_map(|v| v.to_le_bytes()));
    let records = [
        string(0, author),
        string(1, "a < b\rc"),
        string(2, "X"),
        atom(kind::COMMENT_10_ATOM, &data),
    ];
    container(kind::COMMENT_10, &records)
}

#[test]
fn a_comment_states_its_moment_only_when_it_is_one() {
    let comments = [
        comment("A", 3, [2004, 5, 4, 6, 7, 8, 9, 120]),
        comment("B", 1, [2004, 13, 4, 6, 7, 8, 9, 0]),
        comment("A", 1, [2003, 2, 4, 29, 7, 8, 9, 0]),
        // One that is cut off is none.
        container(kind::COMMENT_10, &[string(0, "C")]),
    ]
    .concat();
    let blob = atom(kind::BINARY_TAG_DATA_BLOB, &comments);
    let (blob, _) = Record::read(&blob).unwrap();
    let mut authors = Authors::default();
    let listed = Listed::default();
    let xml =
        comments_xml(&blob, &mut authors, &listed.context(usize::MAX), "", "").expect("comments");
    assert_eq!(
        xml,
        "<p:cmLst ><p:cm authorId=\"1\" dt=\"2004-05-06T07:08:09.120\" idx=\"3\"><p:pos x=\"10\" y=\"20\"/><p:text>a &lt; b\nc</p:text></p:cm><p:cm authorId=\"2\" idx=\"1\"><p:pos x=\"10\" y=\"20\"/><p:text>a &lt; b\nc</p:text></p:cm><p:cm authorId=\"1\" idx=\"1\"><p:pos x=\"10\" y=\"20\"/><p:text>a &lt; b\nc</p:text></p:cm></p:cmLst>"
    );
    assert_eq!(
        authors.xml("", "").as_deref(),
        Some(
            "<p:cmAuthorLst ><p:cmAuthor id=\"1\" name=\"A\" initials=\"X\" lastIdx=\"3\" clrIdx=\"0\"/><p:cmAuthor id=\"2\" name=\"B\" initials=\"X\" lastIdx=\"1\" clrIdx=\"1\"/></p:cmAuthorLst>"
        )
    );
}

#[test]
fn every_author_of_a_name_has_the_colour_first_stated_of_it() {
    let date = [2004, 2, 0, 29, 7, 8, 9, 0];
    let comments = [comment("A", 1, date), comment("B", 1, date)].concat();
    let stated = |name: &str, color: u32| {
        container(
            kind::COMMENT_INDEX_10,
            &[
                string(0, name),
                atom(kind::COMMENT_INDEX_10_ATOM, &words(&[color, 7])),
            ],
        )
    };
    let index = [stated("B", 4), stated("B", 5), stated("C", 6)].concat();
    let [comments, index] = [comments, index].map(|r| atom(kind::BINARY_TAG_DATA_BLOB, &r));
    let mut authors = Authors::default();
    let listed = Listed::default();
    let (blob, _) = Record::read(&comments).unwrap();
    let xml =
        comments_xml(&blob, &mut authors, &listed.context(usize::MAX), "", "").expect("comments");
    assert_eq!(
        xml.matches("dt=\"2004-02-29T07:08:09\"").count(),
        2,
        "{xml}"
    );
    let (blob, _) = Record::read(&index).unwrap();
    authors.stated(&blob);
    let list = authors.xml("", "").expect("authors");
    assert!(
        list.contains("name=\"A\" initials=\"X\" lastIdx=\"1\" clrIdx=\"0\""),
        "{list}"
    );
    assert!(
        list.contains("name=\"B\" initials=\"X\" lastIdx=\"7\" clrIdx=\"4\""),
        "{list}"
    );
}

#[test]
fn a_page_without_comments_has_no_part_for_them() {
    let blob = atom(kind::BINARY_TAG_DATA_BLOB, &[]);
    let (blob, _) = Record::read(&blob).unwrap();
    let mut authors = Authors::default();
    let listed = Listed::default();
    assert_eq!(
        comments_xml(&blob, &mut authors, &listed.context(usize::MAX), "", ""),
        None
    );
    assert_eq!(authors.xml("", ""), None);
}
