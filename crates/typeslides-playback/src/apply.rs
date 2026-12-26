//! A slide's state applied to the display list of the slide at rest (`docs/design/playback.md`,
//! 「상태를 그리기 목록으로」): a hidden shape's group is left out; a moved, turned, stretched,
//! faded or filtered one is wrapped in a group of its own carrying the change. The shape's own
//! group, keyed by its provenance, is kept as drawn, so a backend's per-node cache serves it
//! and only the wrapping is composed again.

use std::collections::BTreeMap;

use typecore_draw::{
    Affine, DisplayList, Filter, Group, ImageData, Input, Item, Mask, MaskKind, Opacity, Picture,
    Primitive, Rect, Stroke, Transfer,
};
use typecore_render::renderer::{copied_key, is_part_key};

use crate::error::{PlaybackError, Skipped};
use crate::filter::Reveal;
use crate::state::{ShapeState, SlideState};
use crate::targets::{Rest, Target};

/// What wraps one shape's group.
struct Wrap<'s> {
    state: &'s ShapeState,
    rest: Rest,
}

/// `list` with `state` applied to the shapes of `targets`, and the elements it could not draw,
/// which are left out.
pub(crate) fn apply(
    list: &DisplayList,
    targets: &BTreeMap<String, Target>,
    state: &SlideState,
) -> Result<(DisplayList, Vec<Skipped>), PlaybackError> {
    let mut wraps = BTreeMap::new();
    for (spid, shape) in &state.shapes {
        let Some(target) = targets.get(spid) else {
            continue;
        };
        if shape.stands_at_rest(&target.rest) {
            continue;
        }
        for key in std::iter::once(&target.key).chain(&target.parts) {
            wraps.insert(
                key.as_str(),
                Wrap {
                    state: shape,
                    rest: target.rest,
                },
            );
        }
    }
    let mut out = list.clone();
    let mut skipped = Vec::new();
    if wraps.is_empty() {
        return Ok((out, skipped));
    }
    let mut own = BTreeMap::new();
    if wraps.keys().any(|key| is_part_key(key)) {
        places(&list.items, Affine::IDENTITY, &wraps, &mut own);
    }
    out.items = items(
        &list.items,
        Affine::IDENTITY,
        &Wraps { wraps, own },
        &mut out,
        &mut skipped,
    )?;
    Ok((out, skipped))
}

/// What wraps the groups of a list.
struct Wraps<'s> {
    /// By the key of the group.
    wraps: BTreeMap<&'s str, Wrap<'s>>,
    /// The space each part of an element stands in, to the slide.
    own: BTreeMap<&'s str, Affine>,
}

impl<'s> Wraps<'s> {
    /// What wraps the group keyed `key`, standing in the space `at`, and the space its change is
    /// worked out in. A copy of a part, which a shadow or a reflection draws, changes as the part
    /// does in the part's own space: the shadow or the reflection then lays the changed part, a word
    /// rising in the shape sinks in the reflection.
    fn of(&self, key: &str, at: Affine) -> Option<(&Wrap<'s>, Affine)> {
        let part = copied_key(key);
        let wrap = self.wraps.get(part)?;
        let space = match part == key {
            true => at,
            false => self.own.get(part).copied().unwrap_or(at),
        };
        Some((wrap, space))
    }
}

/// The space each group of `items`, placed by `at`, stands in, of the parts `wraps` names.
fn places<'s>(
    items: &[Item],
    at: Affine,
    wraps: &BTreeMap<&'s str, Wrap<'s>>,
    out: &mut BTreeMap<&'s str, Affine>,
) {
    for item in items {
        let Item::Group(group) = item else { continue };
        if let Some(key) = &group.key
            && is_part_key(key.as_str())
            && let Some((key, _)) = wraps.get_key_value(key.as_str())
        {
            out.insert(key, at);
        }
        places(&group.items, at.then(group.transform), wraps, out);
    }
}

