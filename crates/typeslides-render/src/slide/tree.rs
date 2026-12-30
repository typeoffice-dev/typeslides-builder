//! A shape tree drawn element by element, groups entered.

use typecore_draw::{Affine, Group, Item, NodeKey, Point};
use typecore_model::element::{ElementKind, FrameContent, Locks, NonVisual};
use typecore_model::resolve::Source;
use typecore_model::schema::a;
use typecore_ooxml::{Choice, Element};
use typeslides_model::element::presentation;
use typeslides_model::resolve::Placed;
use typeslides_model::schema::p;

use super::walker::Walker;
use super::{GroupScene, Place, Renderer, SlidePart};
use crate::grayscale::{self, ColourMode, Shown};
use crate::{canvas, ink, ole, table};
use typecore_render::boxes::edit::Record;
use typecore_render::effects::group::{GroupPlace, is_cast_together};
use typecore_render::error::RenderError;
use typecore_render::three_d::spec::scene_spec;
use typecore_render::transform::{Frame, child_space};
use typecore_render::{chart, connector, diagram, model3d, picture, shape};

/// Why a graphic frame is not drawn: it shows none of a table, an OLE object's preview, a
/// chart, an extended chart, a diagram and a locked canvas, the graphic content the renderer
/// knows, and the deck stores no picture of it. PowerPoint asks to repair a deck whose frame
/// shows content it does not know either (`testing/powerpoint-probes/frames-and-pictures`).
pub(crate) const GRAPHIC_FRAME: &str = "a graphic frame of content the renderer does not know";

/// What a frame of content the renderer does not know, drawn from the picture the deck
/// stores of it, approximates: PowerPoint asks to repair a deck whose chosen frame shows
/// content it does not know, and draws a stored picture only from an `mc:Fallback` whose
/// `mc:Choice` requires a namespace it does not know (`frames-and-pictures`).
pub(crate) const FRAME_PICTURE: &str =
    "a graphic frame drawn from the picture the deck stores of it";

/// Every element of the shape tree `tree` of `part`, drawn.
pub(crate) fn draw_tree<'a>(
    r: &mut Renderer<'a>,
    walker: &Walker<'a>,
    part: &SlidePart<'a>,
    tree: &'a p::GroupShape,
) -> Result<Vec<Item>, RenderError> {
    draw_children(
        r,
        walker,
        part,
        &top_place(tree),
        tree,
        &format!("{}/", part.key),
        true,
    )
}

/// The `p:cNvPr` of an element, where it has one.
fn c_nv_pr(child: &p::GroupShapeChoiceChoice) -> Option<&a::NonVisualDrawingProps> {
    match child {
        p::GroupShapeChoiceChoice::Sp(s) => s.nv_sp_pr.as_deref()?.c_nv_pr.as_deref(),
        p::GroupShapeChoiceChoice::GrpSp(g) => g.nv_grp_sp_pr.as_deref()?.c_nv_pr.as_deref(),
        p::GroupShapeChoiceChoice::GraphicFrame(f) => {
            f.nv_graphic_frame_pr.as_deref()?.c_nv_pr.as_deref()
        }
        p::GroupShapeChoiceChoice::CxnSp(c) => c.nv_cxn_sp_pr.as_deref()?.c_nv_pr.as_deref(),
        p::GroupShapeChoiceChoice::Pic(pic) => pic.nv_pic_pr.as_deref()?.c_nv_pr.as_deref(),
        p::GroupShapeChoiceChoice::ContentPart(_) | p::GroupShapeChoiceChoice::ContentPart14(_) => {
            None
        }
    }
}

/// Whether an element is a placeholder.
fn is_placeholder(child: &p::GroupShapeChoiceChoice) -> bool {
    Placed::of(child).and_then(Placed::placeholder).is_some()
}

/// The children of `group`, each keyed `prefix` and its index. `top` is true
/// for a part's own shape tree, where a master's or a layout's placeholders
/// stand.
pub(crate) fn draw_children<'a>(
    r: &mut Renderer<'a>,
    walker: &Walker<'a>,
    part: &SlidePart<'a>,
    place: &Place<'a>,
    group: &'a p::GroupShape,
    prefix: &str,
    top: bool,
) -> Result<Vec<Item>, RenderError> {
    let mut items = Vec::new();
    for (index, child) in group.choice.iter().enumerate() {
        if is_hidden(child) {
            continue;
        }
        if top && !part.is_slide && is_placeholder(child) {
            continue;
        }
        let key = format!("{prefix}{index}");
        if !r.draws(&key) {
            continue;
        }
        let drawn = draw_child(r, walker, part, place, child, &key)?;
        if kept_alternate(group, index) {
            r.record_kept(&key);
        }
        items.extend(drawn);
    }
    Ok(items)
}

