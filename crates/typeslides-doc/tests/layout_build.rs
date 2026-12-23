//! A built deck laid out: frames written into the parts, groups, autofit, overflow,
//! pictures in proportion, masters before slides.

use crate::common;

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use typeslides_doc::DeckError;

use common::{app_fonts, lay_out_in_app_fonts, placeholder, theme};
use typecore_doc::Built;
use typecore_doc::DocError;
use typecore_font::{AppFonts, DirectorySource, FontFace, stacked_cell_of};
use typecore_model::schema::a;
use typecore_registry::{Child, Node, Prop, object};
use typeslides_doc::{DeckModel, LayoutFailure, PartInfo, lay_out};
use typeslides_model::schema::p;
use typeslides_registry::PRESENTATION_COMPONENTS;
use typeslides_registry::layout::PartRef;
use typeslides_registry::{Registry, build_deck};

const SLIDE_W: i64 = 12_192_000;

fn presentation(master: Node, slide: Node) -> Node {
    Node::new("Presentation").child(master).child(slide)
}

fn master() -> Node {
    Node::new("Master")
        .prop("id", "m".into())
        .child(theme())
        .child(Node::new("Layout").prop("id", "l".into()))
}

fn slide() -> Node {
    Node::new("Slide").prop("layout", "l".into())
}

fn text(key: &str, words: &str) -> Node {
    Node::new("Shape")
        .keyed(key)
        .child(Node::new("P").child(Child::Text(words.into())))
}

fn laid(root: &Node, files: &BTreeMap<String, Vec<u8>>) -> Built {
    let built = build_deck(&Registry::new(&PRESENTATION_COMPONENTS), root, files)
        .unwrap_or_else(|f| panic!("{f:?}"));
    lay_out(built, files, None).unwrap_or_else(|e| panic!("{e}"))
}

fn entries(built: &Built) -> &[p::GroupShapeChoiceChoice] {
    let deck_model = DeckModel::of(built);
    &deck_model.deck.slides[0]
        .slide
        .c_sld
        .as_deref()
        .unwrap()
        .sp_tree
        .as_deref()
        .unwrap()
        .choice
}

fn xfrm(entry: &p::GroupShapeChoiceChoice) -> (i64, i64, i64, i64) {
    let x = match entry {
        p::GroupShapeChoiceChoice::Sp(s) => s.sp_pr.as_deref().unwrap().xfrm.as_deref().unwrap(),
        p::GroupShapeChoiceChoice::Pic(s) => s.sp_pr.as_deref().unwrap().xfrm.as_deref().unwrap(),
        other => panic!("{other:?} is not a shape or a picture"),
    };
    let off = x.off.as_deref().unwrap();
    let ext = x.ext.as_deref().unwrap();
    (
        off.x.unwrap().0,
        off.y.unwrap().0,
        ext.cx.unwrap().0,
        ext.cy.unwrap().0,
    )
}

/// `flex: 1`: growing from no basis, so the shares are equal whatever the words.
fn grow(node: Node) -> Node {
    node.prop("flexGrow", Prop::Number(1.0))
        .prop("flexBasis", Prop::Number(0.0))
}

/// A slide whose root holds its children at their own height. taffy's default is a flex
/// row that stretches them to the slide's.
fn top_held() -> Node {
    slide().prop("alignItems", "start".into())
}

#[test]
fn a_row_of_text_shapes_is_written_as_frames_that_share_the_slide() {
    let deck = presentation(
        master(),
        top_held().child(
            Node::new("Box")
                .prop("width", "100%".into())
                .child(grow(text("a", "First")))
                .child(grow(text("b", "Second"))),
        ),
    );
    let built = laid(&deck, &BTreeMap::new());
    let (ax, ay, aw, ah) = xfrm(&entries(&built)[0]);
    let (bx, _, bw, _) = xfrm(&entries(&built)[1]);
    assert_eq!((ax, ay), (0, 0));
    assert!(
        (aw - bw).abs() <= 1 && (aw + bw - SLIDE_W).abs() <= 1,
        "{aw} {bw}"
    );
    assert_eq!(bx, ax + aw);
    assert!(ah > 0, "a text shape is as tall as its words");
    let deck_model = DeckModel::of(&built);
    assert!(deck_model.layout.estimated);
    let info = &deck_model.layout.parts[0];
    assert_eq!(info.elements.len(), 2);
    assert_eq!(info.elements[0].lines, 1);
    assert_eq!(info.elements[0].overflow, 0);
}

