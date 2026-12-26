//! Flat faces in three dimensions seen through a camera: the step the three-dimensional
//! transitions take to lay a slide, or a part of it, onto a turned or moved plane
//! (`docs/design/playback.md`, 「3차원 전환」).
//!
//! A face is a rectangle of a source picture placed in space by its four corners. It is cut
//! into a grid, each grid cell into two triangles, and each triangle's corners projected by
//! the camera: the [`WarpCell`]s of a [`typecore_draw::Warp`] that draws the picture once
//! and lays it down cell by cell. A finer grid follows the perspective more closely.

use typecore_draw::{Point, Rect, WarpCell};

/// A point in space, in slide px: `x` right, `y` down, `z` towards the viewer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Point3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Point3 {
    pub(crate) const fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }

    fn lerp(self, other: Self, t: f64) -> Self {
        Self::new(
            self.x + (other.x - self.x) * t,
            self.y + (other.y - self.y) * t,
            self.z + (other.z - self.z) * t,
        )
    }

    pub(crate) fn minus(self, other: Self) -> Self {
        Self::new(self.x - other.x, self.y - other.y, self.z - other.z)
    }

    pub(crate) fn plus(self, other: Self) -> Self {
        Self::new(self.x + other.x, self.y + other.y, self.z + other.z)
    }

    pub(crate) fn times(self, k: f64) -> Self {
        Self::new(self.x * k, self.y * k, self.z * k)
    }

    /// Its distance from the origin.
    pub(crate) fn length(self) -> f64 {
        libm::sqrt(self.dot(self))
    }

    fn dot(self, other: Self) -> f64 {
        self.x * other.x + self.y * other.y + self.z * other.z
    }

    pub(crate) fn cross(self, other: Self) -> Self {
        Self::new(
            self.y * other.z - self.z * other.y,
            self.z * other.x - self.x * other.z,
            self.x * other.y - self.y * other.x,
        )
    }

    /// This point turned about the line through the origin along `turn`, by the length of `turn` in
    /// radians, from x towards y about the z axis.
    pub(crate) fn turned_by(self, turn: Self) -> Self {
        let angle = turn.length();
        if angle < 1e-12 {
            return self;
        }
        let axis = turn.times(1.0 / angle);
        let (s, c) = libm::sincos(angle);
        self.times(c)
            .plus(axis.cross(self).times(s))
            .plus(axis.times(axis.dot(self) * (1.0 - c)))
    }

    /// This point turned by `degrees` about the line through `centre` along x (positive turns
    /// the top away from the viewer).
    pub(crate) fn turned_about_x(self, centre: Self, degrees: f64) -> Self {
        let (s, c) = libm::sincos(degrees.to_radians());
        let (y, z) = (self.y - centre.y, self.z - centre.z);
        Self::new(self.x, centre.y + y * c - z * s, centre.z + y * s + z * c)
    }

    /// This point turned by `degrees` about the line through `centre` along y (positive turns
    /// the right side towards the viewer).
    pub(crate) fn turned_about_y(self, centre: Self, degrees: f64) -> Self {
        let (s, c) = libm::sincos(degrees.to_radians());
        let (x, z) = (self.x - centre.x, self.z - centre.z);
        Self::new(centre.x + x * c - z * s, self.y, centre.z + x * s + z * c)
    }

    /// This point turned about the line through `centre` along x (`level`) or along y.
    pub(crate) fn turned(self, level: bool, centre: Self, degrees: f64) -> Self {
        if level {
            self.turned_about_x(centre, degrees)
        } else {
            self.turned_about_y(centre, degrees)
        }
    }
}

/// A pinhole camera looking at the slide from in front of its centre.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Camera {
    /// The point the camera looks at: the slide's centre, in px.
    pub centre: Point,
    /// How far in front of the slide's plane the camera stands, in px.
    pub distance: f64,
}

