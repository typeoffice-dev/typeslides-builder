//! The `p15:prstTrans` presets in which a slide moves as a sheet of paper or a cloth: toppling, unrolling,
//! peeling, turning as a page, folded into an airplane and drawn aside (`docs/design/playback.md`,
//! 「종이로 움직이는 전환」).
//!
//! A sheet bends or folds without stretching; a cloth moves within the slide's plane. Where each of its points stands follows from a few
//! numbers over the transition's length, read from the frames of PowerPoint 16.114's movies on slides
//! of 16:9; the sheet is cut into a grid, seen through the camera of the other transitions of planes
//! and drawn as the cells of a warp, what lies nearer the viewer later. The number of cells depends
//! on the sheet alone, not on what the slide holds.

use std::f64::consts::PI;

use typecore_draw::{Group, Item, Point, Rect, Warp, WarpCell};

use crate::error::PlaybackError;
use crate::solid::{Camera, Point3};

mod airplane;
mod bird;
mod blown;
mod broken;
mod crumpled;
mod curl;
mod curtains;
mod page;
mod pulled;

use self::airplane::airplane_cells;
use self::bird::bird;
use self::blown::{BLOWN_STEPS, blown, blown_light};
use self::broken::broken;
use self::crumpled::{CRUMPLE_STEPS, crumpled, crumpled_light};
use self::curl::{DRAPE_SEEN, drape, peel};
use self::curtains::{CURTAIN_STEPS, curtain, curtain_light};
use self::page::{SLIDING, page, slide_off};
use self::pulled::{PULLED_STEPS, pulled, pulled_light};

/// A preset drawn as a sheet, as `prst` names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sheet {
    /// The outgoing slide topples backwards over its lower edge.
    FallOver,
    /// The incoming slide unrolls downwards over the outgoing one.
    Drape,
    /// The outgoing slide is peeled off from its lower right corner.
    PeelOff,
    /// The right half of the outgoing slide turns as a page, the left half of the incoming one on its
    /// back.
    PageCurlDouble,
    /// The outgoing slide is drawn off to the left, its left part raised.
    PageCurlSingle,
    /// The outgoing slide is folded into an airplane that flies away.
    Airplane,
    /// The outgoing slide parts in the middle and its halves are drawn aside.
    Curtains,
    /// The outgoing slide is pulled up at its middle, its sides folding down.
    Prestige,
    /// The outgoing slide is blown away to the right and up.
    Wind,
    /// The outgoing slide is crumpled into a ball that falls.
    Crush,
    /// The outgoing slide is broken into pieces that fly apart and fall.
    Fracture,
    /// The outgoing slide is folded into a bird that flies away.
    Origami,
}

/// How far before the slide the camera stands, in slide heights.
const CAMERA: f64 = 1.5;

/// The light on a sheet seen edge on, and that on a slide that is peeled or drawn off.
const LIGHT_EDGE_ON: f64 = 0.6;
const LIGHT_DRAWN_OFF: f64 = 0.5;

/// The light left on a sheet whose front leans from the viewer by the angle of cosine `lean`, `edge_on` of
/// it when it is seen edge on.
fn light(edge_on: f64, lean: f64) -> f64 {
    edge_on + (1.0 - edge_on) * lean
}

/// A point of a sheet: its place on the slide, in shares of its width and height, and where it
/// stands, in slide heights from the slide's middle.
#[derive(Clone, Copy, Debug)]
struct Spot {
    on: (f64, f64),
    at: Point3,
}

/// A triangle of a sheet as the camera sees it.
#[derive(Clone, Copy, Debug)]
struct Facet {
    from: [Point; 3],
    to: [Point; 3],
    /// The middle of its place on the slide, in shares.
    on: (f64, f64),
    /// How near the viewer its middle stands, in slide heights.
    near: f64,
    /// The cosine of the angle its front leans from the viewer, below 0 past a right angle.
    lean: f64,
    /// Whether the camera sees its front.
    front: bool,
}

impl Facet {
    fn cell(&self, light: f64) -> WarpCell {
        WarpCell {
            from: self.from,
            to: self.to,
            shade: (1.0 - light).clamp(0.0, 1.0),
        }
    }
}

/// `count` even steps from 0 to 1, both ends included.
fn steps(count: u32) -> Vec<f64> {
    (0..=count)
        .map(|i| f64::from(i) / f64::from(count))
        .collect()
}

