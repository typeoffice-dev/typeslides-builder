//! The links in the words of a slide's modern comments: PowerPoint 16.114 relates each from the
//! comments part, and keeps it when it saves the file.

use std::fs;
use std::path::Path;

use typecore_model::relationship::{RelKind, RelTarget, Relationship};
use typeslides_pptx::{Content, Disassembled, assemble, disassemble, read, write};

use crate::package_files::edited;

const DECK: &str = "../../testing/corpus/decks/powerpoint/comments-modern.pptx";
const PART: &str = "ppt/comments/modernComment_100_8AE19DDF.xml";
const RELS: &str = "ppt/comments/_rels/modernComment_100_8AE19DDF.xml.rels";
const ADDRESS: &str = "https://example.com/";

/// What is read back from [`DECK`] with a link on the words of a comment and one on those of a
/// reply to it, whose relationship the package holds where `related`.
fn linked(related: bool) -> Disassembled {
    let deck = fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join(DECK)).unwrap();
    let bytes = edited(&deck, |files| {
        let mut xml = String::from_utf8(files[PART].clone()).unwrap();
        for words in ["답글 하나", "답글이 둘인 메모"] {
            let plain = format!("<a:r><a:t>{words}</a:t></a:r>");
            assert!(xml.contains(&plain), "{xml}");
            let linked = format!(
                "<a:r><a:rPr><a:hlinkClick r:id=\"rId1\"/></a:rPr><a:t>{words}</a:t></a:r>"
            );
            xml = xml.replacen(&plain, &linked, 1);
        }
        files.insert(PART.into(), xml.into_bytes());
        if related {
            let rels = format!(
                "<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink\" Target=\"{ADDRESS}\" TargetMode=\"External\"/></Relationships>"
            );
            files.insert(RELS.into(), rels.into_bytes());
        }
    });
    disassemble(&read(&bytes).unwrap()).unwrap()
}

#[test]
fn a_link_in_a_comment_is_read_and_written_with_its_address() {
    let back = linked(true);
    assert_eq!(back.dropped, [""; 0]);
    assert_eq!(back.warnings, [""; 0]);
    let link = Relationship {
        id: "rId1".into(),
        kind: RelKind::Hyperlink,
        target: RelTarget::External(ADDRESS.into()),
    };
    assert_eq!(back.deck.slides[0].comment_rels, [link]);
    assert_eq!(back.deck.slides[1].comment_rels, []);

    let package = read(&write(&assemble(&back.deck).unwrap()).unwrap()).unwrap();
    let of_comments =
        |name: &str| name.starts_with("ppt/comments/_rels/") && name.ends_with(".xml.rels");
    let rels: Vec<String> = package
        .parts
        .iter()
        .filter(|part| of_comments(&part.name))
        .map(|part| match &part.content {
            Content::Xml(xml) => String::from_utf8_lossy(xml).into_owned(),
            _ => panic!("relationships are XML"),
        })
        .collect();
    let [rels] = &rels[..] else {
        panic!("the links of one comments part: {rels:?}");
    };
    assert!(rels.contains(ADDRESS), "{rels}");
    let again = disassemble(&package).unwrap();
    assert_eq!(again.dropped, [""; 0]);
    for (slide, before) in again.deck.slides.iter().zip(&back.deck.slides) {
        assert_eq!(slide.comments, before.comments);
        assert_eq!(slide.comment_rels, before.comment_rels);
    }
}

#[test]
fn links_in_comments_without_their_relationship_are_told() {
    let back = linked(false);
    let key = &back.deck.slides[0].key;
    let told = format!(
        "the comments of {key}: links that lead nowhere, their relationship is not in the file: 2, \
         the first names \"rId1\""
    );
    assert_eq!(back.warnings, [told]);
    assert_eq!(back.dropped, [""; 0]);
    assert_eq!(back.deck.slides[0].comment_rels, []);
}
