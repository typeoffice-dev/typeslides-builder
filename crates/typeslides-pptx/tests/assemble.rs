//! A deck built from the typed parts of a corpus deck is written as a package whose parts
//! read back as the same parts, whose lists point at the right parts, and whose bytes are
//! the same every time.

#[path = "../../typeslides-model/tests/typecore/mod.rs"]
mod typecore;

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use typecore_model::ids::id32;
use typecore_package::DrawingRoot;
use typeslides_model::deck::{Deck, Layout, Master, Slide};
use typeslides_model::schema::{p, p14};
use typeslides_pptx::{Content, Package, Root, assemble, read, write};

const DECK: &str = "../../testing/corpus/decks/generated/latin-bullets.pptx";

fn typed(package: &Package) -> BTreeMap<String, Root> {
    package
        .parts
        .iter()
        .filter_map(|part| match &part.content {
            Content::Typed { root, .. } => Some((part.name.clone(), root.clone())),
            _ => None,
        })
        .collect()
}

/// The relationship targets of a part, by ID, resolved to part names.
fn targets(package: &Package, part: &str) -> BTreeMap<String, String> {
    let (dir, file) = part.rsplit_once('/').unwrap_or(("", part));
    let rels = format!("{dir}/_rels/{file}.rels");
    let Some(Content::Xml(xml)) = package
        .parts
        .iter()
        .find(|p| p.name == rels)
        .map(|p| &p.content)
    else {
        panic!("no relationships for {part}");
    };
    let xml = String::from_utf8(xml.clone()).unwrap();
    let mut out = BTreeMap::new();
    for rel in xml.split("<Relationship ").skip(1) {
        let attr = |name: &str| {
            rel.split(&format!("{name}=\""))
                .nth(1)
                .unwrap()
                .split('"')
                .next()
                .unwrap()
                .to_string()
        };
        let mut path: Vec<&str> = dir.split('/').filter(|s| !s.is_empty()).collect();
        let target = attr("Target");
        for seg in target.split('/') {
            if seg == ".." {
                path.pop();
            } else {
                path.push(seg);
            }
        }
        out.insert(attr("Id"), path.join("/"));
    }
    out
}

fn deck_from(original: &BTreeMap<String, Root>) -> Deck {
    let Some(Root::Presentation(presentation)) = original.get("ppt/presentation.xml") else {
        panic!()
    };
    let Some(Root::SlideMaster(master)) = original.get("ppt/slideMasters/slideMaster1.xml") else {
        panic!()
    };
    let Some(Root::SlideLayout(layout)) = original.get("ppt/slideLayouts/slideLayout1.xml") else {
        panic!()
    };
    let Some(Root::Drawing(DrawingRoot::Theme(theme))) = original.get("ppt/theme/theme1.xml")
    else {
        panic!()
    };
    let mut presentation = (**presentation).clone();
    presentation.sld_master_id_lst = None;
    presentation.sld_id_lst = None;
    let mut master = (**master).clone();
    master.sld_layout_id_lst = None;
    let slides = ["ppt/slides/slide1.xml", "ppt/slides/slide2.xml"]
        .iter()
        .enumerate()
        .map(|(i, name)| {
            let Some(Root::Slide(slide)) = original.get(*name) else {
                panic!()
            };
            Slide::shared(Slide {
                key: format!("s{i}"),
                layout: "only".into(),
                slide: (**slide).clone(),
                ..Default::default()
            })
        })
        .collect();
    Deck {
        presentation,
        masters: vec![Master {
            key: "m".into(),
            master,
            theme: (**theme).clone(),
            layouts: vec![Layout {
                key: "only".into(),
                layout: (**layout).clone(),
                ..Default::default()
            }],
            ..Default::default()
        }],
        slides,
        ..Default::default()
    }
}

