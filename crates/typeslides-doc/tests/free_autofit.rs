//! A slide's free text shapes, placed by frames of their own outside any `Box`, are fitted
//! as PowerPoint fits them after a text change: the settings a shrinking text takes
//! (`a:normAutofit`) and the frame of a shape that resizes to its text (`a:spAutoFit`) are
//! written into the deck, at the values PowerPoint 16.114 saved for the same boxes
//! (`testing/powerpoint-probes/autofit`).
//!
//! The boxes are the probe's: a 288 by 108 pt box of 18 pt lines for shrinking, a 216 by
//! 30 pt box of two 18 pt lines for resizing, in Calibri (measured in Carlito, its
//! metric-compatible face in the app set) and in Hangul, Simplified and Traditional Chinese
//! and Japanese alike.

use crate::common;

use std::collections::BTreeMap;

use common::{app_fonts, placeholder, theme};
use typecore_doc::Built;
use typecore_model::schema::a;
use typecore_registry::{Node, Prop, object};
use typeslides_doc::{DeckModel, autofit_placed, lay_out, layout_placed};
use typeslides_model::schema::p;
use typeslides_registry::PRESENTATION_COMPONENTS;
use typeslides_registry::{Registry, build_deck};

const PT: i64 = 12_700;

fn n(v: i64) -> Prop {
    Prop::Number(v as f64)
}

