//! The vortex (`p14:vortex`), by the rule measured in PowerPoint 16.114's movie
//! (`docs/design/playback.md`, 「조각으로 나누는 전환」; `testing/powerpoint-probes/transition-geometry`).
//!
//! The slide is cut into small cells. Each cell of the outgoing slide turns half a turn about an
//! upright line in the slide's plane, away before the viewer or behind the slide, and shows until
//! it stands on edge. The line stands anywhere from a slide's width left of the slide's middle to a
//! width right of it. The cells start one after another across the slide, each put off by chance,
//! in the light and before the camera of the checker (`crate::flip`). The incoming slide's cells
//! run the same way backwards, about the same lines and turning on in the same sense, so that the
//! side that went first comes last.

use std::f64::consts::{FRAC_PI_2, PI};

use typecore_draw::{Affine, Clip, EdgeMode, FillRule, Group, Item, Path, Rect, Warp, WarpCell};

use crate::error::PlaybackError;
use crate::flip::{Draws, camera, darkening, progress, unkeyed};
use crate::layers::black;
use crate::solid::{Point3, face};
use crate::transition::Toward;

/// The cells across and down the slide.
const CELLS: (u32, u32) = (128, 100);
/// How fast a board turns, in radians a unit of the cells' progress.
const SPEED: f64 = 1.0;
/// The most a board's start is put off by its draw.
const CHANCE: f64 = 0.25;

/// The vortex at progress `u`, running `towards` a side: black, then the cells that show, the
/// farthest first. Measured towards the right; up and down the lines lie level, each at the place
/// of the cell's second draw.
pub(crate) fn vortex(
    a: Group,
    b: Group,
    bounds: Rect,
    towards: Toward,
    u: f64,
) -> Result<Vec<Item>, PlaybackError> {
    let camera = camera(bounds);
    let level = matches!(towards, Toward::Up | Toward::Down);
    let mirrored = matches!(towards, Toward::Left | Toward::Up);
    let (gone, left_to_come) = (
        progress(u, PI, SPEED, CHANCE),
        progress(1.0 - u, PI, SPEED, CHANCE),
    );
    let (columns, rows) = CELLS;
    let (w, h) = (
        bounds.width / f64::from(columns),
        bounds.height / f64::from(rows),
    );
    let mut cells: Vec<(f64, Vec<WarpCell>)> = Vec::new();
    // Three draws go to each cell, row by row from the bottom row, left to right.
    let mut draws = Draws::afresh();
    for row in (0..rows).rev() {
        for column in 0..columns {
            let [aside, above, late] = [draws.next(), draws.next(), draws.next()];
            let share = if level {
                (f64::from(row) + 0.5) / f64::from(rows)
            } else {
                (f64::from(column) + 0.5) / f64::from(columns)
            };
            let share = if mirrored { 1.0 - share } else { share };
            let delay = share + CHANCE * late;
            let line = Point3::new(
                camera.centre.x + bounds.width * (2.0 * aside - 1.0),
                camera.centre.y + bounds.height * (2.0 * above - 1.0),
                0.0,
            );
            let cell = Rect::new(
                bounds.x + f64::from(column) * w,
                bounds.y + f64::from(row) * h,
                w,
                h,
            );
            // The incoming slide's cell turns on into its place, so it leans the other way.
            for (shift, p, sense) in [(0.0, gone, -1.0), (bounds.width, left_to_come, 1.0)] {
                let turned = (SPEED * (p - delay)).clamp(0.0, PI);
                if turned >= FRAC_PI_2 {
                    continue;
                }
                let corners = [
                    (cell.x, cell.y),
                    (cell.right(), cell.y),
                    (cell.right(), cell.bottom()),
                    (cell.x, cell.bottom()),
                ]
                .map(|(x, y)| {
                    Point3::new(x, y, 0.0).turned(level, line, sense * turned.to_degrees())
                });
                if camera.sees_front(&corners) {
                    let source = Rect::new(cell.x + shift, cell.y, w, h);
                    let depth = corners.iter().map(|q| q.z).sum::<f64>();
                    let shade = darkening(turned);
                    cells.push((depth, face(&camera, source, corners, (1, 1), shade)));
                }
            }
        }
    }
    cells.sort_by(|x, y| x.0.total_cmp(&y.0));
    let cells = cells.into_iter().flat_map(|(_, cells)| cells).collect();
    let (slides, area) = abreast(a, b, bounds)?;
    Ok(vec![
        black(bounds)?,
        Item::Warp(Warp::new(slides, area, cells)?),
    ])
}

/// The slide `a` with `b` to its right in one drawing, each cut at its edges, and the area of both:
/// cells of the two slides in any order of depth are laid from it in one pass.
fn abreast(a: Group, b: Group, bounds: Rect) -> Result<(Group, Rect), PlaybackError> {
    let cut = |slide: Group, aside: f64| -> Result<Item, PlaybackError> {
        // A slide in cells names its elements to nobody: its copy carries no keys.
        let mut whole = Group::new(vec![Item::Group(unkeyed(slide))]);
        whole.clip = Some(Clip {
            path: Path::rect(bounds)?,
            rule: FillRule::NonZero,
            edges: EdgeMode::Crisp,
        });
        whole.transform = Affine::translate(aside, 0.0);
        Ok(Item::Group(whole))
    };
    let both = Group::new(vec![cut(a, 0.0)?, cut(b, bounds.width)?]);
    let area = Rect::new(bounds.x, bounds.y, 2.0 * bounds.width, bounds.height);
    Ok((both, area))
}