/// Whether `group`'s child `index` was read from the `mc:Fallback` of an
/// `mc:AlternateContent` whose other branches are kept as written (an `mc:Choice` requiring a
/// namespace the reader does not know, such as a slide zoom's): the element stands for
/// content kept as written. An alternate's position counts every declared child, so the
/// group's own properties stand before its shapes.
fn kept_alternate(group: &p::GroupShape, index: usize) -> bool {
    let before = usize::from(group.nv_grp_sp_pr.is_some()) + usize::from(group.grp_sp_pr.is_some());
    let at = before + index;
    // In the order read, none over another.
    let alternates = &group.unknown.alternates;
    let next = alternates.partition_point(|alt| alt.at + alt.count <= at);
    alternates.get(next).is_some_and(|alt| {
        alt.chosen_fallback && alt.at <= at && alt.branches.iter().any(Option::is_some)
    })
}

/// Whether `child` states a link, for a press or for the pointer.
fn is_linked(child: &p::GroupShapeChoiceChoice) -> bool {
    c_nv_pr(child).is_some_and(|c| c.hlink_click.is_some() || c.hlink_hover.is_some())
}

/// One element of a shape tree, keyed `key`; `None` for one that draws
/// nothing. The geometry of an element with a link, and of what is drawn in it, is recorded
/// whether or not edit geometry is asked for: a link answers on the element itself
/// (`LinkAreas::answering`).
pub(crate) fn draw_child<'a>(
    r: &mut Renderer<'a>,
    walker: &Walker<'a>,
    part: &SlidePart<'a>,
    place: &Place<'a>,
    child: &'a p::GroupShapeChoiceChoice,
    key: &str,
) -> Result<Option<Item>, RenderError> {
    let asked = r.records_elements;
    r.records_elements = asked || is_linked(child);
    let drawn = draw_recorded(r, walker, part, place, child, key);
    r.records_elements = asked;
    drawn
}

/// One element of a shape tree and, where the renderer records elements, its geometry.
fn draw_recorded<'a>(
    r: &mut Renderer<'a>,
    walker: &Walker<'a>,
    part: &SlidePart<'a>,
    place: &Place<'a>,
    child: &'a p::GroupShapeChoiceChoice,
    key: &str,
) -> Result<Option<Item>, RenderError> {
    let is_lit = walker.colour != ColourMode::Colour && in_scene(part, place, child);
    r.raised = is_lit
        .then(|| grayscale::raised(walker.colour, shown(child)))
        .flatten();
    let mut drawn = draw_element(r, walker, part, place, child, key)?;
    // A group's children were each toned as they were drawn.
    if walker.colour != ColourMode::Colour
        && !matches!(child, p::GroupShapeChoiceChoice::GrpSp(_))
        && let Some(item) = drawn.take()
    {
        drawn = grayscale::element(item, walker.colour, shown(child), is_lit)?;
    }
    if r.records_elements && drawn.is_some() {
        record_boxed(r, walker, part, place, child, key)?;
    }
    Ok(drawn)
}

/// Whether `child` is an element a 3D scene lights, the one its properties give or that of a group
/// around it: a shape, a connector or a picture, an embedded object's preview among them.
fn in_scene<'a>(
    part: &SlidePart<'a>,
    place: &Place<'_>,
    child: &'a p::GroupShapeChoiceChoice,
) -> bool {
    use p::GroupShapeChoiceChoice as Child;
    let scope = &part.scope;
    let applied = match child {
        Child::Sp(shape) => scope.shape_properties(shape),
        Child::CxnSp(connector) => scope.connector_properties(connector),
        Child::Pic(picture) => scope.picture_properties(picture),
        Child::GraphicFrame(frame) => match ole::preview(frame) {
            Some(picture) => scope.picture_properties(picture),
            None => return false,
        },
        _ => return false,
    };
    place.scene.is_some() || applied.scene.is_some()
}

