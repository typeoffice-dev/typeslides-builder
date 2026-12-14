//! The blinds and the checker as PowerPoint 16.114 draws them, in three dimensions
//! (`docs/design/playback.md`, 「3차원 전환」, 「블라인드와 바둑판」).
//!
//! Both cut the slide into a grid of cells and turn each cell about its own middle line, the
//! camera standing in front of the slide's centre 1.5 slide heights away, so the slide's plane
//! lands on the screen as it is. Each cell starts at its delay `d`: progress `u` maps to
//! `P = u S` with `S = J + A / c + 1`, and a cell has turned `clamp(c (P - d), 0, A)`, where `A`
//! is the cell's whole turn, `c` its speed and `J` the most a cell's delay is put off by chance.
//! A face is lit along the camera's axis: its brightness is `min(1, max(0, cos φ) + 0.3)`, `φ`
//! its lean from facing the viewer. Black shows between the cells.
//!
//! - The checker: 7 columns by 5 rows of flat cards, each turned half a turn at a steady speed
//!   (`c = 4`), the outgoing slide on the front and the incoming on the back. Across starts at the
//!   left column (`d` the cell's share across), down at the top row (`d` its share down), and every
//!   delay is put off by `0.52 r`, `r` the next draw of the cells' random sequence.
//! - The blinds: 14 horizontal slats or 18 vertical ones, each a three-sided prism turned a third
//!   of a turn on a cosine ease (`c = 2`): its front, the outgoing slide's strip, turns away and the
//!   side behind it, the incoming slide's strip, turns to the viewer. A prism turns about its axis
//!   a third of its side behind the slide and moves back as it turns, so its nearest edge stays in
//!   the slide's plane. The middle slats start first: `d = √2 |x - 1/2|`, `x` the slat's middle as
//!   a share of the slide, so the outermost slats end before the transition does.
//!
//! Horizontal slats turn their top edges away from the viewer, vertical ones their left edges; a
//! checker card across turns its right edge away, down its bottom edge. The faces of both slides
//! are drawn from the farthest to the nearest, piece by piece, so a card leaning out over its
//! neighbour covers it.
//!
//! The grid, the delays, the turns, their directions and the light were measured in PowerPoint
//! 16.114's movie exports of these transitions at one second (`testing/vrt/cases/
//! playback-transitions`) and at four seconds.

use std::f64::consts::{FRAC_PI_3, FRAC_PI_6, PI, SQRT_2};
use std::mem;

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{
    Fill, FillRule, Group, Item, Paint, Path, PathItem, Point, Rect, Warp, WarpCell,
};

use crate::error::PlaybackError;
use crate::solid::{Camera, Point3, face};

/// How far in front of the slide the camera stands, in slide heights.
const CAMERA: f64 = 1.5;

/// The least light a face takes, whichever way it leans.
const AMBIENT: f64 = 0.3;

/// How many pieces a face is cut into along its length, so the perspective bends it.
const PIECES: u32 = 8;

const CHECKER_COLUMNS: u32 = 7;
const CHECKER_ROWS: u32 = 5;
/// The most a checker cell's delay is put off by chance.
const CHECKER_JITTER: f64 = 0.52;
/// A checker cell's turn speed: its half turn takes `PI / 4` of the progress `P`.
const CHECKER_SPEED: f64 = 4.0;
/// A checker cell is drawn this much larger about its middle, so neighbouring cards overlap
/// by a hair and no seam shows between two cards facing the viewer.
const CHECKER_CELL: f64 = 1.0001;

const BLINDS_ACROSS: u32 = 14;
const BLINDS_DOWN: u32 = 18;
/// A blinds slat's turn speed: its third of a turn takes `PI / 3` of the progress `P`.
const BLINDS_SPEED: f64 = 2.0;

/// How dark a face whose normal leans `phi` radians from the camera's axis is drawn: the black
/// over it, one less its brightness.
fn darkening(phi: f64) -> f64 {
    1.0 - (libm::cos(phi).max(0.0) + AMBIENT).clamp(0.0, 1.0)
}

