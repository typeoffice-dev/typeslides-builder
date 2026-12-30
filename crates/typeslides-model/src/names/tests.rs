use typecore_ooxml::Value;

use super::*;

fn nv(id: i64, name: Option<&str>) -> Option<Box<a::NonVisualDrawingProps>> {
    Some(Box::new(a::NonVisualDrawingProps {
        id: Some(id),
        name: name.map(str::to_string),
        ..Default::default()
    }))
}

fn preset(prst: &str) -> Option<Box<a::ShapeProperties>> {
    Some(Box::new(a::ShapeProperties {
        choice: Some(a::ShapePropertiesChoiceChoice::PrstGeom(Box::new(
            a::PresetGeometry2D {
                prst: a::ShapeType::parse(prst).ok(),
                ..Default::default()
            },
        ))),
        ..Default::default()
    }))
}

fn shape(
    id: i64,
    name: Option<&str>,
    sp_pr: Option<Box<a::ShapeProperties>>,
) -> p::GroupShapeChoiceChoice {
    p::GroupShapeChoiceChoice::Sp(Box::new(p::Shape {
        nv_sp_pr: Some(Box::new(p::ShapeNonVisual {
            c_nv_pr: nv(id, name),
            ..Default::default()
        })),
        sp_pr,
        ..Default::default()
    }))
}

fn placeholder(
    id: i64,
    type_: Option<p::PlaceholderType>,
    vertical: bool,
) -> p::GroupShapeChoiceChoice {
    p::GroupShapeChoiceChoice::Sp(Box::new(p::Shape {
        nv_sp_pr: Some(Box::new(p::ShapeNonVisual {
            c_nv_pr: nv(id, Some("")),
            nv_pr: Some(Box::new(p::ApplicationNonVisualDrawingProps {
                ph: Some(Box::new(p::Placeholder {
                    type_,
                    orient: vertical.then_some(p::Direction::Vert),
                    ..Default::default()
                })),
                ..Default::default()
            })),
            ..Default::default()
        })),
        ..Default::default()
    }))
}

fn text_box(id: i64) -> p::GroupShapeChoiceChoice {
    p::GroupShapeChoiceChoice::Sp(Box::new(p::Shape {
        nv_sp_pr: Some(Box::new(p::ShapeNonVisual {
            c_nv_pr: nv(id, None),
            c_nv_sp_pr: Some(Box::new(a::NonVisualDrawingShapeProps {
                tx_box: Some(true),
                ..Default::default()
            })),
            ..Default::default()
        })),
        sp_pr: preset("rect"),
        ..Default::default()
    }))
}

fn connector(id: i64, prst: &str, arrow: bool) -> p::GroupShapeChoiceChoice {
    let mut sp_pr = preset(prst);
    if arrow && let Some(sp_pr) = sp_pr.as_deref_mut() {
        sp_pr.ln = Some(Box::new(a::LineProperties {
            tail_end: Some(Box::new(a::LineEndProperties {
                type_: Some(a::LineEndType::Triangle),
                ..Default::default()
            })),
            ..Default::default()
        }));
    }
    p::GroupShapeChoiceChoice::CxnSp(Box::new(p::Connector {
        nv_cxn_sp_pr: Some(Box::new(p::ConnectorNonVisual {
            c_nv_pr: nv(id, Some("")),
            ..Default::default()
        })),
        sp_pr,
        ..Default::default()
    }))
}

fn frame(id: i64, uri: &str) -> p::GroupShapeChoiceChoice {
    p::GroupShapeChoiceChoice::GraphicFrame(Box::new(p::GraphicalObjectFrame {
        nv_graphic_frame_pr: Some(Box::new(p::GraphicalObjectFrameNonVisual {
            c_nv_pr: nv(id, Some("")),
            ..Default::default()
        })),
        graphic: Some(Box::new(a::GraphicalObject {
            graphic_data: Some(Box::new(a::GraphicalObjectData {
                uri: Some(uri.to_string()),
                ..Default::default()
            })),
            ..Default::default()
        })),
        ..Default::default()
    }))
}

fn named(child: &p::GroupShapeChoiceChoice, language: Language) -> String {
    DefaultName::of(child)
        .map(|n| n.text(language))
        .unwrap_or_default()
}

/// Every word is a resource in every language, the languages hold the same keys, and every
/// `shape-` key names a preset geometry of `ST_ShapeType`.
#[test]
fn every_word_has_text_in_every_language() {
    let english = CATALOG.keys(Language::English);
    assert!(english.len() > 150);
    for language in Language::ALL {
        let keys = CATALOG.keys(language);
        assert_eq!(keys, english, "{}", language.tag());
        for key in &keys {
            assert!(
                CATALOG.text(language, key).is_some_and(|t| !t.is_empty()),
                "{} has no word {key}",
                language.tag()
            );
        }
    }
    for key in &english {
        if let Some(token) = key.strip_prefix(PRESET_PREFIX) {
            assert!(a::ShapeType::from_token(token).is_some(), "{key}");
        }
    }
}

