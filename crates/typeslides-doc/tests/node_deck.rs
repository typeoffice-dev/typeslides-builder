//! A component tree becomes a deck, the deck a package, and the package reads back with
//! nothing found, the same bytes every time, valid for the Open XML SDK validator and
//! PowerPoint (the package is left in the test's temporary directory for both).

use std::collections::BTreeMap;
use std::io::{Cursor, Read};
use std::path::Path;

use crate::common;

use common::{frame, list, n, placeholder, theme};
use typecore_doc::Files;
use typecore_model::parts::ThemeOverride;
use typecore_registry::{Child, Node, Prop, object};
use typeslides_doc::{export_pptx, import_pptx};
use typeslides_model::deck::Notes;
use typeslides_pptx::{Content, assemble, read, write};
use typeslides_registry::PRESENTATION_COMPONENTS;
use typeslides_registry::{Registry, build_deck};
use zip::ZipArchive;

fn deck() -> Node {
    let master = Node::new("Master")
        .prop("id", "corporate".into())
        .prop(
            "txStyles",
            object([(
                "titleStyle",
                object([(
                    "lvl1pPr",
                    object([("defRPr", object([("sz", "40pt".into())]))]),
                )]),
            )]),
        )
        .child(theme())
        .child(
            Node::new("Shape")
                .keyed("title")
                .prop("nvSpPr", placeholder("title", None))
                .prop("spPr", frame("1.27cm", "0.76cm", "31.33cm", "3.18cm")),
        )
        .child(
            Node::new("Shape")
                .keyed("body")
                .prop("nvSpPr", placeholder("body", Some(1.0)))
                .prop("spPr", frame("1.27cm", "4.45cm", "31.33cm", "12.6cm")),
        )
        .child(
            Node::new("Layout")
                .prop("id", "title-content".into())
                .prop("type", "obj".into())
                .prop("cSld", object([("name", "제목 및 내용".into())]))
                .child(
                    Node::new("Shape")
                        .keyed("title")
                        .prop("nvSpPr", placeholder("title", None)),
                )
                .child(
                    Node::new("Shape")
                        .keyed("body")
                        .prop("nvSpPr", placeholder("body", Some(1.0))),
                ),
        );
    let results = Node::new("Slide")
        .keyed("results")
        .prop("layout", "title-content".into())
        .child(
            Node::new("Shape")
                .keyed("title")
                .prop("nvSpPr", placeholder("title", None))
                .child(Node::new("P").child("분기 실적")),
        )
        .child(
            Node::new("Shape")
                .keyed("body")
                .prop("nvSpPr", placeholder("body", Some(1.0)))
                .child(
                    Node::new("P")
                        .child("매출 ")
                        .child(
                            Node::new("R")
                                .prop("rPr", object([("b", Prop::Bool(true))]))
                                .child("12%"),
                        )
                        .child(" 증가"),
                )
                .child(
                    Node::new("P")
                        .prop("pPr", object([("lvl", n(1.0))]))
                        .child("신규 고객 수 증가"),
                ),
        )
        .child(Node::new("Notes").child(Node::new("P").child("전년 대비 수치를 먼저 말한다.")));
    let cover = Node::new("Slide")
        .keyed("cover")
        .prop("layout", "title-content".into())
        .child(
            Node::new("Shape")
                .keyed("title")
                .prop("nvSpPr", placeholder("title", None))
                .child(Node::new("P").child("SlideGlance 2")),
        );
    Node::new("Presentation")
        .prop(
            "sldSz",
            object([("cx", "33.867cm".into()), ("cy", "19.05cm".into())]),
        )
        .child(master)
        .child(
            Node::new("Section")
                .prop("name", "개요".into())
                .child(cover),
        )
        .child(
            Node::new("Section")
                .prop("name", "실적".into())
                .child(results),
        )
}

