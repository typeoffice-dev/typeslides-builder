//! What a diagram states of itself as a whole: the 3D scene of its quick style
//! (`dgm:styleDef/dgm:scene3d`), its background (`dgm:bg`) and its outline and effects
//! (`dgm:whole`).
//!
//! PowerPoint 16.114 (`testing/powerpoint-probes/smartart-scenes`):
//!
//! * The scene is a group's: its camera turns and zooms every shape about the centre of the box the
//!   shapes take together, a turned one by the box covering it, and its rig lights them, the scenes
//!   the shapes state themselves left aside. A scene that states nothing but the default one
//!   (`orthographicFront`, lit by `threePt` from `t`) counts as none, and the shapes' own hold.
//! * The background is the frame's rectangle behind the shapes and the outline the same rectangle
//!   in front of them. Neither stands in the scene.
//! * The effects are a group's: cast from the background, the shapes and the outline together. The
//!   background's own fall on it alone.

use typecore_draw::{Affine, Point, Rect};
use typecore_model::parts::Diagram;
use typecore_model::relationship::Relationship;
use typecore_model::schema::a::{
    BackgroundFormattingChoice2Choice as OwnEffects, BackgroundFormattingChoiceChoice as Ground,
    GroupShapePropertiesChoice2Choice as GroupEffects, ShapePropertiesChoice2Choice as Fill,
    ShapePropertiesChoice3Choice as ShapeEffects, WholeE2oFormattingChoiceChoice as WholeEffects,
};
use typecore_model::schema::{a, dsp};
use typecore_ooxml::Emu;
use typecore_render::renderer::GroupScene;
use typecore_render::three_d::spec::{SceneSpec, scene_spec};
use typecore_render::transform::{Frame, covering_box};
use typeslides_model::canvas::text_only_properties;
use typeslides_model::resolve::{Placed, Scope};
use typeslides_model::schema::p;

/// What a diagram draws round its shapes and sees them through.
pub(crate) struct DiagramWhole<'d> {
    /// The box the diagram's shapes take together, in the frame's space.
    pub bounds: Frame,
    /// The scene all shapes stand in; `None` where each stands in its own.
    pub scene: Option<SceneSpec>,
    pub background: Option<p::GroupShapeChoiceChoice>,
    /// What the background's pictures are found through.
    pub background_rels: &'d [Relationship],
    pub outline: Option<p::GroupShapeChoiceChoice>,
}

impl<'d> DiagramWhole<'d> {
    /// What `diagram` states of itself, whose drawing holds `shapes` and which `frame` shows;
    /// `None` where it states nothing.
    pub(crate) fn of(
        diagram: &'d Diagram,
        shapes: &dsp::GroupShape,
        scope: &Scope<'d>,
        frame: &p::GraphicalObjectFrame,
    ) -> Option<Self> {
        let scene = diagram
            .style
            .as_ref()
            .and_then(|style| style.scene3d.as_deref())
            .map(scene_spec)
            .filter(|scene| *scene != SceneSpec::default());
        let ground = diagram.data.bg.as_deref().and_then(ground_of);
        let whole = diagram.data.whole.as_deref();
        let line = whole.and_then(|whole| whole.ln.as_deref());
        if scene.is_none() && ground.is_none() && line.is_none() && effects_of(diagram).is_none() {
            return None;
        }
        let size = scope
            .transform(Placed::Frame(frame))
            .and_then(|xfrm| xfrm.value.ext.clone());
        let boxed = |change: &dyn Fn(&mut a::ShapeProperties)| {
            let mut properties = text_only_properties(a::Transform2D {
                off: Some(Box::new(a::Point2D {
                    x: Some(Emu(0)),
                    y: Some(Emu(0)),
                    ..a::Point2D::default()
                })),
                ext: size.clone(),
                ..a::Transform2D::default()
            });
            change(&mut properties);
            p::GroupShapeChoiceChoice::Sp(Box::new(p::Shape {
                sp_pr: Some(Box::new(properties)),
                ..p::Shape::default()
            }))
        };
        Some(Self {
            bounds: bounds_of(shapes),
            scene,
            background: ground.map(|(fill, effects)| {
                boxed(&|properties| {
                    properties.choice_2 = Some(fill.clone());
                    if effects.is_some() {
                        properties.choice_3.clone_from(&effects);
                    }
                })
            }),
            background_rels: &diagram.data_rels,
            outline: line
                .map(|line| boxed(&|properties| properties.ln = Some(Box::new(line.clone())))),
        })
    }

    /// The scene the shapes stand in where `to_page` maps the frame's space to the page.
    pub(crate) fn scene_on(&self, to_page: Affine) -> Option<GroupScene> {
        let centre = to_page.apply(Point {
            x: self.bounds.x + self.bounds.w / 2.0,
            y: self.bounds.y + self.bounds.h / 2.0,
        });
        self.scene.clone().map(|scene| GroupScene {
            scene,
            centre: (centre.x, centre.y),
        })
    }
}

/// The fill and the effects of a background that paints something.
fn ground_of(bg: &a::BackgroundFormatting) -> Option<(Fill, Option<ShapeEffects>)> {
    let fill = match bg.choice.clone()? {
        Ground::NoFill(_) | Ground::GrpFill(_) => return None,
        Ground::SolidFill(fill) => Fill::SolidFill(fill),
        Ground::GradFill(fill) => Fill::GradFill(fill),
        Ground::BlipFill(fill) => Fill::BlipFill(fill),
        Ground::PattFill(fill) => Fill::PattFill(fill),
    };
    let effects = bg.choice_2.clone().map(|effects| match effects {
        OwnEffects::EffectLst(list) => ShapeEffects::EffectLst(list),
        OwnEffects::EffectDag(graph) => ShapeEffects::EffectDag(graph),
    });
    Some((fill, effects))
}

/// The effects of the whole of `diagram` as those of the group its shapes stand in; `None` where it
/// states none.
pub(crate) fn effects_of(diagram: &Diagram) -> Option<Box<a::GroupShapeProperties>> {
    let whole = diagram.data.whole.as_deref()?;
    let effects = match whole.choice.clone()? {
        WholeEffects::EffectLst(list) => GroupEffects::EffectLst(list),
        WholeEffects::EffectDag(graph) => GroupEffects::EffectDag(graph),
    };
    Some(Box::new(a::GroupShapeProperties {
        choice_2: Some(effects),
        ..a::GroupShapeProperties::default()
    }))
}

/// The box `shapes` take together, each by the box covering it as it is turned; an empty one for
/// shapes that state no place.
fn bounds_of(shapes: &dsp::GroupShape) -> Frame {
    let frames = shapes.choice.iter().filter_map(|child| match child {
        dsp::GroupShapeChoiceChoice::Sp(shape) => {
            shape.sp_pr.as_deref()?.xfrm.as_deref().map(Frame::of)
        }
        dsp::GroupShapeChoiceChoice::GrpSp(group) => {
            let xfrm = group.grp_sp_pr.as_deref()?.xfrm.as_deref();
            xfrm.map(Frame::of_group)
        }
    });
    frames
        .map(|frame| {
            let (x, y, w, h) = covering_box(frame.rotation, frame.w, frame.h);
            Rect::new(frame.x + x, frame.y + y, w, h)
        })
        .reduce(Rect::union)
        .map_or_else(Frame::default, |all| Frame {
            x: all.x,
            y: all.y,
            w: all.width,
            h: all.height,
            ..Frame::default()
        })
}
