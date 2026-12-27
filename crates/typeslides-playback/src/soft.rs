//! The soft shaped transitions of PowerPoint 16.114 (`docs/design/playback.md`, 「모양 전환」):
//! `p:circle`, `p:diamond`, `p:plus`, `p:wedge`, `p:wheel`, `p14:wheelReverse`, `p:strips` and
//! `p:split`, read from
//! its movie export (`testing/vrt/cases/playback-shaped`).
//!
//! Each measures every point of the slide by a number `s` from 0, where the incoming slide B
//! shows first, to 1, where it shows last, and shows B at progress `u` (linear in time) by
//! the cosine ramp `(1 - cos πx) / 2` of `x = ((1 + φ) u - s) / φ`, clamped: the edge runs from
//! `s = 0` at the start to past `s = 1` by the feather `φ` at the end. `s` is taken over the slide
//! stretched to a unit square, but for the circle, which stays round.
//!
//! | transition | `s` | `φ` |
//! | --- | --- | --- |
//! | circle | distance from the centre over half the diagonal | 1/3 |
//! | diamond | `|dx| + |dy|` from the centre | 1/3 |
//! | plus | `2 min(|dx|, |dy|)` | 1/3 |
//! | wedge | the angle from straight up, either way, over a half turn | 1/3 |
//! | wheel | the angle clockwise (anticlockwise for `p14:wheelReverse`) from straight up, in turns times the spokes, its fraction | 1/9 |
//! | strips | `(x + y) / 2` from the corner it leaves | 1 |
//! | split | `2 |dy|` from the centre line (`out`), or one less that | 1 |

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{
    Affine, Compose, Fill, FillRule, GradientStop, Group, Item, LinearGradient, Mask, MaskKind,
    Paint, Path, PathBuilder, PathEl, PathItem, Point, RadialGradient, Rect, Spread, Stops,
};

use crate::filter::fan_spokes;

/// The feather of the circle, diamond, plus and wedge, over their `s`.
const SHAPE_FEATHER: f64 = 1.0 / 3.0;
/// The feather of the wheel, over a spoke.
const WHEEL_FEATHER: f64 = 1.0 / 9.0;
/// The feather of the strips and the split.
const BAND_FEATHER: f64 = 1.0;

/// The cosine ramp PowerPoint's soft transitions follow.
fn ramp(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    (1.0 - libm::cos(std::f64::consts::PI * x)) / 2.0
}

/// B's alpha at `s` when the transition with feather `phi` is at `u`.
fn alpha(s: f64, u: f64, phi: f64) -> f64 {
    ramp(((1.0 + phi) * u - s) / phi)
}

/// Where the edge stands at `u`: B shows whole below the first, nothing past the second.
fn edge(u: f64, phi: f64) -> (f64, f64) {
    let outer = (1.0 + phi) * u;
    (outer - phi, outer)
}

/// The gradient stops of `alpha` over `s` from 0 to 1 at `u`: the ramp in sixteen pieces.
/// The offsets a ramp's stops stand at: both ends and 17 across its edge.
fn ramp_offsets(u: f64, phi: f64) -> Vec<f64> {
    let (inner, outer) = edge(u, phi);
    let mut at = vec![0.0, 1.0];
    for i in 0..=16 {
        let s = inner + (outer - inner) * f64::from(i) / 16.0;
        if s > 0.0 && s < 1.0 {
            at.push(s);
        }
    }
    at.sort_by(f64::total_cmp);
    at.dedup();
    at
}

fn stops(u: f64, phi: f64) -> Option<Stops> {
    Stops::new(
        ramp_offsets(u, phi)
            .into_iter()
            .map(|s| GradientStop {
                offset: s,
                color: white(alpha(s, u, phi)),
            })
            .collect(),
    )
    .ok()
}

fn white(alpha: f64) -> ResolvedColor {
    ResolvedColor::new(Rgb::new(255, 255, 255), alpha.clamp(0.0, 1.0))
}

fn filled(path: Path, paint: Paint) -> Item {
    Item::Path(PathItem::filled(
        path,
        Fill {
            paint,
            rule: FillRule::NonZero,
        },
    ))
}

