//! The blinds transition PowerPoint 16.114 draws in three dimensions (`docs/design/playback.md`,
//! 「3차원 전환」): the slide cut into slats, each turned half a turn about its middle line, the
//! outgoing slide on its front and the incoming one on its back, over black.
//!
//! Read from its movie export (`testing/vrt/cases/playback-transitions`, 1920 x 1080): 14
//! horizontal slats (77 px each), 18 vertical ones; the slats nearest the middle turn first and
//! the turn spreads outwards, each slat's start and length growing with its distance from the
//! middle; a slat turns on a cosine ease; a tilted face is darkened by how far it leans from the
//! camera. The constants are fitted by least squares ([`ACROSS`], [`DOWN`]).
//!
//! The checker is drawn the same way: a 7 by 5 grid of flat cells, each turned half a turn about
//! its own middle line on a cosine, at the time read for that cell from the same movie
//! ([`Checker`]).

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{
    Fill, FillRule, Group, Item, Paint, Path, PathItem, Point, Rect, Warp, WarpCell,
};

use crate::error::PlaybackError;
use crate::solid::{Camera, Point3, face, lean_shade};

/// The blinds as PowerPoint 16.114 draws them in one direction, fitted by least squares to the
/// mid-turn frames of its movie (`testing/vrt/cases/playback-transitions`; mean channel error
/// 0.051 of full scale across, 0.055 down). These are measured only.
#[derive(Clone, Copy)]
struct Blinds {
    /// The slats across the slide's height (horizontal) or width (vertical).
    slats: u32,
    /// How far in front of the slide the camera stands, in slide heights.
    camera: f64,
    /// A slat's thickness over its width.
    thickness: f64,
    /// How much a face square to the camera darkens per unit of lean (the lean is one minus the
    /// cosine of its turn), and how dark a long side is drawn at least.
    face_shade: f64,
    side_shade: f64,
    /// When a slat starts turning and how long it turns, as shares of the transition, by its
    /// distance from the middle in slats: `start + start_step d`, `turn + turn_step d`.
    start: f64,
    start_step: f64,
    turn: f64,
    turn_step: f64,
}

const ACROSS: Blinds = Blinds {
    slats: 14,
    camera: 4.29,
    thickness: 0.571,
    face_shade: 0.330,
    side_shade: 0.601,
    start: 0.166,
    start_step: 0.0548,
    turn: 0.235,
    turn_step: 0.0072,
};

const DOWN: Blinds = Blinds {
    slats: 18,
    camera: 4.01,
    thickness: 0.682,
    face_shade: 0.292,
    side_shade: 0.459,
    start: 0.243,
    start_step: 0.0314,
    turn: 0.124,
    turn_step: 0.0227,
};

/// How many pieces a slat's face is cut into along its length, so the perspective bends it.
const PIECES: u32 = 8;

fn cosine(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    (1.0 - libm::cos(std::f64::consts::PI * x)) / 2.0
}

