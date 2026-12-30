//! A diagram's drawing (`dsp:drawing`) as the presentation shapes it mirrors, which the
//! presentation's walk draws in the diagram's frame.

use typecore_model::parts::Diagram;
use typecore_model::relationship::{RelTarget, Relationship};
use typecore_model::schema::{a, dsp};
use typecore_ooxml::Angle;
use typeslides_model::canvas::text_only_properties;
use typeslides_model::resolve::Scope;
use typeslides_model::schema::p;

use crate::diagram_whole::{self, DiagramWhole};
use crate::frame_shapes::FrameShapes;
use typecore_render::diagram::diagram_rel;
use typecore_render::resources::DrawingResources;

/// A whole turn, in the 60000ths of a degree of `ST_Angle`.
const FULL_TURN: i64 = 360 * 60_000;

/// The diagram `frame` shows with its drawing, where `rels` names its data part and the deck
/// holds a drawing for it.
pub(crate) fn drawing_of<'d>(
    resources: &dyn DrawingResources<'d>,
    rels: &[Relationship],
    frame: &p::GraphicalObjectFrame,
) -> Option<(&'d Diagram, &'d dsp::Drawing)> {
    let id = diagram_rel(frame.graphic.as_deref())?;
    let index = rels
        .iter()
        .find(|rel| rel.id == id)
        .and_then(|rel| match rel.target {
            RelTarget::Diagram(i) => Some(i),
            _ => None,
        })?;
    let diagram = resources.diagram(index)?;
    Some((diagram, diagram.drawing.as_ref()?))
}

/// The shapes of `drawing`, the drawing of `diagram`, as presentation shapes in the EMU space of
/// `frame`, which shows it, their pictures found through the drawing part's relationships, with
/// what the diagram states of itself as a whole.
pub(crate) fn shapes_of<'d>(
    diagram: &'d Diagram,
    drawing: &'d dsp::Drawing,
    scope: &Scope<'d>,
    frame: &p::GraphicalObjectFrame,
) -> Option<FrameShapes<'d>> {
    let tree = drawing.sp_tree.as_deref()?;
    Some(FrameShapes {
        tree: p::GroupShape {
            grp_sp_pr: diagram_whole::effects_of(diagram),
            choice: children(tree),
            ..p::GroupShape::default()
        },
        rels: &diagram.drawing_rels,
        chart: None,
        whole: DiagramWhole::of(diagram, tree, scope, frame),
    })
}

/// The children of a drawing's group as the presentation elements they mirror, a shape
/// stating its own text rectangle followed by its text.
fn children(g: &dsp::GroupShape) -> Vec<p::GroupShapeChoiceChoice> {
    let mut out = Vec::with_capacity(g.choice.len());
    for c in &g.choice {
        match c {
            dsp::GroupShapeChoiceChoice::Sp(s) => {
                let (drawn, text) = shapes(s);
                out.push(p::GroupShapeChoiceChoice::Sp(Box::new(drawn)));
                out.extend(text.map(|t| p::GroupShapeChoiceChoice::Sp(Box::new(t))));
            }
            dsp::GroupShapeChoiceChoice::GrpSp(group) => {
                out.push(p::GroupShapeChoiceChoice::GrpSp(Box::new(p::GroupShape {
                    nv_grp_sp_pr: Some(Box::new(p::GroupShapeNonVisual {
                        c_nv_pr: group
                            .nv_grp_sp_pr
                            .as_deref()
                            .and_then(|n| n.c_nv_pr.clone()),
                        c_nv_grp_sp_pr: group
                            .nv_grp_sp_pr
                            .as_deref()
                            .and_then(|n| n.c_nv_grp_sp_pr.clone()),
                        nv_pr: Some(Box::default()),
                        ..p::GroupShapeNonVisual::default()
                    })),
                    grp_sp_pr: group.grp_sp_pr.clone(),
                    choice: children(group),
                    ..p::GroupShape::default()
                })));
            }
        }
    }
    out
}

/// The turn of a node's text on the slide: the turn of its shape and that of its text
/// rectangle, `own`, together. PowerPoint writes words that stay upright on a node turned a
/// quarter turn with the turn back.
fn turned_with(shape: Option<&a::ShapeProperties>, own: Option<Angle>) -> Option<Angle> {
    let shape = shape.and_then(|sp_pr| sp_pr.xfrm.as_deref()?.rot);
    match (shape, own) {
        (Some(shape), Some(own)) => Some(Angle(shape.0.saturating_add(own.0) % FULL_TURN)),
        (turn, None) | (None, turn) => turn,
    }
}

/// A `dsp:sp` as the `p:sp` it mirrors, and, where it states a text rectangle and holds
/// text, the text-only shape on that rectangle (its text moved off the first).
fn shapes(s: &dsp::Shape) -> (p::Shape, Option<p::Shape>) {
    let nv = s.nv_sp_pr.as_deref();
    let nv_sp_pr = p::ShapeNonVisual {
        c_nv_pr: nv.and_then(|n| n.c_nv_pr.clone()),
        c_nv_sp_pr: nv.and_then(|n| n.c_nv_sp_pr.clone()),
        nv_pr: Some(Box::default()),
        ..p::ShapeNonVisual::default()
    };
    let drawn = p::Shape {
        nv_sp_pr: Some(Box::new(nv_sp_pr.clone())),
        sp_pr: s.sp_pr.clone(),
        style: s.style.clone(),
        tx_body: s.tx_body.clone(),
        ..p::Shape::default()
    };
    let (Some(tx_xfrm), Some(_)) = (s.tx_xfrm.as_deref(), s.tx_body.as_deref()) else {
        return (drawn, None);
    };
    let text_xfrm = a::Transform2D {
        rot: turned_with(s.sp_pr.as_deref(), tx_xfrm.rot),
        ..tx_xfrm.clone()
    };
    let text = p::Shape {
        nv_sp_pr: Some(Box::new(nv_sp_pr)),
        sp_pr: Some(Box::new(text_only_properties(text_xfrm))),
        style: s.style.clone(),
        tx_body: s.tx_body.clone(),
        ..p::Shape::default()
    };
    (
        p::Shape {
            tx_body: None,
            ..drawn
        },
        Some(text),
    )
}
