//! Connectors a layout placed, routed between the connection sites they attach to.
//!
//! A connector attached at both ends (`a:stCxn`, `a:endCxn`) to shapes of its part and
//! placed by a layout has no box of its own to keep: its box is the one that joins its two
//! sites, as PowerPoint writes it when a shape at either end moves. A straight connector
//! spans the two sites, flipped toward the end. A bent or curved one leaves its start
//! across its box: one whose start site faces up or down is written turned a quarter turn,
//! its box's width the vertical run, so its first segment runs vertically.

use typecore_model::geometry;
use typecore_model::schema::a;
use typecore_ooxml::value::Angle;
use typeslides_model::schema::p;

use super::tree::{entry_at, entry_at_mut};
use super::write::{extent, point};

/// A site on the slide: where it is and the direction it faces, in 60,000ths of a degree.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Site {
    pub x: f64,
    pub y: f64,
    pub angle: f64,
}

/// A quarter turn in 60,000ths of a degree.
const QUARTER: f64 = 5_400_000.0;
const FULL: f64 = 21_600_000.0;

/// Routes each connector at `locations` in `tree` between its sites, where both ends
/// attach to shapes the tree holds.
pub(super) fn route(tree: &mut p::GroupShape, locations: &[Vec<usize>]) {
    for location in locations {
        let Some(p::GroupShapeChoiceChoice::CxnSp(c)) = entry_at(tree, location) else {
            continue;
        };
        let Some(ends) = c
            .nv_cxn_sp_pr
            .as_deref()
            .and_then(|nv| nv.c_nv_cxn_sp_pr.as_deref())
        else {
            continue;
        };
        let (Some(start), Some(end)) = (ends.st_cxn.as_deref(), ends.end_cxn.as_deref()) else {
            continue;
        };
        let (Some(start), Some(end)) = (site(tree, start), site(tree, end)) else {
            continue;
        };
        let preset = c
            .sp_pr
            .as_deref()
            .and_then(|s| match s.choice.as_ref()? {
                a::ShapePropertiesChoiceChoice::PrstGeom(g) => g.prst.clone(),
                _ => None,
            })
            .map(|p| format!("{p:?}"))
            .unwrap_or_default();
        let xfrm = between(start, end, turns(&preset));
        if let Some(p::GroupShapeChoiceChoice::CxnSp(c)) = entry_at_mut(tree, location) {
            c.sp_pr.get_or_insert_with(Box::default).xfrm = Some(Box::new(xfrm));
        }
    }
}

/// Whether a connector of this geometry leaves its start across its box, and so is
/// turned when its start site faces up or down.
fn turns(preset: &str) -> bool {
    let lower = preset.to_ascii_lowercase();
    lower.contains("bent") || lower.contains("curved")
}

/// The box that joins `start` to `end`.
pub(super) fn between(start: Site, end: Site, turning: bool) -> a::Transform2D {
    let dx = end.x - start.x;
    let dy = end.y - start.y;
    let facing = start.angle.rem_euclid(FULL / 2.0);
    let vertical = turning && (facing - QUARTER).abs() < 1.0;
    let (cx, cy) = ((start.x + end.x) / 2.0, (start.y + end.y) / 2.0);
    let (w, h, flip_h, flip_v, rot) = if vertical {
        // Turned a quarter turn, the box's own x runs down the slide: its width is the
        // vertical run, its height the horizontal one, and the flips pick the quadrant.
        let (flip_h, flip_v) = match (dx > 0.0, dy > 0.0) {
            (false, true) => (false, false),
            (false, false) => (true, false),
            (true, true) => (false, true),
            (true, false) => (true, true),
        };
        (
            dy.abs(),
            dx.abs(),
            flip_h,
            flip_v,
            Some(Angle(QUARTER as i64)),
        )
    } else {
        (dx.abs(), dy.abs(), dx < 0.0, dy < 0.0, None)
    };
    let x = (cx - w / 2.0).round_ties_even() as i64;
    let y = (cy - h / 2.0).round_ties_even() as i64;
    a::Transform2D {
        rot,
        flip_h: flip_h.then_some(true),
        flip_v: flip_v.then_some(true),
        off: Some(point(x, y)),
        ext: Some(extent(
            w.round_ties_even() as i64,
            h.round_ties_even() as i64,
        )),
        ..a::Transform2D::default()
    }
}

/// The site a connection names, on the slide.
fn site(tree: &p::GroupShape, connection: &a::Connection) -> Option<Site> {
    let id = connection.id?;
    let idx = usize::try_from(connection.idx?).ok()?;
    let sp_pr = shape_properties(tree, id)?;
    let xfrm = sp_pr.xfrm.as_deref()?;
    let off = xfrm.off.as_deref()?;
    let ext = xfrm.ext.as_deref()?;
    let (x0, y0) = (
        off.x.map_or(0, |v| v.0) as f64,
        off.y.map_or(0, |v| v.0) as f64,
    );
    let (w, h) = (
        ext.cx.map_or(0, |v| v.0) as f64,
        ext.cy.map_or(0, |v| v.0) as f64,
    );
    let (definition, adjust) = geometry::of_shape(sp_pr)
        .or_else(|| geometry::preset("rect").map(|d| (d, Default::default())))?;
    let local = *definition.connection_sites(w, h, &adjust).get(idx)?;
    Some(placed(
        local,
        (x0, y0, w, h),
        xfrm.flip_h.unwrap_or(false),
        xfrm.flip_v.unwrap_or(false),
        xfrm.rot.map_or(0.0, |r| r.0 as f64),
    ))
}