/// The blinds at progress `u`: black, then the slats' faces, the outgoing slide `a` on the
/// fronts and the incoming `b` on the backs, each a warp of its slide.
pub(crate) fn blinds(
    a: Group,
    b: Group,
    bounds: Rect,
    horizontal: bool,
    u: f64,
) -> Result<Vec<Item>, PlaybackError> {
    let m = if horizontal { ACROSS } else { DOWN };
    let camera = Camera {
        centre: Point::new(
            bounds.x + bounds.width / 2.0,
            bounds.y + bounds.height / 2.0,
        ),
        distance: m.camera * bounds.height,
    };
    let n = m.slats;
    // Faces of the outgoing slide and of the incoming one, each with its depth.
    let (mut fronts, mut backs): (Vec<Face>, Vec<Face>) = (Vec::new(), Vec::new());
    for k in 0..n {
        let d = (f64::from(k) + 0.5 - f64::from(n) / 2.0).abs();
        let angle = 180.0 * cosine((u - (m.start + m.start_step * d)) / (m.turn + m.turn_step * d));
        let slat = if horizontal {
            let h = bounds.height / f64::from(n);
            Rect::new(bounds.x, bounds.y + f64::from(k) * h, bounds.width, h)
        } else {
            let w = bounds.width / f64::from(n);
            Rect::new(bounds.x + f64::from(k) * w, bounds.y, w, bounds.height)
        };
        let thick = m.thickness * if horizontal { slat.height } else { slat.width } / 2.0;
        let centre = Point3::new(slat.x + slat.width / 2.0, slat.y + slat.height / 2.0, 0.0);
        let turned = |p: Point3, degrees: f64| {
            if horizontal {
                p.turned_about_x(centre, degrees)
            } else {
                p.turned_about_y(centre, degrees)
            }
        };
        let (x0, y0, x1, y1) = (slat.x, slat.y, slat.right(), slat.bottom());
        let pieces = if horizontal { (PIECES, 1) } else { (1, PIECES) };
        let near = [
            Point3::new(x0, y0, thick),
            Point3::new(x1, y0, thick),
            Point3::new(x1, y1, thick),
            Point3::new(x0, y1, thick),
        ];
        // The front, the outgoing slide; the back, the incoming one upright once the slat has
        // turned half way round; and the two long sides, the slide's strip along each edge.
        let shown_angle = if angle < 90.0 { angle } else { angle - 180.0 };
        let mut faces = vec![
            (
                true,
                slat,
                near.map(|p| turned(p, angle)),
                lean_shade(angle),
            ),
            (
                false,
                slat,
                near.map(|p| turned(p, angle - 180.0)),
                lean_shade(angle - 180.0),
            ),
        ];
        let sides: [(Rect, [Point3; 4]); 2] = if horizontal {
            [
                (
                    Rect::new(x0, y0, slat.width, 2.0 * thick),
                    [
                        Point3::new(x0, y0, -thick),
                        Point3::new(x1, y0, -thick),
                        Point3::new(x1, y0, thick),
                        Point3::new(x0, y0, thick),
                    ],
                ),
                (
                    Rect::new(x0, y1 - 2.0 * thick, slat.width, 2.0 * thick),
                    [
                        Point3::new(x0, y1, thick),
                        Point3::new(x1, y1, thick),
                        Point3::new(x1, y1, -thick),
                        Point3::new(x0, y1, -thick),
                    ],
                ),
            ]
        } else {
            [
                (
                    Rect::new(x0, y0, 2.0 * thick, slat.height),
                    [
                        Point3::new(x0, y0, -thick),
                        Point3::new(x0, y0, thick),
                        Point3::new(x0, y1, thick),
                        Point3::new(x0, y1, -thick),
                    ],
                ),
                (
                    Rect::new(x1 - 2.0 * thick, y0, 2.0 * thick, slat.height),
                    [
                        Point3::new(x1, y0, thick),
                        Point3::new(x1, y0, -thick),
                        Point3::new(x1, y1, -thick),
                        Point3::new(x1, y1, thick),
                    ],
                ),
            ]
        };
        for (source, corners) in sides {
            let corners = corners.map(|p| turned(p, angle));
            faces.push((
                angle < 90.0,
                source,
                corners,
                m.side_shade + lean_shade(90.0 - shown_angle.abs()) * (1.0 - m.side_shade),
            ));
        }
        for (outgoing, source, corners, shade) in faces {
            if !camera.sees_front(&corners) {
                continue;
            }
            let depth = corners.iter().map(|p| p.z).sum::<f64>() / 4.0;
            let cells = face(
                &camera,
                source,
                corners,
                pieces,
                shade.clamp(0.0, 1.0) * m.face_shade,
            );
            let side = if outgoing { &mut fronts } else { &mut backs };
            side.push(Face { depth, cells });
        }
    }
    layered(a, b, bounds, fronts, backs)
}

/// The checker as PowerPoint 16.114 draws it in one direction, fitted by least squares to its
/// movie (`testing/vrt/cases/playback-transitions`; mean channel error 0.018 across, 0.021 down).
/// Measured only, like [`Blinds`]: each cell's turn is centred on the time that cell first shows
/// the incoming slide in the movie plus `offset`; no rule ordering the cells was found.
struct Checker {
    /// When each cell first shows the incoming slide, as shares of the transition, by row then
    /// column.
    shown: [[f64; CHECKER_COLUMNS]; CHECKER_ROWS],
    offset: f64,
    /// How long a cell turns, as a share of the transition.
    turn: f64,
    camera: f64,
    /// How much a face darkens per unit of lean.
    shade: f64,
}

const CHECKER_COLUMNS: usize = 7;
const CHECKER_ROWS: usize = 5;

const CHECKER_ACROSS: Checker = Checker {
    shown: [
        [0.4500, 0.6483, 0.4833, 0.5167, 0.5817, 0.7800, 0.8133],
        [0.5817, 0.5817, 0.6483, 0.6483, 0.5817, 0.8467, 0.7150],
        [0.5167, 0.5167, 0.5167, 0.7150, 0.5817, 0.7467, 0.8467],
        [0.5817, 0.4833, 0.6817, 0.5500, 0.7800, 0.6483, 0.7150],
        [0.3850, 0.4833, 0.6150, 0.5500, 0.6483, 0.7150, 0.7467],
    ],
    offset: -0.0905,
    turn: 0.4842,
    camera: 3.5974,
    shade: 0.3836,
};