#[test]
fn a_grouped_box_writes_its_group_as_the_bounding_box_in_slide_coordinates() {
    let deck = presentation(
        master(),
        top_held().child(
            Node::new("Box")
                .prop("group", Prop::Bool(true))
                .prop("display", "block".into())
                .prop("padding", "1cm".into())
                .prop("width", "10cm".into())
                .child(text("a", "Inside").prop("height", "2cm".into())),
        ),
    );
    let built = laid(&deck, &BTreeMap::new());
    let p::GroupShapeChoiceChoice::GrpSp(group) = &entries(&built)[0] else {
        panic!("the box is a group")
    };
    let x = group.grp_sp_pr.as_deref().unwrap().xfrm.as_deref().unwrap();
    let pair = |o: &a::Point2D| (o.x.unwrap().0, o.y.unwrap().0);
    let size = |e: &a::PositiveSize2D| (e.cx.unwrap().0, e.cy.unwrap().0);
    assert_eq!(
        pair(x.off.as_deref().unwrap()),
        pair(x.ch_off.as_deref().unwrap())
    );
    assert_eq!(
        size(x.ext.as_deref().unwrap()),
        size(x.ch_ext.as_deref().unwrap())
    );
    assert_eq!(size(x.ext.as_deref().unwrap()), (3_600_000, 1_440_000));
    let (cx, cy, cw, ch) = xfrm(&group.choice[0]);
    assert_eq!((cx, cy, cw, ch), (360_000, 360_000, 2_880_000, 720_000));
}

fn shrinking(words: &str) -> Node {
    let paragraph = object([("r", Prop::List(vec![object([("t", words.into())])]))]);
    Node::new("Shape")
        .keyed("t")
        .prop("width", "6cm".into())
        .prop("height", "2cm".into())
        .prop(
            "txBody",
            object([
                ("bodyPr", object([("normAutofit", Prop::Bool(true))])),
                ("p", Prop::List(vec![paragraph])),
            ]),
        )
}

#[test]
fn a_shrinking_shape_records_the_font_scale_its_frame_needs_and_none_at_a_ratio_of_one() {
    let long = "Words enough to need far more room than a small box of two centimetres has, many times over and over again";
    let built = laid(
        &presentation(master(), slide().child(shrinking(long))),
        &BTreeMap::new(),
    );
    let p::GroupShapeChoiceChoice::Sp(shape) = &entries(&built)[0] else {
        panic!()
    };
    let body_pr = shape
        .tx_body
        .as_deref()
        .unwrap()
        .body_pr
        .as_deref()
        .unwrap();
    let Some(a::TextBodyPropertiesChoiceChoice::NormAutofit(n)) = &body_pr.choice else {
        panic!("{body_pr:?}")
    };
    let scale = n.font_scale.unwrap().0;
    assert!(scale < 100_000, "{scale}");
    let deck_model = DeckModel::of(&built);
    assert_eq!(deck_model.layout.parts[0].elements[0].overflow, 0);

    let short = laid(
        &presentation(master(), slide().child(shrinking("Fits"))),
        &BTreeMap::new(),
    );
    let p::GroupShapeChoiceChoice::Sp(shape) = &entries(&short)[0] else {
        panic!()
    };
    let body_pr = shape
        .tx_body
        .as_deref()
        .unwrap()
        .body_pr
        .as_deref()
        .unwrap();
    // Text that fits keeps its a:normAutofit and writes no fontScale: a ratio of 1 is the
    // attribute's default.
    let Some(a::TextBodyPropertiesChoiceChoice::NormAutofit(n)) = &body_pr.choice else {
        panic!("{body_pr:?}")
    };
    assert_eq!(n.font_scale, None);
}

/// A shape resizing to its text takes the height PowerPoint's autofit gives it, its text's
/// need times `1 + 5/512` (`typecore_text::autofit`), wherever the row would stretch it.
#[test]
fn a_shape_that_resizes_to_its_text_is_as_tall_as_autofit_makes_it_where_the_row_would_stretch_it()
{
    let shape = |fit: bool| {
        let node = text("t", "Short").prop("width", "6cm".into());
        if fit {
            node.prop("body", object([("spAutoFit", Prop::Bool(true))]))
        } else {
            node
        }
    };
    let height = |slide: Node, fit: bool| {
        let built = laid(
            &presentation(master(), slide.child(shape(fit))),
            &BTreeMap::new(),
        );
        xfrm(&entries(&built)[0]).3
    };
    let stretched = height(slide(), false);
    let own = height(top_held(), false);
    let fitted = height(slide(), true);
    assert!(stretched > own, "{stretched} {own}");
    let autofit = (own as f64 * (1.0 + 5.0 / 512.0)).round() as i64;
    assert_eq!(fitted, autofit, "{fitted} {own}");
}