fn polygon(points: &[(f64, f64)]) -> Option<Path> {
    let (first, rest) = points.split_first()?;
    let mut b = PathBuilder::new();
    b.move_to(first.0, first.1);
    for p in rest {
        b.line_to(p.0, p.1);
    }
    b.close();
    b.finish().ok()
}

/// A linear gradient of `alpha` over `s` from `from` (s 0) to `to` (s 1).
fn linear(u: f64, phi: f64, from: (f64, f64), to: (f64, f64)) -> Option<Paint> {
    Some(Paint::Linear(Box::new(LinearGradient {
        start: Point::new(from.0, from.1),
        end: Point::new(to.0, to.1),
        stops: stops(u, phi)?,
        spread: Spread::Pad,
        transform: Affine::IDENTITY,
    })))
}

/// `items`, drawn in the unit square, stretched over `bounds`, as an alpha mask.
fn unit_mask(bounds: Rect, items: Vec<Item>) -> Mask {
    let mut g = Group::new(items);
    g.transform =
        Affine::translate(bounds.x, bounds.y).then(Affine::scale(bounds.width, bounds.height));
    Mask {
        kind: MaskKind::Alpha,
        items: vec![Item::Group(g)],
    }
}

/// One of the parts that lie side by side in a mask, added to the others. A backend smooths the
/// edge of each part by itself: of a pixel two of them share, one covers `c` and the other
/// `1 - c`, and the two added show the whole of the mask there, where one laid over the other
/// would show `c (1 - c)` less and leave a line along the edge.
fn beside(part: Item) -> Item {
    let mut g = Group::new(vec![part]);
    g.compose = Compose::Plus;
    Item::Group(g)
}

/// A triangle of the unit square and the points its gradient runs from (s 0) and to (s 1).
type Triangle = ([(f64, f64); 3], (f64, f64), (f64, f64));

/// Triangles of the unit square, each filled with its gradient.
fn triangles(u: f64, phi: f64, parts: &[Triangle]) -> Vec<Item> {
    parts
        .iter()
        .filter_map(|(corners, from, to)| {
            let part = filled(polygon(corners)?, linear(u, phi, *from, *to)?);
            Some(beside(part))
        })
        .collect()
}

/// The circle: B inside a soft circle about the centre, round on the slide.
pub(crate) fn circle(bounds: Rect, u: f64) -> Mask {
    let centre = Point::new(
        bounds.x + bounds.width / 2.0,
        bounds.y + bounds.height / 2.0,
    );
    let reach = libm::hypot(bounds.width, bounds.height) / 2.0;
    let items = match (
        stops(u, SHAPE_FEATHER)
            .and_then(|s| RadialGradient::new(centre, reach, centre, 0.0, s).ok()),
        Path::rect(bounds),
    ) {
        (Some(g), Ok(path)) => vec![filled(path, Paint::Radial(Box::new(g)))],
        _ => Vec::new(),
    };
    Mask {
        kind: MaskKind::Alpha,
        items,
    }
}

/// The diamond: `s = |dx| + |dy|`, a gradient in each quarter of the square from the centre
/// to the quarter's far corner, where `s` is 1.
pub(crate) fn diamond(bounds: Rect, u: f64) -> Mask {
    let c = (0.5, 0.5);
    let mut items = Vec::new();
    for (x0, y0, corner) in [
        (0.5, 0.0, (1.0, 0.0)),
        (0.5, 0.5, (1.0, 1.0)),
        (0.0, 0.5, (0.0, 1.0)),
        (0.0, 0.0, (0.0, 0.0)),
    ] {
        let quarter = [
            (x0, y0),
            (x0 + 0.5, y0),
            (x0 + 0.5, y0 + 0.5),
            (x0, y0 + 0.5),
        ];
        if let (Some(path), Some(paint)) = (polygon(&quarter), linear(u, SHAPE_FEATHER, c, corner))
        {
            items.push(beside(filled(path, paint)));
        }
    }
    unit_mask(bounds, items)
}

