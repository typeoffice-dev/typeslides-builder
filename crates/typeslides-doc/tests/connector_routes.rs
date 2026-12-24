//! Connectors glued to a shape at both ends that state no frame: the build routes each between
//! its two shapes as PowerPoint 16.114 routes it, wherever the connector and the shapes stand,
//! and an edit that moves a shape routes the connectors of its slide again.

use crate::common;

use std::collections::BTreeSet;
use std::path::Path;

use typecore_doc::{Built, Changed, Files};
use typecore_model::schema::a;
use typecore_ooxml::Value;
use typeslides_doc::{
    DeckModel, ENTRY, Memo, build, computed_frames, export_pptx, layout_placed, read_folder,
    routed_connectors,
};
use typeslides_model::resolve::{Placed, Scope};
use typeslides_model::schema::p;

/// The rectangle every measured connector starts at (EMU: left, top, width, height).
const START: [i64; 4] = [3_886_200, 2_971_800, 1_371_600, 914_400];
/// The size of the rectangle it ends at.
const END: (i64, i64) = (548_640, 365_760);

/// The quarterly deck whose summary slide holds `elements` after its title.
fn deck(elements: &str) -> Files {
    let mut files =
        read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
            .expect("the quarterly deck reads");
    files.insert("slides/summary.tsx".into(), slide(elements));
    files
}

fn slide(elements: &str) -> Vec<u8> {
    format!(
        r#"import {{ Box, Connector, Group, Shape, Slide, Title }} from "@typeslides/components";

export default function Summary() {{
  return (
    <Slide layout="title-content" key="summary">
      <Title key="title">요약</Title>
      {elements}
    </Slide>
  );
}}
"#
    )
    .into_bytes()
}

/// A length in EMU as the sources write one.
fn pt(emu: i64) -> String {
    format!("{}pt", emu as f64 / 12_700.0)
}

/// A rectangle keyed `key` at `[left, top, width, height]`.
fn rect(key: &str, [x, y, width, height]: [i64; 4]) -> String {
    format!(
        r#"<Shape key="{key}" geometry="rect" frame={{{{ x: "{}", y: "{}", width: "{}", height: "{}" }}}} />"#,
        pt(x),
        pt(y),
        pt(width),
        pt(height)
    )
}

/// A connector of `geometry` (a prop's value) from site `from` of `a` to site `to` of `b`.
fn link(geometry: &str, from: usize, to: usize) -> String {
    format!(
        r#"<Connector key="link" geometry={{{geometry}}} from={{{{ shape: "a", site: {from} }}}} to={{{{ shape: "b", site: {to} }}}} />"#
    )
}

/// A connector as the build wrote it.
#[derive(Debug, Clone, PartialEq)]
struct Written {
    preset: String,
    adjust: Vec<String>,
    /// Left, top, width and height in EMU.
    area: [i64; 4],
    /// In degrees.
    turn: i64,
    flips: &'static str,
}

fn written(
    preset: &str,
    adjust: &[&str],
    area: [i64; 4],
    turn: i64,
    flips: &'static str,
) -> Written {
    Written {
        preset: preset.into(),
        adjust: adjust.iter().map(|a| (*a).to_string()).collect(),
        area,
        turn,
        flips,
    }
}

fn tree(built: &Built) -> &p::GroupShape {
    let (_, slide) = summary(built);
    slide
        .slide
        .c_sld
        .as_deref()
        .and_then(|c| c.sp_tree.as_deref())
        .expect("a shape tree")
}

fn summary(built: &Built) -> (usize, &typeslides_model::deck::Slide) {
    let deck = &DeckModel::of(built).deck;
    let index = deck
        .slides
        .iter()
        .position(|s| s.key == "summary")
        .expect("the summary slide");
    (index, &deck.slides[index])
}