/// Every word an element can be given is a resource: each kind, each placeholder type in both
/// orientations, each preset geometry (a preset without a word of its own takes the shape's).
#[test]
fn every_kind_of_element_is_given_a_word_that_exists() {
    let mut children = vec![
        text_box(2),
        frame(3, graphic_data::TABLE),
        frame(4, graphic_data::CHART),
        frame(5, graphic_data::EXTENDED_CHART),
        frame(6, graphic_data::DIAGRAM),
        frame(
            7,
            "http://schemas.openxmlformats.org/presentationml/2006/ole",
        ),
        shape(8, None, None),
        p::GroupShapeChoiceChoice::GrpSp(Box::new(p::GroupShape {
            nv_grp_sp_pr: Some(Box::new(p::GroupShapeNonVisual {
                c_nv_pr: nv(9, None),
                ..Default::default()
            })),
            ..Default::default()
        })),
    ];
    for token in p::PlaceholderType::BINDING.tokens {
        children.push(placeholder(
            10,
            p::PlaceholderType::parse(token).ok(),
            false,
        ));
        children.push(placeholder(10, p::PlaceholderType::parse(token).ok(), true));
    }
    for token in a::ShapeType::BINDING.tokens {
        children.push(shape(11, None, preset(token)));
        children.push(connector(12, token, false));
        children.push(connector(12, token, true));
    }
    for child in &children {
        let name = DefaultName::of(child).expect("an id");
        for language in Language::ALL {
            assert!(
                CATALOG.text(language, &name.key()).is_some(),
                "{} has no word {}",
                language.tag(),
                name.key()
            );
        }
    }
}

/// PowerPoint 16.114 in Korean, measured: an element is named by its kind and its id less one.
#[test]
fn an_element_is_named_by_its_kind_and_its_id_less_one() {
    let ko = Language::Korean;
    assert_eq!(
        named(&shape(1693219804, Some(""), preset("rect")), ko),
        "직사각형 1693219803"
    );
    assert_eq!(named(&shape(5, None, preset("ellipse")), ko), "타원 4");
    assert_eq!(
        named(&placeholder(2, Some(p::PlaceholderType::Title), false), ko),
        "제목 1"
    );
    assert_eq!(
        named(
            &placeholder(2, Some(p::PlaceholderType::CtrTitle), false),
            ko
        ),
        "제목 1"
    );
    assert_eq!(
        named(
            &placeholder(3, Some(p::PlaceholderType::SubTitle), false),
            ko
        ),
        "부제목 2"
    );
    assert_eq!(named(&placeholder(3, None, false), ko), "내용 개체 틀 2");
    assert_eq!(
        named(&placeholder(3, Some(p::PlaceholderType::Body), true), ko),
        "세로 텍스트 개체 틀 2"
    );
    assert_eq!(
        named(&placeholder(3, Some(p::PlaceholderType::Title), true), ko),
        "세로 제목 2"
    );
    assert_eq!(named(&text_box(4), ko), "TextBox 3");
    assert_eq!(
        named(&connector(6, "straightConnector1", true), ko),
        "직선 화살표 연결선 5"
    );
    assert_eq!(named(&frame(7, graphic_data::TABLE), ko), "표 6");
    assert_eq!(named(&frame(7, graphic_data::DIAGRAM), ko), "다이어그램 6");
    let en = Language::English;
    assert_eq!(
        named(&placeholder(4, Some(p::PlaceholderType::Body), false), en),
        "Text Placeholder 3"
    );
    assert_eq!(named(&text_box(4), en), "TextBox 3");
    assert_eq!(
        named(&shape(4, None, preset("roundRect")), en),
        "Rectangle: Rounded Corners 3"
    );
    assert_eq!(
        named(&connector(4, "straightConnector1", false), en),
        "Straight Connector 3"
    );
    assert_eq!(named(&frame(4, graphic_data::CHART), en), "Chart 3");
}

/// The gallery's tile names are the words of the presets.
#[test]
fn a_preset_is_named_as_the_gallery_names_its_tile() {
    assert_eq!(preset_name("rect", Language::Korean), Some("직사각형"));
    assert_eq!(preset_name("ellipse", Language::English), Some("Oval"));
    assert_eq!(preset_name("funnel", Language::English), None);
}