#[test]
fn a_group_holds_a_member_that_resizes_past_its_box() {
    let tall = "Words enough to need several lines in a box this narrow, and more again";
    let deck = presentation(
        master(),
        top_held().child(
            Node::new("Box")
                .prop("group", Prop::Bool(true))
                .prop("display", "block".into())
                .prop("width", "3cm".into())
                .child(
                    text("t", tall)
                        .prop("height", "1cm".into())
                        .prop("body", object([("spAutoFit", Prop::Bool(true))])),
                ),
        ),
    );
    let built = laid(&deck, &BTreeMap::new());
    let p::GroupShapeChoiceChoice::GrpSp(group) = &entries(&built)[0] else {
        panic!("the box is a group")
    };
    let x = group.grp_sp_pr.as_deref().unwrap().xfrm.as_deref().unwrap();
    let ext = x.ext.as_deref().unwrap();
    let (_, member_y, _, member_h) = xfrm(&group.choice[0]);
    let off = x.off.as_deref().unwrap();
    assert!(
        member_h > 360_000,
        "the member grew to its text: {member_h}"
    );
    assert!(
        off.y.unwrap().0 + ext.cy.unwrap().0 >= member_y + member_h,
        "the group holds its member"
    );
}

#[test]
fn text_taller_than_a_fixed_frame_is_reported_as_overflow() {
    let deck = presentation(
        master(),
        slide().child(
            text(
                "t",
                "Words enough to wrap onto several lines inside a narrow frame",
            )
            .prop("width", "3cm".into())
            .prop("height", "0.5cm".into()),
        ),
    );
    let built = laid(&deck, &BTreeMap::new());
    let deck_model = DeckModel::of(&built);
    let info = &deck_model.layout.parts[0].elements[0];
    assert!(info.lines > 1);
    assert!(info.overflow > 0);
}

fn png(w: u32, h: u32) -> Vec<u8> {
    let mut bytes = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
    bytes.extend(w.to_be_bytes());
    bytes.extend(h.to_be_bytes());
    bytes
}

#[test]
fn a_picture_keeps_its_files_proportions() {
    let mut files = BTreeMap::new();
    files.insert("media/wide.png".to_owned(), png(200, 100));
    let deck = presentation(
        master(),
        top_held().child(
            Node::new("Picture")
                .keyed("pic")
                .prop("src", "media/wide.png".into())
                .prop("width", "4cm".into()),
        ),
    );
    let built = laid(&deck, &files);
    let (_, _, w, h) = xfrm(&entries(&built)[0]);
    assert_eq!((w, h), (1_440_000, 720_000));
}

#[test]
fn a_master_is_laid_out_before_the_slide_that_inherits_from_it() {
    let master = Node::new("Master")
        .prop("id", "m".into())
        .child(theme())
        .child(
            Node::new("Shape")
                .keyed("title")
                .prop("nvSpPr", placeholder("title", None))
                .prop("position", "absolute".into())
                .prop("inset", "1cm auto auto 2cm".into())
                .prop("width", "20cm".into())
                .prop("height", "3cm".into()),
        )
        .child(Node::new("Layout").prop("id", "l".into()));
    let deck = presentation(
        master,
        slide().child(
            Node::new("Shape")
                .keyed("title")
                .prop("nvSpPr", placeholder("title", None))
                .child(Node::new("P").child(Child::Text("Inherits".into()))),
        ),
    );
    let built = laid(&deck, &BTreeMap::new());
    let deck_model = DeckModel::of(&built);
    let tree = deck_model.deck.masters[0]
        .master
        .c_sld
        .as_deref()
        .unwrap()
        .sp_tree
        .as_deref()
        .unwrap();
    assert_eq!(
        xfrm(&tree.choice[0]),
        (720_000, 360_000, 7_200_000, 1_080_000)
    );
    let scope = typeslides_model::resolve::Scope::slide(&deck_model.deck, 0).unwrap();
    let p::GroupShapeChoiceChoice::Sp(slide_title) = &entries(&built)[0] else {
        panic!()
    };
    let frame = scope
        .transform(typeslides_model::resolve::Placed::Shape(slide_title))
        .unwrap();
    assert_eq!(frame.value.off.as_deref().unwrap().x.unwrap().0, 720_000);
    assert_eq!(
        deck_model.layout.parts[0].part,
        typeslides_registry::layout::PartRef::Master(0)
    );
}