#[test]
fn an_assembled_deck_reads_back_as_its_parts() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(DECK);
    let original = read(&std::fs::read(path).unwrap()).unwrap();
    assert!(original.findings.is_empty(), "{:?}", original.findings);
    let original = typed(&original);
    let deck = deck_from(&original);

    let bytes = write(&assemble(&deck).unwrap()).unwrap();
    // Left for the Open XML SDK validator and PowerPoint.
    std::fs::write(
        Path::new(env!("CARGO_TARGET_TMPDIR")).join("assembled.pptx"),
        &bytes,
    )
    .unwrap();
    assert_eq!(
        bytes,
        write(&assemble(&deck).unwrap()).unwrap(),
        "the same deck gives the same bytes"
    );
    let back = read(&bytes).unwrap();
    assert!(back.findings.is_empty(), "{:?}", back.findings);
    let parts = typed(&back);

    // Slides, layout, master and theme come back as they went in; a slide with no
    // creation ID gains one made from its key.
    for (i, slide) in deck.slides.iter().enumerate() {
        let Some(Root::Slide(s)) = parts.get(&format!("ppt/slides/slide{}.xml", i + 1)) else {
            panic!()
        };
        let mut expected = slide.slide.clone();
        expected
            .c_sld
            .get_or_insert_with(Default::default)
            .ext_lst
            .get_or_insert_with(Default::default)
            .ext
            .push(p::CommonSlideDataExtension {
                uri: Some("{BB962C8B-B14F-4D97-AF65-F5344CB8AC3E}".into()),
                creation_id: Some(Box::new(p14::RandomId {
                    val: Some(i64::from(id32(&format!("slide:{}", slide.key)))),
                    ..Default::default()
                })),
                ..Default::default()
            });
        assert_eq!(**s, expected);
    }
    let Some(Root::Drawing(DrawingRoot::Theme(theme))) = parts.get("ppt/theme/theme1.xml") else {
        panic!()
    };
    assert_eq!(**theme, deck.masters[0].theme);

    // Every list entry points at the part it names.
    let Some(Root::Presentation(presentation)) = parts.get("ppt/presentation.xml") else {
        panic!()
    };
    let rels = targets(&back, "ppt/presentation.xml");
    let masters = &presentation
        .sld_master_id_lst
        .as_ref()
        .unwrap()
        .sld_master_id;
    assert_eq!(
        rels[masters[0].r_id.as_ref().unwrap()],
        "ppt/slideMasters/slideMaster1.xml"
    );
    let slides = &presentation.sld_id_lst.as_ref().unwrap().sld_id;
    assert_eq!(slides.len(), 2);
    assert_eq!(
        rels[slides[1].r_id.as_ref().unwrap()],
        "ppt/slides/slide2.xml"
    );
    let ids: Vec<i64> = slides.iter().map(|s| s.id.unwrap()).collect();
    assert_eq!(ids, [256, 257]);
    let Some(Root::SlideMaster(master)) = parts.get("ppt/slideMasters/slideMaster1.xml") else {
        panic!()
    };
    let layouts = &master.sld_layout_id_lst.as_ref().unwrap().sld_layout_id;
    let master_rels = targets(&back, "ppt/slideMasters/slideMaster1.xml");
    assert_eq!(
        master_rels[layouts[0].r_id.as_ref().unwrap()],
        "ppt/slideLayouts/slideLayout1.xml"
    );
    assert!(master_rels.values().any(|t| t == "ppt/theme/theme1.xml"));
    assert_eq!(masters[0].id.unwrap(), 2_147_483_648);
    assert_eq!(layouts[0].id.unwrap(), 2_147_483_649);
    let slide_rels = targets(&back, "ppt/slides/slide2.xml");
    assert_eq!(
        slide_rels.values().collect::<Vec<_>>(),
        ["ppt/slideLayouts/slideLayout1.xml"]
    );

    // The content types name every part.
    let Some(Content::Xml(types)) = back
        .parts
        .iter()
        .find(|p| p.name == "[Content_Types].xml")
        .map(|p| &p.content)
    else {
        panic!()
    };
    let types = String::from_utf8(types.clone()).unwrap();
    for name in parts.keys() {
        assert!(
            types.contains(&format!("PartName=\"/{name}\"")),
            "{name} has no content type"
        );
    }
}

