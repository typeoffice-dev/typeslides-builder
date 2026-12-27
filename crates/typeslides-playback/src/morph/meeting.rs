//! One paired element between its two drawings (`docs/design/playback.md`, 「모핑」): its paths and
//! pictures move from the one to the other in the box between the two, and what does not move so
//! is mixed: both drawings carried into that box, `1 - q` of the outgoing one and `q` of the
//! incoming one added.

use typecore_draw::{Affine, Compose, DisplayList, Group, Item, Point};

use super::outline::{self, Met, Unmet};
use super::painting::{Between, met_between};
use super::pair::Kind;
use super::parts::{Face, Part, Recast, faces, items, parts};
use super::picture;
use super::turning::{self, Turn};
use super::{Element, Found, faded, has_side, placed, rest_between, unit_to_slide};
use crate::error::PlaybackError;
use crate::targets::Rest;

/// The maps of a pair: from the slide into each element's box and from the box between the two to
/// the slide.
#[derive(Clone, Copy)]
struct Boxes<'r> {
    a_unit: Affine,
    b_unit: Affine,
    now: Affine,
    rests: Between<'r>,
}

/// One element of a pair and what draws it.
pub(super) struct Side<'a> {
    pub found: &'a Found,
    pub element: &'a Element,
}

/// The pair of `a` and `b` drawn at `q`, their images in `list`, cutting outlines within what is
/// left of the frame's `budget` of pieces; and how it is drawn when that is not PowerPoint's way.
pub(super) fn paired(
    a: &Side,
    b: &Side,
    list: &DisplayList,
    q: f64,
    budget: &mut usize,
) -> Result<(Vec<Item>, Option<&'static str>), PlaybackError> {
    let (a_rest, b_rest) = (&a.element.rest, &turning::corners(a.element, b.element));
    let (Some(a_unit), Some(b_unit)) = (
        unit_to_slide(a_rest).inverse(),
        unit_to_slide(b_rest).inverse(),
    ) else {
        let what = "a morph between two outlines in boxes without a size, faded in";
        return Ok((vec![placed(b.found, Affine::IDENTITY, q)?], Some(what)));
    };
    let now = rest_between(a_rest, b_rest, q);
    let boxes = Boxes {
        a_unit,
        b_unit,
        now: unit_to_slide(&now),
        rests: Between {
            a: a_rest,
            b: b_rest,
            now: &now,
            q,
        },
    };
    let turn = Turn::between(a.element, b.element);
    let mut pa = parts(a.found, Affine::IDENTITY);
    let mut pb = parts(b.found, turn.mirroring(b_rest));
    // A group, a table or a chart is one drawing, whatever changes in it.
    if matches!(b.element.kind, Kind::Group | Kind::Frame) {
        let both = mixed(items(&pa, &[]), items(&pb, &[]), boxes, q)?;
        let both = both.into_iter().collect();
        return Ok((turn.turned(both, &now, q, list.bounds())?, None));
    }
    let several = a.element.paths > 1 || b.element.paths > 1;
    let sides = ((&*pa, a_rest), (&*pb, b_rest));
    if !matches!(turn, Turn::Space { .. }) {
        return met(sides, several, boxes, list, q, budget);
    }
    // The text of a shape that turns over does not: it is mixed over it.
    let words = |parts: Vec<Part>| {
        let words: Vec<Part> = parts.into_iter().filter(Part::is_text).collect();
        items(&words, &[])
    };
    let text = mixed(
        words(parts(a.found, Affine::IDENTITY)),
        words(parts(b.found, Affine::IDENTITY)),
        boxes,
        q,
    )?;
    pa.retain(|part| !part.is_text());
    pb.retain(|part| !part.is_text());
    let (drawn, rough) = met(
        ((&pa, a_rest), (&pb, b_rest)),
        several,
        boxes,
        list,
        q,
        budget,
    )?;
    let mut out = turn.turned(drawn, &now, q, list.bounds())?;
    out.extend(text);
    Ok((out, rough))
}

/// The parts of one element of a pair, and the box they rest in.
type Parts<'p, 'a> = (&'p [Part<'a>], &'p Rest);

