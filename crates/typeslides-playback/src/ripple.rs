//! The ripple: a sheet with both slides on it, the incoming one spreading over the outgoing one, that
//! rings of waves run over (`docs/design/playback.md`, 「물결」).
//!
//! The rings start at one point and run outwards at one speed. They raise and lower the sheet
//! before the camera, so what stands on it moves a little towards that point and back, and where
//! the sheet falls away outwards it is drawn darker. All lengths go by the slide's height,
//! whatever its width (PowerPoint 16.114, `testing/powerpoint-probes/transition-geometry`).

use std::f64::consts::TAU;

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{
    Fill, FillRule, GradientStop, Group, Item, Mask, MaskKind, Paint, Path, PathItem, Point,
    RadialGradient, Rect, Stops, Warp,
};

use crate::error::PlaybackError;
use crate::flip::camera;
use crate::layers::black;
use crate::solid::{Point3, face};
use crate::transition::Toward;

/// How far the front of the waves runs over the transition, in slide heights. All lengths along
/// the sheet are for rings from the middle; from a corner every one of them is twice as long
/// ([`FROM_CORNER`]).
const RUN: f64 = 1.0;
/// How far ahead of that the front stands.
const AHEAD: f64 = 0.02;
/// From one ring to the next.
const WAVE: f64 = 1.0 / 3.0;
/// How high the first wave is; the waves die down evenly to nothing.
const HEIGHT: f64 = 0.065;
/// How much light the steepest fall of the first wave takes away, and how much of it the sheet has to
/// spare before it gets darker.
const FALL: f64 = 0.298;
const SPARE: f64 = 0.0064;
/// How far behind the front the incoming slide shows whole, the share growing evenly.
const SPREAD: f64 = 0.2225;
/// How much further everything along the sheet is spread when the rings start at a corner.
const FROM_CORNER: f64 = 2.0;
/// The cells down the sheet; across it they are as wide as high.
const CELLS: u32 = 36;
/// The most cells across.
const MOST_ACROSS: f64 = 400.0;
/// The places a slide height at which the light and the share are worked out, and the most of them.
const PLACES: f64 = 100.0;
const MOST_PLACES: f64 = 1024.0;

/// The waves at one time, with their lengths as for rings from the middle.
#[derive(Clone, Copy, Debug)]
struct Waves {
    /// Where the front stands, from where the rings start.
    front: f64,
    /// What is left of the waves' height, 1 to 0.
    left: f64,
}

impl Waves {
    /// Where in its wave the sheet is `behind` the front, in radians from its lowest point.
    fn phase(behind: f64) -> f64 {
        TAU * behind / WAVE
    }

    /// How far the sheet stands towards the viewer at `r` from the start, in slide heights.
    fn height(self, r: f64) -> f64 {
        let behind = self.front - r;
        if behind < 0.0 {
            return 0.0;
        }
        -HEIGHT * self.left * libm::cos(Self::phase(behind))
    }

    /// The light the sheet loses at `r`.
    fn dark(self, r: f64) -> f64 {
        let behind = self.front - r;
        if behind < 0.0 {
            return 0.0;
        }
        (FALL * self.left * libm::sin(Self::phase(behind)) - SPARE).max(0.0)
    }

    /// The share of the incoming slide at `r`.
    fn share(self, r: f64) -> f64 {
        ((self.front - r) / SPREAD).clamp(0.0, 1.0)
    }
}

/// The ripple at progress `u`, from the middle of the slide or, with `towards`, from the corner
/// across from that one.
pub(crate) fn ripple(
    a: Group,
    b: Group,
    bounds: Rect,
    towards: Option<Toward>,
    u: f64,
) -> Result<Vec<Item>, PlaybackError> {
    let (w, h) = (bounds.width, bounds.height);
    let (start, spread) = match towards.map(Toward::step) {
        Some((dx, dy)) => (
            Point::new(
                if dx < 0.0 { bounds.right() } else { bounds.x },
                if dy < 0.0 { bounds.bottom() } else { bounds.y },
            ),
            FROM_CORNER,
        ),
        None => (Point::new(bounds.x + w / 2.0, bounds.y + h / 2.0), 1.0),
    };
    // One of the waves' lengths on the sheet, in px.
    let unit = spread * h;
    let waves = Waves {
        front: RUN * u + AHEAD,
        left: 1.0 - u,
    };
    let across = (start.x - bounds.x).max(bounds.right() - start.x);
    let down = (start.y - bounds.y).max(bounds.bottom() - start.y);
    let reach = libm::hypot(across, down);
    let places = (PLACES * reach / h).ceil().clamp(1.0, MOST_PLACES);
    // A disc about the start that covers the sheet, in one colour whose opacity goes by the place.
    let rings = |rgb: Rgb, opacity: &dyn Fn(f64) -> f64| -> Result<Item, PlaybackError> {
        let stops = (0..=places as u32)
            .map(|i| {
                let offset = f64::from(i) / places;
                GradientStop {
                    offset,
                    color: ResolvedColor::new(rgb, opacity(offset * reach / unit)),
                }
            })
            .collect();
        let paint = RadialGradient::new(start, reach, start, 0.0, Stops::new(stops)?)?;
        Ok(Item::Path(PathItem::filled(
            Path::rect(bounds)?,
            Fill {
                paint: Paint::Radial(Box::new(paint)),
                rule: FillRule::NonZero,
            },
        )))
    };
    let mut incoming = b;
    incoming.mask = Some(Box::new(Mask {
        kind: MaskKind::Alpha,
        items: vec![rings(Rgb::new(255, 255, 255), &|r| waves.share(r))?],
    }));
    let sheet = Group::new(vec![
        Item::Group(a),
        Item::Group(incoming),
        rings(Rgb::new(0, 0, 0), &|r| waves.dark(r))?,
    ]);

    let camera = camera(bounds);
    let columns = (f64::from(CELLS) * w / h).ceil().clamp(1.0, MOST_ACROSS) as u32;
    let at = |i: u32, j: u32| {
        let (x, y) = (
            bounds.x + w * f64::from(i) / f64::from(columns),
            bounds.y + h * f64::from(j) / f64::from(CELLS),
        );
        let r = libm::hypot(x - start.x, y - start.y) / unit;
        Point3::new(x, y, h * waves.height(r))
    };
    let mut cells = Vec::with_capacity((2 * columns * CELLS) as usize);
    for j in 0..CELLS {
        for i in 0..columns {
            let corners = [at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)];
            let source = Rect::new(
                corners[0].x,
                corners[0].y,
                corners[1].x - corners[0].x,
                corners[3].y - corners[0].y,
            );
            cells.extend(face(&camera, source, corners, (1, 1), 0.0));
        }
    }
    // Where the sheet falls away at an edge of the slide, black shows beside it.
    Ok(vec![
        black(bounds)?,
        Item::Warp(Warp::new(sheet, bounds, cells)?),
    ])
}