/// Only an element without a name is named, the members of a group included, and the tree's
/// own group props are left unnamed.
#[test]
fn naming_gives_a_name_only_to_an_element_without_one() {
    let mut tree = p::GroupShape {
        nv_grp_sp_pr: Some(Box::new(p::GroupShapeNonVisual {
            c_nv_pr: nv(1, Some("")),
            ..Default::default()
        })),
        choice: vec![
            shape(2, Some(""), preset("rect")),
            shape(3, Some("Mine"), preset("rect")),
            p::GroupShapeChoiceChoice::GrpSp(Box::new(p::GroupShape {
                nv_grp_sp_pr: Some(Box::new(p::GroupShapeNonVisual {
                    c_nv_pr: nv(4, None),
                    ..Default::default()
                })),
                choice: vec![shape(5, None, preset("ellipse"))],
                ..Default::default()
            })),
        ],
        ..Default::default()
    };
    name_unnamed(&mut tree, Language::English);
    let names: Vec<String> = tree
        .choice
        .iter()
        .map(|c| c_nv_pr(c).and_then(|n| n.name.clone()).unwrap_or_default())
        .collect();
    assert_eq!(names, ["Rectangle 1", "Mine", "Group 3"]);
    let p::GroupShapeChoiceChoice::GrpSp(group) = &tree.choice[2] else {
        panic!("a group");
    };
    assert_eq!(
        c_nv_pr(&group.choice[0]).and_then(|n| n.name.as_deref()),
        Some("Oval 4")
    );
    assert_eq!(
        tree.nv_grp_sp_pr
            .as_deref()
            .and_then(|n| n.c_nv_pr.as_deref())
            .and_then(|n| n.name.as_deref()),
        Some("")
    );
}

#[test]
fn the_body_of_the_notes_master_is_named_by_the_notes() {
    let mut tree = p::GroupShape {
        choice: vec![
            placeholder(2, Some(p::PlaceholderType::Hdr), false),
            placeholder(5, Some(p::PlaceholderType::Body), false),
        ],
        ..Default::default()
    };
    let named = |tree: &p::GroupShape| -> Vec<String> {
        tree.choice
            .iter()
            .filter_map(|c| c_nv_pr(c).and_then(|n| n.name.clone()))
            .collect()
    };
    let mut slide = tree.clone();
    name_unnamed(&mut slide, Language::Korean);
    assert_eq!(named(&slide), ["머리글 개체 틀 1", "텍스트 개체 틀 4"]);
    name_unnamed_on_notes_master(&mut tree, Language::Korean);
    assert_eq!(
        named(&tree),
        ["머리글 개체 틀 1", "슬라이드 노트 개체 틀 4"]
    );
}

/// A name PowerPoint gave leaves with the presentation it was given in, whichever language it is
/// in; a connector drawn with an arrow keeps that word without its arrow, which a deck read whole
/// keeps as written. A name somebody wrote stays.
#[test]
fn a_copied_element_leaves_the_name_it_was_given() {
    let mut drawn = connector(6, "straightConnector1", false);
    if let Some(nv) = c_nv_pr_mut(&mut drawn) {
        nv.name = Some("직선 화살표 연결선 5".to_owned());
    }
    let mut tree = p::GroupShape {
        choice: vec![
            shape(4, Some("Rectangle 3"), preset("rect")),
            shape(5, Some("직사각형 3"), preset("rect")),
            drawn,
        ],
        ..Default::default()
    };
    let names = |tree: &p::GroupShape| -> Vec<Option<String>> {
        let named = |c| c_nv_pr(c).and_then(|n| n.name.clone());
        tree.choice.iter().map(named).collect()
    };
    let kept = |name: &str| Some(name.to_owned());
    unname_defaults(&mut tree, Language::Korean);
    let (rectangle, connector) = (kept("직사각형 3"), kept("직선 화살표 연결선 5"));
    assert_eq!(names(&tree), [None, rectangle.clone(), connector]);
    unname_copied(&mut tree);
    assert_eq!(names(&tree), [None, rectangle, None]);
}

/// An element inserted into a tree takes a name of its own and moves no other element's name:
/// a name depends only on the element it names.
#[test]
fn an_insert_renames_nothing_else() {
    let tree = |children: Vec<p::GroupShapeChoiceChoice>| p::GroupShape {
        choice: children,
        ..Default::default()
    };
    let mut before = tree(vec![shape(7, None, preset("rect")), text_box(3)]);
    name_unnamed(&mut before, Language::Korean);
    let mut after = tree(vec![
        shape(9, None, preset("ellipse")),
        shape(7, None, preset("rect")),
        text_box(3),
    ]);
    name_unnamed(&mut after, Language::Korean);
    let names = |t: &p::GroupShape| -> Vec<String> {
        t.choice
            .iter()
            .filter_map(|c| c_nv_pr(c).and_then(|n| n.name.clone()))
            .collect()
    };
    assert_eq!(names(&before), ["직사각형 6", "TextBox 2"]);
    assert_eq!(names(&after), ["타원 8", "직사각형 6", "TextBox 2"]);
}