/// The plus: `s = 2 min(|dx|, |dy|)`, a gradient in each eighth across from its arm.
pub(crate) fn plus(bounds: Rect, u: f64) -> Mask {
    let c = (0.5, 0.5);
    let parts = [
        // The upper arm's two halves: s grows across from the vertical centre line.
        ([c, (0.5, 0.0), (1.0, 0.0)], (0.5, 0.0), (1.0, 0.0)),
        ([c, (0.5, 0.0), (0.0, 0.0)], (0.5, 0.0), (0.0, 0.0)),
        ([c, (0.5, 1.0), (1.0, 1.0)], (0.5, 1.0), (1.0, 1.0)),
        ([c, (0.5, 1.0), (0.0, 1.0)], (0.5, 1.0), (0.0, 1.0)),
        // The side arms: s grows down and up from the horizontal centre line.
        ([c, (1.0, 0.5), (1.0, 0.0)], (1.0, 0.5), (1.0, 0.0)),
        ([c, (1.0, 0.5), (1.0, 1.0)], (1.0, 0.5), (1.0, 1.0)),
        ([c, (0.0, 0.5), (0.0, 0.0)], (0.0, 0.5), (0.0, 0.0)),
        ([c, (0.0, 0.5), (0.0, 1.0)], (0.0, 0.5), (0.0, 1.0)),
    ];
    unit_mask(bounds, triangles(u, SHAPE_FEATHER, &parts))
}

/// The strips leaving the corner `from` (0 or 1 across and down): `s = (x + y) / 2` measured
/// from it.
pub(crate) fn strips(bounds: Rect, u: f64, from: (f64, f64)) -> Mask {
    let to = (1.0 - from.0, 1.0 - from.1);
    let square = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
    let items = match (polygon(&square), linear(u, BAND_FEATHER, from, to)) {
        (Some(path), Some(paint)) => vec![filled(path, paint)],
        _ => Vec::new(),
    };
    unit_mask(bounds, items)
}

/// The split: `s = 2 |d|` from the centre line (`out`) or `1 - 2 |d|`, the line horizontal
/// (`d` down the slide) or vertical.
pub(crate) fn split(bounds: Rect, u: f64, horizontal: bool, out: bool) -> Mask {
    // One rectangle and one gradient across it, edge to edge, its ramp mirrored about the
    // centre line: each half runs the band from the centre (`out`) or from its edge (`in`).
    // A single linear ramp lets a host compose it as one (the canvas's alpha ramps).
    let mut at: Vec<(f64, f64)> = Vec::new();
    for s in ramp_offsets(u, BAND_FEATHER) {
        let a = alpha(s, u, BAND_FEATHER);
        let (p, q) = if out {
            (0.5 - s / 2.0, 0.5 + s / 2.0)
        } else {
            (s / 2.0, 1.0 - s / 2.0)
        };
        at.push((p, a));
        at.push((q, a));
    }
    at.sort_by(|x, y| x.0.total_cmp(&y.0));
    at.dedup_by(|x, y| (x.0 - y.0).abs() < 1e-12);
    let stops = Stops::new(
        at.into_iter()
            .map(|(offset, a)| GradientStop {
                offset,
                color: white(a),
            })
            .collect(),
    )
    .ok();
    let (from, to) = if horizontal {
        ((0.0, 0.0), (0.0, 1.0))
    } else {
        ((0.0, 0.0), (1.0, 0.0))
    };
    let square = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
    let items = match (polygon(&square), stops) {
        (Some(path), Some(stops)) => vec![filled(
            path,
            Paint::Linear(Box::new(LinearGradient {
                start: Point::new(from.0, from.1),
                end: Point::new(to.0, to.1),
                stops,
                spread: Spread::Pad,
                transform: Affine::IDENTITY,
            })),
        )],
        _ => Vec::new(),
    };
    unit_mask(bounds, items)
}

/// The slices a fan's soft edge is drawn in: as many as keep each a sixteenth of the ramp
/// or finer for a few spokes, fewer as the spokes narrow, at least one.
fn slices(spokes: u32) -> u32 {
    (256 / spokes.max(1)).clamp(1, 24)
}

/// A point of the unit square's plane at `turn` clockwise from straight up, far past the
/// square's corners.
fn ray(turn: f64) -> (f64, f64) {
    let (s, c) = libm::sincos(turn * std::f64::consts::TAU);
    (0.5 + 2.0 * s, 0.5 - 2.0 * c)
}

