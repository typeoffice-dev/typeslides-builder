//! Where the elements a copy writes stand: a member of a group copied without it is put where
//! the group shows it, and the canvas is as large as what it holds.

use std::f64::consts::TAU;

use typecore_model::schema::a;
use typecore_ooxml::value::{Angle, Emu};
use typeslides_model::schema::p;

/// The angle units of a full turn.
const TURN: i64 = 360 * 60_000;

/// A box and how it is turned and mirrored, in EMU and radians.
#[derive(Clone, Copy)]
struct Frame {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    angle: f64,
    flip_h: bool,
    flip_v: bool,
}

impl Frame {
    fn of(
        off: Option<&a::Point2D>,
        ext: Option<&a::PositiveSize2D>,
        rot: Option<Angle>,
        flips: (Option<bool>, Option<bool>),
    ) -> Option<Frame> {
        let (off, ext) = off.zip(ext)?;
        Some(Frame {
            x: off.x?.0 as f64,
            y: off.y?.0 as f64,
            width: ext.cx?.0 as f64,
            height: ext.cy?.0 as f64,
            angle: rot.map_or(0.0, |rot| rot.0 as f64 / TURN as f64 * TAU),
            flip_h: flips.0 == Some(true),
            flip_v: flips.1 == Some(true),
        })
    }

    /// The left, top, right and bottom edge of the box as turned.
    fn edges(self) -> [f64; 4] {
        let (sin, cos) = libm::sincos(self.angle);
        let half_width = (self.width * cos.abs() + self.height * sin.abs()) / 2.0;
        let half_height = (self.width * sin.abs() + self.height * cos.abs()) / 2.0;
        let (x, y) = (self.x + self.width / 2.0, self.y + self.height / 2.0);
        [
            x - half_width,
            y - half_height,
            x + half_width,
            y + half_height,
        ]
    }

    /// Whether the box lies nearer to standing on its side than to upright, where a group's
    /// scale along x stretches its height.
    fn on_its_side(self) -> bool {
        let (sin, cos) = libm::sincos(self.angle);
        sin.abs() > cos.abs()
    }
}

/// The position of an element: a shape's, or a group's with that of its members.
enum At<'a> {
    Shape(&'a mut a::Transform2D),
    Group(&'a mut a::GroupTransform2D),
}

impl At<'_> {
    fn of(element: &mut p::GroupShapeChoiceChoice) -> Option<At<'_>> {
        type Choice = p::GroupShapeChoiceChoice;
        Some(match element {
            Choice::Sp(s) => At::Shape(s.sp_pr.as_deref_mut()?.xfrm.as_deref_mut()?),
            Choice::Pic(s) => At::Shape(s.sp_pr.as_deref_mut()?.xfrm.as_deref_mut()?),
            Choice::CxnSp(s) => At::Shape(s.sp_pr.as_deref_mut()?.xfrm.as_deref_mut()?),
            Choice::GraphicFrame(s) => At::Shape(s.xfrm.as_deref_mut()?),
            Choice::ContentPart(s) | Choice::ContentPart14(s) => At::Shape(s.xfrm.as_deref_mut()?),
            Choice::GrpSp(s) => At::Group(s.grp_sp_pr.as_deref_mut()?.xfrm.as_deref_mut()?),
        })
    }

    fn frame(&self) -> Option<Frame> {
        match self {
            At::Shape(at) => Frame::of(
                at.off.as_deref(),
                at.ext.as_deref(),
                at.rot,
                (at.flip_h, at.flip_v),
            ),
            At::Group(at) => shown(at),
        }
    }

    fn set(self, frame: Frame) {
        let emu = |v: f64| Some(Emu(v.round() as i64));
        let off = Some(Box::new(a::Point2D {
            x: emu(frame.x),
            y: emu(frame.y),
            ..a::Point2D::default()
        }));
        let ext = Some(Box::new(a::PositiveSize2D {
            cx: emu(frame.width),
            cy: emu(frame.height),
            ..a::PositiveSize2D::default()
        }));
        let angle = ((frame.angle / TAU * TURN as f64).round() as i64).rem_euclid(TURN);
        let rot = (angle != 0).then_some(Angle(angle));
        let flip_h = frame.flip_h.then_some(true);
        let flip_v = frame.flip_v.then_some(true);
        match self {
            At::Shape(at) => {
                (at.off, at.ext, at.rot, at.flip_h, at.flip_v) = (off, ext, rot, flip_h, flip_v);
            }
            At::Group(at) => {
                (at.off, at.ext, at.rot, at.flip_h, at.flip_v) = (off, ext, rot, flip_h, flip_v);
            }
        }
    }
}