/// What two shapes, connectors or pictures draw, met at `q`: `several` says that the geometry of
/// one has more paths than one.
fn met(
    ((pa, a_rest), (pb, b_rest)): (Parts, Parts),
    several: bool,
    boxes: Boxes<'_>,
    list: &DisplayList,
    q: f64,
    budget: &mut usize,
) -> Result<(Vec<Item>, Option<&'static str>), PlaybackError> {
    // Pictures of one image move; every other part of an element with a picture is mixed, its
    // line too, which is drawn at both widths rather than at one between them.
    let pictured = pa.iter().chain(pb).any(Part::is_picture);
    if pictured && let Some(moved) = pictures_between((pa, a_rest), (pb, b_rest), list, q, budget)?
    {
        return Ok((
            layered((pa, &[]), (pb, &[]), Part::is_picture, moved, boxes, q)?,
            None,
        ));
    }
    let paths = |parts: &[Part]| parts.iter().filter(|p| p.is_path()).count();
    // A geometry of several paths is no outline that moves: PowerPoint 16.114 mixes a can into a
    // can of another lid, and a can into a cube.
    if pictured || several {
        let out = mixed(items(pa, &[]), items(pb, &[]), boxes, q)?;
        return Ok((out.into_iter().collect(), None));
    }
    let (faces_a, faces_b) = (faces(pa), faces(pb));
    let mut casts = Casts::default();
    let mut rough = None;
    if paths(pa) != paths(pb) || paths(pa) == 0 {
        // An outline under a filter over the whole element is mixed with the other's, both drawn as
        // the outline between the two.
        if faces_a.len() == faces_b.len() {
            for (x, y) in faces_a.iter().zip(&faces_b) {
                match met_faces(*x, *y, boxes, q, budget) {
                    Ok(met) => casts.add(*x, *y, &met, boxes),
                    Err(unmet) => rough = rough.or(crossed(unmet)),
                }
            }
        } else if paths(pa) != paths(pb) {
            rough = Some(
                "a morph between two outlines drawn in parts of different numbers, crossed over",
            );
        }
        let out = mixed(items(pa, &casts.a), items(pb, &casts.b), boxes, q)?;
        return Ok((out.into_iter().collect(), rough));
    }
    let mut moved = Vec::new();
    let painted = pa
        .iter()
        .filter_map(Part::path)
        .zip(pb.iter().filter_map(Part::path));
    for ((x, y), (face_x, face_y)) in painted.zip(faces_a.iter().zip(&faces_b)) {
        match met_faces(*face_x, *face_y, boxes, q, budget) {
            Ok(met) => {
                if let Some(less) = &met.less
                    && matches!(less.part, outline::Part::Outline(_))
                {
                    rough = Some(
                        "a morph between two outlines of which one has a hole, opened from a \
                         fitted size",
                    );
                }
                moved.push(met_between(x, y, &met, boxes.rests)?);
                casts.add(*face_x, *face_y, &met, boxes);
            }
            Err(unmet) => {
                rough = crossed(unmet).or(rough);
                let (x, y) = (Item::Path(x.clone()), Item::Path(y.clone()));
                moved.extend(mixed(vec![x], vec![y], boxes, q)?);
            }
        }
    }
    Ok((
        layered(
            (pa, &casts.a),
            (pb, &casts.b),
            Part::is_path,
            moved,
            boxes,
            q,
        )?,
        rough,
    ))
}

/// The outline between `x` of the outgoing element and `y` of the incoming one, in the unit square of
/// the box between the two, that of a box without a width or a height as [`widened_from_a_line`] says.
fn met_faces(x: Face, y: Face, boxes: Boxes<'_>, q: f64, budget: &mut usize) -> Result<Met, Unmet> {
    let ux = x.path.transformed(boxes.a_unit.then(x.at));
    let uy = y.path.transformed(boxes.b_unit.then(y.at));
    let met = outline::between(&ux, &uy, q, budget)?;
    let (a, b) = (boxes.rests.a, boxes.rests.b);
    let way =
        Affine::rotate(-boxes.rests.now.rot, 0.0, 0.0).apply(Point::new(b.cx - a.cx, b.cy - a.cy));
    let across = widened_from_a_line((a.w, b.w), way.x, (x.line, y.line), q);
    let down = widened_from_a_line((a.h, b.h), way.y, (x.line, y.line), q);
    Ok(match (across, down) {
        (None, None) => met,
        _ => {
            let ((sx, dx), (sy, dy)) = (across.unwrap_or((1.0, 0.0)), down.unwrap_or((1.0, 0.0)));
            met.transformed(Affine::translate(dx, dy).then(Affine::scale(sx, sy)))
        }
    })
}

/// How the outline between two boxes is scaled and then moved along one side of the unit square where
/// one of `sides`, the lengths of that side of the two boxes, is nothing; `None` where neither is.
///
/// A box without the side says nothing of where in it the outline stands, so the outline keeps the
/// place it has in the other box, and leans about the middle of the box between the two. Where that
/// middle goes further than half the width of the line, `way` along the side in slide px, the outline
/// reaches past the box by what is left of the way, in the same measure at both ends: most half way,
/// and not at all on the slides themselves. `lines` are the widths of the two lines.
fn widened_from_a_line(
    sides: (f64, f64),
    way: f64,
    lines: (f64, f64),
    q: f64,
) -> Option<(f64, f64)> {
    // The share of the way from the box without the side to the one that has it.
    let (side, line, share) = match (has_side(sides.0), has_side(sides.1)) {
        (false, true) => (sides.1, lines.0, q),
        (true, false) => (sides.0, lines.1, 1.0 - q),
        _ => return None,
    };
    if share <= 0.0 {
        return None;
    }
    let past = (way.abs() - line / 2.0).max(0.0) * (1.0 - share) / side.abs();
    // What stands at 0 in the box without the side was moved a share of the way only.
    Some(((1.0 + 2.0 * past) / share, -past))
}

