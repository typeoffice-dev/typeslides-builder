//! What a word or a letter of a text draws and where it stands on the slide, for the morph that moves
//! it (`units`).

use typecore_draw::{Affine, FaceId, Fill, Item, Point};

use super::parts::plain;

/// How far apart, in px, a glyph of two drawings of a word may stand for one of them to be drawn alone.
const SAME_PLACE: f64 = 0.25;

/// Where a unit stands on the slide.
#[derive(Clone, Copy, Debug)]
pub(super) struct Stand {
    /// Where its first glyph stands on the baseline.
    pub(super) origin: Point,
    /// The turn of its baseline, in degrees clockwise.
    pub(super) turn: f64,
    /// How far its glyphs go along the baseline.
    pub(super) width: f64,
    /// The size of its first glyph.
    pub(super) size: f64,
}

impl Stand {
    /// How far `p` stands from the first glyph along the baseline and across it.
    fn of(&self, p: Point) -> (f64, f64) {
        let (sin, cos) = libm::sincos(self.turn.to_radians());
        let (x, y) = (p.x - self.origin.x, p.y - self.origin.y);
        (x * cos + y * sin, y * cos - x * sin)
    }
}

/// What the glyphs of a unit draw, whatever its size and its place.
#[derive(Clone, Debug)]
pub(super) struct Look {
    /// The face and the fill of each run.
    runs: Vec<(FaceId, Option<Fill>)>,
    /// Each glyph with where it stands from the first along the baseline and across it, in sizes.
    glyphs: Vec<(u16, f64, f64)>,
}

impl Look {
    /// Whether the two draw the same glyphs in the same places in a unit of `size` px, each in its own
    /// colours.
    pub(super) fn shaped_as(&self, other: &Self, size: f64) -> bool {
        let near = |a: f64, b: f64| (a - b).abs() * size < SAME_PLACE;
        self.runs
            .iter()
            .map(|r| r.0)
            .eq(other.runs.iter().map(|r| r.0))
            && self.glyphs.len() == other.glyphs.len()
            && self
                .glyphs
                .iter()
                .zip(&other.glyphs)
                .all(|(a, b)| a.0 == b.0 && near(a.1, b.1) && near(a.2, b.2))
    }

    /// Whether the two paint their glyphs in the same colours.
    pub(super) fn painted_as(&self, other: &Self) -> bool {
        self.runs
            .iter()
            .map(|r| &r.1)
            .eq(other.runs.iter().map(|r| &r.1))
    }
}

/// What the glyph runs of a unit draw.
#[derive(Default)]
pub(super) struct Drawn {
    pub(super) text: String,
    first: Option<Stand>,
    /// The ends of its glyphs on the slide, white space left out.
    ends: Vec<Point>,
    runs: Vec<(FaceId, Option<Fill>)>,
    /// Its glyphs and where they stand on the slide.
    glyphs: Vec<(u16, Point)>,
    /// Whether it draws something besides glyphs in one fill.
    more: bool,
}

impl Drawn {
    pub(super) fn read(&mut self, items: &[Item], at: Affine) {
        for item in items {
            match item {
                Item::Glyphs(run) => {
                    self.text.push_str(run.text());
                    let o = run.origin();
                    self.runs.push((run.face(), run.fill.clone()));
                    self.glyphs.extend(
                        run.glyphs()
                            .iter()
                            .map(|g| (g.id, at.apply(Point::new(o.x + g.x, o.y + g.y)))),
                    );
                    self.more |=
                        run.stroke.is_some() || run.glyphs().iter().any(|g| g.rotate != 0.0);
                    if self.first.is_none()
                        && let Some(g) = run.glyphs().first()
                    {
                        let (origin, along) = (
                            at.apply(Point::new(o.x + g.x, o.y + g.y)),
                            at.apply(Point::new(o.x + g.x + 1.0, o.y + g.y)),
                        );
                        let (dx, dy) = (along.x - origin.x, along.y - origin.y);
                        self.first = Some(Stand {
                            origin,
                            turn: libm::atan2(dy, dx).to_degrees(),
                            width: 0.0,
                            size: run.size() * libm::hypot(dx, dy),
                        });
                    }
                    if !run.text().trim().is_empty() {
                        self.ends.extend(
                            run.glyphs()
                                .iter()
                                .map(|g| at.apply(Point::new(o.x + g.x + g.advance, o.y + g.y))),
                        );
                    }
                }
                Item::Group(g) => {
                    self.more |= !plain(g);
                    self.read(&g.items, at.then(g.transform));
                }
                Item::Path(_) | Item::Picture(_) | Item::Warp(_) => self.more = true,
            }
        }
    }

    pub(super) fn stand(&self) -> Option<Stand> {
        let first = self.first?;
        let along = |p: &Point| first.of(*p).0;
        Some(Stand {
            width: self.ends.iter().map(along).fold(0.0, f64::max),
            ..first
        })
    }

    pub(super) fn look(self, stand: Stand) -> Option<Look> {
        (!self.more).then(|| Look {
            runs: self.runs,
            glyphs: self
                .glyphs
                .into_iter()
                .map(|(id, p)| {
                    let (along, across) = stand.of(p);
                    (id, share(along, stand.size), share(across, stand.size))
                })
                .collect(),
        })
    }
}

/// `length` in lengths of `whole`; 1 for a `whole` without any.
pub(super) fn share(length: f64, whole: f64) -> f64 {
    if whole > 0.0 { length / whole } else { 1.0 }
}