/// The share `u` of the transition as the cells' progress `P`, for cells whose whole turn is
/// `turn` at `speed` and whose delays are put off by chance by up to `jitter`.
fn progress(u: f64, turn: f64, speed: f64, jitter: f64) -> f64 {
    u.clamp(0.0, 1.0) * (jitter + turn / speed + 1.0)
}

/// The cells' random sequence: a linear congruential generator started at 0 for every
/// transition, giving draws in `[0, 1]`.
struct Draws(u32);

impl Draws {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(214_013).wrapping_add(2_531_011);
        f64::from((self.0 >> 16) & 0x7fff) / 32767.0
    }
}

fn camera(bounds: Rect) -> Camera {
    Camera {
        centre: Point::new(
            bounds.x + bounds.width / 2.0,
            bounds.y + bounds.height / 2.0,
        ),
        distance: CAMERA * bounds.height,
    }
}

/// The checker at progress `u`: black, then each card's face that shows, the outgoing slide `a`
/// on the fronts and the incoming `b` on the backs. Across turns the cards about their vertical
/// middle lines, down about their horizontal ones.
pub(crate) fn checker(
    a: Group,
    b: Group,
    bounds: Rect,
    across: bool,
    u: f64,
) -> Result<Vec<Item>, PlaybackError> {
    let camera = camera(bounds);
    let p = progress(u, PI, CHECKER_SPEED, CHECKER_JITTER);
    let (cw, ch) = (
        bounds.width / f64::from(CHECKER_COLUMNS),
        bounds.height / f64::from(CHECKER_ROWS),
    );
    // The draws go to the cells row by row from the bottom row, left to right.
    let mut draws = Draws(0);
    let mut chance = vec![0.0; (CHECKER_COLUMNS * CHECKER_ROWS) as usize];
    for row in (0..CHECKER_ROWS).rev() {
        for column in 0..CHECKER_COLUMNS {
            chance[(row * CHECKER_COLUMNS + column) as usize] = draws.next();
        }
    }
    let (mut fronts, mut backs): (Vec<Face>, Vec<Face>) = (Vec::new(), Vec::new());
    for row in 0..CHECKER_ROWS {
        for column in 0..CHECKER_COLUMNS {
            let share = if across {
                (f64::from(column) + 0.5) / f64::from(CHECKER_COLUMNS)
            } else {
                (f64::from(row) + 0.5) / f64::from(CHECKER_ROWS)
            };
            let delay = share + CHECKER_JITTER * chance[(row * CHECKER_COLUMNS + column) as usize];
            let turned = (CHECKER_SPEED * (p - delay)).clamp(0.0, PI);
            let cell = Rect::new(
                bounds.x + f64::from(column) * cw,
                bounds.y + f64::from(row) * ch,
                cw,
                ch,
            );
            let centre = Point3::new(cell.x + cw / 2.0, cell.y + ch / 2.0, 0.0);
            let flat = [
                Point3::new(cell.x, cell.y, 0.0),
                Point3::new(cell.right(), cell.y, 0.0),
                Point3::new(cell.right(), cell.bottom(), 0.0),
                Point3::new(cell.x, cell.bottom(), 0.0),
            ]
            .map(|q| {
                Point3::new(
                    centre.x + (q.x - centre.x) * CHECKER_CELL,
                    centre.y + (q.y - centre.y) * CHECKER_CELL,
                    0.0,
                )
            });
            let turn = |q: Point3, radians: f64| {
                if across {
                    q.turned_about_y(centre, -radians.to_degrees())
                } else {
                    q.turned_about_x(centre, -radians.to_degrees())
                }
            };
            // The front leans `turned` from the viewer, the back `PI - turned`; a card shows
            // one of them, the one facing the camera.
            for (outgoing, lean) in [(true, turned), (false, turned - PI)] {
                let corners = flat.map(|q| turn(q, lean));
                if !camera.sees_front(&corners) {
                    continue;
                }
                let side = if outgoing { &mut fronts } else { &mut backs };
                side.extend(pieces_of(&camera, cell, corners, across, darkening(lean)));
            }
        }
    }
    layered(a, b, bounds, fronts, backs)
}