/// Every connector of the summary slide, in drawing order.
fn connectors(built: &Built) -> Vec<Written> {
    fn walk(tree: &p::GroupShape, out: &mut Vec<Written>) {
        for entry in &tree.choice {
            match entry {
                p::GroupShapeChoiceChoice::GrpSp(g) => walk(g, out),
                p::GroupShapeChoiceChoice::CxnSp(c) => out.push(read(c)),
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    walk(tree(built), &mut out);
    out
}

fn read(connector: &p::Connector) -> Written {
    let sp_pr = connector.sp_pr.as_deref().expect("shape properties");
    let xfrm = sp_pr.xfrm.as_deref().expect("a box");
    let (off, ext) = (xfrm.off.as_deref().unwrap(), xfrm.ext.as_deref().unwrap());
    let Some(a::ShapePropertiesChoiceChoice::PrstGeom(g)) = &sp_pr.choice else {
        panic!("a preset geometry");
    };
    let guides = g.av_lst.as_deref().map_or(&[][..], |l| &l.gd);
    Written {
        preset: g.prst.as_ref().unwrap().format(),
        adjust: guides
            .iter()
            .map(|g| {
                let value = g.fmla.as_deref().unwrap().strip_prefix("val ").unwrap();
                format!("{} {value}", g.name.as_deref().unwrap())
            })
            .collect(),
        area: [
            off.x.unwrap().0,
            off.y.unwrap().0,
            ext.cx.unwrap().0,
            ext.cy.unwrap().0,
        ],
        turn: xfrm.rot.map_or(0, |r| r.0 / 60_000),
        flips: match (xfrm.flip_h.unwrap_or(false), xfrm.flip_v.unwrap_or(false)) {
            (false, false) => "",
            (true, false) => "H",
            (false, true) => "V",
            (true, true) => "HV",
        },
    }
}

/// The connectors of the summary slide of a deck whose summary holds `elements`.
fn drawn(elements: &str) -> Vec<Written> {
    let built = build(&deck(elements), ENTRY, None).unwrap_or_else(|e| panic!("{e}\n{elements}"));
    connectors(&built)
}

/// The one connector [`link`] writes between [`START`] and the rectangle at `to`.
fn between(geometry: &str, from: usize, to: usize, (x, y): (i64, i64)) -> Written {
    let elements = [
        rect("a", START),
        rect("b", [x, y, END.0, END.1]),
        link(geometry, from, to),
    ]
    .join("\n      ");
    let mut found = drawn(&elements);
    assert_eq!(found.len(), 1, "{elements}");
    found.remove(0)
}

#[test]
fn a_connector_between_two_shapes_takes_powerpoints_route() {
    // Past the shape above its start: four runs.
    assert_eq!(
        between("\"bentConnector3\"", 3, 0, (5_394_960, 3_246_120)),
        written(
            "bentConnector4",
            &["adj1 16667", "adj2 375000"],
            [5_257_800, 3_246_120, 411_480, 182_880],
            0,
            "V"
        )
    );
    // Straight down and back, its turn in the middle and so not written.
    assert_eq!(
        between("\"bentConnector3\"", 2, 0, (640_080, 4_480_560)),
        written(
            "bentConnector3",
            &[],
            [2_446_020, 2_354_580, 594_360, 3_657_600],
            90,
            ""
        )
    );
    // One corner.
    assert_eq!(
        between("\"bentConnector5\"", 1, 2, (640_080, 548_640)),
        written(
            "bentConnector2",
            &[],
            [914_400, 914_400, 2_971_800, 2_514_600],
            180,
            ""
        )
    );
    // A curve takes the curves of the same route.
    assert_eq!(
        between("\"curvedConnector3\"", 2, 1, (640_080, 548_640)),
        written(
            "curvedConnector4",
            &["adj1 -7246", "adj2 105814"],
            [1_028_700, 342_900, 3_154_680, 3_931_920],
            90,
            "H"
        )
    );
}

#[test]
fn a_straight_connector_runs_from_site_to_site() {
    let area = [
        640_080 + END.0,
        731_520,
        3_886_200 - 640_080 - END.0,
        2_697_480,
    ];
    for geometry in ["straightConnector1", "line"] {
        assert_eq!(
            between(&format!("{geometry:?}"), 1, 3, (640_080, 548_640)),
            written(geometry, &[], area, 0, "HV")
        );
    }
}

#[test]
fn an_elbow_that_states_its_turns_keeps_them_and_takes_its_box() {
    let turn = r#"{ preset: "bentConnector3", adjust: { adj1: 30000 } }"#;
    assert_eq!(
        between(turn, 2, 0, (640_080, 4_480_560)),
        written(
            "bentConnector3",
            &["adj1 30000"],
            [2_446_020, 2_354_580, 594_360, 3_657_600],
            90,
            ""
        )
    );
}

#[test]
fn a_connector_that_states_its_frame_keeps_it() {
    let elements = [
        rect("a", START),
        rect("b", [640_080, 548_640, END.0, END.1]),
        r#"<Connector key="link" geometry="bentConnector3" frame={{ x: "1in", y: "2in", width: "3in", height: "4in" }} from={{ shape: "a", site: 1 }} to={{ shape: "b", site: 3 }} />"#.into(),
    ]
    .join("\n");
    assert_eq!(
        drawn(&elements),
        [written(
            "bentConnector3",
            &[],
            [914_400, 1_828_800, 2_743_200, 3_657_600],
            0,
            ""
        )]
    );
}

/// A group of half its members' size: its members stand in a space of 8 by 8 in shown at 1 in,
/// 1 in on the slide in 4 by 4 in.
fn halved(members: &str) -> String {
    format!(
        r#"<Group key="half" grpSpPr={{{{ xfrm: {{ off: {{ x: "1in", y: "1in" }}, ext: {{ cx: "4in", cy: "4in" }}, chOff: {{ x: "0in", y: "0in" }}, chExt: {{ cx: "8in", cy: "8in" }} }} }}}}>
        {members}
      </Group>"#
    )
}

#[test]
fn members_of_a_group_are_joined_in_the_groups_own_space() {
    let inside = halved(
        &[
            rect("a", START),
            rect("b", [5_394_960, 3_246_120, END.0, END.1]),
            link("\"bentConnector3\"", 3, 0),
        ]
        .join("\n        "),
    );
    assert_eq!(
        drawn(&inside),
        [written(
            "bentConnector4",
            &["adj1 16667", "adj2 375000"],
            [5_257_800, 3_246_120, 411_480, 182_880],
            0,
            "V"
        )]
    );
}

#[test]
fn a_connector_reaches_a_shape_inside_a_group_where_the_slide_shows_it() {
    // The member stands at 2 in, 2 in, 2 in square in the group, so on the slide at 2 in, 2 in,
    // 1 in square.
    let elements = [
        rect("a", [4_572_000, 914_400, 914_400, 914_400]),
        halved(&rect("b", [1_828_800, 1_828_800, 1_828_800, 1_828_800])),
        link("\"straightConnector1\"", 1, 3),
    ]
    .join("\n      ");
    assert_eq!(
        drawn(&elements),
        [written(
            "straightConnector1",
            &[],
            [2_743_200, 1_371_600, 1_828_800, 914_400],
            0,
            "H"
        )]
    );
}

#[test]
fn a_connector_finds_a_placeholder_where_its_layout_puts_it() {
    let elements = [
        rect("b", [640_080, 4_480_560, END.0, END.1]),
        r#"<Connector key="link" geometry="straightConnector1" from={{ shape: "title", site: 2 }} to={{ shape: "b", site: 0 }} />"#.into(),
    ]
    .join("\n      ");
    let built = build(&deck(&elements), ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let (index, _) = summary(&built);
    let scope = Scope::slide(&DeckModel::of(&built).deck, index).unwrap();
    let title = tree(&built)
        .choice
        .iter()
        .find_map(|entry| match entry {
            p::GroupShapeChoiceChoice::Sp(s) => Some(s),
            _ => None,
        })
        .expect("the title");
    assert!(
        title.sp_pr.as_deref().is_none_or(|s| s.xfrm.is_none()),
        "the title states no frame of its own"
    );
    let inherited = scope.transform(Placed::Shape(title)).unwrap().value;
    let (off, ext) = (
        inherited.off.as_deref().unwrap(),
        inherited.ext.as_deref().unwrap(),
    );
    // The bottom of the title in the middle, and the top of the shape below it in the middle.
    let start = (
        off.x.unwrap().0 + ext.cx.unwrap().0 / 2,
        off.y.unwrap().0 + ext.cy.unwrap().0,
    );
    let end = (640_080 + END.0 / 2, 4_480_560);
    let found = connectors(&built);
    assert_eq!(found.len(), 1);
    assert_eq!(
        found[0].area,
        [end.0, start.1, start.0 - end.0, end.1 - start.1]
    );
    assert_eq!(found[0].flips, "H");
}

#[test]
fn a_connector_follows_the_shapes_a_box_lays_out() {
    let elements = r#"<Box key="row" display="flex" gap="1in" padding="1in">
        <Shape key="a" geometry="rect" width="2in" height="1in" />
        <Shape key="b" geometry="rect" width="2in" height="1in" />
      </Box>
      <Connector key="link" geometry="straightConnector1" from={{ shape: "a", site: 3 }} to={{ shape: "b", site: 1 }} />"#;
    let built = build(&deck(elements), ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let found = connectors(&built);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].area[2..], [914_400, 0], "the gap, level");
    // Its frame is the build's own, as the two shapes' are, and no layout holds it.
    let (index, _) = summary(&built);
    let place = |of: fn(&p::GroupShapeChoiceChoice) -> bool| -> BTreeSet<Vec<usize>> {
        let entries = tree(&built).choice.iter().enumerate();
        entries
            .filter(|(_, e)| of(e))
            .map(|(i, _)| vec![i])
            .collect()
    };
    let connector = place(|e| matches!(e, p::GroupShapeChoiceChoice::CxnSp(_)));
    let slide = built.parts.get(index).expect("the summary slide");
    assert_eq!(routed_connectors(&built, slide), connector);
    let laid = layout_placed(&built, index);
    assert_eq!(laid.len(), 2);
    assert!(laid.is_disjoint(&connector));
    assert_eq!(
        computed_frames(&built, index),
        laid.union(&connector).cloned().collect()
    );
}

#[test]
fn a_connection_site_the_shape_does_not_have_is_refused() {
    let elements = [
        rect("a", START),
        rect("b", [640_080, 548_640, END.0, END.1]),
        link("\"bentConnector3\"", 1, 4),
    ]
    .join("\n      ");
    let error = build(&deck(&elements), ENTRY, None).expect_err("a rectangle has four sites");
    let found = error.diagnostics();
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].code.to_string(), "reference-dangling");
    assert_eq!(found[0].prop.as_deref(), Some("to"));
    assert_eq!(found[0].expected, ["0", "1", "2", "3"]);
    assert!(
        found[0]
            .source
            .as_ref()
            .is_some_and(|s| s.file == "slides/summary.tsx"),
        "{found:?}"
    );
    // The sites of a drawn path are known once the part is laid out: a path without any.
    let path = [
        rect("a", START),
        r#"<Shape key="b" geometry={{ paths: [{ width: 10, height: 10, d: "M 0 0 L 10 10" }] }} frame={{ x: "1in", y: "1in", width: "1in", height: "1in" }} />"#.into(),
        link("\"bentConnector3\"", 1, 0),
    ]
    .join("\n      ");
    let error = export_pptx(&deck(&path), ENTRY, None).expect_err("a path without sites");
    assert!(error.to_string().contains("no such site"), "{error}");
}

#[test]
fn a_connector_no_layout_reaches_states_its_frame() {
    let ends = [
        rect("a", START),
        rect("b", [640_080, 548_640, END.0, END.1]),
    ]
    .join("\n        ");
    let notes = |connector: &str| {
        let elements = format!("<Notes>\n        {ends}\n        {connector}\n      </Notes>");
        let source = String::from_utf8(slide(&elements)).expect("a module is text");
        let mut files = deck("");
        files.insert(
            "slides/summary.tsx".into(),
            source.replacen("Group, ", "Group, Notes, ", 1).into_bytes(),
        );
        build(&files, ENTRY, None)
    };
    let route = link("\"bentConnector3\"", 3, 1);
    let error = notes(&route).expect_err("a notes page is not laid out");
    let found = error.diagnostics();
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].code.to_string(), "required-missing");
    assert!(
        found[0]
            .message
            .contains("a connector here states its frame"),
        "{found:?}"
    );
    // One that states where it stands is written there.
    let framed = route.replacen(
        " />",
        r#" frame={{ x: "1in", y: "1in", width: "1in", height: "1in" }} />"#,
        1,
    );
    notes(&framed).unwrap_or_else(|e| panic!("{e}"));
}