/// The outline of the sector from `a` to `b` turns about the centre, appended to `els`.
fn sector(els: &mut Vec<PathEl>, a: f64, b: f64) {
    if b <= a {
        return;
    }
    // About one piece every 64th of a turn, at most 16 a sector: a narrow sector is one.
    let steps = (((b - a) * 64.0).ceil() as usize).clamp(1, 16);
    els.push(PathEl::MoveTo(Point::new(0.5, 0.5)));
    for k in 0..=steps {
        let (x, y) = ray(a + (b - a) * k as f64 / steps as f64);
        els.push(PathEl::LineTo(Point::new(x, y)));
    }
    els.push(PathEl::Close);
}

/// How a fan's spoke opens from its start.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Opening {
    Clockwise,
    Anticlockwise,
    BothWays,
}

/// `n` spokes, each `1 / n` turns wide (`width` for one), their `s` running from 0 at the
/// spoke's start to 1 a spoke's width round the way `opening` names.
///
/// The soft edge is drawn as nested sectors from each spoke's start, the widest first: each
/// covers the slices inside it, its alpha chosen so the sectors over a slice composite to the
/// slice's alpha. Nested, no two sectors share an edge inside the soft part, so their
/// anti-aliased edges leave no seams. Every spoke's sector of one nesting level shares one
/// path, so the items do not grow with the spokes.
fn fan(n: u32, width: f64, u: f64, phi: f64, opening: Opening) -> Vec<Item> {
    let (inner, outer) = edge(u, phi);
    let inner = inner.clamp(0.0, 1.0);
    let outer = outer.clamp(0.0, 1.0);
    let k = slices(n);
    let mut levels = Vec::new();
    let mut below = 0.0_f64;
    for i in (0..k).rev() {
        let s0 = inner + (outer - inner) * f64::from(i) / f64::from(k);
        let s1 = inner + (outer - inner) * f64::from(i + 1) / f64::from(k);
        let target = alpha((s0 + s1) / 2.0, u, phi);
        if target <= below {
            continue;
        }
        levels.push((s1, 1.0 - (1.0 - target) / (1.0 - below)));
        below = target;
    }
    if inner > 0.0 {
        levels.push((inner, 1.0));
    }
    levels
        .into_iter()
        .filter_map(|(s, a)| {
            let mut els = Vec::new();
            for spoke in 0..n {
                let start = f64::from(spoke) * width;
                match opening {
                    Opening::Clockwise => sector(&mut els, start, start + s * width),
                    Opening::Anticlockwise => sector(&mut els, start - s * width, start),
                    Opening::BothWays => sector(&mut els, start - s * width, start + s * width),
                }
            }
            let path = Path::new(els).ok()?;
            Some(filled(path, Paint::Solid(white(a))))
        })
        .collect()
}

/// The wedge: B opens both ways from straight up, `s` the angle over a half turn.
pub(crate) fn wedge(bounds: Rect, u: f64) -> Mask {
    unit_mask(bounds, fan(1, 0.5, u, SHAPE_FEATHER, Opening::BothWays))
}

