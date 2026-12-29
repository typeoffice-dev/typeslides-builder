//! SmartArt parts written to make the layout walk without end: cyclic and multi-parent
//! connections, axis lists that multiply, `forEach` references that come back to
//! themselves or multiply, font sizes and angles no countdown or quarter-turn step can
//! pass. Each deck is laid out in a thread of its own and must finish within
//! [`DEADLINE`].

use crate::common;

use std::collections::BTreeMap;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use common::{app_fonts, n, theme};
use typecore_layout::smartart::Note;
use typecore_model::schema::dsp;
use typecore_registry::{Node, Prop, object};
use typeslides_doc::{DeckModel, DiagramNote, lay_out};
use typeslides_model::read_part;
use typeslides_registry::PRESENTATION_COMPONENTS;
use typeslides_registry::{Registry, build_deck};

const DEADLINE: Duration = Duration::from_secs(300);

const NS: &str = r#"xmlns:dgm="http://schemas.openxmlformats.org/drawingml/2006/diagram" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main""#;

fn point(id: &str, text: &str) -> String {
    format!(
        r#"<dgm:pt modelId="{id}"><dgm:t><a:bodyPr/><a:p><a:r><a:t>{text}</a:t></a:r></a:p></dgm:t></dgm:pt>"#
    )
}

