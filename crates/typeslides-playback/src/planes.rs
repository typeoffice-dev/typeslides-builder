//! The transitions that lay the two slides on planes before a camera (`docs/design/playback.md`,
//! 「면에 놓는 전환」), as PowerPoint 16.114's movies show them: each plane's place, turn and
//! opacity is a closed form of the progress `u`, or for the flip, the switch and the ferris a course read
//! from the movies (`crate::cards`).
//!
//! Lengths are in slide widths and heights, the camera [`EYE`] slide heights before the slide.
//! A transition of whole slides stands on black; one of their content (window, flythrough,
//! conveyor, pan, reveal, ferris, a prism of content) cross-fades the backgrounds behind it on a half
//! cosine. A slide's background is the run of items before its first keyed group: what
//! `typeslides-render` draws for `p:bg`.

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{
    Affine, Fill, FillRule, GradientStop, Group, Item, LinearGradient, Paint, Path, PathItem,
    Point, Rect, Spread, Stops,
};
use typecore_render::merge::prefixed;

use crate::cards::{self, Pose};
use crate::error::PlaybackError;
use crate::flip::darkening;
use crate::layers::{Parts, Plane, black, darkened, flat, laid, layer, mirrored, scaled_about};
use crate::masks::{cosine, cosine_stops, mask_along, span};
use crate::morph;
use crate::solid::{Camera, Point3};
use crate::transition::Toward;

/// How far before the slide the camera stands, in slide heights.
const EYE: f64 = 1.5;
/// How far the content flies to the viewer or from behind the slide, in slide heights.
const FLIGHT: f64 = 1.8;
/// How many cells across and down a leaning plane is cut into: the picture inside a cell is laid
/// down without perspective, which at this size is under half a pixel of a 1080 line picture.
const CELLS: (u32, u32) = (24, 12);
/// The turn between two neighbouring faces of the prism, which has five.
const FACE_TURN: f64 = 72.0;
/// The belt's and the gallery's lean, in degrees, the share of the length it takes to lean and
/// the distance between the slides, in slide widths.
const LEAN: f64 = 15.0;
const LEANING: f64 = 0.32;
const PITCH: f64 = 1.1;
/// The space between a slide of the gallery and its reflection, in slide heights.
const FLOOR: f64 = 0.01;

/// The share of its length a flight takes to its place when it bounces there, how far the bounce
/// first goes past it (a share of the way, before it dies away) and how fast that dies away.
const LANDING: f64 = 0.79;
const BOUNCE: f64 = 0.034;
const DYING: f64 = 0.8;
/// The prism seen from inside: how far its axis stands before the slide, in widths of a face (of
/// heights for one that turns up or down), and how far it is pushed back half way, a share of
/// the face's width for one that turns to a side and for one that turns up or down.
const INSIDE_AXIS: f64 = 0.735;
const INSIDE_PUSH: (f64, f64) = (0.522, 0.386);

/// The reveal: how long a point of a slide takes to fade, how much later the far side starts, and
/// how far aside and towards the camera a slide goes over the whole length, in slide heights.
const FADING: f64 = 0.4;
const FADING_ACROSS: f64 = 0.1;
/// The same of the reveal through black, whose fades end past the middle, where the slides change.
const BLACK_FADING: f64 = 0.443;
const BLACK_FADING_ACROSS: f64 = 0.11;
const REVEAL_ASIDE: f64 = 0.06;
const REVEAL_NEARER: f64 = 0.12;

/// A transition of planes and its options.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Planes {
    /// `p14:doors`, the leaves beside each other or, `level`, one over the other.
    Doors { level: bool },
    /// `p14:window`.
    Window { level: bool },
    /// `p14:flythrough`.
    Flythrough { inward: bool, bounce: bool },
    /// `p14:warp`.
    Warp { inward: bool },
    /// `p14:conveyor`.
    Conveyor { mirror: bool },
    /// `p14:gallery`.
    Gallery { mirror: bool },
    /// `p14:prism`, turning towards the side the outgoing slide leaves to: of the slides'
    /// content over their backgrounds or of the whole slides, seen from outside or inside.
    Prism {
        toward: Toward,
        content: bool,
        inside: bool,
    },
    /// `p14:pan`, the content going towards the side.
    Pan { toward: Toward },
    /// `p14:reveal`, the slides going to the left or, `mirror`, to the right.
    Reveal { mirror: bool, through_black: bool },
    /// `p14:flip`, the slides the two sides of one card that turns its right side away.
    Flip { mirror: bool },
    /// `p14:switch`, two cards that swap, the outgoing one going round by the right.
    Switch { mirror: bool },
    /// `p14:ferris`, the slides' content carried over the viewer's head.
    Ferris { mirror: bool },
}