#[test]
fn overlapping_elements_are_reported_in_pairs() {
    let at = |key: &str, left: &str| {
        Node::new("Shape")
            .keyed(key)
            .prop("position", "absolute".into())
            .prop("inset", Prop::String(format!("1cm auto auto {left}")))
            .prop("width", "3cm".into())
            .prop("height", "3cm".into())
    };
    let deck = presentation(
        master(),
        slide()
            .child(at("a", "1cm"))
            .child(at("b", "2cm"))
            .child(at("c", "10cm")),
    );
    let built = laid(&deck, &BTreeMap::new());
    let deck_model = DeckModel::of(&built);
    let overlaps = &deck_model.layout.parts[0].overlaps;
    assert_eq!(overlaps.len(), 1);
    assert_eq!(
        (overlaps[0].0.key.as_deref(), overlaps[0].1.key.as_deref()),
        (Some("a"), Some("b"))
    );
}

/// With the app font set, text is measured in the faces it is drawn in, and the frame a
/// line is given holds it on one line when the deck is read back.
#[test]
fn text_is_measured_in_the_app_fonts_when_they_are_given() {
    let deck = presentation(
        master(),
        top_held().child(
            text("t", "Measured in Calibri, the theme's minor font")
                .prop("flexShrink", Prop::Number(0.0)),
        ),
    );
    let files = BTreeMap::new();
    let built = build_deck(&Registry::new(&PRESENTATION_COMPONENTS), &deck, &files).unwrap();
    let laid = lay_out(built.clone(), &files, Some(&app_fonts())).unwrap_or_else(|e| panic!("{e}"));
    assert!(!DeckModel::of(&laid).layout.estimated);
    let laid_model = DeckModel::of(&laid);
    let info = &laid_model.layout.parts[0].elements[0];
    assert_eq!((info.lines, info.overflow), (1, 0));
    let estimate = lay_out(built, &files, None).unwrap();
    let estimate_model = DeckModel::of(&estimate);
    assert_ne!(
        estimate_model.layout.parts[0].elements[0].frame.cx, info.frame.cx,
        "the faces and the estimate measure the words apart"
    );
}

/// A font set over a folder that is not there reads no face, and no run finds one. A layout
/// measured through it would be all failed lookups, so it is refused with the first file
/// that did not read.
#[test]
fn an_app_font_set_that_reads_no_face_is_refused_with_its_reason() {
    let dir = std::env::temp_dir().join("typeslides-no-such-font-folder");
    assert!(!dir.exists(), "{} exists", dir.display());
    let dead = Arc::new(AppFonts::new(DirectorySource::new(dir.clone())).expect("the lock reads"));
    let deck = presentation(master(), top_held().child(text("t", "Words")));
    let files = BTreeMap::new();
    let built = build_deck(&Registry::new(&PRESENTATION_COMPONENTS), &deck, &files).unwrap();
    let refused = lay_out(built, &files, Some(&dead)).err();
    let Some(DeckError::Layout(LayoutFailure::Layout(why))) =
        refused.as_ref().and_then(DocError::product::<DeckError>)
    else {
        panic!("the layout is refused");
    };
    assert!(why.contains("app font set reads no face"), "{why}");
    assert!(why.contains(&*dir.to_string_lossy()), "{why}");
}

fn sized_text(body_pr: Prop, geometry: Option<&str>, width: Option<&str>) -> Node {
    let paragraph = object([(
        "r",
        Prop::List(vec![object([(
            "t",
            "Words to measure, enough to wrap in a narrow box".into(),
        )])]),
    )]);
    let mut shape = Node::new("Shape")
        .keyed("t")
        .prop("flexShrink", Prop::Number(0.0))
        .prop(
            "txBody",
            object([("bodyPr", body_pr), ("p", Prop::List(vec![paragraph]))]),
        );
    if let Some(g) = geometry {
        shape = shape.prop("geometry", g.into());
    }
    if let Some(w) = width {
        shape = shape.prop("width", w.into());
    }
    shape
}