/// The slide the sheets stand before, seen by the camera.
struct Stage {
    bounds: Rect,
    camera: Camera,
}

impl Stage {
    fn new(bounds: Rect) -> Self {
        Self {
            bounds,
            camera: Camera {
                centre: Point::new(
                    bounds.x + bounds.width / 2.0,
                    bounds.y + bounds.height / 2.0,
                ),
                distance: CAMERA * bounds.height,
            },
        }
    }

    fn aspect(&self) -> f64 {
        self.bounds.width / self.bounds.height
    }

    /// The triangles of the sheet `spot` places, cut at `across` and `down`, column by column. One the
    /// camera stands within, or without an area on the slide, is left out.
    fn facets(&self, across: &[f64], down: &[f64], spot: impl Fn(f64, f64) -> Spot) -> Vec<Facet> {
        let (r, h) = (self.bounds, self.bounds.height);
        let grid: Vec<Vec<(Spot, Option<Point>)>> = across
            .iter()
            .map(|&s| {
                down.iter()
                    .map(|&t| {
                        let spot = spot(s, t);
                        let at = Point3::new(
                            self.camera.centre.x + spot.at.x * h,
                            self.camera.centre.y + spot.at.y * h,
                            spot.at.z * h,
                        );
                        (spot, self.camera.project(at))
                    })
                    .collect()
            })
            .collect();
        let mut out = Vec::with_capacity(2 * across.len() * down.len());
        for (left, right) in grid.iter().zip(grid.iter().skip(1)) {
            for (l, r_) in left.windows(2).zip(right.windows(2)) {
                for corners in [[l[0], r_[0], r_[1]], [l[0], r_[1], l[1]]] {
                    let [(a, Some(pa)), (b, Some(pb)), (c, Some(pc))] = corners else {
                        continue;
                    };
                    let from = [a, b, c]
                        .map(|q| Point::new(r.x + q.on.0 * r.width, r.y + q.on.1 * r.height));
                    if twice_area(from) <= 1e-9 * r.width * r.height {
                        continue;
                    }
                    let normal = b.at.minus(a.at).cross(c.at.minus(a.at));
                    let to = [pa, pb, pc];
                    out.push(Facet {
                        from,
                        to,
                        on: (
                            (a.on.0 + b.on.0 + c.on.0) / 3.0,
                            (a.on.1 + b.on.1 + c.on.1) / 3.0,
                        ),
                        near: (a.at.z + b.at.z + c.at.z) / 3.0,
                        lean: normal.z / normal.length().max(1e-12),
                        front: twice_area(to) > 0.0,
                    });
                }
            }
        }
        out
    }

    /// `slide` laid on `cells`, `None` when there are none.
    fn laid(&self, slide: Group, cells: Vec<WarpCell>) -> Result<Option<Item>, PlaybackError> {
        if cells.is_empty() {
            return Ok(None);
        }
        Ok(Some(Item::Warp(Warp::new(slide, self.bounds, cells)?)))
    }
}

/// Twice the area of a triangle, positive when its corners run clockwise on the slide.
fn twice_area([a, b, c]: [Point; 3]) -> f64 {
    (b.x - a.x) * (c.y - a.y) - (c.x - a.x) * (b.y - a.y)
}