/// Speeding up all along: the first half of [`eased`] over twice the time, past its end 1.
fn quickening(u: f64) -> f64 {
    (2.0 * u * u).min(1.0)
}

/// Speeding up evenly to the middle and slowing down evenly from it.
fn eased(u: f64) -> f64 {
    let u = u.clamp(0.0, 1.0);
    if u < 0.5 {
        2.0 * u * u
    } else {
        1.0 - 2.0 * (1.0 - u) * (1.0 - u)
    }
}

/// Speeding up evenly to the place, then swinging past it and back over the rest of the length.
fn bouncing(u: f64) -> f64 {
    if u < LANDING {
        return (u / LANDING) * (u / LANDING);
    }
    let s = ((u - LANDING) / (1.0 - LANDING)).min(1.0);
    1.0 + BOUNCE * libm::exp(-DYING * s) * libm::sin(2.0 * std::f64::consts::PI * s)
}

/// The half wave of the cosine from 0 to 1.
fn waved(u: f64) -> f64 {
    cosine(u.clamp(0.0, 1.0))
}

/// `a` and `b` composed by `kind` at progress `u` (linear in time) over the slide `bounds`.
pub(crate) fn compose(
    kind: Planes,
    a: &[Item],
    b: &[Item],
    bounds: Rect,
    u: f64,
) -> Result<Vec<Item>, PlaybackError> {
    let mirror = match kind {
        Planes::Conveyor { mirror }
        | Planes::Gallery { mirror }
        | Planes::Reveal { mirror, .. }
        | Planes::Flip { mirror }
        | Planes::Switch { mirror }
        | Planes::Ferris { mirror } => (mirror, false),
        Planes::Prism { toward, .. } => (toward == Toward::Right, toward == Toward::Down),
        _ => (false, false),
    };
    mirrored(mirror, a, b, bounds, |a, b| {
        let scene = Scene::new(bounds);
        match kind {
            Planes::Doors { level } => {
                let behind = vec![black(bounds)?];
                let leaves = Leaves {
                    travel: EYE * bounds.height,
                    level,
                };
                scene.parted(behind, &a.whole(), (&b.whole(), 1.0), &leaves, u)
            }
            Planes::Window { level } => scene.with_backgrounds(a, b, waved(u), |behind, a, b| {
                let leaves = Leaves {
                    travel: FLIGHT * bounds.height,
                    level,
                };
                scene.parted(behind, a, (b, u), &leaves, u)
            }),
            Planes::Flythrough { inward, bounce } => {
                let way = if bounce { bouncing(u) } else { eased(u) };
                scene.with_backgrounds(a, b, waved(u), |behind, a, b| {
                    scene.flown(behind, a, b, signed(FLIGHT * bounds.height, inward), u, way)
                })
            }
            Planes::Warp { inward } => {
                let behind = vec![black(bounds)?];
                let travel = signed(EYE * bounds.height, inward);
                scene.flown(behind, &a.whole(), &b.whole(), travel, 1.0, eased(u))
            }
            Planes::Conveyor { .. } => scene.with_backgrounds(a, b, waved(u), |mut out, a, b| {
                let belt = Belt::at(0.2 * bounds.height, u);
                out.extend(scene.hung(b, &belt, belt.incoming(bounds))?);
                out.extend(scene.hung(a, &belt, belt.outgoing(bounds))?);
                Ok(out)
            }),
            Planes::Gallery { .. } => scene.gallery(&a.whole(), &b.whole(), u),
            Planes::Prism {
                toward,
                content,
                inside,
            } => {
                let prism = Prism::at(
                    bounds,
                    matches!(toward, Toward::Up | Toward::Down),
                    inside,
                    u,
                );
                if content {
                    scene.with_backgrounds(a, b, waved(u), |behind, a, b| {
                        scene.prism(behind, [a, b], &prism, |items, dark| {
                            Ok((vec![darkened(items.to_vec(), dark, bounds)?], 0.0))
                        })
                    })
                } else {
                    let (a, b) = (a.whole(), b.whole());
                    scene.prism(vec![black(bounds)?], [&a, &b], &prism, |items, dark| {
                        Ok((items.to_vec(), dark))
                    })
                }
            }
            Planes::Pan { toward } => {
                let gone = morph::progress(u);
                scene.with_backgrounds(a, b, gone, |mut out, a, b| {
                    let (x, y) = match toward {
                        Toward::Left | Toward::LeftUp | Toward::LeftDown => (-bounds.width, 0.0),
                        Toward::Right | Toward::RightUp | Toward::RightDown => (bounds.width, 0.0),
                        Toward::Up => (0.0, -bounds.height),
                        Toward::Down => (0.0, bounds.height),
                    };
                    for (items, way) in [(b, gone - 1.0), (a, gone)] {
                        out.push(layer(
                            items.to_vec(),
                            Affine::translate(x * way, y * way),
                            1.0,
                        )?);
                    }
                    Ok(out)
                })
            }
            Planes::Reveal {
                through_black: true,
                ..
            } => scene.revealed_from_black(a, b, u),
            Planes::Reveal { .. } => scene.with_backgrounds(a, b, waved(u), |behind, a, b| {
                scene.revealed(behind, a, b, u)
            }),
            Planes::Flip { .. } => {
                let (pose, incoming) = cards::flip(u, scene.aspect());
                let shown = if incoming { b } else { a };
                scene.dealt(vec![black(bounds)?], [Some((shown.whole(), pose)), None])
            }
            Planes::Switch { .. } => {
                let ([out, into], swapped) = cards::switch(u, scene.aspect());
                let (out, into) = (Some((a.whole(), out)), Some((b.whole(), into)));
                let order = if swapped { [out, into] } else { [into, out] };
                scene.dealt(vec![black(bounds)?], order)
            }
            Planes::Ferris { .. } => scene.with_backgrounds(a, b, waved(u), |behind, a, b| {
                let [out, into] = cards::ferris(u);
                let cards = [
                    into.map(|pose| (b.to_vec(), pose)),
                    out.map(|pose| (a.to_vec(), pose)),
                ];
                scene.dealt(behind, cards)
            }),
        }
    })
}