/// `items`, placed by `at` (their space to the slide), with each keyed group `wraps` names
/// wrapped or left out; a mask image a filter draws goes into `images`' table.
fn items(
    items: &[Item],
    at: Affine,
    wraps: &Wraps<'_>,
    images: &mut DisplayList,
    skipped: &mut Vec<Skipped>,
) -> Result<Vec<Item>, PlaybackError> {
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let Item::Group(group) = item else {
            out.push(item.clone());
            continue;
        };
        let mut group = group.clone();
        let inner = at.then(group.transform);
        group.items = self::items(&group.items, inner, wraps, images, skipped)?;
        let wrap = (group.key.as_ref()).and_then(|k| wraps.of(k.as_str(), at));
        match wrap {
            None => out.push(Item::Group(group)),
            Some((w, _)) if !w.state.visible => {}
            Some((w, at)) => {
                let key = (group.key.as_ref()).map(|k| copied_key(k.as_str()).to_owned());
                match wrapped(Item::Group(group), at, w, images) {
                    Ok(item) => out.extend(item),
                    // An element the position cannot draw is left out of this frame; the rest of
                    // the slide is drawn.
                    Err(error) => skipped.push(Skipped {
                        key: key.unwrap_or_default(),
                        error,
                    }),
                }
            }
        }
    }
    Ok(out)
}

/// `item`, drawn in the space `at` places on the slide, wrapped in the groups `w` asks for:
/// one per filter (innermost first), then one carrying the move, turn, stretch and opacity;
/// `None` when a filter shows none of it. A filter's mask image goes into `images`' table.
fn wrapped(
    item: Item,
    at: Affine,
    w: &Wrap<'_>,
    images: &mut DisplayList,
) -> Result<Option<Item>, PlaybackError> {
    let to_local = at.inverse().unwrap_or(Affine::IDENTITY);
    let rest = w.rest;
    // The rest box's own space (its top left at the origin, unturned) to the slide.
    let frame = Affine::translate(rest.cx, rest.cy)
        .then(Affine::rotate(rest.rot, 0.0, 0.0))
        .then(Affine::translate(-rest.w / 2.0, -rest.h / 2.0));
    let frame_here = to_local.then(frame);
    let ink = widest_stroke(&item);
    let mut item = item;
    let mut opacity = w.state.opacity;
    for f in &w.state.filters {
        match f.spec.reveal(rest.w, rest.h, f.progress, f.leaving) {
            Reveal::Opacity(o) => opacity *= o,
            Reveal::Texture {
                image,
                slope,
                intercept,
            } => {
                let over = reveal_box(rest.w, rest.h, ink);
                let mask = texture_mask(images, image, over, (slope, intercept))?;
                let mut g = Group::new(vec![item]);
                g.mask = Some(Box::new(Mask {
                    kind: mask.kind,
                    items: mask.items.iter().map(|m| moved(m, frame_here)).collect(),
                }));
                item = Item::Group(g);
            }
            Reveal::Shift { dx, dy, mask } => {
                let mut shifted = Group::new(vec![item]);
                let inverse = frame_here.inverse().unwrap_or(Affine::IDENTITY);
                shifted.transform = frame_here.then(Affine::translate(dx, dy)).then(inverse);
                let mut g = Group::new(vec![Item::Group(shifted)]);
                g.mask = Some(Box::new(Mask {
                    kind: mask.kind,
                    items: mask.items.iter().map(|m| moved(m, frame_here)).collect(),
                }));
                item = Item::Group(g);
            }
        }
    }
    let mut g = Group::new(vec![item]);
    g.transform = to_local.then(placed(w.state, rest)).then(at);
    g.opacity = Opacity::new(opacity.clamp(0.0, 1.0)).map_err(PlaybackError::Draw)?;
    Ok(Some(Item::Group(g)))
}

/// Takes a shape from where it stands at `rest` to where `state` puts it. The size changes along the
/// shape's own sides. What it leans is taken along the slide's axes about its centre, over its own
/// turn and under the turn effects give it, both leans at once (PowerPoint 16.114, measured).
pub(crate) fn placed(state: &ShapeState, rest: Rest) -> Affine {
    let grown = |now: f64, own: f64, stretch: f64| match own > 0.0 {
        true => now / own * stretch,
        false => stretch,
    };
    let (lean_x, lean_y) = state.shear;
    Affine::translate(state.cx, state.cy)
        .then(Affine::rotate(state.rot - rest.rot, 0.0, 0.0))
        .then(Affine::new([1.0, lean_y, lean_x, 1.0, 0.0, 0.0]))
        .then(Affine::rotate(rest.rot, 0.0, 0.0))
        .then(Affine::scale(
            grown(state.w, rest.w, state.scale.0),
            grown(state.h, rest.h, state.scale.1),
        ))
        .then(Affine::rotate(-rest.rot, 0.0, 0.0))
        .then(Affine::translate(-rest.cx, -rest.cy))
}

/// The least a zero-extent shape's reveal covers across its length, in slide px, so a shape with
/// no stroke (which draws nothing) still has a box with an area.
const LEAST_REACH: f64 = 0.5;