/// What `child` shows, for its tones in output that is not in colour: a chart, a table, a picture
/// or a shape, with the black-and-white mode it states (`a:spPr@bwMode`), which a graphic frame's
/// is not read for.
fn shown(child: &p::GroupShapeChoiceChoice) -> Shown<'_> {
    use a::GraphicalObjectDataContentChoice as Data;
    use p::GroupShapeChoiceChoice as Child;
    match child {
        Child::Sp(s) => Shown::Shape(s.sp_pr.as_deref().and_then(|s| s.bw_mode.as_ref())),
        Child::CxnSp(c) => Shown::Shape(c.sp_pr.as_deref().and_then(|s| s.bw_mode.as_ref())),
        Child::Pic(pic) => Shown::Picture(pic.sp_pr.as_deref().and_then(|s| s.bw_mode.as_ref())),
        Child::GraphicFrame(f) if table::table_of(f).is_some() => Shown::Table,
        Child::GraphicFrame(f) => f
            .graphic
            .as_deref()
            .and_then(|g| g.graphic_data.as_deref())
            .into_iter()
            .flat_map(|data| &data.content)
            .find_map(|content| match content {
                Data::Chart(_) | Data::ChartEx(_) => Some(Shown::Chart),
                Data::OleObj(_) => Some(Shown::Picture(None)),
                _ => None,
            })
            .unwrap_or(Shown::Shape(None)),
        _ => Shown::Shape(None),
    }
}

/// Records a drawn picture or graphic frame for edit mode: a picture by the geometry it is
/// cut to, a graphic frame by its box. Shapes, connectors and groups record themselves.
fn record_boxed<'a>(
    r: &mut Renderer<'a>,
    walker: &Walker<'a>,
    part: &SlidePart<'a>,
    place: &Place<'a>,
    child: &'a p::GroupShapeChoiceChoice,
    key: &str,
) -> Result<(), RenderError> {
    let (kind, placed) = match child {
        p::GroupShapeChoiceChoice::Pic(pic) => (ElementKind::Picture, Placed::Picture(pic)),
        p::GroupShapeChoiceChoice::GraphicFrame(f) => (ElementKind::Frame, Placed::Frame(f)),
        _ => return Ok(()),
    };
    let Some(xfrm) = part.scope.transform(placed) else {
        return Ok(());
    };
    let (geometry, line_width) = match child {
        p::GroupShapeChoiceChoice::Pic(pic) => {
            let applied = part.scope.picture_properties(pic);
            let line = r.paints(part).outline(&applied.line)?;
            let geometry = r.geometry(key, applied.geometry.as_ref().map(|g| g.value));
            (Some(geometry), line.map_or(0.0, |o| o.width))
        }
        _ => (None, 0.0),
    };
    r.record_element(
        Record {
            key,
            part_key: part.key,
            own_part: part.is_slide,
            kind,
            id: c_nv_pr(child).and_then(|c| c.id),
            glue: [None, None],
            holds: match child {
                p::GroupShapeChoiceChoice::GraphicFrame(f) => {
                    Some(FrameContent::of(presentation::frame_view(f).graphic))
                }
                _ => None,
            },
            frame: Frame::of(xfrm.value),
            frame_inherited: xfrm.source != Source::Own,
            to_page: place.to_page,
            geometry: geometry.as_ref(),
            fills: true,
            line_width,
            text: false,
            locks: match child {
                p::GroupShapeChoiceChoice::Pic(pic) => presentation::picture_locks(pic),
                p::GroupShapeChoiceChoice::GraphicFrame(f) => presentation::frame_locks(f),
                _ => Locks::default(),
            },
        },
        &|f| child.walk(f),
        walker.cells_of(key),
    );
    // An OLE frame draws its preview picture too; only a picture's record takes the crop.
    if kind == ElementKind::Picture {
        r.record_crop(key);
    } else {
        r.drawn_crop = None;
    }
    Ok(())
}

/// One element of a shape tree drawn, keyed `key`.
///
/// Drawing goes one level deeper for each group inside another, so what a level takes of the
/// stack is a group's own: each other kind of element is drawn by a function that is never
/// merged into this one, whose frame would then hold what drawing any of them needs.
fn draw_element<'a>(
    r: &mut Renderer<'a>,
    walker: &Walker<'a>,
    part: &SlidePart<'a>,
    place: &Place<'a>,
    child: &'a p::GroupShapeChoiceChoice,
    key: &str,
) -> Result<Option<Item>, RenderError> {
    match child {
        p::GroupShapeChoiceChoice::Sp(s) => draw_shape(r, part, place, s, key),
        p::GroupShapeChoiceChoice::CxnSp(c) => draw_connector(r, part, place, c, key),
        p::GroupShapeChoiceChoice::GrpSp(g) => draw_group(r, walker, part, place, g, key),
        p::GroupShapeChoiceChoice::Pic(pic) => draw_picture(r, part, place, pic, key),
        p::GroupShapeChoiceChoice::GraphicFrame(f) => draw_frame(r, walker, part, place, f, key),
        // Hidden ink draws nothing and so records no element to select.
        p::GroupShapeChoiceChoice::ContentPart(_) if walker.hide_ink => Ok(None),
        p::GroupShapeChoiceChoice::ContentPart(c) => draw_ink(r, walker, part, place, c, key),
        // PowerPoint draws nothing for a `p14:contentPart`.
        p::GroupShapeChoiceChoice::ContentPart14(_) => Ok(None),
    }
}

