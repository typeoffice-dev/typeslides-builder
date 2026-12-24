//! The relationship kind of a media file through the nodes a deck writes: a reference
//! takes the kind of the attribute it is written in, and a package that relates the file by
//! another media kind states that kind in front of the path (`video:media/clip.mp4`).

use std::collections::BTreeMap;

use typecore_model::relationship::{RelKind, RelTarget};
use typecore_registry::{Node, Prop};
use typeslides_registry::PRESENTATION_COMPONENTS;
use typeslides_registry::Registry;

const NS: &str = r#"xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p14="http://schemas.microsoft.com/office/powerpoint/2010/main""#;

/// A media picture: `file` is the element that links the file (`a:videoFile` or
/// `a:audioFile`), `link` and `embed` the relationship IDs it and `p14:media` use.
fn picture(file: &str, link: &str, embed: &str, poster: &str) -> String {
    format!(
        r#"<p:pic {NS}><p:nvPicPr><p:cNvPr id="2" name="Clip"/><p:cNvPicPr/><p:nvPr><a:{file} r:link="{link}"/><p:extLst><p:ext uri="{{DAA4B4D4-6D71-4841-9C94-3DE7FCFB9230}}"><p14:media r:embed="{embed}"/></p:ext></p:extLst></p:nvPr></p:nvPicPr><p:blipFill><a:blip r:embed="{poster}"/><a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr/></p:pic>"#
    )
}

fn rels(entries: &[(&str, &str)]) -> BTreeMap<String, Prop> {
    entries
        .iter()
        .map(|(id, target)| (id.to_string(), Prop::String(target.to_string())))
        .collect()
}

/// The string at `path` among a node's props.
fn text<'n>(node: &'n Node, path: &[&str]) -> &'n str {
    let (first, rest) = path.split_first().unwrap();
    let mut at = node
        .props
        .get(*first)
        .unwrap_or_else(|| panic!("no {first} in {node:?}"));
    for step in rest {
        // A repeated element reads as a list; the picture has one of each.
        if let Prop::List(items) = at {
            at = &items[0];
        }
        let Prop::Object(props) = at else {
            panic!("{step}: not an object in {node:?}")
        };
        at = props
            .get(*step)
            .unwrap_or_else(|| panic!("no {step} in {node:?}"));
    }
    let Prop::String(text) = at else {
        panic!("not a string at {path:?} in {node:?}")
    };
    text
}

fn read(xml: &str, rels: &BTreeMap<String, Prop>) -> Node {
    let (node, problems) = Registry::new(&PRESENTATION_COMPONENTS)
        .node_from_xml("p:CT_Picture", xml, rels)
        .unwrap();
    assert!(problems.is_empty(), "{problems:?}");
    node
}

/// The relationships the written picture makes, by kind and target.
fn related(node: &Node) -> Vec<(RelKind, RelTarget)> {
    let (_, rels) = Registry::new(&PRESENTATION_COMPONENTS)
        .xml_from_node("p:CT_Picture", "p:pic", node)
        .unwrap_or_else(|findings| panic!("{findings:#?}"));
    let mut out: Vec<_> = rels.into_iter().map(|r| (r.kind, r.target)).collect();
    out.sort();
    out
}

fn asset(path: &str) -> RelTarget {
    RelTarget::Asset(path.into())
}

#[test]
fn a_media_kind_other_than_the_attributes_is_stated_before_the_path() {
    let node = read(
        &picture("audioFile", "rId1", "rId2", "rId3"),
        &rels(&[
            ("rId1", "video:media/clip.mp4"),
            ("rId2", "media:media/clip.mp4"),
            ("rId3", "img/poster.png"),
        ]),
    );
    let link = ["nvPicPr", "nvPr", "audioFile", "rLink"];
    assert_eq!(text(&node, &link), "video:media/clip.mp4");
}

#[test]
fn the_kind_an_attribute_takes_anyway_is_not_stated() {
    let rels = rels(&[
        ("rId1", "video:media/clip.mp4"),
        ("rId2", "media:media/clip.mp4"),
        ("rId3", "img/poster.png"),
    ]);
    let node = read(&picture("videoFile", "rId1", "rId2", "rId3"), &rels);
    assert_eq!(
        text(&node, &["nvPicPr", "nvPr", "videoFile", "rLink"]),
        "media/clip.mp4"
    );
    assert_eq!(
        text(
            &node,
            &["nvPicPr", "nvPr", "extLst", "ext", "media", "rEmbed"]
        ),
        "media/clip.mp4"
    );
    assert_eq!(
        text(&node, &["blipFill", "blip", "rEmbed"]),
        "img/poster.png"
    );
}