/// The widest stroke any path of `item` draws, in the item's units.
fn widest_stroke(item: &Item) -> f64 {
    match item {
        Item::Path(p) => p.stroke.as_ref().map_or(0.0, Stroke::width),
        Item::Group(g) => g.items.iter().map(widest_stroke).fold(0.0, f64::max),
        _ => 0.0,
    }
}

/// The box a textured reveal stretches over for a shape `w` by `h` whose widest stroke is
/// `stroke` wide (its own space, top left at the origin): the box PowerPoint reveals is the
/// ink's, so a shape with no width or no height, a straight line, is revealed across the
/// stroke's thickness, half of it to each side of the line (PowerPoint 16.114 revealed a 10 pt
/// line's thickness of rows by a wipe from the top, and its length by a wipe from the left;
/// `testing/powerpoint-probes/wipe-lines`).
fn reveal_box(w: f64, h: f64, stroke: f64) -> Rect {
    let reach = |side: f64| {
        if side > 0.0 {
            0.0
        } else {
            (stroke / 2.0).max(LEAST_REACH)
        }
    };
    let (rx, ry) = (reach(w), reach(h));
    // `0.0 - r`, not `-r`: a side with extent keeps the origin at +0.0, so the box of a shape with
    // an area is the box it always was, bit for bit.
    Rect::new(0.0 - rx, 0.0 - ry, w + 2.0 * rx, h + 2.0 * ry)
}

/// A mask item placed by `at`.
fn moved(item: &Item, at: Affine) -> Item {
    let mut g = Group::new(vec![item.clone()]);
    g.transform = at;
    Item::Group(g)
}

/// An alpha mask of `image` stretched over `over`, the image added to `list`'s table.
pub(crate) fn picture_mask(
    list: &mut DisplayList,
    image: ImageData,
    over: Rect,
) -> Result<Mask, PlaybackError> {
    let id = list.add_image(image).ok_or(PlaybackError::TooManyEntries)?;
    Ok(Mask {
        kind: MaskKind::Alpha,
        items: vec![Item::Picture(Picture::new(id, over, None)?)],
    })
}

/// An alpha mask of `image` stretched over `over`, its alpha mapped by `slope * alpha +
/// intercept` and clamped, the image added to `list`'s table.
pub(crate) fn texture_mask(
    list: &mut DisplayList,
    image: ImageData,
    over: Rect,
    (slope, intercept): (f64, f64),
) -> Result<Mask, PlaybackError> {
    let picture = picture_mask(list, image, over)?;
    let mut g = Group::new(picture.items);
    g.filter = Some(Box::new(Filter::new(
        over,
        vec![Primitive::ComponentTransfer {
            input: Input::SourceGraphic,
            r: Transfer::Identity,
            g: Transfer::Identity,
            b: Transfer::Identity,
            a: Transfer::Linear { slope, intercept },
        }],
    )?));
    Ok(Mask {
        kind: MaskKind::Alpha,
        items: vec![Item::Group(g)],
    })
}

#[cfg(test)]
mod tests {
    use typecore_color::{ResolvedColor, Rgb};
    use typecore_draw::{NodeKey, Paint, PathBuilder, PathItem, Point};

    use super::*;
    use crate::filter::FilterSpec;
    use crate::filter::Side;
    use crate::state::{ActiveFilter, Style};

    fn target(key: &str, rest: Rest) -> Target {
        Target {
            key: key.to_owned(),
            parts: Vec::new(),
            rest,
        }
    }

    /// The state of a shape `rest` big that a wipe from the left has played to `progress`.
    fn wiping(rest: Rest, progress: f64) -> ShapeState {
        ShapeState {
            visible: true,
            opacity: 1.0,
            cx: rest.cx,
            cy: rest.cy,
            w: rest.w,
            h: rest.h,
            rot: rest.rot,
            scale: (1.0, 1.0),
            shear: (0.0, 0.0),
            filters: vec![ActiveFilter {
                spec: FilterSpec::Wipe(Side::Left),
                progress,
                leaving: false,
            }],
            style: Style::default(),
        }
    }