#[inline(never)]
fn draw_shape<'a>(
    r: &mut Renderer<'a>,
    part: &SlidePart<'a>,
    place: &Place<'a>,
    s: &'a p::Shape,
    key: &str,
) -> Result<Option<Item>, RenderError> {
    let view = presentation::shape_view(s);
    shape::draw(r, part, place, &view, &|f| s.walk(f), key)
}

#[inline(never)]
fn draw_connector<'a>(
    r: &mut Renderer<'a>,
    part: &SlidePart<'a>,
    place: &Place<'a>,
    c: &'a p::Connector,
    key: &str,
) -> Result<Option<Item>, RenderError> {
    let view = presentation::connector_view(c);
    connector::draw(r, part, place, &view, &|f| c.walk(f), key)
}

#[inline(never)]
fn draw_picture<'a>(
    r: &mut Renderer<'a>,
    part: &SlidePart<'a>,
    place: &Place<'a>,
    pic: &'a p::Picture,
    key: &str,
) -> Result<Option<Item>, RenderError> {
    picture::draw(r, part, place, &presentation::picture_view(pic), key)
}

#[inline(never)]
fn draw_ink<'a>(
    r: &mut Renderer<'a>,
    walker: &Walker<'a>,
    part: &SlidePart<'a>,
    place: &Place<'a>,
    c: &'a p::ContentPart,
    key: &str,
) -> Result<Option<Item>, RenderError> {
    ink::draw(r, walker, part, place, c, key)
}

/// A graphic frame: the first of what it can show that it does show.
#[inline(never)]
fn draw_frame<'a>(
    r: &mut Renderer<'a>,
    walker: &Walker<'a>,
    part: &SlidePart<'a>,
    place: &Place<'a>,
    f: &'a p::GraphicalObjectFrame,
    key: &str,
) -> Result<Option<Item>, RenderError> {
    let view = presentation::frame_view(f);
    if let Some(drawn) = ole::draw(r, part, place, f, key)? {
        return Ok(drawn);
    }
    if let Some(t) = table::table_of(f) {
        return table::draw(r, walker, part, place, f, t, key);
    }
    if let Some(drawn) = chart::draw(r, part, place, &view, key)? {
        return Ok(drawn);
    }
    if let Some(drawn) = chart::chartex::draw(r, part, place, &view, key)? {
        return Ok(drawn);
    }
    if let Some(drawn) = diagram::draw(r, part, place, &view, key)? {
        return Ok(drawn);
    }
    if let Some(drawn) = canvas::draw(r, walker, part, place, f, key)? {
        return Ok(drawn);
    }
    if let Some(drawn) = model3d::draw(r, part, place, &view, key)? {
        return Ok(drawn);
    }
    unknown_frame(r, walker, part, place, f, key)
}

/// A graphic frame of content the renderer does not know: the picture the deck stores of
/// it, where it stores one, drawn and reported as approximated; nothing otherwise.
fn unknown_frame<'a>(
    r: &mut Renderer<'a>,
    walker: &Walker<'a>,
    part: &SlidePart<'a>,
    place: &Place<'a>,
    frame: &'a p::GraphicalObjectFrame,
    key: &str,
) -> Result<Option<Item>, RenderError> {
    let Some(stored) = walker
        .frames
        .and_then(|all| all.fallback(&presentation::frame_view(frame)))
    else {
        r.not_drawn(key, GRAPHIC_FRAME)?;
        return Ok(None);
    };
    r.approximated(key, FRAME_PICTURE);
    picture::draw(r, part, place, &stored, key)
}

/// Whether an element is hidden (`p:cNvPr @hidden`).
pub(crate) fn is_hidden(child: &p::GroupShapeChoiceChoice) -> bool {
    c_nv_pr(child).and_then(|c| c.hidden).unwrap_or(false)
}

/// The place of an element at the top of a part's shape tree.
pub(crate) fn top_place<'a>(tree: &'a p::GroupShape) -> Place<'a> {
    Place {
        to_page: Affine::IDENTITY,
        ancestors: vec![presentation::group_view(tree)],
        stroke_scale: 1.0,
        scene: None,
        grouped: false,
    }
}