// The times are frame times read from the movie; 0.4342 is one of them, not log10(e).
#[allow(clippy::approx_constant)]
const CHECKER_DOWN: Checker = Checker {
    shown: [
        [0.4342, 0.5658, 0.3675, 0.3675, 0.3675, 0.4658, 0.4658],
        [0.6308, 0.5658, 0.5992, 0.5325, 0.4342, 0.6308, 0.4342],
        [0.6642, 0.6308, 0.5658, 0.6975, 0.5325, 0.5992, 0.6642],
        [0.8292, 0.6642, 0.7958, 0.6308, 0.7958, 0.5992, 0.5992],
        [0.6975, 0.7308, 0.8292, 0.6975, 0.7308, 0.7642, 0.7308],
    ],
    offset: -0.0928,
    turn: 0.4630,
    camera: 5.4637,
    shade: 0.3353,
};

/// The checker at progress `u`: black, then each cell's face, the outgoing slide `a` until the
/// cell has turned a quarter turn and the incoming `b` after; a horizontal checker turns its
/// cells about their vertical middle lines, a vertical one about their horizontal ones.
pub(crate) fn checker(
    a: Group,
    b: Group,
    bounds: Rect,
    horizontal: bool,
    u: f64,
) -> Result<Vec<Item>, PlaybackError> {
    let m = if horizontal {
        &CHECKER_ACROSS
    } else {
        &CHECKER_DOWN
    };
    let camera = Camera {
        centre: Point::new(
            bounds.x + bounds.width / 2.0,
            bounds.y + bounds.height / 2.0,
        ),
        distance: m.camera * bounds.height,
    };
    let (cw, ch) = (
        bounds.width / CHECKER_COLUMNS as f64,
        bounds.height / CHECKER_ROWS as f64,
    );
    let (mut fronts, mut backs): (Vec<Face>, Vec<Face>) = (Vec::new(), Vec::new());
    for (j, row) in m.shown.iter().enumerate() {
        for (i, shown) in row.iter().enumerate() {
            let middle = shown + m.offset;
            let angle = 180.0 * cosine((u - middle + m.turn / 2.0) / m.turn);
            let (outgoing, turn) = if angle < 90.0 {
                (true, angle)
            } else {
                (false, angle - 180.0)
            };
            let cell = Rect::new(bounds.x + i as f64 * cw, bounds.y + j as f64 * ch, cw, ch);
            let centre = Point3::new(cell.x + cw / 2.0, cell.y + ch / 2.0, 0.0);
            let corners = [
                Point3::new(cell.x, cell.y, 0.0),
                Point3::new(cell.right(), cell.y, 0.0),
                Point3::new(cell.right(), cell.bottom(), 0.0),
                Point3::new(cell.x, cell.bottom(), 0.0),
            ]
            .map(|p| {
                if horizontal {
                    p.turned_about_y(centre, -turn)
                } else {
                    p.turned_about_x(centre, turn)
                }
            });
            let depth = corners.iter().map(|p| p.z).sum::<f64>() / 4.0;
            let pieces = if horizontal { (PIECES, 1) } else { (1, PIECES) };
            let cells = face(&camera, cell, corners, pieces, m.shade * lean_shade(turn));
            let side = if outgoing { &mut fronts } else { &mut backs };
            side.push(Face { depth, cells });
        }
    }
    layered(a, b, bounds, fronts, backs)
}

/// Black, then the faces of `a` and of `b`, each set one warp of its slide, the set whose nearest
/// face is nearer drawn last.
fn layered(
    a: Group,
    b: Group,
    bounds: Rect,
    fronts: Vec<Face>,
    backs: Vec<Face>,
) -> Result<Vec<Item>, PlaybackError> {
    let mut items = vec![black(bounds)?];
    let nearest = |faces: &[Face]| faces.iter().map(|f| f.depth).fold(f64::MIN, f64::max);
    let mut sets = [(nearest(&fronts), a, fronts), (nearest(&backs), b, backs)];
    sets.sort_by(|x, y| x.0.total_cmp(&y.0));
    for (_, source, mut faces) in sets {
        if faces.is_empty() {
            continue;
        }
        faces.sort_by(|x, y| x.depth.total_cmp(&y.depth));
        let cells = faces.into_iter().flat_map(|f| f.cells).collect();
        items.push(Item::Warp(warp(source, bounds, cells)?));
    }
    Ok(items)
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
