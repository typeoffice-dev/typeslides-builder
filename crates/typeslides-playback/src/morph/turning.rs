//! A pair of a morph of which one element is mirrored and the other is not (`docs/design/playback.md`,
//! 「모핑」). A shape turns over in space before the camera of the three-dimensional transitions: half
//! a turn about the level middle line of its box when it is mirrored top to bottom, its lower side
//! nearer the viewer, and then half a turn about the upright one when it is mirrored left to right,
//! its right side nearer. From the mirrored side it turns back the way it came. A group, a table or a
//! chart is squeezed flat and drawn out again mirrored.
//! Measured on PowerPoint 16.114's movies of `kinds.py` and `parts.py`
//! (`testing/powerpoint-probes/morph-content`).

use std::slice;

use typecore_draw::{Affine, Group, Item, Point, Rect, Warp};
use typecore_text::outline::covering;

use super::lerp;
use super::pair::{Element, Kind, Mirrored};
use crate::error::PlaybackError;
use crate::flip::camera;
use crate::solid::{Point3, face};
use crate::targets::Rest;

/// How many pieces a turning drawing is cut into each way, so the perspective bends it.
const PIECES: u32 = 12;

/// The share of its size under which a squeezed drawing shows nothing.
const FLAT: f64 = 1e-3;

/// How a pair gets from the one side of its drawing to the other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Turn {
    /// Both elements show the same side.
    None,
    /// Squeezed to nothing and drawn out mirrored.
    Flat(Mirrored),
    /// Turned over in space, from the side the outgoing element shows to the incoming one's.
    Space { from: Mirrored, into: Mirrored },
}

impl Turn {
    /// How `a` turns into `b`. A picture is none of it: its corners go to their places by themselves
    /// ([`corners`]).
    pub fn between(a: &Element, b: &Element) -> Self {
        let (from, into) = (a.mirrored, b.mirrored);
        match b.kind {
            _ if from == into => Self::None,
            Kind::Picture => Self::None,
            Kind::Shape | Kind::Connector => Self::Space { from, into },
            Kind::Group | Kind::Frame => Self::Flat(apart(from, into)),
        }
    }

    /// The map that turns the incoming drawing, in the box `rest`, to the side the outgoing one shows.
    pub fn mirroring(self, rest: &Rest) -> Affine {
        match self {
            Self::None => Affine::IDENTITY,
            Self::Flat(ways) => scaled(rest, ways, -1.0),
            Self::Space { from, into } => scaled(rest, apart(from, into), -1.0),
        }
    }

    /// `items`, the pair drawn on the outgoing side in the box `rest`, `q` of the way to the other
    /// side on a page of `bounds`. The letters of a shape are none of them: they stay in the plane of
    /// the slide.
    pub fn turned(
        self,
        items: Vec<Item>,
        rest: &Rest,
        q: f64,
        bounds: Rect,
    ) -> Result<Vec<Item>, PlaybackError> {
        let (from, into) = match self {
            Self::None => return Ok(items),
            Self::Flat(_) if (1.0 - 2.0 * q).abs() < FLAT => return Ok(Vec::new()),
            Self::Flat(ways) => {
                let mut squeezed = Group::new(items);
                squeezed.transform = scaled(rest, ways, 1.0 - 2.0 * q);
                return Ok(vec![Item::Group(squeezed)]);
            }
            Self::Space { from, into } => (from, into),
        };
        let mut upright = Group::new(items);
        upright.transform = Affine::rotate(-rest.rot, rest.cx, rest.cy);
        let upright = Item::Group(upright);
        let area = match covering(slice::from_ref(&upright), &[]) {
            Ok(Some(area)) => area,
            Ok(None) => return Ok(Vec::new()),
            // Letters after all: what they cover is not known without their faces, the page is.
            Err(_) => bounds,
        };
        // A pixel around it holds the smoothing of its edges.
        let area = Rect::new(
            area.x - 1.0,
            area.y - 1.0,
            area.width + 2.0,
            area.height + 2.0,
        );
        let (sin, cos) = libm::sincos(rest.rot.to_radians());
        let corner = |x: f64, y: f64| {
            let middle = Point3::new(0.0, 0.0, 0.0);
            let side = |mirrored: bool| if mirrored { 180.0 } else { 0.0 };
            // The corner of the element without a mirror, turned to the side the pair shows.
            let (x, y) = (x - rest.cx, y - rest.cy);
            let p = Point3::new(
                if from.across { -x } else { x },
                if from.down { -y } else { y },
                0.0,
            )
            .turned_about_x(middle, lerp(side(from.down), side(into.down), q))
            .turned_about_y(middle, lerp(side(from.across), side(into.across), q));
            Point3::new(
                rest.cx + p.x * cos - p.y * sin,
                rest.cy + p.x * sin + p.y * cos,
                p.z,
            )
        };
        let corners = [
            corner(area.x, area.y),
            corner(area.right(), area.y),
            corner(area.right(), area.bottom()),
            corner(area.x, area.bottom()),
        ];
        let cells = face(&camera(bounds), area, corners, (PIECES, PIECES), 0.0);
        let source = Group::new(vec![upright]);
        Ok(vec![Item::Warp(Warp::new(source, area, cells)?)])
    }
}

/// The box of `b` as its corners stand beside those of `a`: of a picture that only one of the two
/// mirrors, the width or the height is below zero, so that the box between passes through nothing and
/// all the picture draws is squeezed with it, its line too.
pub(super) fn corners(a: &Element, b: &Element) -> Rest {
    let ways = apart(a.mirrored, b.mirrored);
    let turned = |way: bool, side: f64| {
        if way && b.kind == Kind::Picture {
            -side
        } else {
            side
        }
    };
    Rest {
        w: turned(ways.across, b.rest.w),
        h: turned(ways.down, b.rest.h),
        ..b.rest
    }
}

/// The ways one of two elements is mirrored and the other is not.
fn apart(a: Mirrored, b: Mirrored) -> Mirrored {
    Mirrored {
        across: a.across != b.across,
        down: a.down != b.down,
    }
}

/// The map that scales a drawing in the box `rest` by `by` about the middle lines `ways` names.
fn scaled(rest: &Rest, ways: Mirrored, by: f64) -> Affine {
    let of = |way: bool| if way { by } else { 1.0 };
    let middle = Point::new(rest.cx, rest.cy);
    Affine::translate(middle.x, middle.y)
        .then(Affine::rotate(rest.rot, 0.0, 0.0))
        .then(Affine::scale(of(ways.across), of(ways.down)))
        .then(Affine::rotate(-rest.rot, 0.0, 0.0))
        .then(Affine::translate(-middle.x, -middle.y))
}