#[test]
fn a_media_kind_at_an_attribute_that_is_no_media_reference_is_not_stated() {
    // The build would read `video:` as part of the picture's path there.
    let node = read(
        &picture("videoFile", "rId1", "rId2", "rId3"),
        &rels(&[
            ("rId1", "video:media/clip.mp4"),
            ("rId2", "media:media/clip.mp4"),
            ("rId3", "video:media/poster.mp4"),
        ]),
    );
    assert_eq!(
        text(&node, &["blipFill", "blip", "rEmbed"]),
        "media/poster.mp4"
    );
}

#[test]
fn a_stated_kind_writes_the_relationship_of_that_kind() {
    let node = read(
        &picture("audioFile", "rId1", "rId2", "rId3"),
        &rels(&[
            ("rId1", "video:media/clip.mp4"),
            ("rId2", "media:media/clip.mp4"),
            ("rId3", "img/poster.png"),
        ]),
    );
    assert_eq!(
        related(&node),
        [
            (RelKind::Image, asset("img/poster.png")),
            (RelKind::Video, asset("media/clip.mp4")),
            (RelKind::Media, asset("media/clip.mp4")),
        ]
    );
}

#[test]
fn the_attributes_own_kind_is_written_when_no_other_is_stated() {
    let node = read(
        &picture("audioFile", "rId1", "rId2", "rId3"),
        &rels(&[
            ("rId1", "audio:media/clip.mp3"),
            ("rId2", "media:media/clip.mp3"),
            ("rId3", "img/poster.png"),
        ]),
    );
    assert_eq!(
        text(&node, &["nvPicPr", "nvPr", "audioFile", "rLink"]),
        "media/clip.mp3"
    );
    assert_eq!(
        related(&node),
        [
            (RelKind::Image, asset("img/poster.png")),
            (RelKind::Audio, asset("media/clip.mp3")),
            (RelKind::Media, asset("media/clip.mp3")),
        ]
    );
}

#[test]
fn a_linked_media_address_states_its_kind_the_same_way() {
    let node = read(
        &picture("audioFile", "rId1", "rId2", "rId3"),
        &rels(&[
            ("rId1", "video:https://example.org/clip.mp4"),
            ("rId2", "media:https://example.org/clip.mp4"),
            ("rId3", "img/poster.png"),
        ]),
    );
    assert_eq!(
        text(&node, &["nvPicPr", "nvPr", "audioFile", "rLink"]),
        "video:https://example.org/clip.mp4"
    );
    let external = || RelTarget::External("https://example.org/clip.mp4".into());
    assert_eq!(
        related(&node),
        [
            (RelKind::Image, asset("img/poster.png")),
            (RelKind::Video, external()),
            (RelKind::Media, external()),
        ]
    );
}

/// A value names its file as the build relates it: the kind it states aside, the path resolved
/// from the module that writes it.
#[test]
fn a_value_names_the_file_the_build_relates() {
    let named = |value: &'static str| PRESENTATION_COMPONENTS.named_file(value, "slides/plan.tsx");
    for (value, before, file) in [
        ("img/logo.png", "", "img/logo.png"),
        ("./shot.png", "", "slides/shot.png"),
        ("../img/logo.png", "", "img/logo.png"),
        ("video:media/clip.mp4", "video:", "media/clip.mp4"),
        (
            "inkAction:./strokes.xml",
            "inkAction:",
            "slides/strokes.xml",
        ),
        ("inkXml:ink/one.xml", "inkXml:", "ink/one.xml"),
    ] {
        assert_eq!(named(value), Some((before, file.to_string())), "{value}");
    }
    for value in [
        "https://example.com/logo.png",
        "video://example.com/clip",
        "mailto:a@example.com",
        "external:Book1",
        "slide:results",
        "#anchor",
        "chart:0",
        "../../outside.png",
        "",
    ] {
        assert_eq!(named(value), None, "{value}");
    }
}