fn frame_of(shape: Node) -> typecore_layout::Frame {
    let built = laid(
        &presentation(master(), top_held().child(shape)),
        &BTreeMap::new(),
    );
    let deck_model = DeckModel::of(&built);
    deck_model.layout.parts[0].elements[0].frame
}

/// A text box's frame holds its words and its insets: the same words with no insets
/// take exactly the insets less room.
#[test]
fn a_text_frame_is_its_words_and_its_insets() {
    let none = object([
        ("lIns", Prop::Number(0.0)),
        ("tIns", Prop::Number(0.0)),
        ("rIns", Prop::Number(0.0)),
        ("bIns", Prop::Number(0.0)),
    ]);
    let bare = frame_of(sized_text(none, None, None));
    let inset = frame_of(sized_text(object([]), None, None));
    assert_eq!(inset.cx - bare.cx, 2 * 91_440);
    assert_eq!(inset.cy - bare.cy, 2 * 45_720);
}

/// A rounded rectangle's text rectangle narrows the column its words wrap in, so at the
/// same width it is taller than a plain rectangle.
#[test]
fn a_rounded_rectangle_wraps_its_words_inside_its_text_rectangle() {
    let rect = frame_of(sized_text(object([]), Some("rect"), Some("4cm")));
    let round = frame_of(sized_text(object([]), Some("roundRect"), Some("4cm")));
    assert_eq!(rect.cx, round.cx);
    assert!(round.cy > rect.cy, "{} {}", round.cy, rect.cy);
}

/// A placeholder wraps its words inside the text rectangle of the geometry it inherits
/// from its layout.
#[test]
fn a_placeholder_wraps_inside_the_geometry_it_inherits() {
    let with_layout_geometry = |geometry: &str| {
        let master = Node::new("Master")
            .prop("id", "m".into())
            .child(theme())
            .child(
                Node::new("Layout").prop("id", "l".into()).child(
                    Node::new("Shape")
                        .keyed("body")
                        .prop("nvSpPr", placeholder("body", Some(1.0)))
                        .prop("geometry", geometry.into()),
                ),
            );
        let slide = top_held().child(
            Node::new("Shape")
                .keyed("body")
                .prop("nvSpPr", placeholder("body", Some(1.0)))
                .prop("width", "4cm".into())
                .prop("flexShrink", Prop::Number(0.0))
                .child(Node::new("P").child(Child::Text(
                    "Words to measure, enough to wrap in a narrow box".into(),
                ))),
        );
        let built = laid(&presentation(master, slide), &BTreeMap::new());
        let deck_model = DeckModel::of(&built);
        deck_model.layout.parts.last().unwrap().elements[0].frame
    };
    let rect = with_layout_geometry("rect");
    let round = with_layout_geometry("roundRect");
    assert!(round.cy > rect.cy, "{} {}", round.cy, rect.cy);
}

/// The slide part of a laid-out deck.
fn slide_part(built: &Built) -> &PartInfo {
    let deck_model = DeckModel::of(built);
    deck_model
        .layout
        .parts
        .iter()
        .find(|part| part.part == PartRef::Slide(0))
        .expect("the slide is laid out")
}

/// A grid container reports its tracks in EMU from the slide's origin, keyed like its
/// elements: the slide root's two columns, and the columns of a grid `Box` inside it.
#[test]
fn every_grid_container_reports_its_tracks() {
    let inner = Node::new("Box")
        .keyed("inner")
        .prop("display", "grid".into())
        .prop("gridTemplateColumns", "1fr 1fr".into())
        .prop("width", "6cm".into())
        .child(text("a", "A"))
        .child(text("b", "B"));
    let deck = presentation(
        master(),
        top_held()
            .prop("display", "grid".into())
            .prop("gridTemplateColumns", "1fr 2fr".into())
            .child(inner)
            .child(text("c", "C")),
    );
    let built = build_deck(
        &Registry::new(&PRESENTATION_COMPONENTS),
        &deck,
        &BTreeMap::new(),
    )
    .unwrap_or_else(|f| panic!("{f:?}"));
    let root = built.layout.parts[0].root.key.clone();
    let laid = lay_out(built, &BTreeMap::new(), None).unwrap_or_else(|e| panic!("{e}"));
    let grids = &slide_part(&laid).grids;
    assert_eq!(grids.len(), 2, "{grids:?}");
    assert_eq!(
        grids[&root].columns,
        vec![(0, SLIDE_W / 3), (SLIDE_W / 3, SLIDE_W)]
    );
    let inner = grids
        .keys()
        .find(|key| key.key.as_deref() == Some("inner"))
        .expect("the grid box reports its own tracks");
    assert_eq!(
        grids[inner].columns,
        vec![(0, 1_080_000), (1_080_000, 2_160_000)]
    );
}