/// A `p:grpSp`: its children drawn in its child space, placed in its box.
#[inline(never)]
fn draw_group<'a>(
    r: &mut Renderer<'a>,
    walker: &Walker<'a>,
    part: &SlidePart<'a>,
    place: &Place<'a>,
    group: &'a p::GroupShape,
    key: &str,
) -> Result<Option<Item>, RenderError> {
    let Some(xfrm) = group.grp_sp_pr.as_deref().and_then(|g| g.xfrm.as_deref()) else {
        return Ok(None);
    };
    let frame = Frame::of_group(xfrm);
    r.record_element(
        Record {
            key,
            part_key: part.key,
            own_part: part.is_slide,
            kind: ElementKind::Group,
            id: presentation::group_view(group).non_visual.id,
            glue: [None, None],
            holds: None,
            frame,
            frame_inherited: false,
            to_page: place.to_page,
            geometry: None,
            fills: false,
            line_width: 0.0,
            text: false,
            locks: presentation::group_locks(group),
        },
        &|f| group.walk(f),
        Vec::new(),
    );
    let inner = child_space(xfrm);
    let transform = frame.affine().then(inner);
    // A line keeps its stated width whatever the group's scale, so the
    // children's lines are drawn by the inverse of the scale's geometric
    // mean.
    let (sx, sy) = inner.axis_scales();
    let mean = (sx * sy).sqrt();
    let stroke_scale = if mean > 0.0 && mean.is_finite() {
        place.stroke_scale / mean
    } else {
        place.stroke_scale
    };
    let view = presentation::group_view(group);
    let mut ancestors = Vec::with_capacity(place.ancestors.len() + 1);
    ancestors.push(view);
    ancestors.extend(place.ancestors.iter().copied());
    let to_page = place.to_page.then(transform);
    let scene = match group
        .grp_sp_pr
        .as_deref()
        .and_then(|g| g.scene3d.as_deref())
    {
        Some(scene) => Some(GroupScene {
            scene: scene_spec(scene),
            centre: {
                let c = place.to_page.then(frame.affine()).apply(Point {
                    x: frame.w / 2.0,
                    y: frame.h / 2.0,
                });
                (c.x, c.y)
            },
        }),
        None => place.scene.clone(),
    };
    let inner_place = Place {
        to_page,
        ancestors,
        stroke_scale,
        scene,
        grouped: is_cast_together(&view, place),
    };
    let effects = r.enter_group(part, &view)?;
    let children = draw_children(
        r,
        walker,
        part,
        &inner_place,
        group,
        &format!("{key}."),
        false,
    )?;
    let items = match effects {
        Some(effects) => r.leave_group(
            effects,
            GroupPlace {
                frame: &frame,
                inner,
                to_page: place.to_page,
            },
            key,
            children,
        )?,
        None => children,
    };
    let mut drawn = Group::new(items);
    drawn.transform = transform;
    drawn.key = Some(NodeKey::new(key)?);
    let named = group
        .nv_grp_sp_pr
        .as_deref()
        .and_then(|nv| nv.c_nv_pr.as_deref());
    r.link_group(&mut drawn, &NonVisual::of(named), part);
    Ok(Some(Item::Group(drawn)))
}

/// The preview pictures of `controls` (ActiveX controls, `p:controls`),
/// over the shape tree, each keyed `c` and its index after the part's key.
pub(crate) fn draw_controls<'a>(
    r: &mut Renderer<'a>,
    part: &SlidePart<'a>,
    controls: &'a p::ControlList,
) -> Result<Vec<Item>, RenderError> {
    let place = Place {
        to_page: Affine::IDENTITY,
        ancestors: Vec::new(),
        stroke_scale: 1.0,
        scene: None,
        grouped: false,
    };
    let mut items = Vec::new();
    for (index, control) in controls.control.iter().enumerate() {
        let Some(pic) = control.pic.as_deref() else {
            continue;
        };
        let hidden = pic
            .nv_pic_pr
            .as_deref()
            .and_then(|nv| nv.c_nv_pr.as_deref())
            .and_then(|c| c.hidden)
            .unwrap_or(false);
        if hidden {
            continue;
        }
        let key = format!("{}/c{index}", part.key);
        items.extend(picture::draw(
            r,
            part,
            &place,
            &presentation::picture_view(pic),
            &key,
        )?);
    }
    Ok(items)
}
