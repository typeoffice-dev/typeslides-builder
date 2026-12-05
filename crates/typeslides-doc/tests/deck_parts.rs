//! SlideGlance 1's probe decks come back through the component tree: each deck read back
//! is printed as components (`Registry::deck_nodes`), built again (`build_deck`), and the
//! package the built deck writes equals the one the deck read back writes, the way
//! `testing/roundtrip`'s `decks --components` compares them.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use typecore_model::relationship::{RelKind, RelTarget, Relationship};
use typecore_model::schema::thm15;
use typecore_registry::{Child, Node};
use typeslides_model::deck::{Deck, SMART_TAGS_RELATIONSHIP};
use typeslides_model::schema::p;
use typeslides_registry::PRESENTATION_COMPONENTS;
use typeslides_registry::{Registry, build_deck};

/// The probe decks whose file names start with `prefix`.
fn decks(prefix: &str) -> Vec<PathBuf> {
    let dir =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/corpus/decks/first-product");
    let mut out: Vec<PathBuf> = fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with(prefix) && n.ends_with(".pptx"))
        })
        .collect();
    out.sort();
    assert!(!out.is_empty(), "no deck starts with {prefix}");
    out
}

/// How many nodes of `component` the tree holds.
fn count(node: &Node, component: &str) -> usize {
    let own = usize::from(node.component == component);
    own + node
        .children
        .iter()
        .map(|c| match c {
            Child::Node(n) => count(n, component),
            Child::Text(_) => 0,
        })
        .sum::<usize>()
}

/// What each slide's relationships are and point at; the builder numbers their IDs.
fn targets(deck: &Deck) -> Vec<Vec<(RelKind, RelTarget)>> {
    deck.slides
        .iter()
        .map(|s| {
            let mut out: Vec<(RelKind, RelTarget)> =
                s.rels.iter().map(|r| (r.kind, r.target.clone())).collect();
            out.sort();
            out
        })
        .collect()
}

/// Reads `path` back into its deck and takes it through components; see
/// [`deck_through_components`].
fn through_components(path: &Path) -> (Deck, Node, Deck) {
    let package = typeslides_pptx::read(&fs::read(path).unwrap()).unwrap();
    let back = typeslides_pptx::disassemble(&package).unwrap();
    let (tree, built) = deck_through_components(&back.deck, &path.display().to_string());
    (back.deck, tree, built)
}

/// Prints `deck` as components and builds those again; returns the printed tree and the
/// deck built from it, after checking that both decks write the same package.
fn deck_through_components(deck: &Deck, label: &str) -> (Node, Deck) {
    let first = typeslides_pptx::write(&typeslides_pptx::assemble(deck).unwrap()).unwrap();
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let nodes = registry.deck_nodes(deck);
    assert!(nodes.problems.is_empty(), "{label}: {:?}", nodes.problems);
    let mut files = deck.assets.to_map();
    files.extend(nodes.files.clone());
    let built =
        build_deck(&registry, &nodes.root, &files).unwrap_or_else(|f| panic!("{label}: {f:?}"));
    let second = typeslides_pptx::write(&typeslides_pptx::assemble(&built.deck).unwrap()).unwrap();
    let diffs = typecore_ooxml_compare::diff_packages(&first, &second).unwrap();
    assert!(
        diffs.is_empty(),
        "{label}: {:?}",
        diffs
            .iter()
            .map(|d| format!("{}: {}", d.part, d.detail))
            .collect::<Vec<_>>()
    );
    (nodes.root, built.deck)
}

#[test]
fn extended_charts_come_back_through_components() {
    for path in decks("chartex-") {
        let (read, tree, built) = through_components(&path);
        assert!(!read.extended_charts.is_empty(), "{}", path.display());
        assert_eq!(
            count(&tree, "ExtendedChart"),
            read.extended_charts.len(),
            "{}",
            path.display()
        );
        assert_eq!(
            built.extended_charts,
            read.extended_charts,
            "{}",
            path.display()
        );
        assert_eq!(targets(&built), targets(&read), "{}", path.display());
    }
}