/// `travel` towards the viewer, or away.
fn signed(travel: f64, inward: bool) -> f64 {
    if inward { travel } else { -travel }
}

/// How a prism of five faces stands.
struct Prism {
    /// Whether it turns up or down rather than to a side.
    level: bool,
    /// How far the faces of the outgoing and of the incoming slide are turned, in degrees.
    turns: [f64; 2],
    /// Where its axis stands before the slide's plane, in px.
    axis: f64,
    /// Where a face stands before the axis.
    face: f64,
}

impl Prism {
    /// Seen from outside, it stands so far back that the edge between the two faces stays in the
    /// slide's plane. Seen from inside, the axis stands before the slide, the faces turn the
    /// other way with a gap between them, and the whole is pushed back while it turns.
    fn at(bounds: Rect, level: bool, inside: bool, u: f64) -> Self {
        let width = if level { bounds.height } else { bounds.width };
        let turn = FACE_TURN * waved(u);
        if inside {
            let axis = INSIDE_AXIS * width;
            let push = if level { INSIDE_PUSH.1 } else { INSIDE_PUSH.0 } * width;
            let turned = libm::sin(std::f64::consts::PI * u.clamp(0.0, 1.0));
            return Self {
                level,
                turns: [-turn, FACE_TURN - turn],
                axis: axis - push * turned * turned,
                face: -axis,
            };
        }
        let half = (FACE_TURN / 2.0).to_radians();
        let radius = width / 2.0 / libm::sin(half);
        Self {
            level,
            turns: [turn, turn - FACE_TURN],
            axis: -radius * libm::cos(half - turn.to_radians()),
            face: radius * libm::cos(half),
        }
    }
}

/// How a slide parts into two leaves.
struct Leaves {
    /// How far they come before they are gone, in px.
    travel: f64,
    /// Whether they part at the level centre line rather than the upright one.
    level: bool,
}

/// How far the slides of the conveyor and the gallery have leaned back and moved along.
struct Belt {
    /// The share of the full lean, 0 to 1.
    lean: f64,
    /// How far behind the slide's plane they hang, in px.
    back: f64,
    /// The share of the way from one slide to the next.
    along: f64,
}

