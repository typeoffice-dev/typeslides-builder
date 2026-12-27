//! SlideGlance 1's probe decks come back through the component tree: each deck read back
//! is printed as components (`Registry::deck_nodes`), built again (`build_deck`), and the
//! package the built deck writes equals the one the deck read back writes, the way
//! `testing/roundtrip`'s `decks --components` compares them.

use crate::common;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use typecore_doc::Files;
use typecore_model::relationship::{RelKind, RelTarget, Relationship};
use typecore_model::schema::{oac, thm15};
use typecore_registry::{Child, Node, Prop, object};
use typeslides_model::deck::{Deck, SMART_TAGS_RELATIONSHIP};
use typeslides_model::read_part;
use typeslides_model::schema::{p, p188};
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

/// A deck whose first slide has `video` ([`CAPTIONED_VIDEO`] or one made from it) added; no corpus
/// deck holds a caption track.
fn deck_with(video: &str) -> Deck {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../testing/corpus/decks/generated/latin-bullets.pptx");
    let package = typeslides_pptx::read(&fs::read(&path).unwrap()).unwrap();
    let mut deck = typeslides_pptx::disassemble(&package).unwrap().deck;
    let picture: p::Picture = read_part(video.as_bytes()).unwrap();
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
    deck
}

#[test]
fn a_caption_track_comes_back_through_components() {
    let deck = deck_with(CAPTIONED_VIDEO);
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
fn a_command_to_a_bookmark_its_video_does_not_have_is_no_deck_to_write() {
    let marked = CAPTIONED_VIDEO.replace(
        "<p14:extLst>",
        r#"<p14:bmkLst><p14:bmk name="two" time="2000"/></p14:bmkLst><p14:extLst>"#,
    );
    // A slide whose effects a bookmark starts as well is saved with its timing in alternate content.
    let started = r#"<p:seq concurrent="1" nextAc="seek"><p:cTn id="7" restart="whenNotActive" fill="hold" evtFilter="cancelBubble" nodeType="interactiveSeq"><p:stCondLst><p:cond evt="onMediaBookmark" delay="0"><p:tgtEl><p14:bmkTgt spid="40" bmkName="two"/></p:tgtEl></p:cond></p:stCondLst><p:endSync evt="end" delay="0"><p:rtn val="all"/></p:endSync><p:childTnLst><p:par><p:cTn id="8" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst><p:par><p:cTn id="9" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst><p:par><p:cTn id="10" presetID="8" presetClass="emph" presetSubtype="0" fill="hold" nodeType="clickEffect"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst><p:animRot by="21600000"><p:cBhvr><p:cTn id="11" dur="2000" fill="hold"/><p:tgtEl><p:spTgt spid="40"/></p:tgtEl><p:attrNameLst><p:attrName>r</p:attrName></p:attrNameLst></p:cBhvr></p:animRot></p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn><p:nextCondLst><p:cond evt="onMediaBookmark" delay="0"><p:tgtEl><p14:bmkTgt spid="40" bmkName="two"/></p:tgtEl></p:cond></p:nextCondLst></p:seq>"#;
    let playing_from = |bookmark: &str, beside: &str| {
        let mut deck = deck_with(&marked);
        let timing = format!(
            r#"<p:timing xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:p14="http://schemas.microsoft.com/office/powerpoint/2010/main"><p:tnLst><p:par><p:cTn id="1" dur="indefinite" restart="never" nodeType="tmRoot"><p:childTnLst><p:seq concurrent="1" nextAc="seek"><p:cTn id="2" dur="indefinite" nodeType="mainSeq"><p:childTnLst><p:par><p:cTn id="3" fill="hold"><p:stCondLst><p:cond delay="indefinite"/></p:stCondLst><p:childTnLst><p:par><p:cTn id="4" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst><p:par><p:cTn id="5" presetID="3" presetClass="mediacall" presetSubtype="0" fill="hold" nodeType="clickEffect"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst><p:cmd type="call" cmd="playFromBookmark({bookmark})"><p:cBhvr><p:cTn id="6" dur="1" fill="hold"/><p:tgtEl><p:spTgt spid="40"/></p:tgtEl></p:cBhvr></p:cmd></p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn></p:seq>{beside}</p:childTnLst></p:cTn></p:par></p:tnLst></p:timing>"#
        );
        Arc::make_mut(&mut deck.slides[0]).slide.timing =
            Some(Box::new(read_part(timing.as_bytes()).unwrap()));
        deck
    };
    let build = |deck: &Deck| {
        let registry = Registry::new(&PRESENTATION_COMPONENTS);
        let nodes = registry.deck_nodes(deck);
        let mut files = deck.assets.to_map();
        files.extend(nodes.files.clone());
        build_deck(&registry, &nodes.root, &files).map_err(|refused| format!("{refused:?}"))
    };
    deck_through_components(&playing_from("two", ""), "a command to a bookmark");
    for beside in ["", started] {
        let built = build(&playing_from("two", beside)).expect("the video has the bookmark");
        let timing = built.deck.slides[0].slide.timing.as_deref();
        assert!(timing.is_some(), "the timing is read from either form");
        let refused = build(&playing_from("Two", beside));
        let refused = refused.expect_err("PowerPoint repairs it");
        assert!(
            refused.contains("PartInvalid") && refused.contains("Two"),
            "{refused}"
        );
    }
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

/// Each slide's comments as `Comment` and comments-list children in their order: the
/// comments the component carries whole as `Comment`, the others in a list in their places.
fn comment_children(tree: &Node) -> Vec<Vec<String>> {
    fn slides<'a>(node: &'a Node, out: &mut Vec<&'a Node>) {
        if node.component == "Slide" {
            out.push(node);
            return;
        }
        for c in &node.children {
            if let Child::Node(n) = c {
                slides(n, out);
            }
        }
    }
    let mut found = Vec::new();
    slides(tree, &mut found);
    found
        .into_iter()
        .map(|slide| {
            slide
                .children
                .iter()
                .filter_map(|c| match c {
                    Child::Node(n) if n.component.contains("Comment") => Some(n.component.clone()),
                    _ => None,
                })
                .collect()
        })
        .collect()
}

/// A deck of one slide whose comments are written with `Comment`, each stating its GUID,
/// author, initials and time.
fn commented_deck() -> Deck {
    let reply = |id: &str, author: &str, text: &str| {
        object([
            ("id", id.into()),
            ("author", author.into()),
            ("initials", "SY".into()),
            ("created", "2026-10-02T10:00:00.000Z".into()),
            ("text", text.into()),
        ])
    };
    let comment = |n: u32, author: &str| {
        Node::new("Comment")
            .prop(
                "id",
                format!("{{2A6C1F0E-9B3D-4E57-8C21-0F4D6B9A7E{n:02}}}")
                    .as_str()
                    .into(),
            )
            .prop("author", author.into())
            .prop("initials", "JW".into())
            .prop("created", "2026-10-01T09:00:00.000Z".into())
    };
    let slide = Node::new("Slide")
        .keyed("s")
        .prop("layout", "l".into())
        .child(
            comment(1, "김지원")
                .prop(
                    "replies",
                    Prop::List(vec![reply(
                        "{0B7E4D2C-61A9-4F38-9E05-C3D8A1F62B01}",
                        "박서연",
                        "확인했습니다",
                    )]),
                )
                .child(Node::new("P").child("첫 문단"))
                .child(Node::new("P").child("둘째 문단")),
        )
        .child(
            comment(2, "김지원")
                .prop(
                    "pos",
                    object([("x", "0.0882in".into()), ("y", "1cm".into())]),
                )
                .child(
                    Node::new("P").child(Node::new("R").prop("lang", "ko-KR".into()).child("언어")),
                ),
        )
        .child(
            comment(3, "김지원")
                .prop("status", "resolved".into())
                .child("해결"),
        )
        .child(
            comment(4, "김지원")
                .prop("status", "active".into())
                .child("다시 열기"),
        )
        .child(comment(5, "김지원").child("슬라이드 밖 표지"))
        .child(comment(6, "김지원").child("알 수 없는 상태"))
        .child(comment(7, "김지원").child("요소 표지"))
        .child(
            comment(8, "김지원")
                .prop(
                    "replies",
                    Prop::List(vec![
                        reply("{0B7E4D2C-61A9-4F38-9E05-C3D8A1F62B02}", "박서연", ""),
                        reply(
                            "{0B7E4D2C-61A9-4F38-9E05-C3D8A1F62B03}",
                            "박서연",
                            "줄\n바꿈",
                        ),
                    ]),
                )
                .child("빈 답글"),
        )
        .child(
            comment(9, "김지원")
                .prop(
                    "replies",
                    Prop::List(vec![reply(
                        "{0B7E4D2C-61A9-4F38-9E05-C3D8A1F62B04}",
                        "박서연",
                        "서식",
                    )]),
                )
                .child("서식 있는 답글"),
        )
        .child(comment(10, "이도윤").child("같은 이름의 작성자 둘"))
        .child(comment(11, "김지원").child("마지막"));
    let root = Node::new("Presentation")
        .child(
            Node::new("Master")
                .prop("id", "m".into())
                .child(common::theme())
                .child(Node::new("Layout").prop("id", "l".into())),
        )
        .child(slide);
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    build_deck(&registry, &root, &Files::default())
        .expect("the deck builds")
        .deck
}

#[test]
fn a_comment_the_component_carries_prints_as_comment_and_the_others_stay_in_the_list() {
    // The deck as a package reads it back: every comment anchored on its slide.
    let written =
        typeslides_pptx::write(&typeslides_pptx::assemble(&commented_deck()).unwrap()).unwrap();
    let mut deck = typeslides_pptx::disassemble(&typeslides_pptx::read(&written).unwrap())
        .unwrap()
        .deck;
    // The authors as PowerPoint lists them, each with the account it names.
    for a in &mut deck.authors {
        a.user_id = Some(format!("{}::user", a.name.as_deref().unwrap_or_default()));
        a.provider_id = Some("AD".into());
    }
    let twin = p188::Author {
        id: Some("{5F2B8C41-0D7E-4A93-B6C5-1E8F2A7D3C90}".into()),
        ..deck
            .authors
            .iter()
            .find(|a| a.name.as_deref() == Some("이도윤"))
            .expect("the author is listed")
            .clone()
    };
    deck.authors.push(twin);
    let cms = &mut Arc::make_mut(&mut deck.slides[0]).comments;
    let anchor = cms[0]
        .choice
        .clone()
        .expect("the slide anchors its comments");
    let p188::CommentChoiceChoice::SldMkLst(mut other) = anchor else {
        panic!("{anchor:?}")
    };
    other.sld_mk.as_mut().expect("a slide moniker").sld_id = Some(300);
    cms[4].choice = Some(p188::CommentChoiceChoice::SldMkLst(other));
    cms[5].status = Some(p188::CommentStatus::Unknown("pending".into()));
    cms[6].choice = Some(p188::CommentChoiceChoice::DeMkLst(Box::<
        oac::DrawingElementMonikerList,
    >::default()));
    let lang = cms[1].tx_body.clone();
    cms[8]
        .reply_lst
        .as_mut()
        .expect("the replies are written")
        .reply[0]
        .tx_body = lang;
    cms[3].complete = Some(50000);

    let (tree, built) = deck_through_components(&deck, "commented");
    assert_eq!(built.authors, deck.authors);
    assert_eq!(
        comment_children(&tree)[0],
        // c1-c3 carried; c4 (part-way complete), c5 (another slide's moniker), c6 (unknown
        // status) and c7 (element moniker) raw; c8 carried; c9 (formatted reply) and c10 (an
        // author two list entries share) raw; c11 carried.
        [
            "Comment",
            "Comment",
            "Comment",
            "P188CommentList",
            "Comment",
            "P188CommentList",
            "Comment",
        ]
    );
}

#[test]
fn a_deck_powerpoint_saved_prints_its_carriable_comments_as_comment() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../testing/corpus/decks/powerpoint/comments-modern.pptx");
    let (read, tree, built) = through_components(&path);
    assert_eq!(built.authors, read.authors);
    // The comment anchored on the subtitle shape stays in its list.
    assert_eq!(
        comment_children(&tree),
        [
            vec!["Comment", "Comment", "Comment"],
            vec!["P188CommentList", "Comment"],
        ]
    );
}