#[test]
fn ink_content_parts_come_back_through_components() {
    for path in decks("ink") {
        let (read, _, built) = through_components(&path);
        let ink = |deck: &Deck| {
            deck.slides
                .iter()
                .flat_map(|s| &s.rels)
                .filter(|r| matches!(r.kind, RelKind::Ink | RelKind::InkXml))
                .count()
        };
        assert!(ink(&read) > 0, "{}", path.display());
        assert_eq!(targets(&built), targets(&read), "{}", path.display());
    }
}

/// A video picture whose media carries a caption track, as MS-PPTX 2.2.4.1 places it.
const CAPTIONED_VIDEO: &str = r#"<p:pic xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p14="http://schemas.microsoft.com/office/powerpoint/2010/main" xmlns:p173="http://schemas.microsoft.com/office/powerpoint/2017/3/main"><p:nvPicPr><p:cNvPr id="40" name="Video"/><p:cNvPicPr/><p:nvPr><a:videoFile r:link="rIdV1"/><p:extLst><p:ext uri="{DAA4B4D4-6D71-4841-9C94-3DE7FCFB9230}"><p14:media r:link="rIdM1"><p14:extLst><p:ext uri="{3AFAAA56-56D3-431D-BCD4-E75A35582382}"><p173:tracksInfo displayLoc="media"><p173:trackLst><p173:track id="{6F9619FF-8B86-D011-B42D-00C04FC964FF}" label="English" lang="en-US" r:embed="rIdT1"/></p173:trackLst></p173:tracksInfo></p:ext></p14:extLst></p14:media></p:ext></p:extLst></p:nvPr></p:nvPicPr><p:blipFill><a:blip/><a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr><a:xfrm><a:off x="914400" y="914400"/><a:ext cx="3657600" cy="2057400"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic>"#;

#[test]
fn a_caption_track_comes_back_through_components() {
    // No corpus deck holds a caption track, so a captioned video is added to a deck.
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../testing/corpus/decks/generated/latin-bullets.pptx");
    let package = typeslides_pptx::read(&fs::read(&path).unwrap()).unwrap();
    let mut deck = typeslides_pptx::disassemble(&package).unwrap().deck;
    let picture: p::Picture = typeslides_model::read_part(CAPTIONED_VIDEO.as_bytes()).unwrap();
    Arc::make_mut(&mut deck.slides[0])
        .slide
        .c_sld
        .as_mut()
        .and_then(|c| c.sp_tree.as_mut())
        .unwrap()
        .choice
        .push(p::GroupShapeChoiceChoice::Pic(Box::new(picture)));
    let video = "https://example.org/talk.mp4";
    Arc::make_mut(&mut deck.slides[0]).rels.extend([
        Relationship {
            id: "rIdV1".into(),
            kind: RelKind::Video,
            target: RelTarget::External(video.into()),
        },
        Relationship {
            id: "rIdM1".into(),
            kind: RelKind::Media,
            target: RelTarget::External(video.into()),
        },
        Relationship {
            id: "rIdT1".into(),
            kind: RelKind::Track,
            target: RelTarget::Asset("media/captions.vtt".into()),
        },
    ]);
    deck.assets
        .insert("media/captions.vtt".into(), b"WEBVTT\n\n".to_vec());

    let (_, built) = deck_through_components(&deck, "a captioned video");
    let track = RelTarget::Asset("media/captions.vtt".into());
    assert!(
        built.slides[0]
            .rels
            .iter()
            .any(|r| r.kind == RelKind::Track && r.target == track),
        "{:?}",
        built.slides[0].rels
    );
    assert_eq!(targets(&built), targets(&deck));
}