impl Belt {
    /// The slides lean back steadily by `depth` px over the first [`LEANING`] of the length, move
    /// on, and come back over the last.
    fn at(depth: f64, u: f64) -> Self {
        let lean = (u / LEANING).min((1.0 - u) / LEANING).clamp(0.0, 1.0);
        Self {
            lean,
            back: depth * lean,
            along: eased((u - LEANING) / (1.0 - 2.0 * LEANING)),
        }
    }

    /// Where the outgoing slide stands along the belt, in px from the middle.
    fn outgoing(&self, bounds: Rect) -> f64 {
        -PITCH * bounds.width * self.along
    }

    fn incoming(&self, bounds: Rect) -> f64 {
        PITCH * bounds.width * (1.0 - self.along)
    }
}

/// The slide's place and the camera before it.
struct Scene {
    bounds: Rect,
    camera: Camera,
}

impl Scene {
    fn new(bounds: Rect) -> Self {
        let centre = Point::new(
            bounds.x + bounds.width / 2.0,
            bounds.y + bounds.height / 2.0,
        );
        let camera = Camera {
            centre,
            distance: EYE * bounds.height,
        };
        Self { bounds, camera }
    }

    /// The slides' backgrounds, the incoming one `shown` so far over the other, and over them what
    /// `content` makes of the rest.
    fn with_backgrounds(
        &self,
        a: &Parts,
        b: &Parts,
        shown: f64,
        content: impl FnOnce(Vec<Item>, &[Item], &[Item]) -> Result<Vec<Item>, PlaybackError>,
    ) -> Result<Vec<Item>, PlaybackError> {
        let behind = vec![
            layer(a.background.clone(), Affine::IDENTITY, 1.0)?,
            layer(b.background.clone(), Affine::IDENTITY, shown)?,
        ];
        content(behind, &a.content, &b.content)
    }

    /// The part `from` of `items` on the plane with these corners.
    fn plane(
        &self,
        items: &[Item],
        from: Rect,
        corners: [Point3; 4],
        opacity: f64,
    ) -> Result<Option<Item>, PlaybackError> {
        let plane = Plane {
            from,
            corners,
            cells: CELLS,
            shade: 0.0,
            opacity,
        };
        laid(&self.camera, items, self.bounds, &plane)
    }

    /// How many times as wide as high the slide is.
    fn aspect(&self) -> f64 {
        self.bounds.width / self.bounds.height
    }

    /// The cards over `behind` in their poses, the first at the back.
    fn dealt(
        &self,
        behind: Vec<Item>,
        cards: [Option<(Vec<Item>, Pose)>; 2],
    ) -> Result<Vec<Item>, PlaybackError> {
        let mut out = behind;
        for (items, pose) in cards.into_iter().flatten() {
            let plane = Plane {
                from: self.bounds,
                corners: pose.corners(self.bounds),
                cells: CELLS,
                shade: 1.0 - pose.light,
                opacity: 1.0,
            };
            out.extend(laid(&self.camera, &items, self.bounds, &plane)?);
        }
        Ok(out)
    }

    /// `items` moved `z` px towards the camera, facing it.
    fn facing(&self, items: &[Item], z: f64, opacity: f64) -> Result<Option<Item>, PlaybackError> {
        let away = self.camera.distance - z;
        if away <= 0.0 || opacity <= 0.0 {
            return Ok(None);
        }
        let grown = scaled_about(self.bounds, self.camera.distance / away);
        Ok(Some(layer(items.to_vec(), grown, opacity)?))
    }

    /// How much is left of a plane `z` px nearer or farther than the slide: it fades out over the
    /// distance of the camera.
    fn left(&self, z: f64) -> f64 {
        (1.0 - z.abs() / self.camera.distance).clamp(0.0, 1.0)
    }