/// The box a group is shown in.
fn shown(at: &a::GroupTransform2D) -> Option<Frame> {
    Frame::of(
        at.off.as_deref(),
        at.ext.as_deref(),
        at.rot,
        (at.flip_h, at.flip_v),
    )
}

/// Moves `element`, a member of `group`, to where the group shows it, in the coordinates the
/// group itself stands in. An element or a group without a box stays as it is.
pub(super) fn out_of(element: &mut p::GroupShapeChoiceChoice, group: &p::GroupShape) {
    let Some(transform) = group
        .grp_sp_pr
        .as_deref()
        .and_then(|props| props.xfrm.as_deref())
    else {
        return;
    };
    let inner = Frame::of(
        transform.ch_off.as_deref(),
        transform.ch_ext.as_deref(),
        None,
        (None, None),
    );
    let Some((shown, inner)) = shown(transform).zip(inner) else {
        return;
    };
    let Some(at) = At::of(element) else { return };
    let Some(frame) = at.frame() else { return };
    at.set(member_shown(frame, shown, inner));
}

/// The box a member at `frame` of a group whose members' coordinates are `inner` takes when the
/// group is shown at `group`: scaled with it, then mirrored, then turned about its centre.
fn member_shown(frame: Frame, group: Frame, inner: Frame) -> Frame {
    // A side without a length has no scale.
    let scale = |shown: f64, inner: f64| if inner > 0.0 { shown / inner } else { 1.0 };
    let (sx, sy) = (
        scale(group.width, inner.width),
        scale(group.height, inner.height),
    );
    let mut dx = (frame.x + frame.width / 2.0 - inner.x) * sx - group.width / 2.0;
    let mut dy = (frame.y + frame.height / 2.0 - inner.y) * sy - group.height / 2.0;
    if group.flip_h {
        dx = -dx;
    }
    if group.flip_v {
        dy = -dy;
    }
    let (sin, cos) = libm::sincos(group.angle);
    let x = group.x + group.width / 2.0 + dx * cos - dy * sin;
    let y = group.y + group.height / 2.0 + dx * sin + dy * cos;
    let (across, along) = if frame.on_its_side() {
        (sy, sx)
    } else {
        (sx, sy)
    };
    let (width, height) = (frame.width * across, frame.height * along);
    let mirrored = group.flip_h != group.flip_v;
    Frame {
        x: x - width / 2.0,
        y: y - height / 2.0,
        width,
        height,
        angle: group.angle + if mirrored { -frame.angle } else { frame.angle },
        flip_h: frame.flip_h != group.flip_h,
        flip_v: frame.flip_v != group.flip_v,
    }
}

/// The box around `elements`, as an offset and a size; none where no element has a box.
pub(super) fn around(
    elements: &mut [p::GroupShapeChoiceChoice],
) -> Option<(a::Point2D, a::PositiveSize2D)> {
    let [left, top, right, bottom] = elements
        .iter_mut()
        .filter_map(|element| At::of(element)?.frame())
        .map(Frame::edges)
        .reduce(|all, next| {
            [
                all[0].min(next[0]),
                all[1].min(next[1]),
                all[2].max(next[2]),
                all[3].max(next[3]),
            ]
        })?;
    let emu = |v: f64| Some(Emu(v.round() as i64));
    Some((
        a::Point2D {
            x: emu(left),
            y: emu(top),
            ..a::Point2D::default()
        },
        a::PositiveSize2D {
            cx: emu(right - left),
            cy: emu(bottom - top),
            ..a::PositiveSize2D::default()
        },
    ))
}