    /// Where the corners of a box 320 by 160 about (640, 360) stand once it leans, as the frames
    /// PowerPoint 16.114 exported show them (`testing/powerpoint-probes/shear`).
    #[test]
    fn a_shape_leans_over_its_own_turn_and_under_an_effects() {
        const TOP_LEFT: Point = Point::new(480.0, 280.0);
        const TOP_RIGHT: Point = Point::new(800.0, 280.0);
        // The lean, the shape's own turn, the turn of an effect and the stretch across; a corner
        // and where it stands.
        type Case = ((f64, f64), f64, f64, f64, Point, (f64, f64));
        let cases: [Case; 9] = [
            ((0.5, 0.0), 0.0, 0.0, 1.0, TOP_LEFT, (440.0, 280.0)),
            ((-0.5, 0.0), 0.0, 0.0, 1.0, TOP_LEFT, (520.0, 280.0)),
            ((0.0, 0.5), 0.0, 0.0, 1.0, TOP_LEFT, (480.0, 200.0)),
            ((0.5, 0.5), 0.0, 0.0, 1.0, TOP_LEFT, (440.0, 200.0)),
            ((0.5, 0.0), 30.0, 0.0, 1.0, TOP_LEFT, (467.0, 211.0)),
            ((0.5, 0.0), 30.0, 0.0, 1.0, TOP_RIGHT, (824.0, 371.0)),
            ((0.5, 0.0), 0.0, 45.0, 1.0, TOP_LEFT, (555.0, 162.0)),
            ((0.5, 0.0), 0.0, 45.0, 1.0, TOP_RIGHT, (781.0, 388.0)),
            ((0.5, 0.0), 0.0, 0.0, 0.5, TOP_LEFT, (520.0, 280.0)),
        ];
        for (shear, own, turn, stretch, corner, (x, y)) in cases {
            let rest = Rest {
                cx: 640.0,
                cy: 360.0,
                w: 320.0,
                h: 160.0,
                rot: own,
            };
            let mut state = wiping(rest, 1.0);
            state.shear = shear;
            state.rot = own + turn;
            state.scale = (stretch, 1.0);
            // Where the shape draws the corner at rest.
            let stands = Affine::rotate(own, 640.0, 360.0).apply(corner);
            let at = placed(&state, rest).apply(stands);
            assert!(
                (at.x - x).abs() < 1.0 && (at.y - y).abs() < 1.0,
                "{shear:?} {own} {turn} {stretch}: {at:?}, not ({x}, {y})"
            );
        }
    }

    /// The box a reveal stretches over for a shape with an area is the shape's own, with its origin
    /// at +0.0 (a negated zero is a different value to anything that prints or hashes it).
    #[test]
    fn a_shape_with_an_area_is_revealed_over_its_own_box_bit_for_bit() {
        let own = reveal_box(40.0, 10.0, 2.0);
        assert!(
            own.x.is_sign_positive() && own.y.is_sign_positive(),
            "{own:?}"
        );
        assert_eq!(
            (own.x, own.y, own.width, own.height),
            (0.0, 0.0, 40.0, 10.0)
        );
        let line = reveal_box(40.0, 0.0, 2.0);
        assert_eq!(line.x, 0.0);
        assert!(line.y < 0.0 && line.height > 0.0, "{line:?}");
    }

    /// A slide holding one keyed group, wiped in from the left to `progress`.
    fn wiped(rest: Rest, progress: f64) -> Result<DisplayList, PlaybackError> {
        let mut list = DisplayList::new(800.0, 600.0).expect("a list");
        let mut group = Group::new(Vec::new());
        group.key = Some(NodeKey::new("slide/1").expect("a key"));
        list.items.push(Item::Group(group));
        let targets = BTreeMap::from([("2".to_owned(), target("slide/1", rest))]);
        let state = SlideState {
            shapes: BTreeMap::from([("2".to_owned(), wiping(rest, progress))]),
            approximated: Vec::new(),
        };
        apply(&list, &targets, &state).map(|(list, _)| list)
    }

    fn rest(w: f64, h: f64) -> Rest {
        Rest {
            cx: 100.0,
            cy: 100.0,
            w,
            h,
            rot: 0.0,
        }
    }