    /// A parted into two leaves that turn away about its outer edges while they come nearer, and
    /// B, as opaque as it says, coming from as far behind to the slide.
    fn parted(
        &self,
        behind: Vec<Item>,
        a: &[Item],
        (b, shown): (&[Item], f64),
        &Leaves { travel, level }: &Leaves,
        u: f64,
    ) -> Result<Vec<Item>, PlaybackError> {
        let r = self.bounds;
        let q = quickening(u);
        let z = travel * q;
        let turn = 90.0 * z / self.camera.distance;
        let opacity = self.left(z);
        let mut out = behind;
        out.extend(self.facing(b, -travel * (1.0 - q), shown)?);
        if opacity <= 0.0 {
            return Ok(out);
        }
        let (across, down) = if level { (1.0, 0.5) } else { (0.5, 1.0) };
        let (w, h) = (r.width * across, r.height * down);
        // The second leaf draws a copy of A, its keys renamed: a list holds a key once.
        let second = prefixed(a, "leaf/")?;
        for (leaf, hinge, turn, items) in [
            (Rect::new(r.x, r.y, w, h), (r.x, r.y), -turn, a),
            (
                Rect::new(r.right() - w, r.bottom() - h, w, h),
                (r.right(), r.bottom()),
                turn,
                second.as_slice(),
            ),
        ] {
            let hinge = Point3::new(hinge.0, hinge.1, z);
            let corners = flat(leaf, z).map(|p| p.turned(level, hinge, turn));
            out.extend(self.plane(items, leaf, corners, opacity)?);
        }
        Ok(out)
    }

    /// A going the share `way` of `travel` px nearer (farther where it is negative) and fading as
    /// it goes, over B coming from as far on the other side to the slide.
    fn flown(
        &self,
        behind: Vec<Item>,
        a: &[Item],
        b: &[Item],
        travel: f64,
        shown: f64,
        way: f64,
    ) -> Result<Vec<Item>, PlaybackError> {
        let z = travel * way;
        let mut out = behind;
        out.extend(self.facing(b, travel * (way - 1.0), shown)?);
        out.extend(self.facing(a, z, self.left(z))?);
        Ok(out)
    }

    /// A going aside and nearer while it fades out over the first half, its trailing side first,
    /// then B coming the same way to the slide while it fades in, that side first again.
    fn revealed(
        &self,
        behind: Vec<Item>,
        a: &[Item],
        b: &[Item],
        u: f64,
    ) -> Result<Vec<Item>, PlaybackError> {
        // The ramp runs over FADING / FADING_ACROSS widths, whole on its left side.
        let ramp = FADING / FADING_ACROSS;
        let left = if u < 0.5 {
            1.0 - u / FADING_ACROSS
        } else {
            (u - 0.5) / FADING_ACROSS - ramp
        };
        let content = self.passing(if u < 0.5 { a } else { b }, u)?;
        let mut out = behind;
        out.push(self.ramped(vec![content], (left, 1.0), (left + ramp, 0.0)));
        Ok(out)
    }

    /// A fading out to black over the first half, its leading side first, then B fading in from it,
    /// that side last. The content moves as in the reveal; the background stays in its place.
    fn revealed_from_black(
        &self,
        a: &Parts,
        b: &Parts,
        u: f64,
    ) -> Result<Vec<Item>, PlaybackError> {
        let (slide, way) = if u < 0.5 { (a, u) } else { (b, 1.0 - u) };
        let shown = vec![
            layer(slide.background.clone(), Affine::IDENTITY, 1.0)?,
            self.passing(&slide.content, u)?,
        ];
        let gone = (way - BLACK_FADING) / BLACK_FADING_ACROSS;
        let whole = way / BLACK_FADING_ACROSS;
        Ok(vec![
            black(self.bounds)?,
            self.ramped(shown, (gone, 0.0), (whole, 1.0)),
        ])
    }

    /// The content of the slide shown at `u` in a reveal: A going aside and nearer over the first
    /// half, B coming the same way to its place over the second.
    fn passing(&self, content: &[Item], u: f64) -> Result<Item, PlaybackError> {
        let r = self.bounds;
        let (way, side) = if u < 0.5 { (u, -1.0) } else { (1.0 - u, 1.0) };
        let near = self.camera.distance / (self.camera.distance - REVEAL_NEARER * r.height * way);
        let aside = side * REVEAL_ASIDE * r.height * way;
        let place = scaled_about(r, near).then(Affine::translate(aside, 0.0));
        layer(content.to_vec(), place, 1.0)
    }

    /// `items` faded along half a wave of the cosine between two places across the slide, each a
    /// share of its width from the left and the opacity there.
    fn ramped(&self, items: Vec<Item>, (x0, a0): (f64, f64), (x1, a1): (f64, f64)) -> Item {
        let (from, to, width) = span(self.bounds, Toward::Right);
        let mut points = Vec::new();
        cosine_stops(&mut points, x0 * width, a0, x1 * width, a1);
        let mut shown = Group::new(items);
        shown.mask = Some(Box::new(mask_along(self.bounds, from, to, &points)));
        Item::Group(shown)
    }