/// The deck's language is the one its default text style declares; English when it declares
/// none or one without words.
#[test]
fn the_deck_language_is_the_language_of_its_default_text() {
    let mut deck = Deck::default();
    assert_eq!(deck_language(&deck), Language::English);
    let with = |lang: &str| {
        Some(Box::new(a::TextListStyle {
            def_p_pr: Some(Box::new(a::TextParagraphProperties {
                def_r_pr: Some(Box::new(a::TextCharacterProperties {
                    lang: Some(lang.to_string()),
                    ..Default::default()
                })),
                ..Default::default()
            })),
            ..Default::default()
        }))
    };
    deck.presentation.default_text_style = with("ko-KR");
    assert_eq!(deck_language(&deck), Language::Korean);
    deck.presentation.default_text_style = with("fr-FR");
    assert_eq!(deck_language(&deck), Language::English);
}

/// A deck that declares no language takes the one given; one that declares its own keeps it.
#[test]
fn a_language_is_declared_only_where_the_deck_declares_none() {
    let mut deck = Deck::default();
    assert!(declare_language(&mut deck, "ko-KR"));
    assert_eq!(deck_language(&deck), Language::Korean);
    assert!(!declare_language(&mut deck, "en-US"));
    assert_eq!(deck_language(&deck), Language::Korean);
}

/// A default text style that is stated is the whole style: one written to declare a language
/// holds the built-in levels, and one the deck states already takes the language alone.
#[test]
fn a_language_is_declared_without_changing_the_plain_text() {
    let mut unstated = Deck::default();
    assert!(declare_language(&mut unstated, "ko-KR"));
    let mut style = unstated.presentation.default_text_style.unwrap();
    assert!(style.def_p_pr.take().is_some());
    assert_eq!(*style, *default_text());

    let mut stated = Deck::default();
    stated.presentation.default_text_style = Some(Box::default());
    assert!(declare_language(&mut stated, "ko-KR"));
    let mut style = stated.presentation.default_text_style.unwrap();
    assert!(style.def_p_pr.take().is_some());
    assert_eq!(*style, a::TextListStyle::default());
}

/// A reader takes out a name that is the element's default name in the deck's language or in
/// English, and keeps any other: a renamed element, and a default name in a language that is
/// neither.
#[test]
fn a_default_name_is_taken_out_and_any_other_kept() {
    let tree = |children: Vec<p::GroupShapeChoiceChoice>| p::GroupShape {
        choice: children,
        ..Default::default()
    };
    let mut korean = tree(vec![
        shape(4, Some("직사각형 3"), preset("rect")),
        shape(5, Some("Rectangle 4"), preset("rect")),
        shape(6, Some("Rectangle 4"), preset("rect")),
        shape(7, Some("매출 카드"), preset("rect")),
    ]);
    unname_defaults(&mut korean, Language::Korean);
    let names = |t: &p::GroupShape| -> Vec<Option<String>> {
        t.choice
            .iter()
            .map(|c| c_nv_pr(c).and_then(|n| n.name.clone()))
            .collect()
    };
    // Its own number only: 「Rectangle 4」 is the default of id 5, not of id 6.
    assert_eq!(
        names(&korean),
        [
            None,
            None,
            Some("Rectangle 4".into()),
            Some("매출 카드".into())
        ]
    );
    let mut english = tree(vec![shape(4, Some("직사각형 3"), preset("rect"))]);
    unname_defaults(&mut english, Language::English);
    assert_eq!(names(&english), [Some("직사각형 3".into())]);
    // What a reader took out, the writer gives back.
    name_unnamed(&mut korean, Language::Korean);
    assert_eq!(
        names(&korean)[..2],
        [Some("직사각형 3".into()), Some("직사각형 4".into())]
    );
}

#[test]
fn an_element_is_called_by_its_kind_without_its_number() {
    let kind = |child: &p::GroupShapeChoiceChoice, language| {
        DefaultName::of(child).map(|name| name.kind(language))
    };
    let picture = p::GroupShapeChoiceChoice::Pic(Box::new(p::Picture {
        nv_pic_pr: Some(Box::new(p::PictureNonVisual {
            c_nv_pr: nv(4, Some("로고")),
            ..Default::default()
        })),
        ..Default::default()
    }));
    assert_eq!(kind(&picture, Language::Korean), Some("그림"));
    assert_eq!(kind(&picture, Language::English), Some("Picture"));
    let rect = shape(5, None, preset("rect"));
    assert_eq!(kind(&rect, Language::Korean), Some("직사각형"));
}