#[test]
fn a_part_with_no_grid_container_reports_no_tracks() {
    let deck = presentation(
        master(),
        top_held().child(Node::new("Box").child(text("a", "Words"))),
    );
    let built = laid(&deck, &BTreeMap::new());
    assert_eq!(slide_part(&built).elements.len(), 1, "the part is laid out");
    assert!(slide_part(&built).grids.is_empty());
}

/// The laid-out tree reaches the caller with the `Box`es in it: a drag in a row of five boxes
/// authored 5.25 cm wide in 24 cm finds its place among them, and the five, shrunk to 4 cm,
/// are listed as smaller than authored (the editor design's measured row, layout-ui.md
/// 「측정한 배치 동작」).
#[test]
fn the_laid_tree_holds_the_boxes_an_editor_drags_in() {
    let mut row = Node::new("Box")
        .keyed("row")
        .prop("width", "24cm".into())
        .prop("gap", "1cm".into());
    for key in ["a", "b", "c", "d", "e"] {
        row = row.child(text(key, "x").prop("width", "5.25cm".into()));
    }
    let built = laid(
        &presentation(master(), top_held().child(row)),
        &BTreeMap::new(),
    );
    let laid = &slide_part(&built).laid;
    let row = laid
        .nodes
        .keys()
        .find(|k| k.key.as_deref() == Some("row"))
        .expect("the row is in the tree")
        .clone();
    let frame = laid.frames[&row];
    assert_eq!(frame.cx, 24 * 360_000);
    let named = |k: &typecore_registry::layout::PlanKey| k.key.clone();
    // Between b's centre (7 cm) and c's (12 cm): before c.
    let place = laid
        .insertion(&row, frame.x + 9 * 360_000, frame.y + 10_000, None)
        .expect("a row has places");
    assert_eq!(place.index, 2);
    assert_eq!(place.before.as_ref().and_then(named).as_deref(), Some("c"));
    assert_eq!(laid.container_at(frame.x + 10, frame.y + 10, None), &row);
    let shrunk: Vec<_> = laid
        .shrunk()
        .iter()
        .map(|s| (named(&s.key), s.laid))
        .collect();
    assert_eq!(shrunk.len(), 5, "{shrunk:?}");
    assert!(shrunk.iter().all(|(_, w)| *w == 4 * 360_000), "{shrunk:?}");
}

/// A master whose body placeholder stands at 1in, 2in, 8in by 4in, and the slide layout
/// `layout`.
fn master_with_body(layout: Node) -> Node {
    Node::new("Master")
        .prop("id", "m".into())
        .child(theme())
        .child(
            Node::new("Shape")
                .keyed("body")
                .prop("nvSpPr", placeholder("body", Some(1.0)))
                .prop("spPr", common::frame("1in", "2in", "8in", "4in")),
        )
        .child(layout)
}

/// A slide on layout `l` whose one `Box` takes the body placeholder's frame, holding one
/// shape that fills it.
fn area_slide() -> Node {
    let area = object([(
        "placeholder",
        object([("type", "body".into()), ("idx", Prop::Number(1.0))]),
    )]);
    slide().child(
        Node::new("Box")
            .prop("area", area)
            .child(grow(text("a", "Inside"))),
    )
}

#[test]
fn a_box_with_an_area_lays_its_content_out_in_the_frame_its_placeholder_takes() {
    const IN: i64 = 914_400;
    // The layout states no body: the master's body frame.
    let deck = presentation(
        master_with_body(Node::new("Layout").prop("id", "l".into())),
        area_slide(),
    );
    let built = laid(&deck, &BTreeMap::new());
    assert_eq!(xfrm(&entries(&built)[0]), (IN, 2 * IN, 8 * IN, 4 * IN));
    // The layout's own body frame.
    let layout = Node::new("Layout").prop("id", "l".into()).child(
        Node::new("Shape")
            .keyed("body")
            .prop("nvSpPr", placeholder("body", Some(1.0)))
            .prop("spPr", common::frame("2in", "1in", "4in", "3in")),
    );
    let built = laid(
        &presentation(master_with_body(layout), area_slide()),
        &BTreeMap::new(),
    );
    assert_eq!(xfrm(&entries(&built)[0]), (2 * IN, IN, 4 * IN, 3 * IN));
}