/// A site of a box's own geometry, on the slide: flipped in the box, then turned about
/// its centre by `rot`.
pub(super) fn placed(
    site: geometry::ConnectionSite,
    (x0, y0, w, h): (f64, f64, f64, f64),
    flip_h: bool,
    flip_v: bool,
    rot: f64,
) -> Site {
    let mut x = if flip_h { w - site.x } else { site.x };
    let mut y = if flip_v { h - site.y } else { site.y };
    let mut angle = site.angle;
    if flip_h {
        angle = FULL / 2.0 - angle;
    }
    if flip_v {
        angle = -angle;
    }
    if rot != 0.0 {
        let (sin, cos) = turn(rot);
        let (rx, ry) = (x - w / 2.0, y - h / 2.0);
        x = w / 2.0 + rx * cos - ry * sin;
        y = h / 2.0 + rx * sin + ry * cos;
        angle += rot;
    }
    Site {
        x: x0 + x,
        y: y0 + y,
        angle: angle.rem_euclid(FULL),
    }
}

/// The sine and cosine of an angle in 60,000ths of a degree, exact at quarter turns.
fn turn(rot: f64) -> (f64, f64) {
    let r = rot.rem_euclid(FULL);
    if r % QUARTER == 0.0 {
        return match (r / QUARTER) as i64 {
            0 => (0.0, 1.0),
            1 => (1.0, 0.0),
            2 => (0.0, -1.0),
            _ => (-1.0, 0.0),
        };
    }
    let radians = r / FULL * 2.0 * std::f64::consts::PI;
    (libm::sin(radians), libm::cos(radians))
}

/// The shape properties of the shape, picture or connector with drawing id `id`.
fn shape_properties(tree: &p::GroupShape, id: i64) -> Option<&a::ShapeProperties> {
    for entry in &tree.choice {
        let found = match entry {
            p::GroupShapeChoiceChoice::Sp(s) => s
                .nv_sp_pr
                .as_deref()
                .and_then(|nv| nv.c_nv_pr.as_deref())
                .filter(|c| c.id == Some(id))
                .and(s.sp_pr.as_deref()),
            p::GroupShapeChoiceChoice::Pic(s) => s
                .nv_pic_pr
                .as_deref()
                .and_then(|nv| nv.c_nv_pr.as_deref())
                .filter(|c| c.id == Some(id))
                .and(s.sp_pr.as_deref()),
            p::GroupShapeChoiceChoice::GrpSp(g) => shape_properties(g, id),
            _ => None,
        };
        if found.is_some() {
            return found;
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: f64, y: f64, angle: f64) -> Site {
        Site { x, y, angle }
    }

    /// Where a box's path starts and ends on the slide: its own corners (0, 0) and
    /// (w, h), flipped in the box and turned about its centre.
    fn ends(x: &a::Transform2D) -> ((f64, f64), (f64, f64)) {
        let off = x.off.as_deref().unwrap();
        let ext = x.ext.as_deref().unwrap();
        let (x0, y0) = (off.x.unwrap().0 as f64, off.y.unwrap().0 as f64);
        let (w, h) = (ext.cx.unwrap().0 as f64, ext.cy.unwrap().0 as f64);
        let corner = |px: f64, py: f64| {
            let s = placed(
                geometry::ConnectionSite {
                    x: px,
                    y: py,
                    angle: 0.0,
                },
                (x0, y0, w, h),
                x.flip_h == Some(true),
                x.flip_v == Some(true),
                x.rot.map_or(0.0, |r| r.0 as f64),
            );
            (s.x, s.y)
        };
        (corner(0.0, 0.0), corner(w, h))
    }

    #[test]
    fn a_routed_box_starts_and_ends_on_the_sites_in_every_quadrant() {
        for turning in [false, true] {
            for (dx, dy) in [
                (300.0, 200.0),
                (-300.0, 200.0),
                (300.0, -200.0),
                (-300.0, -200.0),
            ] {
                for angle in [0.0, QUARTER, 2.0 * QUARTER, 3.0 * QUARTER] {
                    let start = at(1000.0, 1000.0, angle);
                    let end = at(1000.0 + dx, 1000.0 + dy, 0.0);
                    let x = between(start, end, turning);
                    let (a, b) = ends(&x);
                    assert_eq!(a, (1000.0, 1000.0), "{turning} {dx} {dy} {angle}: {x:?}");
                    assert_eq!(b, (1000.0 + dx, 1000.0 + dy), "{turning} {dx} {dy} {angle}");
                    let vertical = turning && (angle == QUARTER || angle == 3.0 * QUARTER);
                    assert_eq!(x.rot.is_some(), vertical, "{turning} {angle}");
                }
            }
        }
    }

    #[test]
    fn a_site_turns_and_flips_with_its_box() {
        let bottom = geometry::ConnectionSite {
            x: 50.0,
            y: 100.0,
            angle: QUARTER,
        };
        let s = placed(bottom, (0.0, 0.0, 100.0, 100.0), false, true, 0.0);
        assert_eq!((s.x, s.y, s.angle), (50.0, 0.0, 3.0 * QUARTER));
        let s = placed(bottom, (10.0, 20.0, 100.0, 100.0), false, false, QUARTER);
        assert_eq!((s.x, s.y, s.angle), (10.0, 70.0, 2.0 * QUARTER));
    }
}