#[test]
fn a_component_tree_becomes_a_package_that_reads_back_clean() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let deck = match build_deck(&registry, &deck(), &Files::default()).map(|b| b.deck) {
        Ok(d) => d,
        Err(findings) => panic!(
            "{}",
            findings
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("\n")
        ),
    };
    assert_eq!(deck.slides.len(), 2);
    assert_eq!(deck.sections.len(), 2);
    assert!(deck.notes_master.is_some(), "notes bring a notes master");

    let package = assemble(&deck).unwrap();
    let bytes = write(&package).unwrap();
    assert_eq!(bytes, write(&assemble(&deck).unwrap()).unwrap());
    std::fs::write(
        Path::new(env!("CARGO_TARGET_TMPDIR")).join("node-deck.pptx"),
        &bytes,
    )
    .unwrap();

    let back = read(&bytes).unwrap();
    assert!(back.findings.is_empty(), "{:?}", back.findings);
    for part in &back.parts {
        if let Content::Typed { root, .. } = &part.content {
            assert!(root.opaque_fragments().is_empty(), "{}", part.name);
            assert!(root.undeclared_attributes().is_empty(), "{}", part.name);
        }
    }

    // The bold run, the slide size in EMU and the title size in hundredths of a point.
    let slide = back
        .parts
        .iter()
        .find(|p| p.name == "ppt/slides/slide2.xml")
        .unwrap();
    let Content::Typed { root, .. } = &slide.content else {
        panic!()
    };
    let xml = root.write();
    // Text keeps its place among the runs written between it.
    assert!(
        xml.contains(r#"<a:p><a:r><a:t>매출 </a:t></a:r><a:r><a:rPr b="1"/><a:t>12%</a:t></a:r><a:r><a:t> 증가</a:t></a:r></a:p>"#),
        "{xml}"
    );
    let pres = back
        .parts
        .iter()
        .find(|p| p.name == "ppt/presentation.xml")
        .unwrap();
    let Content::Typed { root, .. } = &pres.content else {
        panic!()
    };
    assert!(
        root.write()
            .contains(r#"<p:sldSz cx="12192120" cy="6858000"/>"#),
        "{}",
        root.write()
    );
}

#[test]
fn a_prop_the_type_does_not_have_is_reported_where_it_was_written() {
    let mut tree = deck();
    let Child::Node(master) = &mut tree.children[0] else {
        panic!()
    };
    master.props.insert("colour".into(), "red".into());
    let findings = build_deck(
        &Registry::new(&PRESENTATION_COMPONENTS),
        &tree,
        &Files::default(),
    )
    .unwrap_err();
    assert!(
        findings
            .iter()
            .any(|f| f.message.contains("no prop \"colour\"")),
        "{findings:?}"
    );
}

#[test]
fn a_unit_on_a_plain_integer_is_refused_rather_than_converted() {
    // `a:rPr@kern` counts hundredths of a point with no unit form, so "12pt" is not a
    // value it can hold.
    let mut tree = deck();
    let Child::Node(section) = &mut tree.children[2] else {
        panic!()
    };
    let Child::Node(results) = &mut section.children[0] else {
        panic!()
    };
    let Child::Node(body) = &mut results.children[1] else {
        panic!()
    };
    let Child::Node(paragraph) = &mut body.children[0] else {
        panic!()
    };
    let Child::Node(run) = &mut paragraph.children[1] else {
        panic!()
    };
    run.props.insert(
        "rPr".into(),
        object([("b", Prop::Bool(true)), ("kern", "12pt".into())]),
    );
    let findings = build_deck(
        &Registry::new(&PRESENTATION_COMPONENTS),
        &tree,
        &Files::default(),
    )
    .unwrap_err();
    assert!(
        findings
            .iter()
            .any(|f| f.message.contains("@kern=\"12pt\"")),
        "{findings:?}"
    );
}

/// A slide timing whose one click sets `target` visible.
fn appear(target: &str) -> Prop {
    let set = object([
        (
            "cBhvr",
            object([
                (
                    "cTn",
                    object([("id", n(3.0)), ("dur", n(1.0)), ("fill", "hold".into())]),
                ),
                (
                    "tgtEl",
                    object([("spTgt", object([("spid", target.into())]))]),
                ),
                (
                    "attrNameLst",
                    object([("attrName", list(vec!["style.visibility".into()]))]),
                ),
            ]),
        ),
        (
            "to",
            object([("strVal", object([("val", "visible".into())]))]),
        ),
    ]);
    let root = object([
        ("id", n(1.0)),
        ("dur", "indefinite".into()),
        ("restart", "never".into()),
        ("nodeType", "tmRoot".into()),
        ("childTnLst", object([("set", list(vec![set]))])),
    ]);
    object([("tnLst", object([("par", object([("cTn", root)]))]))])
}

fn with_timing(timing: Prop) -> Node {
    let mut tree = deck();
    let Child::Node(section) = &mut tree.children[2] else {
        panic!()
    };
    let Child::Node(results) = &mut section.children[0] else {
        panic!()
    };
    results.props.insert("timing".into(), timing);
    tree
}

#[test]
fn an_animation_names_its_target_by_the_shape_key() {
    let deck = build_deck(
        &Registry::new(&PRESENTATION_COMPONENTS),
        &with_timing(appear("body")),
        &Files::default(),
    )
    .unwrap()
    .deck;
    let xml = typecore_ooxml::write_fragment(&deck.slides[1].slide, "p:sld");
    // The body is the second shape after the tree's own ID.
    let body_id = xml
        .split(r#"<p:cNvPr id=""#)
        .nth(3)
        .unwrap()
        .split('"')
        .next()
        .unwrap();
    assert!(
        xml.contains(&format!(r#"<p:spTgt spid="{body_id}"/>"#)),
        "{xml}"
    );

    let findings = build_deck(
        &Registry::new(&PRESENTATION_COMPONENTS),
        &with_timing(appear("nowhere")),
        &Files::default(),
    )
    .unwrap_err();
    assert!(
        findings.iter().any(|f| f.message.contains("\"nowhere\"")),
        "{findings:?}"
    );
}

#[test]
fn a_comment_custom_show_or_tag_list_that_cannot_be_written_is_refused() {
    let mut tree = deck();
    tree.props.insert(
        "tags".into(),
        object([("owner", "finance".into()), ("OWNER", "sales".into())]),
    );
    tree.children.push(Child::from(
        Node::new("CustomShow")
            .prop("name", "요약".into())
            .prop("slides", list(vec!["cover".into(), "missing".into()])),
    ));
    let Child::Node(section) = &mut tree.children[2] else {
        panic!()
    };
    let Child::Node(results) = &mut section.children[0] else {
        panic!()
    };
    results.children.push(Child::from(
        Node::new("Comment")
            .prop("author", "김지원".into())
            .child("작성 시각이 없는 메모"),
    ));
    let findings = build_deck(
        &Registry::new(&PRESENTATION_COMPONENTS),
        &tree,
        &Files::default(),
    )
    .unwrap_err();
    let messages: Vec<&str> = findings.iter().map(|f| f.message.as_str()).collect();
    for expected in [
        "differs from it only in case",
        "no slide has the key String(\"missing\")",
        "a Comment needs created",
    ] {
        assert!(
            messages.iter().any(|m| m.contains(expected)),
            "{expected} not in {messages:?}"
        );
    }
}

#[test]
fn a_comment_written_with_an_empty_reply_list_keeps_the_list_and_a_resolved_one_is_complete() {
    let mut tree = deck();
    let Child::Node(section) = &mut tree.children[2] else {
        panic!()
    };
    let Child::Node(results) = &mut section.children[0] else {
        panic!()
    };
    let comment = |key: &str| {
        Node::new("Comment")
            .keyed(key)
            .prop("author", "김지원".into())
            .prop("created", "2026-10-01T09:00:00.000".into())
            .child("메모")
    };
    results.children.push(Child::from(
        comment("emptied").prop("replies", list(Vec::new())),
    ));
    results.children.push(Child::from(comment("plain")));
    results.children.push(Child::from(
        comment("resolved").prop("status", "resolved".into()),
    ));
    let built = build_deck(
        &Registry::new(&PRESENTATION_COMPONENTS),
        &tree,
        &Files::default(),
    )
    .expect("the deck builds");
    let slide = built
        .deck
        .slides
        .iter()
        .find(|s| !s.comments.is_empty())
        .expect("a slide holds the comments");
    let lists: Vec<Option<usize>> = slide
        .comments
        .iter()
        .map(|c| c.reply_lst.as_ref().map(|l| l.reply.len()))
        .collect();
    assert_eq!(lists, [Some(0), None, None]);
    let complete: Vec<Option<i64>> = slide.comments.iter().map(|c| c.complete).collect();
    assert_eq!(
        complete,
        [None, None, Some(100_000)],
        "a resolved thread is complete"
    );
}

#[test]
fn a_comment_and_a_reply_keep_the_guid_they_state() {
    let mut tree = deck();
    let Child::Node(section) = &mut tree.children[2] else {
        panic!()
    };
    let Child::Node(results) = &mut section.children[0] else {
        panic!()
    };
    let kept = "{2A6C1F0E-9B3D-4E57-8C21-0F4D6B9A7E13}";
    let reply = |id: Option<&str>| {
        let Prop::Object(mut fields) = object([
            ("author", "박서연".into()),
            ("created", "2026-10-02T10:00:00.000".into()),
            ("text", "확인했습니다".into()),
        ]) else {
            unreachable!()
        };
        if let Some(id) = id {
            fields.insert("id".into(), id.into());
        }
        Prop::Object(fields)
    };
    results.children.push(Child::from(
        Node::new("Comment")
            .keyed("stated")
            .prop("id", kept.into())
            .prop("author", "김지원".into())
            .prop("created", "2026-10-01T09:00:00.000".into())
            .prop(
                "replies",
                list(vec![
                    reply(Some("{0B7E4D2C-61A9-4F38-9E05-C3D8A1F62B47}")),
                    reply(None),
                    reply(None),
                ]),
            )
            .child("메모"),
    ));
    let built = build_deck(
        &Registry::new(&PRESENTATION_COMPONENTS),
        &tree,
        &Files::default(),
    )
    .expect("the deck builds");
    let comment = built
        .deck
        .slides
        .iter()
        .flat_map(|s| s.comments.iter())
        .next()
        .expect("the comment is written");
    assert_eq!(comment.id.as_deref(), Some(kept));
    let ids: Vec<&str> = comment
        .reply_lst
        .as_ref()
        .expect("the replies are written")
        .reply
        .iter()
        .map(|r| r.id.as_deref().expect("every reply has a GUID"))
        .collect();
    assert_eq!(ids[0], "{0B7E4D2C-61A9-4F38-9E05-C3D8A1F62B47}");
    for made in &ids[1..] {
        assert!(made.starts_with('{') && made.len() == 38, "{made}");
    }
    assert_ne!(ids[1], ids[2]);

    let Child::Node(section) = &mut tree.children[2] else {
        panic!()
    };
    let Child::Node(results) = &mut section.children[0] else {
        panic!()
    };
    results.children.push(Child::from(
        Node::new("Comment")
            .prop("author", "김지원".into())
            .prop("created", "2026-10-01T09:00:00.000".into())
            .prop("replies", list(vec![reply(Some("not-a-guid"))]))
            .child("메모"),
    ));
    let findings = build_deck(
        &Registry::new(&PRESENTATION_COMPONENTS),
        &tree,
        &Files::default(),
    )
    .unwrap_err();
    assert!(
        findings
            .iter()
            .any(|f| f.message.contains("id is a braced GUID") && f.message.contains("not-a-guid")),
        "{findings:?}"
    );
}

#[test]
fn an_embedded_font_lands_in_the_fonts_folder() {
    let mut tree = deck();
    tree.props.insert(
        "embeddedFontLst".into(),
        object([(
            "embeddedFont",
            list(vec![object([
                ("font", object([("typeface", "Brand Sans".into())])),
                ("regular", object([("rId", "fonts/brand.fntdata".into())])),
            ])]),
        )]),
    );
    let bytes = b"font bytes the package carries unchanged".to_vec();
    let files: Files = [("fonts/brand.fntdata".to_string(), bytes.clone())]
        .into_iter()
        .collect();
    let deck = build_deck(&Registry::new(&PRESENTATION_COMPONENTS), &tree, &files)
        .map(|b| b.deck)
        .unwrap_or_else(|f| panic!("{f:?}"));
    let package = assemble(&deck).unwrap();
    let part = |name: &str| {
        package
            .parts
            .iter()
            .find(|p| p.name == name)
            .unwrap_or_else(|| panic!("{name} missing"))
    };
    assert_eq!(
        part("ppt/fonts/brand.fntdata").content,
        Content::Binary(bytes)
    );
    let Content::Xml(rels) = &part("ppt/_rels/presentation.xml.rels").content else {
        panic!()
    };
    let rels = String::from_utf8_lossy(rels);
    assert!(
        rels.contains(r#"relationships/font" Target="fonts/brand.fntdata""#),
        "{rels}"
    );
    let Content::Xml(types) = &part("[Content_Types].xml").content else {
        panic!()
    };
    assert!(
        String::from_utf8_lossy(types)
            .contains(r#"<Default Extension="fntdata" ContentType="application/x-fontdata"/>"#)
    );
}

/// A deck listing embedded faces states `embedTrueTypeFonts`, which PowerPoint 16.114 needs
/// to draw them (TypeCORE's `testing/powerpoint-probes/undrawn-parts`, `font-attrs-*`), unless its
/// author set it.
#[test]
fn a_deck_listing_embedded_faces_states_embed_true_type_fonts() {
    let built = |flag: Option<bool>| {
        let mut tree = deck();
        tree.props.insert(
            "embeddedFontLst".into(),
            object([(
                "embeddedFont",
                list(vec![object([
                    ("font", object([("typeface", "Brand Sans".into())])),
                    ("regular", object([("rId", "fonts/brand.fntdata".into())])),
                ])]),
            )]),
        );
        if let Some(flag) = flag {
            tree.props
                .insert("embedTrueTypeFonts".into(), Prop::Bool(flag));
        }
        let files: Files = [("fonts/brand.fntdata".to_string(), b"font".to_vec())]
            .into_iter()
            .collect();
        build_deck(&Registry::new(&PRESENTATION_COMPONENTS), &tree, &files)
            .map(|b| b.deck.presentation.embed_true_type_fonts)
            .unwrap_or_else(|f| panic!("{f:?}"))
    };
    assert_eq!(built(None), Some(true));
    assert_eq!(built(Some(false)), Some(false));
    let none = build_deck(
        &Registry::new(&PRESENTATION_COMPONENTS),
        &deck(),
        &Files::new(),
    )
    .unwrap_or_else(|f| panic!("{f:?}"));
    assert_eq!(none.deck.presentation.embed_true_type_fonts, None);
}

/// An imported deck keeps what it read: a PowerPoint deck listing faces without
/// `embedTrueTypeFonts` drew them as substitutes, and still states no such attribute after
/// it is imported, printed as TSX and built again.
#[test]
fn an_imported_deck_keeps_embed_true_type_fonts_absent_through_a_round_trip() {
    let mut tree = deck();
    tree.props.insert(
        "embeddedFontLst".into(),
        object([(
            "embeddedFont",
            list(vec![object([
                ("font", object([("typeface", "Brand Sans".into())])),
                ("regular", object([("rId", "fonts/brand.fntdata".into())])),
            ])]),
        )]),
    );
    let files: Files = [("fonts/brand.fntdata".to_string(), b"font".to_vec())]
        .into_iter()
        .collect();
    let mut built = build_deck(&Registry::new(&PRESENTATION_COMPONENTS), &tree, &files)
        .unwrap_or_else(|f| panic!("{f:?}"));
    // The deck as PowerPoint may write it: the faces listed, the attribute left out.
    built.deck.presentation.embed_true_type_fonts = None;
    let package = assemble(&built.deck).unwrap();
    let source = write(&package).unwrap();
    let presentation = |bytes: &[u8]| {
        let mut zip = ZipArchive::new(Cursor::new(bytes)).unwrap();
        let mut xml = String::new();
        zip.by_name("ppt/presentation.xml")
            .unwrap()
            .read_to_string(&mut xml)
            .unwrap();
        xml
    };
    assert!(!presentation(&source).contains("embedTrueTypeFonts"));
    let imported = import_pptx(&source).unwrap();
    let exported = export_pptx(&imported.files, "deck.tsx", None).unwrap();
    let xml = presentation(&exported);
    assert!(xml.contains("embeddedFontLst"), "{xml}");
    assert!(!xml.contains("embedTrueTypeFonts"), "{xml}");
}

/// A `ThemeOverride` child of a layout, a slide or a notes page becomes its theme override, and
/// the deck's component tree writes it back as that child.
#[test]
fn a_theme_override_child_becomes_the_parts_override_and_prints_back() {
    let fonts = object([
        ("name", "o".into()),
        ("majorFont", common::font("Impact")),
        ("minorFont", common::font("Georgia")),
    ]);
    let theme_override = || Node::new("ThemeOverride").prop("fontScheme", fonts.clone());
    // Every slide, notes page and layout, wherever the tree holds it, takes the override.
    fn add(node: &mut Node, child: &Node) {
        for c in &mut node.children {
            if let Child::Node(n) = c {
                add(n, child);
            }
        }
        if matches!(node.component.as_str(), "Slide" | "Notes" | "Layout") {
            node.children.insert(0, Child::from(child.clone()));
        }
    }
    let mut tree = deck();
    add(&mut tree, &theme_override());
    let built = build_deck(
        &Registry::new(&PRESENTATION_COMPONENTS),
        &tree,
        &BTreeMap::new(),
    )
    .unwrap_or_else(|f| panic!("{f:?}"));
    let major = |o: &Option<ThemeOverride>| {
        o.as_ref()
            .and_then(|o| o.styles.font_scheme.as_deref())
            .and_then(|f| f.major_font.as_deref())
            .and_then(|f| f.latin.as_deref())
            .and_then(|l| l.typeface.clone())
    };
    assert_eq!(
        major(&built.deck.slides[0].theme_override).as_deref(),
        Some("Impact")
    );
    assert_eq!(
        major(&built.deck.masters[0].layouts[0].theme_override).as_deref(),
        Some("Impact")
    );
    let printed = Registry::new(&PRESENTATION_COMPONENTS).deck_nodes(&built.deck);
    assert!(printed.problems.is_empty(), "{:?}", printed.problems);
    let count = |node: &Node| -> usize {
        fn walk(node: &Node, n: &mut usize) {
            if node.component == "ThemeOverride" {
                *n += 1;
            }
            for c in &node.children {
                if let Child::Node(c) = c {
                    walk(c, n);
                }
            }
        }
        let mut n = 0;
        walk(node, &mut n);
        n
    };
    let notes: Vec<&Notes> = built.deck.slides.iter().flat_map(|s| &s.notes).collect();
    for page in &notes {
        assert_eq!(major(&page.theme_override).as_deref(), Some("Impact"));
    }
    // Two slides, the notes page of one of them and one layout.
    assert_eq!(notes.len(), 1);
    assert_eq!(count(&printed.root), 4);
}