#[test]
fn an_area_that_names_no_placeholder_type_or_places_its_box_twice_is_refused() {
    let wrong = object([("placeholder", object([("type", "content".into())]))]);
    let deck = presentation(
        master_with_body(Node::new("Layout").prop("id", "l".into())),
        slide().child(
            Node::new("Box")
                .prop("area", wrong)
                .child(grow(text("a", "x"))),
        ),
    );
    let findings = match build_deck(
        &Registry::new(&PRESENTATION_COMPONENTS),
        &deck,
        &BTreeMap::new(),
    ) {
        Ok(built) => built.diagnostics,
        Err(f) => f,
    };
    assert!(
        findings
            .iter()
            .any(|d| d.prop.as_deref() == Some("area") && d.message.contains("placeholder type")),
        "{findings:#?}"
    );
    let area = object([("placeholder", object([("type", "body".into())]))]);
    let deck = presentation(
        master_with_body(Node::new("Layout").prop("id", "l".into())),
        slide().child(
            Node::new("Box")
                .prop("area", area)
                .prop("inset", "1cm".into())
                .child(grow(text("a", "x"))),
        ),
    );
    let findings = match build_deck(
        &Registry::new(&PRESENTATION_COMPONENTS),
        &deck,
        &BTreeMap::new(),
    ) {
        Ok(built) => built.diagnostics,
        Err(f) => f,
    };
    assert!(
        findings
            .iter()
            .any(|d| d.message == "a Box placed by its area takes no inset"),
        "{findings:#?}"
    );
}

/// A stacked (`wordArtVert`) text box laid out at a height stands its characters in
/// columns as tall as the box less its insets, and is as wide as those columns side by
/// side with its insets: a box tall enough for all twelve characters is one column wide,
/// and a shorter one as many of those columns wide as it takes to hold them. The app font
/// set draws the Hangul in Noto Sans CJK KR, whose cell is not a turned line's pitch.
#[test]
fn a_stacked_text_box_is_as_wide_as_the_columns_its_height_makes() {
    const INSETS_X: i64 = 2 * 91_440;
    const INSETS_Y: f64 = 2.0 * 45_720.0;
    let stacked = |height_cm: f64| {
        let paragraph = object([(
            "r",
            Prop::List(vec![object([("t", "가나다라마바사아자차카타".into())])]),
        )]);
        let shape = Node::new("Shape")
            .keyed("t")
            .prop("flexShrink", Prop::Number(0.0))
            .prop("height", format!("{height_cm}cm").as_str().into())
            .prop(
                "txBody",
                object([
                    ("bodyPr", object([("vert", "wordArtVert".into())])),
                    ("p", Prop::List(vec![paragraph])),
                ]),
            );
        let built = lay_out_in_app_fonts(
            &presentation(master(), top_held().child(shape)),
            &BTreeMap::new(),
        );
        let deck_model = DeckModel::of(&built);
        deck_model.layout.parts[0].elements[0].frame
    };
    let tall = stacked(18.0);
    let pitch = tall.cx - INSETS_X;
    // One column is one cell of the face the Hangul is drawn in, at the master's 18 pt.
    let dir = typecore_font::env::FONTS.get().map_or_else(
        || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/fonts"),
        PathBuf::from,
    );
    let bytes = std::fs::read(dir.join("NotoSansCJKkr-Regular.otf")).expect("the app font set");
    let noto = FontFace::from_shared(Arc::new(bytes), 0).expect("the face parses");
    let cell = stacked_cell_of(&noto).expect("an extent").pitch * 18.0 * 12_700.0;
    assert!(
        (pitch as f64 - cell).abs() <= 2.0,
        "{tall:?}: a cell is {cell} EMU"
    );
    let short = stacked(5.0);
    let column = short.cy as f64 - INSETS_Y;
    let per_column = (column / pitch as f64).floor().max(1.0) as i64;
    let columns = (12 + per_column - 1) / per_column;
    assert!(columns > 1, "{per_column} a column");
    assert!(
        (short.cx - INSETS_X - columns * pitch).abs() <= 2,
        "{short:?}: {columns} columns of {pitch}"
    );
}