/// The blinds at progress `u`: black, then the slats' faces that show, the outgoing slide `a`
/// on each prism's front and the incoming `b` on its two other sides. Horizontal slats turn
/// about horizontal axes, their tops away from the viewer; vertical ones about vertical axes,
/// their left edges away.
pub(crate) fn blinds(
    a: Group,
    b: Group,
    bounds: Rect,
    horizontal: bool,
    u: f64,
) -> Result<Vec<Item>, PlaybackError> {
    let camera = camera(bounds);
    let whole = 2.0 * FRAC_PI_3;
    let p = progress(u, whole, BLINDS_SPEED, 0.0);
    let n = if horizontal {
        BLINDS_ACROSS
    } else {
        BLINDS_DOWN
    };
    let (mut fronts, mut backs): (Vec<Face>, Vec<Face>) = (Vec::new(), Vec::new());
    for k in 0..n {
        let middle = (f64::from(k) + 0.5) / f64::from(n);
        let delay = SQRT_2 * (middle - 0.5).abs();
        let raw = (BLINDS_SPEED * (p - delay)).clamp(0.0, whole);
        // A cosine ease over the third of a turn.
        let turned = (1.0 - libm::cos(raw * PI / whole)) / 2.0 * whole;
        let slat = if horizontal {
            let h = bounds.height / f64::from(n);
            Rect::new(bounds.x, bounds.y + f64::from(k) * h, bounds.width, h)
        } else {
            let w = bounds.width / f64::from(n);
            Rect::new(bounds.x + f64::from(k) * w, bounds.y, w, bounds.height)
        };
        let side = if horizontal { slat.height } else { slat.width };
        // The prism's axis stands behind the slide by its inradius; its edges are its
        // circumradius from the axis.
        let inradius = side / (2.0 * 3f64.sqrt());
        let circumradius = 2.0 * inradius;
        let back = (libm::sin(FRAC_PI_6 + turned) - libm::sin(FRAC_PI_6)) * circumradius;
        let axis = Point3::new(
            slat.x + slat.width / 2.0,
            slat.y + slat.height / 2.0,
            -inradius,
        );
        let flat = [
            Point3::new(slat.x, slat.y, 0.0),
            Point3::new(slat.right(), slat.y, 0.0),
            Point3::new(slat.right(), slat.bottom(), 0.0),
            Point3::new(slat.x, slat.bottom(), 0.0),
        ];
        // The front at 0, the sides at a third of a turn either way; as the prism turns, the
        // side a third of a turn back comes round to face the viewer.
        for (outgoing, place) in [(true, 0.0), (false, whole), (false, -whole)] {
            let lean = place + turned;
            let corners = flat.map(|q| {
                let q = if horizontal {
                    q.turned_about_x(axis, lean.to_degrees())
                } else {
                    q.turned_about_y(axis, lean.to_degrees())
                };
                Point3::new(q.x, q.y, q.z - back)
            });
            if !camera.sees_front(&corners) {
                continue;
            }
            let set = if outgoing { &mut fronts } else { &mut backs };
            set.extend(pieces_of(
                &camera,
                slat,
                corners,
                horizontal,
                darkening(lean),
            ));
        }
    }
    layered(a, b, bounds, fronts, backs)
}

/// Black, then the faces of `a` and of `b` from the farthest to the nearest, each run of faces of
/// one slide one warp of it: a card or a prism leaning out over its neighbour is drawn over it
/// when it stands nearer, whichever slide each shows.
fn layered(
    a: Group,
    b: Group,
    bounds: Rect,
    fronts: Vec<Face>,
    backs: Vec<Face>,
) -> Result<Vec<Item>, PlaybackError> {
    // A slide laid on several warps names its elements once in each: the copies carry no keys,
    // so the display list keeps each key on one group.
    let (a, b) = (unkeyed(a), unkeyed(b));
    let mut items = vec![black(bounds)?];
    let mut faces: Vec<(bool, Face)> = fronts
        .into_iter()
        .map(|f| (true, f))
        .chain(backs.into_iter().map(|f| (false, f)))
        .collect();
    faces.sort_by(|x, y| x.1.depth.total_cmp(&y.1.depth));
    let mut run: Vec<WarpCell> = Vec::new();
    let mut run_of: Option<bool> = None;
    for (outgoing, face) in faces {
        if run_of.is_some_and(|o| o != outgoing) {
            let source = if outgoing { b.clone() } else { a.clone() };
            items.push(Item::Warp(warp(source, bounds, mem::take(&mut run))?));
        }
        run_of = Some(outgoing);
        run.extend(face.cells);
    }
    if let Some(outgoing) = run_of {
        let source = if outgoing { a } else { b };
        items.push(Item::Warp(warp(source, bounds, run)?));
    }
    Ok(items)
}