/// Builds `files` through `memo`, checks that the build equals the full one of the same files,
/// and answers how many parts were laid out.
fn step(memo: &mut Memo, files: &Files, changed: &Changed) -> u64 {
    let (before, _) = common::counts(memo);
    let kept = memo
        .build(files, ENTRY, None, changed)
        .unwrap_or_else(|e| panic!("{e}"));
    let full = build(files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    assert!(kept == full, "the builds differ");
    let (after, _) = common::counts(memo);
    after.parts.parts_laid_out - before.parts.parts_laid_out
}

#[test]
fn moving_a_shape_routes_the_connectors_of_its_slide_again() {
    let elements = |to: (i64, i64)| {
        [
            rect("a", START),
            rect("b", [to.0, to.1, END.0, END.1]),
            link("\"bentConnector3\"", 3, 0),
        ]
        .join("\n      ")
    };
    let mut files = deck(&elements((5_394_960, 3_246_120)));
    let mut memo = Memo::default();
    step(&mut memo, &files, &Changed::All);
    let routed = connectors(memo.kept().unwrap());
    assert_eq!(routed[0].preset, "bentConnector4");

    // The shape moved: its own frame is all the source changes, and one slide is laid out.
    files.insert(
        "slides/summary.tsx".into(),
        slide(&elements((6_400_800, 4_480_560))),
    );
    let summary: Changed = Changed::Files(BTreeSet::from(["slides/summary.tsx".to_string()]));
    assert_eq!(step(&mut memo, &files, &summary), 1);
    let moved = connectors(memo.kept().unwrap());
    assert_eq!(
        moved,
        [written(
            "bentConnector2",
            &[],
            [5_257_800, 3_429_000, 1_417_320, 1_051_560],
            0,
            ""
        )]
    );

    // An edit to another slide lays out none again, and leaves the route as it was.
    let cover = String::from_utf8(files["slides/cover.tsx"].clone()).unwrap();
    files.insert(
        "slides/cover.tsx".into(),
        cover.replacen("분기 보고", "분기 보고서", 1).into_bytes(),
    );
    let elsewhere = Changed::Files(BTreeSet::from(["slides/cover.tsx".to_string()]));
    assert_eq!(step(&mut memo, &files, &elsewhere), 0);
    assert_eq!(connectors(memo.kept().unwrap()), moved);
}
