//! Frames on the slide: rectangles in EMU, and a group's mapping of its children's
//! coordinates onto the slide.

use typecore_model::schema::a;

/// A rectangle on the slide, in EMU.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Rect {
    pub x: i64,
    pub y: i64,
    pub w: i64,
    pub h: i64,
}

impl Rect {
    pub fn right(self) -> i64 {
        self.x + self.w
    }

    pub fn bottom(self) -> i64 {
        self.y + self.h
    }

    /// The width and height two rectangles share; `None` when they share no area.
    pub fn overlap(self, other: Rect) -> Option<(i64, i64)> {
        let w = self.right().min(other.right()) - self.x.max(other.x);
        let h = self.bottom().min(other.bottom()) - self.y.max(other.y);
        (w > 0 && h > 0).then_some((w, h))
    }

    pub fn contains(self, other: Rect) -> bool {
        self.x <= other.x
            && self.y <= other.y
            && self.right() >= other.right()
            && self.bottom() >= other.bottom()
    }
}

/// A group's mapping of its children's coordinates onto the slide.
#[derive(Debug, Clone, Copy)]
pub(super) struct Mapping {
    scale_x: f64,
    scale_y: f64,
    shift_x: f64,
    shift_y: f64,
}

impl Mapping {
    pub(super) const IDENTITY: Mapping = Mapping {
        scale_x: 1.0,
        scale_y: 1.0,
        shift_x: 0.0,
        shift_y: 0.0,
    };

    pub(super) fn rect(self, x: i64, y: i64, w: i64, h: i64) -> Rect {
        let fx = |v: i64| (v as f64 * self.scale_x + self.shift_x).round_ties_even() as i64;
        let fy = |v: i64| (v as f64 * self.scale_y + self.shift_y).round_ties_even() as i64;
        let (x0, y0) = (fx(x), fy(y));
        Rect {
            x: x0,
            y: y0,
            w: fx(x + w) - x0,
            h: fy(y + h) - y0,
        }
    }

    /// The mapping inside a group whose frame is `(off, ext)` and child frame `(ch_off,
    /// ch_ext)`.
    pub(super) fn inside(self, g: &a::GroupTransform2D) -> Mapping {
        let num = |v: Option<i64>| v.unwrap_or(0) as f64;
        let off = g.off.as_deref();
        let ext = g.ext.as_deref();
        let ch_off = g.ch_off.as_deref();
        let ch_ext = g.ch_ext.as_deref();
        let (ox, oy) = (
            num(off.and_then(|o| o.x).map(|v| v.0)),
            num(off.and_then(|o| o.y).map(|v| v.0)),
        );
        let (ew, eh) = (
            num(ext.and_then(|e| e.cx).map(|v| v.0)),
            num(ext.and_then(|e| e.cy).map(|v| v.0)),
        );
        let (cx, cy) = (
            num(ch_off.and_then(|o| o.x).map(|v| v.0)),
            num(ch_off.and_then(|o| o.y).map(|v| v.0)),
        );
        let (cw, ch) = (
            num(ch_ext.and_then(|e| e.cx).map(|v| v.0)),
            num(ch_ext.and_then(|e| e.cy).map(|v| v.0)),
        );
        let sx = if cw > 0.0 { ew / cw } else { 1.0 };
        let sy = if ch > 0.0 { eh / ch } else { 1.0 };
        // child -> group: ox + (v - cx) * sx; then the outer mapping.
        Mapping {
            scale_x: self.scale_x * sx,
            scale_y: self.scale_y * sy,
            shift_x: self.scale_x * (ox - cx * sx) + self.shift_x,
            shift_y: self.scale_y * (oy - cy * sy) + self.shift_y,
        }
    }
}

pub(super) fn xfrm_rect(x: &a::Transform2D) -> Option<(i64, i64, i64, i64)> {
    let off = x.off.as_deref()?;
    let ext = x.ext.as_deref()?;
    Some((off.x?.0, off.y?.0, ext.cx?.0, ext.cy?.0))
}