/// How two outlines that do not meet are drawn when that is not PowerPoint's way.
fn crossed(unmet: Unmet) -> Option<&'static str> {
    (unmet == Unmet::TooMany)
        .then_some("a morph between two outlines of more pieces than a frame cuts, crossed over")
}

/// The outlines between those of a pair, drawn in place of each element's own in what its effects cast.
#[derive(Default)]
struct Casts<'a> {
    a: Vec<Recast<'a>>,
    b: Vec<Recast<'a>>,
}

impl<'a> Casts<'a> {
    /// `met`, the outline between `x` and `y`, for both elements. An outline that stays is drawn as it
    /// is, and so is one of which only one element has a hole or the way back.
    fn add(&mut self, x: Face<'a>, y: Face<'a>, met: &Met, boxes: Boxes<'_>) {
        if met.still || met.less.is_some() {
            return;
        }
        for (face, unit, casts) in [
            (x, boxes.a_unit, &mut self.a),
            (y, boxes.b_unit, &mut self.b),
        ] {
            if let Some(back) = unit.then(face.at).inverse() {
                casts.push(Recast {
                    from: face.path,
                    into: met.path.transformed(back),
                });
            }
        }
    }
}

/// `moved`, one for each part of `a` and of `b` that `moves` picks, with what the two draw under,
/// between and over those parts mixed there: a shadow stays under its outline, a text over it. Each
/// side's parts come with the outlines drawn in them in place of its own.
fn layered<'a>(
    (a, casts_a): (&[Part<'a>], &[Recast]),
    (b, casts_b): (&[Part<'a>], &[Recast]),
    moves: fn(&Part<'a>) -> bool,
    moved: Vec<Item>,
    boxes: Boxes<'_>,
    q: f64,
) -> Result<Vec<Item>, PlaybackError> {
    let mut out = Vec::new();
    let mut moved = moved.into_iter();
    for (below_a, below_b) in a.split(moves).zip(b.split(moves)) {
        out.extend(mixed(
            items(below_a, casts_a),
            items(below_b, casts_b),
            boxes,
            q,
        )?);
        out.extend(moved.next());
    }
    Ok(out)
}

/// The pictures of a pair moved from `a`'s to `b`'s, one by one in drawing order; `None` when they
/// are not as many, not of the same images or do not meet.
fn pictures_between(
    (a, a_rest): (&[Part], &Rest),
    (b, b_rest): (&[Part], &Rest),
    list: &DisplayList,
    q: f64,
    budget: &mut usize,
) -> Result<Option<Vec<Item>>, PlaybackError> {
    let xs: Vec<_> = a.iter().filter_map(Part::picture).collect();
    let ys: Vec<_> = b.iter().filter_map(Part::picture).collect();
    // `absorb` gives equal images one id.
    if xs.len() != ys.len() || xs.iter().zip(&ys).any(|(x, y)| x.image() != y.image()) {
        return Ok(None);
    }
    let mut out = Vec::with_capacity(ys.len());
    for (x, y) in xs.iter().zip(&ys) {
        let Some(image) = list.image(y.image()) else {
            return Ok(None);
        };
        match picture::between((x, a_rest), (y, b_rest), image, q, budget)? {
            Some(item) => out.push(item),
            None => return Ok(None),
        }
    }
    Ok(Some(out))
}

/// `a` faded to `1 - q` with `b` faded to `q` added, each carried from its own box into the one
/// between: PowerPoint 16.114 draws every part of a pair it does not move so, and what both draw
/// alike stays as it is all the way (`testing/vrt/cases/playback-morph-pictures`).
fn mixed(
    a: Vec<Item>,
    b: Vec<Item>,
    boxes: Boxes<'_>,
    q: f64,
) -> Result<Option<Item>, PlaybackError> {
    let carried = |items: Vec<Item>, unit: Affine, opacity: f64| {
        let mut g = Group::new(items);
        g.transform = boxes.now.then(unit);
        faded(g, opacity)
    };
    Ok(match (a.is_empty(), b.is_empty()) {
        (true, true) => None,
        (false, true) => Some(Item::Group(carried(a, boxes.a_unit, 1.0 - q)?)),
        (true, false) => Some(Item::Group(carried(b, boxes.b_unit, q)?)),
        (false, false) => Some(added(
            carried(a, boxes.a_unit, 1.0 - q)?,
            carried(b, boxes.b_unit, q)?,
        )),
    })
}

/// `b` added to `a`, apart from what lies behind the two.
pub(super) fn added(a: Group, mut b: Group) -> Item {
    b.compose = Compose::Plus;
    Item::Group(Group::new(vec![Item::Group(a), Item::Group(b)]))
}