#[test]
fn a_p14_content_part_among_shapes_is_reported_rather_than_moved() {
    // The p14 form is written as its prop, which cannot keep its place among the shapes
    // a slide prints as children.
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../testing/corpus/decks/generated/latin-bullets.pptx");
    let package = typeslides_pptx::read(&fs::read(&path).unwrap()).unwrap();
    let mut deck = typeslides_pptx::disassemble(&package).unwrap().deck;
    let ink = p::ContentPart {
        r_id: Some("rIdI1".into()),
        ..Default::default()
    };
    let tree = Arc::make_mut(&mut deck.slides[0])
        .slide
        .c_sld
        .as_mut()
        .and_then(|c| c.sp_tree.as_mut())
        .unwrap();
    assert!(!tree.choice.is_empty());
    tree.choice
        .insert(0, p::GroupShapeChoiceChoice::ContentPart14(Box::new(ink)));
    Arc::make_mut(&mut deck.slides[0]).rels.push(Relationship {
        id: "rIdI1".into(),
        kind: RelKind::Ink,
        target: RelTarget::Asset("ink/a.xml".into()),
    });
    deck.assets.insert("ink/a.xml".into(), b"<ink/>".to_vec());

    let nodes = Registry::new(&PRESENTATION_COMPONENTS).deck_nodes(&deck);
    assert!(
        nodes
            .problems
            .iter()
            .any(|p| p.contains("lose their place")),
        "{:?}",
        nodes.problems
    );
}

#[test]
fn smart_tags_and_a_theme_variant_come_back_through_components() {
    // No corpus deck holds either, so a deck is given both.
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../testing/corpus/decks/generated/latin-bullets.pptx");
    let package = typeslides_pptx::read(&fs::read(&path).unwrap()).unwrap();
    let mut deck = typeslides_pptx::disassemble(&package).unwrap().deck;
    deck.presentation.smart_tags = Some(Box::new(p::SmartTags {
        r_id: Some("rIdS1".into()),
        ..Default::default()
    }));
    deck.presentation_rels.push(Relationship {
        id: "rIdS1".into(),
        kind: SMART_TAGS_RELATIONSHIP,
        target: RelTarget::Asset("smartTags.bin".into()),
    });
    deck.assets
        .insert("smartTags.bin".into(), vec![0x0f, 0x00, 0x06, 0x14]);
    // The theme variant manager PowerPoint's own themes relate from the package root.
    deck.theme_variants = Some(thm15::ThemeVariantList {
        theme_variant: vec![thm15::ThemeVariant {
            name: Some("Wisp".into()),
            vid: Some("{24B1A44C-C006-48B2-A4D7-E5549B3D8CD4}".into()),
            cx: Some(12192000),
            cy: Some(6858000),
            r_id: Some("rIdV1".into()),
            ..Default::default()
        }],
        ..Default::default()
    });
    deck.theme_variant_rels.push(Relationship {
        id: "rIdV1".into(),
        kind: RelKind::ThemeVariant,
        target: RelTarget::Asset("theme/themeManager.xml".into()),
    });
    deck.assets.insert(
        "theme/themeManager.xml".into(),
        br#"<a:themeManager xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"/>"#
            .to_vec(),
    );

    let (tree, built) = deck_through_components(&deck, "smart tags and a theme variant");
    assert_eq!(count(&tree, "ThemeVariantList"), 1);
    let tags = RelTarget::Asset("smartTags.bin".into());
    assert!(
        built
            .presentation_rels
            .iter()
            .any(|r| r.kind == SMART_TAGS_RELATIONSHIP && r.target == tags),
        "{:?}",
        built.presentation_rels
    );
    assert_eq!(targets(&built), targets(&deck));
    // The builder gives the relationships its own IDs.
    let without_ids = |d: &Deck| {
        d.theme_variants.clone().map(|mut list| {
            for v in &mut list.theme_variant {
                v.r_id = None;
            }
            list
        })
    };
    assert_eq!(without_ids(&built), without_ids(&deck));
    let variant_targets = |d: &Deck| {
        d.theme_variant_rels
            .iter()
            .map(|r| (r.kind, r.target.clone()))
            .collect::<Vec<_>>()
    };
    assert_eq!(variant_targets(&built), variant_targets(&deck));
}