impl Camera {
    /// Where `p` lands on the slide's plane; `None` behind or at the camera.
    pub(crate) fn project(&self, p: Point3) -> Option<Point> {
        let depth = self.distance - p.z;
        if depth <= 1e-6 {
            return None;
        }
        let k = self.distance / depth;
        Some(Point::new(
            self.centre.x + (p.x - self.centre.x) * k,
            self.centre.y + (p.y - self.centre.y) * k,
        ))
    }

    /// Whether the face whose corners run `corners` (top left, top right, bottom right,
    /// bottom left on the source) shows its front to the camera.
    pub(crate) fn sees_front(&self, corners: &[Point3; 4]) -> bool {
        let normal = corners[1]
            .minus(corners[0])
            .cross(corners[3].minus(corners[0]));
        let eye = Point3::new(self.centre.x, self.centre.y, self.distance);
        let to_eye = eye.minus(corners[0]);
        // Across then down a face in the slide's plane gives a normal towards the viewer.
        normal.x * to_eye.x + normal.y * to_eye.y + normal.z * to_eye.z > 0.0
    }
}

/// The cells laying `source` (a rectangle of the source picture) onto the face whose corners
/// are `corners` (top left, top right, bottom right, bottom left), cut `across` by `down`, each
/// cell darkened by `shade`. A grid point the camera cannot see leaves its cells out.
pub(crate) fn face(
    camera: &Camera,
    source: Rect,
    corners: [Point3; 4],
    (across, down): (u32, u32),
    shade: f64,
) -> Vec<WarpCell> {
    let (across, down) = (across.max(1), down.max(1));
    let at = |i: u32, j: u32| {
        let (s, t) = (
            f64::from(i) / f64::from(across),
            f64::from(j) / f64::from(down),
        );
        let top = corners[0].lerp(corners[1], s);
        let bottom = corners[3].lerp(corners[2], s);
        let p = top.lerp(bottom, t);
        let q = Point::new(source.x + s * source.width, source.y + t * source.height);
        (q, camera.project(p))
    };
    let mut cells = Vec::with_capacity((2 * across * down) as usize);
    for j in 0..down {
        for i in 0..across {
            let (a, b, c, d) = (at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1));
            let (Some(pa), Some(pb), Some(pc), Some(pd)) = (a.1, b.1, c.1, d.1) else {
                continue;
            };
            cells.push(WarpCell {
                from: [a.0, b.0, c.0],
                to: [pa, pb, pc],
                shade,
            });
            cells.push(WarpCell {
                from: [a.0, c.0, d.0],
                to: [pa, pc, pd],
                shade,
            });
        }
    }
    cells
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_face_in_the_slides_plane_lands_where_it_stands() {
        let camera = Camera {
            centre: Point::new(480.0, 270.0),
            distance: 2000.0,
        };
        let r = Rect::new(100.0, 50.0, 200.0, 100.0);
        let corners = [
            Point3::new(100.0, 50.0, 0.0),
            Point3::new(300.0, 50.0, 0.0),
            Point3::new(300.0, 150.0, 0.0),
            Point3::new(100.0, 150.0, 0.0),
        ];
        assert!(camera.sees_front(&corners));
        let cells = face(&camera, r, corners, (2, 2), 0.0);
        assert_eq!(cells.len(), 8);
        for cell in &cells {
            assert_eq!(cell.from, cell.to);
        }
        // Turned half a turn about its middle line, the face shows its back.
        let middle = Point3::new(200.0, 100.0, 0.0);
        let turned = corners.map(|p| p.turned_about_x(middle, 180.0));
        assert!(!camera.sees_front(&turned));
        // Nearer the camera, it draws larger.
        let near = corners.map(|p| Point3::new(p.x, p.y, 500.0));
        let big = face(&camera, r, near, (1, 1), 0.0);
        let w = big[0].to[1].x - big[0].to[0].x;
        assert!(w > 200.0, "{w}");
    }
}