    /// Where a point of the belt's plane stands: `belt` leans about the slide's upright middle
    /// line, its right side nearer.
    fn on_belt(&self, belt: &Belt, p: Point3) -> Point3 {
        let middle = Point3::new(self.camera.centre.x, self.camera.centre.y, 0.0);
        Point3::new(p.x, p.y, p.z - belt.back).turned_about_y(middle, LEAN * belt.lean)
    }

    /// `items` on the belt, `along` px from its middle.
    fn hung(&self, items: &[Item], belt: &Belt, along: f64) -> Result<Option<Item>, PlaybackError> {
        let r = self.bounds;
        let corners = flat(r, 0.0).map(|p| self.on_belt(belt, Point3::new(p.x + along, p.y, p.z)));
        self.plane(items, r, corners, 1.0)
    }

    /// Both slides on a wall over a shining floor.
    fn gallery(&self, a: &[Item], b: &[Item], u: f64) -> Result<Vec<Item>, PlaybackError> {
        let r = self.bounds;
        let belt = Belt::at(0.36 * r.height, u);
        let mut out = vec![black(r)?];
        for (items, along) in [(b, belt.incoming(r)), (a, belt.outgoing(r))] {
            // The reflection draws a copy, its keys renamed: a list holds a key once.
            let mut reflected = prefixed(items, "reflection/")?;
            reflected.push(self.dimmed()?);
            let lower = Rect::new(r.x, r.y + r.height / 2.0, r.width, r.height / 2.0);
            let floor = r.bottom() + FLOOR * r.height;
            let corners = [
                (r.x, floor + lower.height),
                (r.right(), floor + lower.height),
                (r.right(), floor),
                (r.x, floor),
            ]
            .map(|(x, y)| self.on_belt(&belt, Point3::new(x + along, y, 0.0)));
            out.extend(self.plane(&reflected, lower, corners, 1.0)?);
            out.extend(self.hung(items, &belt, along)?);
        }
        Ok(out)
    }

    /// The black over a reflected slide: of the slide's light a point `v` slide heights over its
    /// lower edge sends back the share `(1 - v)^9.6`.
    fn dimmed(&self) -> Result<Item, PlaybackError> {
        let r = self.bounds;
        let stops = (0..=16)
            .map(|i| {
                let offset = f64::from(i) / 16.0;
                let light = libm::pow(1.0 - offset / 2.0, 9.6);
                GradientStop {
                    offset,
                    color: ResolvedColor::new(Rgb::new(0, 0, 0), 1.0 - light),
                }
            })
            .collect();
        let gradient = LinearGradient {
            start: Point::new(r.x, r.bottom()),
            end: Point::new(r.x, r.y + r.height / 2.0),
            stops: Stops::new(stops)?,
            spread: Spread::Pad,
            transform: Affine::IDENTITY,
        };
        Ok(Item::Path(PathItem::filled(
            Path::rect(r)?,
            Fill {
                paint: Paint::Linear(Box::new(gradient)),
                rule: FillRule::NonZero,
            },
        )))
    }

    /// The slides on two neighbouring faces of `prism`, each in the light a face takes that leans so
    /// far: `lit` gives what stands on a face and how dark the face itself is, for how dark both are
    /// to be together.
    fn prism(
        &self,
        behind: Vec<Item>,
        slides: [&[Item]; 2],
        prism: &Prism,
        lit: impl Fn(&[Item], f64) -> Result<(Vec<Item>, f64), PlaybackError>,
    ) -> Result<Vec<Item>, PlaybackError> {
        let r = self.bounds;
        let centre = Point3::new(self.camera.centre.x, self.camera.centre.y, prism.axis);
        let front = flat(r, prism.axis + prism.face);
        let mut out = behind;
        for (items, turn) in slides.into_iter().zip(prism.turns) {
            let corners = front.map(|p| p.turned(prism.level, centre, turn));
            if self.camera.sees_front(&corners) {
                let (items, shade) = lit(items, darkening(turn.to_radians()))?;
                let plane = Plane {
                    from: r,
                    corners,
                    cells: CELLS,
                    shade,
                    opacity: 1.0,
                };
                out.extend(laid(&self.camera, &items, r, &plane)?);
            }
        }
        Ok(out)
    }
}