/// The slides `a` and `b` at `u` of the length of `sheet`.
pub(crate) fn draw(
    sheet: Sheet,
    a: &[Item],
    b: &[Item],
    bounds: Rect,
    u: f64,
) -> Result<Vec<Item>, PlaybackError> {
    let stage = Stage::new(bounds);
    let aspect = stage.aspect();
    let lit = |edge_on: f64, facets: Vec<Facet>| -> Vec<WarpCell> {
        facets
            .iter()
            .map(|f| f.cell(light(edge_on, f.lean.abs())))
            .collect()
    };
    let (under, sheet) = match sheet {
        Sheet::FallOver => {
            let facets = stage.facets(&steps(24), &steps(16), topple(aspect, u));
            // Its back stays in the dark.
            let cells = facets
                .iter()
                .map(|f| f.cell(light(LIGHT_EDGE_ON, f.lean)))
                .collect();
            (b, stage.laid(Group::new(a.to_vec()), cells)?)
        }
        Sheet::Drape => {
            if u < DRAPE_SEEN {
                return Ok(vec![Item::Group(Group::new(a.to_vec()))]);
            }
            let curl = drape(u);
            let mut facets = stage.facets(&steps(32), &steps(48), |s, t| curl.spot(aspect, s, t));
            curl.sort(aspect, &mut facets);
            (
                a,
                stage.laid(Group::new(b.to_vec()), lit(LIGHT_EDGE_ON, facets))?,
            )
        }
        Sheet::PeelOff => {
            let curl = peel(aspect, u);
            let mut facets = stage.facets(&steps(48), &steps(27), |s, t| curl.spot(aspect, s, t));
            curl.sort(aspect, &mut facets);
            (
                b,
                stage.laid(Group::new(a.to_vec()), lit(LIGHT_DRAWN_OFF, facets))?,
            )
        }
        Sheet::PageCurlSingle => {
            let facets = stage.facets(&steps(SLIDING), &steps(2), slide_off(aspect, u));
            (
                b,
                stage.laid(Group::new(a.to_vec()), lit(LIGHT_DRAWN_OFF, facets))?,
            )
        }
        Sheet::Airplane => {
            let cells = airplane_cells(&stage, u);
            (b, stage.laid(Group::new(a.to_vec()), cells)?)
        }
        Sheet::Curtains => {
            let (across, down) = CURTAIN_STEPS;
            let mut cells = Vec::new();
            for right in [false, true] {
                let from = if right { 0.5 } else { 0.0 };
                let across: Vec<f64> = steps(across).iter().map(|s| from + s / 2.0).collect();
                let facets = stage.facets(&across, &steps(down), curtain(aspect, right, u));
                cells.extend(facets.iter().map(|f| f.cell(curtain_light(right, u, f))));
            }
            (b, stage.laid(Group::new(a.to_vec()), cells)?)
        }
        Sheet::Prestige => {
            let (across, down) = PULLED_STEPS;
            let facets = stage.facets(&steps(across), &steps(down), pulled(aspect, u));
            let cells = facets.iter().map(|f| f.cell(pulled_light(u))).collect();
            (b, stage.laid(Group::new(a.to_vec()), cells)?)
        }
        Sheet::Wind => {
            let (across, down) = BLOWN_STEPS;
            let facets = stage.facets(&steps(across), &steps(down), blown(aspect, u));
            let cells = facets.iter().map(|f| f.cell(blown_light(u))).collect();
            (b, stage.laid(Group::new(a.to_vec()), cells)?)
        }
        Sheet::Crush => {
            let (across, down) = CRUMPLE_STEPS;
            let facets = stage.facets(&steps(across), &steps(down), crumpled(aspect, u));
            let cells = facets
                .iter()
                .map(|f| f.cell(crumpled_light(u, f)))
                .collect();
            (b, stage.laid(Group::new(a.to_vec()), cells)?)
        }
        Sheet::Fracture => {
            let cells = broken(&stage, u);
            (b, stage.laid(Group::new(a.to_vec()), cells)?)
        }
        Sheet::Origami => {
            let cells = bird(&stage, u);
            (b, stage.laid(Group::new(a.to_vec()), cells)?)
        }
        Sheet::PageCurlDouble => return page(&stage, a, b, u),
    };
    let mut out = vec![Item::Group(Group::new(under.to_vec()))];
    out.extend(sheet);
    Ok(out)
}

/// The toppling sheet: it stands on its lower edge and falls as a rod pushed from upright does, slowly at
/// first and ever faster by [`TOPPLE_PACE`], until it hangs below at [`TOPPLE_WHEN`] of the length. Its
/// left side goes before its right one by [`TOPPLE_LAG`].
const TOPPLE_PACE: f64 = 6.04;
const TOPPLE_WHEN: f64 = 0.996;
const TOPPLE_LAG: f64 = 0.054;

fn topple(aspect: f64, u: f64) -> impl Fn(f64, f64) -> Spot {
    move |s, t| {
        let when = TOPPLE_WHEN + TOPPLE_LAG * (s - 0.5);
        // Upright and at rest at the start: the second term takes away what the first has there.
        let fallen = libm::exp(TOPPLE_PACE * (u - when)) - libm::exp(-TOPPLE_PACE * (u + when));
        let angle = (4.0 * libm::atan(fallen)).min(PI);
        let (sin, cos) = libm::sincos(angle);
        let up = 1.0 - t;
        Spot {
            on: (s, t),
            at: Point3::new((s - 0.5) * aspect, 0.5 - up * cos, -up * sin),
        }
    }
}

#[cfg(test)]
mod tests;
