//! A click action that names no target writes the reference empty (`r:id=""`) or leaves it out,
//! as PowerPoint does: PowerPoint 16.114 opened a deck with each form without a repair prompt
//! and wrote `<a:hlinkClick r:id="" action="ppaction://hlinkshowjump?jump=nextslide"/>` for both
//! (`testing/powerpoint-probes/empty-rel-ids`, `readings.json`), and an empty reference makes no
//! relationship.

use crate::common;

use std::collections::BTreeMap;
use std::io::{Cursor, Read};

use common::{list, theme};
use typecore_registry::{Node, Prop, object};
use typeslides_doc::{lay_out, write_pptx};
use typeslides_registry::PRESENTATION_COMPONENTS;
use typeslides_registry::{Registry, build_deck};

const SHOW_JUMP: &str = "ppaction://hlinkshowjump?jump=nextslide";

fn deck(click: Prop) -> Node {
    let master = Node::new("Master")
        .prop("id", "m".into())
        .child(theme())
        .child(Node::new("Layout").prop("id", "l".into()));
    let shape = Node::new("Shape")
        .keyed("go")
        .prop(
            "frame",
            object([
                ("x", Prop::Number(571_500.0)),
                ("y", Prop::Number(571_500.0)),
                ("width", Prop::Number(3_810_000.0)),
                ("height", Prop::Number(762_000.0)),
            ]),
        )
        .prop("geometry", "rect".into())
        .prop(
            "txBody",
            object([
                ("bodyPr", object([("wrap", "square".into())])),
                ("lstStyle", Prop::Bool(true)),
                (
                    "p",
                    list(vec![object([(
                        "r",
                        list(vec![object([
                            (
                                "rPr",
                                object([("lang", "en-US".into()), ("hlinkClick", click)]),
                            ),
                            ("t", "go on".into()),
                        ])]),
                    )])]),
                ),
            ]),
        );
    Node::new("Presentation")
        .child(master)
        .child(Node::new("Slide").prop("layout", "l".into()).child(shape))
}

/// The slide part and its relationships part of the deck `click` builds, written as a package.
fn written(click: Prop) -> (String, String) {
    let files = BTreeMap::new();
    let built = build_deck(
        &Registry::new(&PRESENTATION_COMPONENTS),
        &deck(click),
        &files,
    )
    .unwrap_or_else(|f| panic!("{f:?}"));
    let built = lay_out(built, &files, None).unwrap_or_else(|e| panic!("{e}"));
    let package = write_pptx(&built).unwrap_or_else(|e| panic!("{e}")).bytes;
    let mut zip = zip::ZipArchive::new(Cursor::new(package)).expect("a zip");
    let mut part = |name: &str| {
        let mut text = String::new();
        zip.by_name(name)
            .unwrap_or_else(|e| panic!("{name}: {e}"))
            .read_to_string(&mut text)
            .unwrap();
        text
    };
    (
        part("ppt/slides/slide1.xml"),
        part("ppt/slides/_rels/slide1.xml.rels"),
    )
}

#[test]
fn a_show_jump_with_an_empty_reference_writes_it_empty_and_relates_nothing() {
    let (slide, rels) = written(object([("action", SHOW_JUMP.into()), ("rId", "".into())]));
    assert!(
        slide.contains(&format!(r#"<a:hlinkClick r:id="" action="{SHOW_JUMP}"/>"#)),
        "{slide}"
    );
    assert_eq!(rels.matches("<Relationship ").count(), 1, "{rels}");
    assert!(rels.contains("slideLayout"), "{rels}");
}

#[test]
fn a_show_jump_without_a_reference_writes_none() {
    let (slide, rels) = written(object([("action", SHOW_JUMP.into())]));
    assert!(
        slide.contains(&format!(r#"<a:hlinkClick action="{SHOW_JUMP}"/>"#)),
        "{slide}"
    );
    assert_eq!(rels.matches("<Relationship ").count(), 1, "{rels}");
}

/// A click that names a web address is related by a hyperlink relationship whose ID the
/// attribute takes: what an empty reference does not do.
#[test]
fn a_reference_to_an_address_is_related() {
    let (slide, rels) = written(object([("rId", "https://example.com".into())]));
    assert!(slide.contains(r#"<a:hlinkClick r:id="rId"#), "{slide}");
    assert!(rels.contains(r#"Target="https://example.com""#), "{rels}");
    assert!(rels.contains("TargetMode=\"External\""), "{rels}");
}