/// The wheel of `n` spokes turning from straight up, clockwise (`p:wheel`) or not
/// (`p14:wheelReverse`, measured on one spoke); `n` bounded by [`fan_spokes`].
pub(crate) fn wheel(bounds: Rect, u: f64, n: u32, clockwise: bool) -> Mask {
    let n = fan_spokes(bounds, n);
    let opening = if clockwise {
        Opening::Clockwise
    } else {
        Opening::Anticlockwise
    };
    unit_mask(
        bounds,
        fan(n, 1.0 / f64::from(n), u, WHEEL_FEATHER, opening),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use typecore_draw::DisplayList;

    /// The alpha a slide of `opacity`, seen through `mask` over an opaque one, gives each pixel of a
    /// picture of `size`, as the red it brings to the black one; no mask is the whole slide.
    fn brought(mask: Option<Mask>, opacity: f64, size: (u32, u32)) -> Vec<f64> {
        let bounds = Rect::new(0.0, 0.0, f64::from(size.0), f64::from(size.1));
        let whole = |rgb: Rgb, alpha: f64| {
            let paint = Paint::Solid(ResolvedColor::new(rgb, alpha));
            filled(Path::rect(bounds).unwrap(), paint)
        };
        let mut seen = Group::new(vec![whole(Rgb::new(255, 0, 0), opacity)]);
        seen.mask = mask.map(Box::new);
        let drawn = typecore_raster::render_items(
            &DisplayList::new(bounds.width, bounds.height).unwrap(),
            &[],
            &[whole(Rgb::new(0, 0, 0), 1.0), Item::Group(seen)],
            Affine::IDENTITY,
            size.0,
            size.1,
        )
        .unwrap();
        let pixels = drawn.premultiplied().chunks(4);
        pixels
            .map(|p| {
                assert_eq!(p[3], 255, "nothing shows through the two slides");
                f64::from(p[0])
            })
            .collect()
    }

    /// A shape's name, its mask and its measure of a place.
    type Shape = (&'static str, fn(Rect, f64) -> Mask, fn(f64, f64) -> f64);

    /// The parts of a shape meet inside pixels: along the diagonals of the slide, and on its middle
    /// lines where the picture has an odd size. An opaque slide and one half as opaque show there
    /// what the shape's own measure gives, and never more or less than the two slides do.
    #[test]
    fn the_parts_of_a_shape_leave_no_line_where_they_meet() {
        let diamond_s = |x: f64, y: f64| x + y;
        let plus_s = |x: f64, y: f64| 2.0 * x.min(y);
        let shapes: [Shape; 2] = [("diamond", diamond, diamond_s), ("plus", plus, plus_s)];
        let mut wrong = Vec::new();
        for (w, h) in [(333_u32, 187_u32), (320, 180)] {
            let bounds = Rect::new(0.0, 0.0, f64::from(w), f64::from(h));
            // A part's gradient is drawn on past its edge in the pixel it shares, where the mask
            // changes by no more than half of what it does from one pixel to the next, and a level
            // is rounded.
            let steepest = std::f64::consts::FRAC_PI_2 / SHAPE_FEATHER * 2.0 / f64::from(h);
            let most = 255.0 * steepest / 2.0 + 1.0;
            for (name, shape, s) in shapes {
                for opacity in [1.0, 0.5] {
                    let full = brought(None, opacity, (w, h));
                    for u in [0.15, 0.5, 0.85, 1.0] {
                        let drawn = brought(Some(shape(bounds, u)), opacity, (w, h));
                        let mut worst = (0.0_f64, 0, 0);
                        for (n, (got, full)) in drawn.iter().zip(&full).enumerate() {
                            let (x, y) = (n as u32 % w, n as u32 / w);
                            let off = |at: u32, of: u32| {
                                ((f64::from(at) + 0.5) / f64::from(of) - 0.5).abs()
                            };
                            let shows = alpha(s(off(x, w), off(y, h)), u, SHAPE_FEATHER);
                            // Whole, the shape shows the slide itself, to a level's rounding.
                            let held = if u == 1.0 { 1.0 } else { most };
                            let short = shows * full - got;
                            if short.abs() > held || got > full {
                                wrong.push((name, (w, h), opacity, u, (x, y)));
                            }
                            if short.abs() > worst.0.abs() {
                                worst = (short, x, y);
                            }
                        }
                        println!("{name} {w}x{h}, opacity {opacity}, at {u}: most off {worst:?}");
                    }
                }
            }
        }
        assert!(
            wrong.is_empty(),
            "{} pixels, first {:?}",
            wrong.len(),
            wrong[0]
        );
    }

    #[test]
    fn the_edge_runs_past_the_far_end_by_the_feather() {
        assert_eq!(alpha(0.0, 0.0, SHAPE_FEATHER), 0.0);
        assert!((alpha(1.0, 1.0, SHAPE_FEATHER) - 1.0).abs() < 1e-12);
        // Half way, the circle's edge is half shown at s = (4/3 · 0.5) - 1/6.
        assert!((alpha(0.5, 0.5, SHAPE_FEATHER) - 0.5).abs() < 1e-12);
        assert!((alpha(0.5, 0.5, BAND_FEATHER) - 0.5).abs() < 1e-12);
    }
}