/// A `Prop::Object` of `pairs`, however many.
fn entries(pairs: Vec<(&str, Prop)>) -> Prop {
    Prop::Object(pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}

fn presentation(slide: Node) -> Node {
    presentation_on(Node::new("Layout").prop("id", "l".into()), slide)
}

fn presentation_on(layout: Node, slide: Node) -> Node {
    Node::new("Presentation")
        .child(
            Node::new("Master")
                .prop("id", "m".into())
                .child(theme())
                .child(layout),
        )
        .child(slide)
}

/// The text of each script's lines, with its language.
fn script(name: &str) -> (&'static str, &'static str) {
    match name {
        "Latn" => ("en-US", "Autofit text line"),
        "Hang" => ("ko-KR", "자동 맞춤 한국어 문장"),
        "Hans" => ("zh-CN", "自动调整简体中文句子"),
        "Hant" => ("zh-TW", "自動調整繁體中文句子"),
        "Jpan" => ("ja-JP", "自動調整の日本語の文章"),
        other => panic!("no script {other}"),
    }
}

/// A free text box at `frame` (pt), turned `rot` degrees, whose `a:bodyPr` holds `body`
/// and whose text is `count` numbered 18 pt lines of `script`.
fn text_box(
    frame: (i64, i64, i64, i64),
    rot: i64,
    body: Vec<(&str, Prop)>,
    script_name: &str,
    count: usize,
) -> Node {
    let (lang, text) = script(script_name);
    let (x, y, w, h) = frame;
    let mut xfrm = vec![
        ("off", object([("x", n(x * PT)), ("y", n(y * PT))])),
        ("ext", object([("cx", n(w * PT)), ("cy", n(h * PT))])),
    ];
    if rot != 0 {
        xfrm.push(("rot", n(rot * 60_000)));
    }
    let paragraphs = (1..=count)
        .map(|i| {
            object([(
                "r",
                Prop::List(vec![object([
                    ("rPr", object([("lang", lang.into()), ("sz", n(1800))])),
                    ("t", Prop::String(format!("{text} {i}"))),
                ])]),
            )])
        })
        .collect();
    Node::new("Shape")
        .keyed("fit")
        .prop(
            "spPr",
            object([
                ("xfrm", entries(xfrm)),
                ("prstGeom", object([("prst", "rect".into())])),
            ]),
        )
        .prop(
            "txBody",
            object([("bodyPr", entries(body)), ("p", Prop::List(paragraphs))]),
        )
}

fn built(shape: Node) -> Built {
    built_deck(presentation(
        Node::new("Slide").prop("layout", "l".into()).child(shape),
    ))
}

fn built_deck(root: Node) -> Built {
    let files = BTreeMap::new();
    let built = build_deck(&Registry::new(&PRESENTATION_COMPONENTS), &root, &files)
        .unwrap_or_else(|f| panic!("{f:?}"));
    lay_out(built, &files, Some(&app_fonts())).unwrap_or_else(|e| panic!("{e}"))
}

fn shape(built: &Built) -> &p::Shape {
    let deck_model = DeckModel::of(built);
    let tree = deck_model.deck.slides[0]
        .slide
        .c_sld
        .as_deref()
        .unwrap()
        .sp_tree
        .as_deref()
        .unwrap();
    let Some(p::GroupShapeChoiceChoice::Sp(sp)) = tree.choice.first() else {
        panic!("the slide's first entry is the shape")
    };
    sp
}

/// The `fontScale` and `lnSpcReduction` the built shape states, absent ones at their
/// defaults.
fn settings(built: &Built) -> (i64, i64) {
    let body = shape(built)
        .tx_body
        .as_deref()
        .unwrap()
        .body_pr
        .as_deref()
        .unwrap();
    let Some(a::TextBodyPropertiesChoiceChoice::NormAutofit(n)) = &body.choice else {
        panic!("{body:?}")
    };
    (
        n.font_scale.map_or(100_000, |v| v.0),
        n.ln_spc_reduction.map_or(0, |v| v.0),
    )
}

fn frame_of(built: &Built) -> (i64, i64, i64, i64) {
    let x = shape(built)
        .sp_pr
        .as_deref()
        .unwrap()
        .xfrm
        .as_deref()
        .unwrap();
    let off = x.off.as_deref().unwrap();
    let ext = x.ext.as_deref().unwrap();
    (
        off.x.unwrap().0,
        off.y.unwrap().0,
        ext.cx.unwrap().0,
        ext.cy.unwrap().0,
    )
}

fn shrinking(script_name: &str, count: usize, rot: i64, extra: Vec<(&str, Prop)>) -> Node {
    text_box((72, 72, 288, 108), rot, extra, script_name, count).prop("autofit", "shrink".into())
}

/// Nine lines overflow the box at full size and take (62.5 %, 20 %), five take a 10 % line
/// reduction alone, two fit: what PowerPoint saved for each, in every script.
#[test]
fn a_free_shrinking_box_takes_the_settings_powerpoint_saved_in_every_script() {
    for name in ["Latn", "Hang", "Hans", "Hant", "Jpan"] {
        assert_eq!(
            settings(&built(shrinking(name, 9, 0, vec![]))),
            (62_500, 20_000),
            "{name}"
        );
        assert_eq!(
            settings(&built(shrinking(name, 5, 0, vec![]))),
            (100_000, 10_000),
            "{name}"
        );
        assert_eq!(
            settings(&built(shrinking(name, 2, 0, vec![]))),
            (100_000, 0),
            "{name}"
        );
    }
}

/// Rotation and the anchor change nothing of the settings; vertical text shrinks against
/// the box's width (eight Hangul lines take (92.5 %, 20 %), as PowerPoint saved).
#[test]
fn rotation_anchor_and_vertical_text_shrink_as_powerpoint_saved() {
    assert_eq!(
        settings(&built(shrinking("Latn", 9, 30, vec![]))),
        (62_500, 20_000)
    );
    assert_eq!(
        settings(&built(shrinking(
            "Latn",
            9,
            0,
            vec![("anchor", "b".into())]
        ))),
        (62_500, 20_000)
    );
    for vert in ["eaVert", "vert"] {
        assert_eq!(
            settings(&built(shrinking("Hang", 8, 0, vec![("vert", vert.into())]))),
            (92_500, 20_000),
            "{vert}"
        );
    }
}

/// Autofit values the source states without asking are kept, as PowerPoint keeps them
/// when it opens a deck: a stated (55 %, 20 %) on text that fits, a bare `normAutofit` on
/// text that overflows, and a 30 pt `spAutoFit` box holding two lines.
#[test]
fn stated_autofit_values_are_kept_as_powerpoint_keeps_them_on_open() {
    let stated = object([("fontScale", n(55_000)), ("lnSpcReduction", n(20_000))]);
    let node = text_box(
        (72, 72, 288, 108),
        0,
        vec![("normAutofit", stated)],
        "Latn",
        2,
    );
    assert_eq!(settings(&built(node)), (55_000, 20_000));
    let bare = text_box(
        (72, 72, 288, 108),
        0,
        vec![("normAutofit", Prop::Bool(true))],
        "Latn",
        9,
    );
    assert_eq!(settings(&built(bare)), (100_000, 0));
    let short = text_box(
        (144, 144, 216, 30),
        0,
        vec![("spAutoFit", Prop::Bool(true))],
        "Latn",
        2,
    );
    assert_eq!(frame_of(&built(short)).3, 30 * PT);
}

fn resizing(script_name: &str, anchor: &str, rot: i64) -> Node {
    text_box(
        (144, 144, 216, 30),
        rot,
        vec![("anchor", anchor.into())],
        script_name,
        2,
    )
    .prop("autofit", "shape".into())
}

/// Two 18 pt lines in a 30 pt box take 646,331 EMU (their need times `1 + 5/512`): the
/// top anchor keeps the top, the middle moves it up by half the growth, the bottom by all
/// of it, and a rotated box grows about its centre, as PowerPoint saved.
#[test]
fn a_free_resizing_box_takes_the_frame_powerpoint_saved_per_anchor_and_rotation() {
    let (x, y, cx) = (144 * PT, 144 * PT, 216 * PT);
    let grown = 646_331;
    let delta = grown - 30 * PT;
    assert_eq!(
        frame_of(&built(resizing("Latn", "t", 0))),
        (x, y, cx, grown)
    );
    assert_eq!(
        frame_of(&built(resizing("Latn", "ctr", 0))),
        (x, y - delta / 2, cx, grown)
    );
    assert_eq!(
        frame_of(&built(resizing("Latn", "b", 0))),
        (x, y - delta, cx, grown)
    );
    for anchor in ["t", "ctr", "b"] {
        assert_eq!(
            frame_of(&built(resizing("Latn", anchor, 30))),
            (x, y - delta / 2, cx, grown),
            "{anchor}"
        );
    }
}

/// The four CJK scripts resize as Latin does: Hangul, Simplified and Traditional Chinese keep
/// two lines; the Japanese lines wrap to four, 1,200,329 EMU, as PowerPoint saved.
#[test]
fn every_cjk_script_resizes_as_powerpoint_saved() {
    let (x, y, cx) = (144 * PT, 144 * PT, 216 * PT);
    for name in ["Hang", "Hans", "Hant"] {
        assert_eq!(
            frame_of(&built(resizing(name, "t", 0))),
            (x, y, cx, 646_331),
            "{name}"
        );
    }
    assert_eq!(
        frame_of(&built(resizing("Jpan", "t", 0))),
        (x, y, cx, 1_200_329)
    );
}

/// Vertical text resizes across its columns: two Hangul columns take 738,664 EMU, the box
/// growing to the left for the top anchor, about its middle for the middle one and to the
/// right for the bottom one, and the other way for `vert270`, as PowerPoint saved.
#[test]
fn vertical_text_resizes_across_its_columns_as_powerpoint_saved() {
    let (x, y, cy) = (144 * PT, 72 * PT, 216 * PT);
    let grown = 738_664;
    let delta = grown - 30 * PT;
    let column = |vert: &str, anchor: &str| {
        text_box(
            (144, 72, 30, 216),
            0,
            vec![("anchor", anchor.into()), ("vert", vert.into())],
            "Hang",
            2,
        )
        .prop("autofit", "shape".into())
    };
    for vert in ["eaVert", "vert"] {
        assert_eq!(
            frame_of(&built(column(vert, "t"))),
            (x - delta, y, grown, cy),
            "{vert}"
        );
        assert_eq!(
            frame_of(&built(column(vert, "ctr"))),
            (x - delta / 2, y, grown, cy),
            "{vert}"
        );
        assert_eq!(
            frame_of(&built(column(vert, "b"))),
            (x, y, grown, cy),
            "{vert}"
        );
    }
    assert_eq!(frame_of(&built(column("vert270", "t"))), (x, y, grown, cy));
    assert_eq!(
        frame_of(&built(column("vert270", "b"))),
        (x - delta, y, grown, cy)
    );
}

/// A box already holding its words within 5 % over their need keeps its frame; one more
/// than 5 % over shrinks to it.
#[test]
fn a_box_within_five_percent_of_its_need_keeps_its_frame() {
    let tall =
        |h: i64| text_box((144, 144, 216, h), 0, vec![], "Latn", 2).prop("autofit", "shape".into());
    assert_eq!(frame_of(&built(tall(52))).3, 52 * PT);
    assert_eq!(frame_of(&built(tall(53))).3, 646_331);
    assert_eq!(frame_of(&built(tall(200))).3, 646_331);
}

/// The numbered 18 pt lines of `script`, as paragraphs of a text body.
fn lines(script_name: &str, count: usize) -> Prop {
    let (lang, text) = script(script_name);
    Prop::List(
        (1..=count)
            .map(|i| {
                object([(
                    "r",
                    Prop::List(vec![object([
                        ("rPr", object([("lang", lang.into()), ("sz", n(1800))])),
                        ("t", Prop::String(format!("{text} {i}"))),
                    ])]),
                )])
            })
            .collect(),
    )
}

/// A slide layout whose body placeholder states the frame and `a:bodyPr` the slide's
/// placeholder inherits.
fn body_layout(frame: Vec<(&str, Prop)>, body: Vec<(&str, Prop)>) -> Node {
    Node::new("Layout").prop("id", "l".into()).child(
        Node::new("Shape")
            .keyed("body")
            .prop("nvSpPr", placeholder("body", Some(1.0)))
            .prop("spPr", object([("xfrm", entries(frame))]))
            .prop(
                "txBody",
                object([("bodyPr", entries(body)), ("p", lines("Latn", 1))]),
            ),
    )
}

/// The slide's body placeholder, stating no frame of its own and asking the build to fit
/// its text as `autofit` says.
fn inheriting_body(script_name: &str, count: usize, autofit: &str) -> Node {
    Node::new("Slide").prop("layout", "l".into()).child(
        Node::new("Shape")
            .keyed("body")
            .prop("nvSpPr", placeholder("body", Some(1.0)))
            .prop("autofit", autofit.into())
            .prop("txBody", object([("p", lines(script_name, count))])),
    )
}

fn pt_frame(x: i64, y: i64, w: i64, h: i64) -> Vec<(&'static str, Prop)> {
    vec![
        ("off", object([("x", n(x * PT)), ("y", n(y * PT))])),
        ("ext", object([("cx", n(w * PT)), ("cy", n(h * PT))])),
    ]
}

/// A slide placeholder that inherits its frame from the slide layout, the commonest free
/// shape, asking to shrink its text, is fitted in the inherited frame and states the
/// settings on the slide. Its lines stand in PowerPoint's built-in body style, as the master
/// states none: nine reach the floor PowerPoint saved for them (`readings-styled.tsv`).
#[test]
fn a_placeholder_inheriting_its_frame_and_autofit_states_the_settings_on_the_slide() {
    let layout = body_layout(
        pt_frame(72, 72, 288, 108),
        vec![("normAutofit", Prop::Bool(true))],
    );
    let built = built_deck(presentation_on(
        layout,
        inheriting_body("Latn", 9, "shrink"),
    ));
    assert_eq!(settings(&built), (25_000, 20_000));
}

/// A slide placeholder resizing to its text in a frame it inherits writes the frame on the
/// slide with the inherited rotation: grown about its centre, still turned 30 degrees, to the
/// height PowerPoint saved for two lines in its built-in body style (`readings-styled.tsv`).
#[test]
fn a_placeholder_resizing_in_an_inherited_turned_frame_keeps_the_turn() {
    let mut frame = pt_frame(144, 144, 216, 30);
    frame.push(("rot", n(30 * 60_000)));
    let layout = body_layout(frame, vec![("spAutoFit", Prop::Bool(true))]);
    let built = built_deck(presentation_on(layout, inheriting_body("Latn", 2, "shape")));
    let delta = 719_171 - 30 * PT;
    assert_eq!(
        frame_of(&built),
        (144 * PT, 144 * PT - delta / 2, 216 * PT, 719_171)
    );
    let xfrm = shape(&built)
        .sp_pr
        .as_deref()
        .unwrap()
        .xfrm
        .as_deref()
        .unwrap();
    assert_eq!(xfrm.rot.map(|r| r.0), Some(30 * 60_000));
}

/// The case the finding named: a `TextBox` with a frame of its own, resizing to its text,
/// 1 cm tall with two lines, takes the height autofit gives it.
#[test]
fn a_text_box_one_centimetre_tall_with_two_lines_grows_to_them() {
    let node = Node::new("TextBox")
        .keyed("fit")
        .prop(
            "frame",
            object([
                ("x", "2cm".into()),
                ("y", "2cm".into()),
                ("width", "7.62cm".into()),
                ("height", "1cm".into()),
            ]),
        )
        .prop("autofit", "shape".into())
        .prop(
            "shape",
            object([("txBody", object([("p", lines("Latn", 2))]))]),
        );
    let (_, _, _, cy) = frame_of(&built(node));
    assert_eq!(cy, 646_331);
}

/// The elements a composing overlay refits are those the build fits: a shape asking to fit
/// its text, and not a shape stating its autofit without asking.
#[test]
fn the_shapes_the_build_fits_are_the_ones_a_composing_overlay_refits() {
    let fitted = built(shrinking("Latn", 9, 0, vec![]));
    assert!(layout_placed(&fitted, 0).is_empty());
    assert!(autofit_placed(&fitted, 0).contains(&vec![0]));
    let stated = text_box(
        (72, 72, 288, 108),
        0,
        vec![("normAutofit", Prop::Bool(true))],
        "Latn",
        9,
    );
    assert!(autofit_placed(&built(stated), 0).is_empty());
}

/// A frame may leave its height out only on a shape asking for its height from its text:
/// such a box takes the height autofit gives it, and any other shape is refused.
#[test]
fn only_a_shape_sized_by_its_text_may_leave_its_frame_height_out() {
    let frame = object([
        ("x", "2cm".into()),
        ("y", "2cm".into()),
        ("width", "7.62cm".into()),
    ]);
    let text = object([("txBody", object([("p", lines("Latn", 2))]))]);
    let grown = Node::new("TextBox")
        .keyed("fit")
        .prop("frame", frame.clone())
        .prop("autofit", "shape".into())
        .prop("shape", text.clone());
    assert_eq!(frame_of(&built(grown)).3, 646_331);
    let refused = Node::new("TextBox")
        .keyed("fit")
        .prop("frame", frame)
        .prop("shape", text);
    let root = presentation(Node::new("Slide").prop("layout", "l".into()).child(refused));
    assert!(
        build_deck(
            &Registry::new(&PRESENTATION_COMPONENTS),
            &root,
            &BTreeMap::new()
        )
        .is_err()
    );
}