fn link(id: &str, src: &str, dest: &str, ord: usize) -> String {
    format!(r#"<dgm:cxn modelId="{id}" srcId="{src}" destId="{dest}" srcOrd="{ord}" destOrd="0"/>"#)
}

fn data(points: &[String], links: &[String]) -> String {
    format!(
        r#"<dgm:dataModel {NS}><dgm:ptLst><dgm:pt modelId="doc" type="doc"><dgm:t><a:bodyPr/><a:p/></dgm:t></dgm:pt>{}</dgm:ptLst><dgm:cxnLst>{}</dgm:cxnLst></dgm:dataModel>"#,
        points.concat(),
        links.concat()
    )
}

/// A chain of `count` points under the doc point.
fn chain(count: usize) -> String {
    let points: Vec<String> = (0..count).map(|i| point(&format!("p{i}"), "x")).collect();
    let links: Vec<String> = (0..count)
        .map(|i| {
            let src = if i == 0 {
                "doc".to_string()
            } else {
                format!("p{}", i - 1)
            };
            link(&format!("c{i}"), &src, &format!("p{i}"), 0)
        })
        .collect();
    data(&points, &links)
}

/// `count` points straight under the doc point.
fn fan(count: usize) -> String {
    let points: Vec<String> = (0..count).map(|i| point(&format!("p{i}"), "x")).collect();
    let links: Vec<String> = (0..count)
        .map(|i| link(&format!("c{i}"), "doc", &format!("p{i}"), i))
        .collect();
    data(&points, &links)
}

fn layout(root: &str) -> String {
    format!(r#"<dgm:layoutDef {NS}>{root}</dgm:layoutDef>"#)
}

/// A text box per point the walk reaches, laid out in a row.
fn boxes(walk: &str) -> String {
    layout(&format!(
        r#"<dgm:layoutNode name="root"><dgm:alg type="lin"/><dgm:constrLst><dgm:constr type="w" for="ch" forName="box" refType="w"/><dgm:constr type="h" for="ch" forName="box" refType="h"/><dgm:constr type="primFontSz" for="ch" forName="box" val="65"/></dgm:constrLst>{walk}</dgm:layoutNode>"#
    ))
}

/// A node that draws a shape and no text.
const SHAPE: &str = r#"<dgm:layoutNode name="box" styleLbl="node1"><dgm:alg type="sp"/><dgm:shape type="rect"/><dgm:presOf axis="self"/></dgm:layoutNode>"#;

const BOX: &str = r#"<dgm:layoutNode name="box" styleLbl="node1"><dgm:alg type="tx"/><dgm:shape type="rect"/><dgm:presOf axis="self"/></dgm:layoutNode>"#;

/// The shapes of the drawing the layout pass makes of a deck holding one SmartArt with
/// `data` and `layout`, or `None` when it makes none; panics when the pass passes
/// [`DEADLINE`].
fn laid(data: String, layout: String) -> Option<usize> {
    laid_in(data, layout, false)
}

/// [`laid`] with the text measured in the app fonts when `fonts` is set.
fn laid_in(data: String, layout: String, fonts: bool) -> Option<usize> {
    laid_noted(data, layout, fonts).0
}

/// [`laid_in`] with what the layout noted for the diagram.
fn laid_noted(data: String, layout: String, fonts: bool) -> (Option<usize>, Vec<DiagramNote>) {
    let (send, receive) = mpsc::channel();
    thread::spawn(move || {
        let frame = object([
            ("x", n(762_000.0)),
            ("y", n(762_000.0)),
            ("width", n(7_200_000.0)),
            ("height", n(3_600_000.0)),
        ]);
        let smartart = Node::new("SmartArt")
            .keyed("d")
            .prop("frame", frame)
            .prop("layout", "list".into())
            .prop("items", Prop::List(vec!["x".into()]));
        let root = Node::new("Presentation")
            .child(
                Node::new("Master")
                    .prop("id", "m".into())
                    .child(theme())
                    .child(Node::new("Layout").prop("id", "l".into())),
            )
            .child(
                Node::new("Slide")
                    .prop("layout", "l".into())
                    .child(smartart),
            );
        let files = BTreeMap::new();
        let mut built = build_deck(&Registry::new(&PRESENTATION_COMPONENTS), &root, &files)
            .unwrap_or_else(|f| panic!("{f:?}"));
        let diagram = &mut built.deck.diagrams[0];
        diagram.layout = Some(read_part(layout.as_bytes()).unwrap());
        diagram.data = read_part(data.as_bytes()).unwrap();
        diagram.drawing = None;
        let fonts = fonts.then(app_fonts);
        let out = lay_out(built, &files, fonts.as_ref()).unwrap_or_else(|e| panic!("{e}"));
        let out_model = DeckModel::of(&out);
        let drawing = out_model.deck.diagrams[0].drawing.as_ref().map(shapes);
        let _ = send.send((drawing, out_model.layout.diagram_notes.clone()));
    });
    receive
        .recv_timeout(DEADLINE)
        .unwrap_or_else(|e| panic!("the layout pass did not finish: {e}"))
}

fn shapes(d: &dsp::Drawing) -> usize {
    d.sp_tree.as_deref().map_or(0, |t| t.choice.len())
}

#[test]
fn connections_that_close_a_loop_or_give_a_point_two_parents_are_refused() {
    // a under the doc point, b under a, a again under b (a loop), and c under both the doc
    // point and a.
    let points = [point("a", "A"), point("b", "B"), point("c", "C")];
    let links = [
        link("c1", "doc", "a", 0),
        link("c2", "a", "b", 0),
        link("c3", "b", "a", 0),
        link("c4", "doc", "c", 1),
        link("c5", "a", "c", 1),
    ];
    // Every walk the depth, the descendants and the ancestors take.
    let def = boxes(&format!(
        r#"<dgm:choose><dgm:if func="maxDepth" op="gte" val="1"><dgm:forEach axis="des" ptType="node">{BOX}</dgm:forEach></dgm:if></dgm:choose><dgm:forEach axis="ch" ptType="node"><dgm:forEach axis="ancstOrSelf" ptType="node"><dgm:choose><dgm:if func="depth" op="gte" val="1"><dgm:layoutNode name="deep"/></dgm:if></dgm:choose></dgm:forEach></dgm:forEach>"#
    ));
    let d = laid(data(&points, &links), def).expect("a drawing");
    // a, b and c, each once.
    assert_eq!(d, 3);
}

#[test]
fn an_axis_list_that_multiplies_reaches_each_point_once() {
    // From each of 100 points, every point after it: 4950 visits of 99 points.
    let def = boxes(&format!(
        r#"<dgm:forEach axis="follow follow" ptType="node node">{BOX}</dgm:forEach>"#
    ));
    assert_eq!(laid(fan(100), def), Some(99));
}

#[test]
fn a_reference_back_to_its_own_pass_on_the_same_point_is_not_followed() {
    // Each pass over `self` would start two more on the same point.
    let def = boxes(&format!(
        r#"<dgm:forEach axis="ch" ptType="node"><dgm:forEach name="again" axis="self">{BOX}<dgm:forEach ref="again"/><dgm:forEach ref="again"/></dgm:forEach></dgm:forEach>"#
    ));
    let d = laid(fan(3), def).expect("a drawing");
    assert_eq!(d, 3);
}

#[test]
fn a_walk_that_multiplies_past_its_budget_draws_nothing() {
    // Each pass over the descendants starts two more under every point it reaches.
    let def = boxes(&format!(
        r#"<dgm:forEach name="again" axis="des" ptType="node">{BOX}<dgm:forEach ref="again"/><dgm:forEach ref="again"/></dgm:forEach>"#
    ));
    assert!(laid(chain(40), def).is_none());
}

#[test]
fn a_font_size_past_what_a_run_states_is_fitted_from_the_largest() {
    let def = layout(&format!(
        r#"<dgm:layoutNode name="root"><dgm:alg type="lin"/><dgm:constrLst><dgm:constr type="w" for="ch" forName="box" refType="w"/><dgm:constr type="h" for="ch" forName="box" refType="h"/><dgm:constr type="primFontSz" for="ch" forName="box" val="1e300"/></dgm:constrLst><dgm:ruleLst><dgm:rule type="primFontSz" for="ch" forName="box" val="5"/></dgm:ruleLst><dgm:forEach axis="ch" ptType="node">{BOX}</dgm:forEach></dgm:layoutNode>"#
    ));
    let (d, notes) = laid_noted(fan(2), def, false);
    assert_eq!(d, Some(2));
    // A rule that finds its fit spends little of the budget and notes nothing.
    assert!(notes.is_empty(), "{notes:?}");
}

#[test]
fn a_rule_stepping_a_wide_diagram_down_from_the_largest_size_spends_a_bounded_budget() {
    // 500 boxes whose width is their font size in millimetres: stepping the font from 4000
    // pt to 1 pt never makes the row fit, and each step lays out all of them again.
    let def = layout(&format!(
        r#"<dgm:layoutNode name="root"><dgm:alg type="lin"/><dgm:constrLst><dgm:constr type="primFontSz" for="ch" forName="box" val="4000"/><dgm:constr type="w" for="ch" forName="box" refType="primFontSz" refFor="ch" refForName="box"/><dgm:constr type="h" for="ch" forName="box" refType="h"/></dgm:constrLst><dgm:ruleLst><dgm:rule type="primFontSz" for="ch" forName="box" val="1"/></dgm:ruleLst><dgm:forEach axis="ch" ptType="node">{BOX}</dgm:forEach></dgm:layoutNode>"#
    ));
    let (d, notes) = laid_noted(fan(500), def, false);
    assert_eq!(d, Some(500));
    assert_eq!(
        notes,
        vec![DiagramNote {
            slide: 0,
            rel: notes.first().map(|n| n.rel.clone()).unwrap_or_default(),
            note: Note::RuleWorkSpent,
        }]
    );
}

#[test]
fn a_rule_whose_step_leaves_the_overflow_as_it_was_stops_stepping() {
    // 500 boxes as wide as their row that carry no text, so that the font size changes
    // nothing: a run of steps that leaves the overflow as it was ends the countdown from
    // 4000 pt, so the budget is not spent.
    let def = layout(&format!(
        r#"<dgm:layoutNode name="root"><dgm:alg type="lin"/><dgm:constrLst><dgm:constr type="w" for="ch" forName="box" refType="w"/><dgm:constr type="h" for="ch" forName="box" refType="h"/><dgm:constr type="primFontSz" for="ch" forName="box" val="4000"/></dgm:constrLst><dgm:ruleLst><dgm:rule type="primFontSz" for="ch" forName="box" val="1"/></dgm:ruleLst><dgm:forEach axis="ch" ptType="node">{SHAPE}</dgm:forEach></dgm:layoutNode>"#
    ));
    let (d, notes) = laid_noted(fan(500), def, false);
    assert_eq!(d, Some(500));
    assert!(notes.is_empty(), "{notes:?}");
}

#[test]
fn many_text_groups_counting_down_from_the_largest_size_are_bounded() {
    // Forty boxes, each its own group from 4000 pt down to 1 pt, measured in the app fonts.
    let def = layout(&format!(
        r#"<dgm:layoutNode name="root"><dgm:alg type="lin"/><dgm:constrLst><dgm:constr type="w" for="ch" forName="box" refType="w"/><dgm:constr type="h" for="ch" forName="box" refType="h"/><dgm:constr type="primFontSz" for="ch" forName="box" val="4000"/></dgm:constrLst><dgm:ruleLst><dgm:rule type="primFontSz" for="ch" forName="box" val="1"/></dgm:ruleLst><dgm:forEach axis="ch" ptType="node">{BOX}</dgm:forEach></dgm:layoutNode>"#
    ));
    assert_eq!(laid_in(fan(40), def, true), Some(40));
}

#[test]
fn a_ring_start_and_span_past_a_whole_turn_are_taken_within_one() {
    let def = layout(&format!(
        r#"<dgm:layoutNode name="root"><dgm:alg type="cycle"><dgm:param type="stAng" val="1e17"/><dgm:param type="spanAng" val="1e17"/></dgm:alg><dgm:constrLst><dgm:constr type="w" for="ch" forName="box" refType="w" fact="0.2"/><dgm:constr type="h" for="ch" forName="box" refType="w" refFor="ch" refForName="box"/></dgm:constrLst><dgm:forEach axis="ch" ptType="node">{BOX}</dgm:forEach></dgm:layoutNode>"#
    ));
    let d = laid(fan(5), def).expect("a drawing");
    assert_eq!(d, 5);
}

/// A deck whose one point carries `bytes` bytes of text, in a text box.
fn long_text(bytes: usize) -> String {
    data(
        &[point("p0", &"a".repeat(bytes))],
        &[link("c0", "doc", "p0", 0)],
    )
}

#[test]
fn a_text_too_long_to_measure_is_not_measured_and_the_layout_says_so() {
    // The measurement cache holds a hash of the text, never the text; a text past what one
    // measurement may be asked about is left unmeasured and the diagram notes that its
    // rules were cut short.
    let def = layout(&format!(
        r#"<dgm:layoutNode name="root"><dgm:alg type="lin"/><dgm:constrLst><dgm:constr type="primFontSz" for="ch" forName="box" val="40"/></dgm:constrLst><dgm:ruleLst><dgm:rule type="primFontSz" for="ch" forName="box" val="5"/></dgm:ruleLst><dgm:forEach axis="ch" ptType="node">{BOX}</dgm:forEach></dgm:layoutNode>"#
    ));
    let (d, notes) = laid_noted(long_text(2_000_000), def.clone(), true);
    assert_eq!(d, Some(1));
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert_eq!(notes[0].note, Note::RuleWorkSpent);
    let (_, short) = laid_noted(long_text(100), def, true);
    assert!(short.is_empty(), "{short:?}");
}

/// Columns each holding a text node that grows, the heights tied by `op="equ"`.
fn tied_columns() -> String {
    layout(
        r#"<dgm:layoutNode name="root"><dgm:alg type="lin"/><dgm:constrLst><dgm:constr type="w" for="ch" forName="col" refType="w" fact="0.001"/><dgm:constr type="h" for="ch" forName="col" refType="h"/><dgm:constr op="equ" type="h" for="des" forName="t"/></dgm:constrLst><dgm:forEach axis="ch" ptType="node"><dgm:layoutNode name="col"><dgm:alg type="composite"/><dgm:shape/><dgm:presOf/><dgm:constrLst><dgm:constr type="w" for="ch" forName="t" refType="w"/><dgm:constr type="h" for="ch" forName="t" val="5"/></dgm:constrLst><dgm:layoutNode name="t" styleLbl="node1"><dgm:alg type="tx"/><dgm:shape type="rect"/><dgm:presOf axis="self"/><dgm:ruleLst><dgm:rule type="h" val="INF"/></dgm:ruleLst></dgm:layoutNode></dgm:layoutNode></dgm:forEach></dgm:layoutNode>"#,
    )
}

#[test]
fn thousands_of_text_nodes_tied_on_their_height_are_left_to_their_own_text() {
    // A group past the bound of tied members is not equalised, and the diagram notes it.
    let (d, notes) = laid_noted(fan(1500), tied_columns(), true);
    assert_eq!(d, Some(1500));
    assert!(
        notes.iter().any(|n| n.note == Note::RuleWorkSpent),
        "{notes:?}"
    );
    let (d, notes) = laid_noted(fan(20), tied_columns(), true);
    assert_eq!(d, Some(20));
    assert!(notes.is_empty(), "{notes:?}");
}

/// Nested nodes each writing 26 `userX` values from its spacing for its children: a value read
/// again by reference asks the node that wrote it, which asks its own, 26 ways at every
/// level.
fn user_value_chain(levels: usize) -> String {
    let users: String = ('A'..='Z')
        .map(|c| format!(r#"<dgm:constr type="user{c}" for="ch" refType="sp"/>"#))
        .collect();
    let mut body = String::from(
        r#"<dgm:layoutNode name="leaf"><dgm:alg type="sp"/><dgm:shape/><dgm:presOf/></dgm:layoutNode>"#,
    );
    for k in (0..levels).rev() {
        body = format!(
            r#"<dgm:layoutNode name="n{k}"><dgm:alg type="composite"/><dgm:shape/><dgm:presOf/><dgm:constrLst><dgm:constr type="sp" val="1"/>{users}</dgm:constrLst>{body}</dgm:layoutNode>"#
        );
    }
    layout(&body)
}

#[test]
fn user_values_read_again_through_many_levels_spend_a_bounded_budget() {
    // 26 values at each of ten levels would be 26^9 evaluations; the budget ends them.
    let (d, notes) = laid_noted(fan(1), user_value_chain(10), false);
    let _ = d;
    assert!(
        notes.iter().any(|n| n.note == Note::RuleWorkSpent),
        "{notes:?}"
    );
}