/// The face laying `source` onto `corners` (top left, top right, bottom right, bottom left),
/// cut into [`PIECES`] pieces along x (`along_x`) or along y, each piece a [`Face`] of its own
/// so faces leaning over one another are ordered piece by piece.
fn pieces_of(
    camera: &Camera,
    source: Rect,
    corners: [Point3; 4],
    along_x: bool,
    shade: f64,
) -> Vec<Face> {
    let lerp = |p: Point3, q: Point3, t: f64| {
        Point3::new(
            p.x + (q.x - p.x) * t,
            p.y + (q.y - p.y) * t,
            p.z + (q.z - p.z) * t,
        )
    };
    let n = f64::from(PIECES);
    (0..PIECES)
        .map(|k| {
            let (t0, t1) = (f64::from(k) / n, f64::from(k + 1) / n);
            let (part, sub) = if along_x {
                (
                    Rect::new(
                        source.x + t0 * source.width,
                        source.y,
                        source.width / n,
                        source.height,
                    ),
                    [
                        lerp(corners[0], corners[1], t0),
                        lerp(corners[0], corners[1], t1),
                        lerp(corners[3], corners[2], t1),
                        lerp(corners[3], corners[2], t0),
                    ],
                )
            } else {
                (
                    Rect::new(
                        source.x,
                        source.y + t0 * source.height,
                        source.width,
                        source.height / n,
                    ),
                    [
                        lerp(corners[0], corners[3], t0),
                        lerp(corners[1], corners[2], t0),
                        lerp(corners[1], corners[2], t1),
                        lerp(corners[0], corners[3], t1),
                    ],
                )
            };
            Face {
                depth: sub.iter().map(|q| q.z).sum::<f64>() / 4.0,
                cells: face(camera, part, sub, (1, 1), shade),
            }
        })
        .collect()
}

/// `group` with no node key on it or on any group inside it.
fn unkeyed(mut group: Group) -> Group {
    group.key = None;
    group.items = group
        .items
        .into_iter()
        .map(|item| match item {
            Item::Group(inner) => Item::Group(unkeyed(inner)),
            other => other,
        })
        .collect();
    group
}

/// One face's cells and how near it stands, its corners' mean depth.
struct Face {
    depth: f64,
    cells: Vec<WarpCell>,
}

fn warp(source: Group, bounds: Rect, cells: Vec<WarpCell>) -> Result<Warp, PlaybackError> {
    Ok(Warp::new(source, bounds, cells)?)
}

fn black(bounds: Rect) -> Result<Item, PlaybackError> {
    Ok(Item::Path(PathItem::filled(
        Path::rect(bounds)?,
        Fill {
            paint: Paint::Solid(ResolvedColor::opaque(Rgb::new(0, 0, 0))),
            rule: FillRule::NonZero,
        },
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cells_random_sequence_starts_from_zero() {
        let mut draws = Draws(0);
        let first: Vec<f64> = (0..3).map(|_| draws.next()).collect();
        assert!((first[0] - 38.0 / 32767.0).abs() < 1e-12, "{first:?}");
        assert!((first[1] - 0.2356).abs() < 1e-4, "{first:?}");
        assert!((first[2] - 0.6482).abs() < 1e-4, "{first:?}");
    }

    #[test]
    fn a_face_square_to_the_camera_is_lit_whole_and_one_turned_away_keeps_the_ambient_light() {
        assert!(darkening(0.0).abs() < 1e-12);
        assert!((darkening(FRAC_PI_3) - 0.2).abs() < 1e-12);
        assert!((darkening(2.0 * FRAC_PI_3) - 0.7).abs() < 1e-12);
    }
}