#[test]
fn a_slide_naming_an_unknown_layout_is_refused() {
    let mut deck = Deck::default();
    deck.masters.push(Master::default());
    deck.slides.push(Slide::shared(Slide {
        key: "a".into(),
        layout: "missing".into(),
        ..Default::default()
    }));
    assert_eq!(
        assemble(&deck).unwrap_err(),
        typeslides_pptx::AssembleError::UnknownLayout {
            slide: "a".into(),
            layout: "missing".into()
        }
    );
}

/// The deck with its first slide's first rectangle made an `upArrow` stating `adjusts`.
fn with_up_arrow(adjusts: &str) -> Deck {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(DECK);
    let mut deck = deck_from(&typed(&read(&std::fs::read(path).unwrap()).unwrap()));
    let xml = Root::Slide(Box::new(deck.slides[0].slide.clone())).write();
    let rect = r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>"#;
    assert!(xml.contains(rect));
    let xml = xml.replacen(
        rect,
        &format!(r#"<a:prstGeom prst="upArrow"><a:avLst>{adjusts}</a:avLst></a:prstGeom>"#),
        1,
    );
    Arc::make_mut(&mut deck.slides[0]).slide =
        typecore_ooxml::read_fragment(xml.as_bytes()).unwrap();
    deck
}

#[test]
fn a_deck_stating_part_of_a_presets_adjusts_is_refused() {
    // Built as a model, not from components: assembling is where every path meets.
    let adj1 = r#"<a:gd name="adj1" fmla="val 50000"/>"#;
    let adj2 = r#"<a:gd name="adj2" fmla="val 50000"/>"#;
    assert_eq!(
        assemble(&with_up_arrow(adj1)).unwrap_err(),
        typeslides_pptx::AssembleError::RefusedAdjusts {
            part: "ppt/slides/slide1.xml".into(),
            preset: "upArrow".into(),
            stated: vec!["adj1".into()],
            takes: vec!["adj1".into(), "adj2".into()],
        }
    );
    assert!(matches!(
        assemble(&with_up_arrow(&format!("{adj2}{adj1}"))),
        Err(typeslides_pptx::AssembleError::RefusedAdjusts { .. })
    ));
    assert!(assemble(&with_up_arrow(&format!("{adj1}{adj2}"))).is_ok());
    assert!(assemble(&with_up_arrow("")).is_ok());
}

/// The deck with its first slide's first rectangle carrying the click hyperlink `link`.
fn with_link(link: &str) -> Deck {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(DECK);
    let mut deck = deck_from(&typed(&read(&std::fs::read(path).unwrap()).unwrap()));
    let xml = Root::Slide(Box::new(deck.slides[0].slide.clone())).write();
    let at = xml.find("<p:cNvPr ").expect("a shape");
    let end = at + xml[at..].find("/>").expect("an empty cNvPr");
    let xml = format!("{}>{link}</p:cNvPr>{}", &xml[..end], &xml[end + 2..]);
    Arc::make_mut(&mut deck.slides[0]).slide =
        typecore_ooxml::read_fragment(xml.as_bytes()).unwrap();
    deck
}

#[test]
fn a_slide_jump_no_relationship_names_is_refused() {
    // PowerPoint asks to repair a deck holding one (testing/powerpoint-probes/show-links).
    let r = r#"xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships""#;
    let unlinked = format!(r#"<a:hlinkClick {r} r:id="" action="ppaction://hlinksldjump?num=2"/>"#);
    assert_eq!(
        assemble(&with_link(&unlinked)).unwrap_err(),
        typeslides_pptx::AssembleError::UnlinkedSlideJump {
            part: "ppt/slides/slide1.xml".into(),
            element: "a:hlinkClick",
            action: "ppaction://hlinksldjump?num=2".into(),
        }
    );
    let next =
        format!(r#"<a:hlinkClick {r} r:id="" action="ppaction://hlinkshowjump?jump=nextslide"/>"#);
    assert!(assemble(&with_link(&next)).is_ok());
}

#[test]
fn constants_match_the_sdk_part_descriptions() {
    let parts = typecore::testing("schemas/open-xml-sdk/parts");
    for (file, rel, ty) in [
        (
            "SlidePart",
            typeslides_pptx::rel::SLIDE,
            Some(typeslides_pptx::content_type::SLIDE),
        ),
        (
            "SlideMasterPart",
            typeslides_pptx::rel::SLIDE_MASTER,
            Some(typeslides_pptx::content_type::SLIDE_MASTER),
        ),
        (
            "SlideLayoutPart",
            typeslides_pptx::rel::SLIDE_LAYOUT,
            Some(typeslides_pptx::content_type::SLIDE_LAYOUT),
        ),
        (
            "ThemePart",
            typeslides_pptx::rel::THEME,
            Some(typeslides_pptx::content_type::THEME),
        ),
        (
            "ThemeOverridePart",
            typeslides_pptx::rel::THEME_OVERRIDE,
            Some(typeslides_pptx::content_type::THEME_OVERRIDE),
        ),
        (
            "NotesSlidePart",
            typeslides_pptx::rel::NOTES_SLIDE,
            Some(typeslides_pptx::content_type::NOTES_SLIDE),
        ),
        (
            "NotesMasterPart",
            typeslides_pptx::rel::NOTES_MASTER,
            Some(typeslides_pptx::content_type::NOTES_MASTER),
        ),
        (
            "PresentationPart",
            typeslides_pptx::rel::OFFICE_DOCUMENT,
            None,
        ),
        ("ImagePart", typeslides_pptx::rel::IMAGE, None),
        (
            "ChartPart",
            typeslides_pptx::rel::CHART,
            Some(typeslides_pptx::content_type::CHART),
        ),
        (
            "ExtendedChartPart",
            typeslides_pptx::rel::CHART_EX,
            Some(typeslides_pptx::content_type::CHART_EX),
        ),
        (
            "ChartStylePart",
            typeslides_pptx::rel::CHART_STYLE,
            Some(typeslides_pptx::content_type::CHART_STYLE),
        ),
        (
            "ChartColorStylePart",
            typeslides_pptx::rel::CHART_COLOR_STYLE,
            Some(typeslides_pptx::content_type::CHART_COLOR_STYLE),
        ),
        (
            "DiagramDataPart",
            typeslides_pptx::rel::DIAGRAM_DATA,
            Some(typeslides_pptx::content_type::DIAGRAM_DATA),
        ),
        (
            "DiagramLayoutDefinitionPart",
            typeslides_pptx::rel::DIAGRAM_LAYOUT,
            Some(typeslides_pptx::content_type::DIAGRAM_LAYOUT),
        ),
        (
            "DiagramStylePart",
            typeslides_pptx::rel::DIAGRAM_STYLE,
            Some(typeslides_pptx::content_type::DIAGRAM_STYLE),
        ),
        (
            "DiagramColorsPart",
            typeslides_pptx::rel::DIAGRAM_COLORS,
            Some(typeslides_pptx::content_type::DIAGRAM_COLORS),
        ),
        (
            "UserDefinedTagsPart",
            typeslides_pptx::rel::TAGS,
            Some(typeslides_pptx::content_type::TAGS),
        ),
        ("EmbeddedPackagePart", typeslides_pptx::rel::PACKAGE, None),
        ("EmbeddedObjectPart", typeslides_pptx::rel::OLE_OBJECT, None),
        ("FontPart", typeslides_pptx::rel::FONT, None),
        (
            "Model3DReferenceRelationshipPart",
            typeslides_pptx::rel::MODEL_3D,
            None,
        ),
    ] {
        let json = std::fs::read_to_string(parts.join(format!("{file}.json"))).unwrap();
        assert!(
            json.contains(&format!("\"RelationshipType\": \"{rel}\"")),
            "{file} relationship type"
        );
        if let Some(ty) = ty {
            // The descriptions escape `+` as `\u002B`.
            let escaped = ty.replace('+', "\\u002B");
            assert!(
                json.contains(&format!("\"ContentType\": \"{escaped}\"")),
                "{file} content type"
            );
        }
    }
}