    #[test]
    fn an_element_that_cannot_be_drawn_is_left_out_and_the_others_are_drawn() {
        let mut list = DisplayList::new(800.0, 600.0).expect("a list");
        for key in ["slide/1", "slide/2"] {
            let mut group = Group::new(Vec::new());
            group.key = Some(NodeKey::new(key).expect("a key"));
            list.items.push(Item::Group(group));
        }
        let broken = rest(f64::NAN, 50.0);
        let fine = rest(200.0, 50.0);
        let targets = BTreeMap::from([
            ("2".to_owned(), target("slide/1", broken)),
            ("3".to_owned(), target("slide/2", fine)),
        ]);
        let state = SlideState {
            shapes: BTreeMap::from([
                ("2".to_owned(), wiping(broken, 0.5)),
                ("3".to_owned(), wiping(fine, 0.5)),
            ]),
            approximated: Vec::new(),
        };
        let (drawn, skipped) = apply(&list, &targets, &state).expect("the slide is drawn");
        assert_eq!(skipped.len(), 1, "{skipped:?}");
        assert_eq!(skipped[0].key, "slide/1");
        let keys: Vec<_> = drawn
            .items
            .iter()
            .filter_map(|item| match item {
                Item::Group(g) => g.key.as_ref().map(|k| k.as_str().to_owned()),
                _ => None,
            })
            .collect();
        assert!(!keys.contains(&"slide/1".to_owned()), "{keys:?}");
        assert_eq!(drawn.items.len(), 1, "the element that can be drawn stays");
    }

    /// A slide of one keyed group drawing a line of `stroke` wide over `w` by `h`, wiped in from
    /// `side` to `progress`; the destination of the picture its reveal's mask stretches.
    fn mask_dest(w: f64, h: f64, stroke: f64, side: Side) -> Rect {
        let mut path = PathBuilder::new();
        path.move_to(0.0, 0.0).line_to(w, h);
        let stroke = Stroke::new(
            Paint::Solid(ResolvedColor::opaque(Rgb::new(0, 0, 0))),
            stroke,
        )
        .expect("a stroke");
        let line = Item::Path(PathItem::stroked(path.finish().expect("a path"), stroke));
        let mut list = DisplayList::new(800.0, 600.0).expect("a list");
        let mut group = Group::new(vec![line]);
        group.key = Some(NodeKey::new("slide/1").expect("a key"));
        list.items.push(Item::Group(group));
        let rest = rest(w, h);
        let targets = BTreeMap::from([("2".to_owned(), target("slide/1", rest))]);
        let mut shape = wiping(rest, 0.5);
        shape.filters[0].spec = FilterSpec::Wipe(side);
        let state = SlideState {
            shapes: BTreeMap::from([("2".to_owned(), shape)]),
            approximated: Vec::new(),
        };
        let (drawn, skipped) = apply(&list, &targets, &state).expect("drawn");
        assert!(skipped.is_empty(), "{skipped:?}");
        let mut found = Vec::new();
        fn pictures(items: &[Item], found: &mut Vec<Rect>) {
            for item in items {
                match item {
                    Item::Picture(p) => found.push(p.dest()),
                    Item::Group(g) => {
                        pictures(&g.items, found);
                        if let Some(mask) = &g.mask {
                            pictures(&mask.items, found);
                        }
                    }
                    _ => {}
                }
            }
        }
        pictures(&drawn.items, &mut found);
        assert_eq!(found.len(), 1, "one mask picture: {found:?}");
        found[0]
    }

    // The ink PowerPoint 16.114 reveals (`testing/powerpoint-probes/wipe-lines`): a 10 pt line
    // 400 long was wiped in along its length from the left and the right and across its
    // 10 pt thickness from the top and the bottom; the vertical one the other way round.
    #[test]
    fn a_wipe_over_a_line_reveals_its_stroke_across_its_thickness() {
        for side in [Side::Left, Side::Right, Side::Top, Side::Bottom] {
            assert_eq!(
                mask_dest(400.0, 0.0, 10.0, side),
                Rect::new(0.0, -5.0, 400.0, 10.0),
                "a horizontal line wiped from {side:?}"
            );
            assert_eq!(
                mask_dest(0.0, 300.0, 10.0, side),
                Rect::new(-5.0, 0.0, 10.0, 300.0),
                "a vertical line wiped from {side:?}"
            );
            // A shape with no width and no height draws nothing, as PowerPoint's did: its box
            // still has an area.
            let point = mask_dest(0.0, 0.0, 10.0, side);
            assert_eq!(
                point,
                Rect::new(-5.0, -5.0, 10.0, 10.0),
                "a point wiped from {side:?}"
            );
        }
    }

    #[test]
    fn a_wipe_over_a_line_with_no_height_is_drawn() {
        for (w, h) in [(200.0, 0.0), (0.0, 120.0), (0.0, 0.0)] {
            let drawn = wiped(rest(w, h), 0.5);
            assert!(drawn.is_ok(), "a {w} by {h} shape: {drawn:?}");
        }
    }
}
