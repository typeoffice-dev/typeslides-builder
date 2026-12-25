//! Transitions (`docs/design/playback.md`, 「화면 전환」): the outgoing slide's picture A and
//! the incoming one's B composed at a time into one display list. Each picture is a group
//! moved, cut, masked or faded by the transition's progress, so every backend draws the
//! result and a screen composes again only the two groups.
//!
//! The progress curves and edges are PowerPoint 16.114's, read from its movie export
//! (`testing/powerpoint-probes/playback`, the playback VRT): a fade crosses over on a cosine
//! curve (through black, a cosine for each half), a push moves on a quadratic ease in and out,
//! a cover and a pull on a curve slow to leave, and a wipe moves its edge at a steady speed with
//! a soft band as wide as the slide whose alpha follows a cosine. A dissolve and random bars
//! draw PowerPoint's patterns (`crate::noise`): the dissolve's cells as alpha rectangles, the
//! bars as an alpha image over the slide. The transitions no reference has measured yet are
//! drawn with hard edges and fixed patterns and reported as approximated.

use std::collections::BTreeMap;

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{
    Affine, DisplayList, EdgeMode, Fill, FillRule, GradientStop, Group, Item, LinearGradient, Mask,
    MaskKind, Opacity, Paint, Path, PathEl, PathItem, Point, Rect, Spread, Stops,
};
use typecore_model::relationship::Relationship;
use typeslides_model::deck::{Deck, Slide};
use typeslides_model::schema::{p, p14, p159};

use crate::apply::picture_mask;
use crate::error::PlaybackError;
use crate::filter::Reveal;
use crate::fitted::{self, Fitted};
use crate::flip;
use crate::noise;
use crate::soft;
use crate::targets::made_from;
use crate::timeline::Unplayed;
use crate::{Frame, Played};
use typecore_render::merge::{absorb, prefixed};

/// A side a transition moves towards.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Toward {
    Left,
    Up,
    Right,
    Down,
    LeftUp,
    RightUp,
    LeftDown,
    RightDown,
}

impl Toward {
    /// The unit step towards the side, y down.
    pub(crate) fn step(self) -> (f64, f64) {
        match self {
            Self::Left => (-1.0, 0.0),
            Self::Up => (0.0, -1.0),
            Self::Right => (1.0, 0.0),
            Self::Down => (0.0, 1.0),
            Self::LeftUp => (-1.0, -1.0),
            Self::RightUp => (1.0, -1.0),
            Self::LeftDown => (-1.0, 1.0),
            Self::RightDown => (1.0, 1.0),
        }
    }
}

/// What a slide's transition draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransitionKind {
    /// `p:cut`, and no transition stated.
    Cut {
        through_black: bool,
    },
    Fade {
        through_black: bool,
    },
    /// The incoming slide pushes the outgoing one out, both moving towards the side.
    Push(Toward),
    /// The incoming slide moves over the outgoing one towards the side.
    Cover(Toward),
    /// The outgoing slide moves off the incoming one towards the side.
    Pull(Toward),
    /// An edge moving towards the side shows the incoming slide behind it.
    Wipe(Toward),
    /// Two edges from the centre line (`out`) or towards it; the line is horizontal or
    /// vertical.
    Split {
        horizontal: bool,
        out: bool,
    },
    Zoom {
        inward: bool,
    },
    Circle,
    Diamond,
    Plus,
    Wedge,
    Wheel(u32),
    /// `p14:wheelReverse`: the wheel turning anticlockwise.
    WheelReverse(u32),
    /// A diagonal wipe towards the corner.
    Strips(Toward),
    Blinds {
        horizontal: bool,
    },
    Checker {
        horizontal: bool,
    },
    Comb {
        horizontal: bool,
    },
    RandomBar {
        horizontal: bool,
    },
    Newsflash,
    Dissolve,
    /// `p159:morph`: the two slides' elements paired and each pair drawn as one element
    /// changing (`crate::morph`).
    Morph(MorphOption),
    /// A `p14` transition or a `p15:prstTrans` preset, drawn by a model fitted to PowerPoint's
    /// frames (`crate::fitted`).
    Fitted(Fitted),
    /// A transition the playback does not draw yet (a `p15:prstTrans` preset it does not
    /// know), drawn as a fade.
    NotDrawn(&'static str),
}

/// What a morph pairs and moves (`p159:morph@option`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MorphOption {
    /// Elements as wholes (the default).
    ByObject,
    /// Elements, and the words of their text.
    ByWord,
    /// Elements, and the letters of their text.
    ByChar,
}

/// A slide's transition: what it draws and for how long.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Transition {
    pub kind: TransitionKind,
    /// The length, in ms: `p14:dur`, else the speed's (`fast` 500, `med` 750, `slow` 1000).
    pub duration: u32,
    /// Whether `kind` was picked for `p:random` (`random_pick`).
    pub random: bool,
}

/// The `p:transition` that brings `slide` in, with the relationships its sound goes by: the
/// slide's own, also where it names no transition, else its layout's, else its master's, each
/// whole, with its length, its sound and its time to move on (PowerPoint 16.114's movie,
/// `testing/powerpoint-probes/transition-cuts`).
#[must_use]
pub fn stated<'d>(
    deck: &'d Deck,
    slide: &'d Slide,
) -> Option<(&'d p::SlideTransition, &'d [Relationship])> {
    if let Some(own) = slide.slide.transition.as_deref() {
        return Some((own, &slide.rels));
    }
    let (m, l) = made_from(deck, slide)?;
    let master = &deck.masters[m];
    let layout = &master.layouts[l];
    if let Some(above) = layout.layout.transition.as_deref() {
        return Some((above, &layout.rels));
    }
    Some((master.master.transition.as_deref()?, &master.rels))
}

impl Transition {
    /// The transition a show brings `slide` of `deck` in by ([`stated`], [`Transition::of`]).
    #[must_use]
    pub fn into_slide(deck: &Deck, slide: &Slide) -> Option<Self> {
        Self::of(stated(deck, slide).map(|(t, _)| t), &slide.key)
    }

    /// The transition into a slide whose `p:transition` is `t` and whose provenance key is
    /// `key`; `None` when it states none, which shows the slide at once. `p:random` is resolved
    /// here to the transition [`random_pick`] gives for the key.
    #[must_use]
    pub fn of(t: Option<&p::SlideTransition>, key: &str) -> Option<Self> {
        let t = t?;
        let duration = stated_duration(t);
        let kind = match t.choice.as_ref()? {
            p::SlideTransitionChoiceChoice::Cut(c) => TransitionKind::Cut {
                through_black: c.thru_blk.unwrap_or(false),
            },
            p::SlideTransitionChoiceChoice::Fade(f) => TransitionKind::Fade {
                through_black: f.thru_blk.unwrap_or(false),
            },
            p::SlideTransitionChoiceChoice::Push(s) => TransitionKind::Push(side(s.dir.as_ref())),
            p::SlideTransitionChoiceChoice::Wipe(s) => TransitionKind::Wipe(side(s.dir.as_ref())),
            p::SlideTransitionChoiceChoice::Cover(e) => {
                TransitionKind::Cover(eight(e.dir.as_ref()))
            }
            p::SlideTransitionChoiceChoice::Pull(e) => TransitionKind::Pull(eight(e.dir.as_ref())),
            p::SlideTransitionChoiceChoice::Split(s) => TransitionKind::Split {
                horizontal: matches!(
                    s.orient,
                    Some(p::Direction::Horz | p::Direction::Unknown(_)) | None
                ),
                out: s.dir != Some(p::TransitionInOutDirectionType::In),
            },
            p::SlideTransitionChoiceChoice::Zoom(z) => TransitionKind::Zoom {
                inward: z.dir != Some(p::TransitionInOutDirectionType::Out),
            },
            p::SlideTransitionChoiceChoice::Circle(_) => TransitionKind::Circle,
            p::SlideTransitionChoiceChoice::Diamond(_) => TransitionKind::Diamond,
            p::SlideTransitionChoiceChoice::Plus(_) => TransitionKind::Plus,
            p::SlideTransitionChoiceChoice::Wedge(_) => TransitionKind::Wedge,
            // A count that is not a positive `xsd:unsignedInt` draws as the default, 4; the
            // drawing bounds a valid one (`filter::fan_spokes`), and the model keeps the count
            // as the deck states it.
            p::SlideTransitionChoiceChoice::Wheel(w) => TransitionKind::Wheel(
                w.spokes
                    .and_then(|s| u32::try_from(s).ok())
                    .filter(|s| *s > 0)
                    .unwrap_or(crate::filter::WHEEL_SPOKES),
            ),
            p::SlideTransitionChoiceChoice::WheelReverse(w) => TransitionKind::WheelReverse(
                w.spokes
                    .and_then(|s| u32::try_from(s).ok())
                    .filter(|s| *s > 0)
                    .unwrap_or(crate::filter::WHEEL_SPOKES),
            ),
            p::SlideTransitionChoiceChoice::Strips(s) => {
                TransitionKind::Strips(corner(s.dir.as_ref()))
            }
            p::SlideTransitionChoiceChoice::Blinds(o) => TransitionKind::Blinds {
                horizontal: matches!(
                    o.dir,
                    Some(p::Direction::Horz | p::Direction::Unknown(_)) | None
                ),
            },
            p::SlideTransitionChoiceChoice::Checker(o) => TransitionKind::Checker {
                horizontal: matches!(
                    o.dir,
                    Some(p::Direction::Horz | p::Direction::Unknown(_)) | None
                ),
            },
            p::SlideTransitionChoiceChoice::Comb(o) => TransitionKind::Comb {
                horizontal: matches!(
                    o.dir,
                    Some(p::Direction::Horz | p::Direction::Unknown(_)) | None
                ),
            },
            p::SlideTransitionChoiceChoice::RandomBar(o) => TransitionKind::RandomBar {
                horizontal: matches!(
                    o.dir,
                    Some(p::Direction::Horz | p::Direction::Unknown(_)) | None
                ),
            },
            p::SlideTransitionChoiceChoice::Newsflash(_) => TransitionKind::Newsflash,
            p::SlideTransitionChoiceChoice::Dissolve(_) => TransitionKind::Dissolve,
            p::SlideTransitionChoiceChoice::Random(_) => random_pick(key),
            p::SlideTransitionChoiceChoice::PrstTrans(t) => t
                .prst
                .as_deref()
                .and_then(|name| {
                    fitted::preset(name, t.inv_x.unwrap_or(false), t.inv_y.unwrap_or(false))
                })
                .map_or(
                    TransitionKind::NotDrawn("p15:prstTrans"),
                    TransitionKind::Fitted,
                ),
            p::SlideTransitionChoiceChoice::Flash(_) => TransitionKind::Fitted(Fitted::Flash),
            p::SlideTransitionChoiceChoice::Vortex(_) => {
                TransitionKind::Fitted(Fitted::Cells(fitted::CellKind::Vortex))
            }
            p::SlideTransitionChoiceChoice::Shred(_) => {
                TransitionKind::Fitted(Fitted::Cells(fitted::CellKind::Shred))
            }
            p::SlideTransitionChoiceChoice::Glitter(_) => {
                TransitionKind::Fitted(Fitted::Cells(fitted::CellKind::Glitter))
            }
            p::SlideTransitionChoiceChoice::Honeycomb(_) => {
                TransitionKind::Fitted(Fitted::Cells(fitted::CellKind::Honeycomb))
            }
            p::SlideTransitionChoiceChoice::Ripple(r) => TransitionKind::Fitted(Fitted::Ripple {
                from: match &r.dir {
                    Some(p14::RippleTransitionDir::TransitionCornerDirectionType(c)) => {
                        Some(corner(Some(c)))
                    }
                    _ => None,
                },
            }),
            p::SlideTransitionChoiceChoice::Doors(_) => TransitionKind::Fitted(Fitted::Doors),
            p::SlideTransitionChoiceChoice::Window(_) => TransitionKind::Fitted(Fitted::Window),
            p::SlideTransitionChoiceChoice::Switch(t) => TransitionKind::Fitted(Fitted::Switch {
                mirror: t.dir == Some(p14::TransitionLeftRightDirectionType::L),
            }),
            p::SlideTransitionChoiceChoice::Flip(t) => TransitionKind::Fitted(Fitted::Flip {
                mirror: t.dir == Some(p14::TransitionLeftRightDirectionType::L),
            }),
            p::SlideTransitionChoiceChoice::Ferris(t) => TransitionKind::Fitted(Fitted::Ferris {
                mirror: t.dir == Some(p14::TransitionLeftRightDirectionType::R),
            }),
            p::SlideTransitionChoiceChoice::Gallery(t) => TransitionKind::Fitted(Fitted::Gallery {
                mirror: t.dir == Some(p14::TransitionLeftRightDirectionType::R),
            }),
            p::SlideTransitionChoiceChoice::Conveyor(t) => {
                TransitionKind::Fitted(Fitted::Conveyor {
                    mirror: t.dir == Some(p14::TransitionLeftRightDirectionType::R),
                })
            }
            p::SlideTransitionChoiceChoice::Prism(t) => TransitionKind::Fitted(Fitted::Prism {
                mirror: t.dir == Some(p::TransitionSideDirectionType::R),
            }),
            p::SlideTransitionChoiceChoice::Reveal(t) => TransitionKind::Fitted(Fitted::Reveal {
                mirror: t.dir == Some(p14::TransitionLeftRightDirectionType::R),
                through_black: t.thru_blk.unwrap_or(false),
            }),
            p::SlideTransitionChoiceChoice::Flythrough(t) => {
                TransitionKind::Fitted(Fitted::Flythrough {
                    inward: t.dir != Some(p::TransitionInOutDirectionType::Out),
                })
            }
            p::SlideTransitionChoiceChoice::Warp(t) => TransitionKind::Fitted(Fitted::Warp {
                inward: t.dir != Some(p::TransitionInOutDirectionType::Out),
            }),
            p::SlideTransitionChoiceChoice::Pan(t) => {
                let dir = t.dir.as_ref();
                TransitionKind::Fitted(Fitted::Pan {
                    axis_x: matches!(
                        dir,
                        Some(p::TransitionSideDirectionType::L | p::TransitionSideDirectionType::R)
                    ),
                    forward: matches!(
                        dir,
                        Some(p::TransitionSideDirectionType::D | p::TransitionSideDirectionType::R)
                    ) || dir.is_none(),
                })
            }
            p::SlideTransitionChoiceChoice::Morph(m) => TransitionKind::Morph(match m.option {
                Some(p159::TransitionMorphOption::ByWord) => MorphOption::ByWord,
                Some(p159::TransitionMorphOption::ByChar) => MorphOption::ByChar,
                Some(
                    p159::TransitionMorphOption::ByObject | p159::TransitionMorphOption::Unknown(_),
                )
                | None => MorphOption::ByObject,
            }),
        };
        Some(Self::settled(
            kind,
            duration,
            matches!(t.choice, Some(p::SlideTransitionChoiceChoice::Random(_))),
        ))
    }

    /// Every transition the slide may be drawn through: for `p:random`, each transition
    /// PowerPoint may pick ([`random_choices`]) at the slide's stated length; otherwise the one
    /// [`Transition::of`] gives.
    #[must_use]
    pub fn choices(t: Option<&p::SlideTransition>, key: &str) -> Vec<Self> {
        let Some(one) = Self::of(t, key) else {
            return Vec::new();
        };
        if !one.random {
            return vec![one];
        }
        let stated = t.map_or(one.duration, stated_duration);
        random_choices()
            .into_iter()
            .map(|kind| Self::settled(kind, stated, true))
            .collect()
    }

    /// `kind` lasting `duration`, but a plain cut, which shows the slide at once whatever
    /// length it states: PowerPoint 16.114's movie shows the next slide in the frame after the
    /// slide's time is up (testing/vrt/cases/playback-authoring). One through black keeps its
    /// length: the slide before stays for the first half of it, and black for the second
    /// (`testing/powerpoint-probes/transition-cuts`).
    fn settled(kind: TransitionKind, duration: u32, random: bool) -> Self {
        let duration = match kind {
            TransitionKind::Cut {
                through_black: false,
            } => 0,
            _ => duration,
        };
        Self {
            kind,
            duration,
            random,
        }
    }

    /// Whether the playback draws the transition other than as PowerPoint does.
    #[must_use]
    pub fn approximated(&self) -> bool {
        !matches!(
            self.kind,
            TransitionKind::Fade { .. }
                | TransitionKind::Push(_)
                | TransitionKind::Wipe(_)
                | TransitionKind::Zoom { .. }
                | TransitionKind::Pull(_)
                | TransitionKind::Cover(_)
                | TransitionKind::Comb { .. }
                | TransitionKind::Newsflash
                | TransitionKind::Dissolve
                | TransitionKind::RandomBar { .. }
                | TransitionKind::Morph(_)
                | TransitionKind::Split { .. }
                | TransitionKind::Circle
                | TransitionKind::Diamond
                | TransitionKind::Plus
                | TransitionKind::Wedge
                | TransitionKind::Wheel(_)
                | TransitionKind::WheelReverse(_)
                | TransitionKind::Strips(_)
                | TransitionKind::Blinds { .. }
                | TransitionKind::Checker { .. }
                | TransitionKind::Cut { .. }
        )
    }
}

/// The length `t` states, in ms: `p14:dur`, else the speed's. A plain cut states one too,
/// though it shows its slide at once.
#[must_use]
pub fn stated_duration(t: &p::SlideTransition) -> u32 {
    t.dur
        .as_deref()
        .and_then(|d| d.trim().parse::<u32>().ok())
        .unwrap_or(match &t.spd {
            Some(p::TransitionSpeed::Slow) => 1000,
            Some(p::TransitionSpeed::Med) => 750,
            Some(p::TransitionSpeed::Fast | p::TransitionSpeed::Unknown(_)) | None => 500,
        })
}

/// The transitions PowerPoint 16.114 drew for `p:random`, as legacy transition kinds and options
/// ([MS-PPT] `SSSlideInfoAtom`), each with the number of times it was drawn in 360 random
/// transitions (measured in PowerPoint 16.114: six movie exports of 60 `p:random` slides,
/// `testing/powerpoint-probes/random-transition`). The plain cut stands for options 0 and 2,
/// which draw alike.
const RANDOM_PICKS: [(u8, u32, u32); 38] = [
    (0, 0, 17),
    (0, 1, 7),
    (2, 0, 11),
    (2, 1, 6),
    (3, 0, 2),
    (3, 1, 6),
    (4, 0, 9),
    (4, 1, 8),
    (4, 2, 6),
    (4, 3, 2),
    (4, 4, 6),
    (4, 5, 12),
    (4, 6, 8),
    (4, 7, 13),
    (5, 0, 17),
    (6, 0, 8),
    (7, 0, 12),
    (7, 1, 10),
    (7, 2, 6),
    (7, 3, 19),
    (7, 4, 5),
    (7, 5, 5),
    (7, 6, 4),
    (7, 7, 10),
    (8, 0, 6),
    (8, 1, 5),
    (10, 0, 9),
    (10, 1, 30),
    (10, 2, 9),
    (10, 3, 23),
    (11, 0, 5),
    (11, 1, 16),
    (13, 0, 20),
    (13, 1, 6),
    (13, 2, 6),
    (13, 3, 3),
    (26, 0, 10),
    (26, 2, 3),
];

/// The transition `p:random` is drawn as on the slide whose provenance key is `key`.
///
/// PowerPoint picks anew on every run, so the playback picks once from the slide's key: a seed
/// made from the key falls among [`RANDOM_PICKS`] in proportion to how often PowerPoint drew
/// each, so a slide always plays the same pick and an edit elsewhere leaves it.
#[must_use]
pub fn random_pick(key: &str) -> TransitionKind {
    // FNV-1a over the key's bytes, a seed that is the same on every platform.
    let mut seed: u64 = 0xcbf2_9ce4_8422_2325;
    for b in key.bytes() {
        seed ^= u64::from(b);
        seed = seed.wrapping_mul(0x0000_0100_0000_01b3);
    }
    let total: u32 = RANDOM_PICKS.iter().map(|(_, _, n)| n).sum();
    let mut draw = (seed % u64::from(total)) as u32;
    for (kind, option, count) in RANDOM_PICKS {
        if draw < count {
            return legacy(kind, option);
        }
        draw -= count;
    }
    // The draw lies below the counts' sum, so the walk always lands.
    legacy(0, 0)
}

/// Every transition PowerPoint drew for `p:random`, each once.
#[must_use]
pub fn random_choices() -> Vec<TransitionKind> {
    let mut out: Vec<TransitionKind> = Vec::new();
    for (kind, option, _) in RANDOM_PICKS {
        let k = legacy(kind, option);
        if !out.contains(&k) {
            out.push(k);
        }
    }
    out
}

/// The transition of legacy kind `kind` with option `option` ([MS-PPT] `SSSlideInfoAtom`): the
/// directions of cover, pull and wipe in the order left, up, right, down, then the corners; the
/// strips' four diagonal directions; the wheel's one to four spokes. The probe's movie of each
/// is the transition its option is read back as (`random-transition` `choices.pptx`).
fn legacy(kind: u8, option: u32) -> TransitionKind {
    let eight = |o: u32| match o {
        0 => Toward::Left,
        1 => Toward::Up,
        2 => Toward::Right,
        3 => Toward::Down,
        4 => Toward::LeftUp,
        5 => Toward::RightUp,
        6 => Toward::LeftDown,
        _ => Toward::RightDown,
    };
    match kind {
        2 => TransitionKind::Blinds {
            horizontal: option == 1,
        },
        3 => TransitionKind::Checker {
            horizontal: option == 1,
        },
        4 => TransitionKind::Cover(eight(option)),
        5 => TransitionKind::Dissolve,
        // Legacy kind 6 is the fade through black; the smooth fade is kind 23.
        6 => TransitionKind::Fade {
            through_black: true,
        },
        7 => TransitionKind::Pull(eight(option)),
        8 => TransitionKind::RandomBar {
            horizontal: option == 1,
        },
        9 => TransitionKind::Strips(eight(4 + option)),
        10 => TransitionKind::Wipe(eight(option)),
        11 => TransitionKind::Zoom {
            inward: option == 1,
        },
        13 => TransitionKind::Split {
            horizontal: option < 2,
            out: option.is_multiple_of(2),
        },
        26 => TransitionKind::Wheel(option + 1),
        // A cut: through black for option 1; options 0 and 2 are the plain cut.
        _ => TransitionKind::Cut {
            through_black: option == 1,
        },
    }
}

fn side(dir: Option<&p::TransitionSideDirectionType>) -> Toward {
    match dir {
        Some(p::TransitionSideDirectionType::U) => Toward::Up,
        Some(p::TransitionSideDirectionType::R) => Toward::Right,
        Some(p::TransitionSideDirectionType::D) => Toward::Down,
        Some(_) | None => Toward::Left,
    }
}

fn corner(dir: Option<&p::TransitionCornerDirectionType>) -> Toward {
    match dir {
        Some(p::TransitionCornerDirectionType::Ru) => Toward::RightUp,
        Some(p::TransitionCornerDirectionType::Ld) => Toward::LeftDown,
        Some(p::TransitionCornerDirectionType::Rd) => Toward::RightDown,
        Some(
            p::TransitionCornerDirectionType::Lu | p::TransitionCornerDirectionType::Unknown(_),
        )
        | None => Toward::LeftUp,
    }
}

fn eight(dir: Option<&p::TransitionEightDirectionType>) -> Toward {
    match dir {
        Some(p::TransitionEightDirectionType::TransitionSideDirectionType(s)) => side(Some(s)),
        Some(p::TransitionEightDirectionType::TransitionCornerDirectionType(c)) => corner(Some(c)),
        _ => Toward::Left,
    }
}

/// What the outgoing slide's keys are prefixed with in a transition's list.
pub const FROM: &str = "from/";

/// The cosine ease PowerPoint's fade follows.
fn cosine(u: f64) -> f64 {
    (1.0 - libm::cos(std::f64::consts::PI * u)) / 2.0
}

/// The quadratic ease in and out PowerPoint's push follows.
fn quadratic(u: f64) -> f64 {
    if u < 0.5 {
        2.0 * u * u
    } else {
        let v = 1.0 - u;
        1.0 - 2.0 * v * v
    }
}

/// The curve PowerPoint 16.114's pull towards a side follows: slow to leave, fast through the
/// middle, the CSS timing curve `cubic-bezier(0.72, -0.05, 0.39, 1)` (fitted to the movie's
/// pull within 6 px of 1920). PowerPoint draws no shadow along the moving slide's edge: the
/// edge is one pixel of the two slides blended (`testing/vrt/cases/playback-transitions`). A
/// pull towards a corner and every cover take curves of their own (the corner pull's fit and
/// [`cover_curve`]).
fn slide_in(u: f64) -> f64 {
    cubic_bezier(0.72, -0.05, 0.39, 1.0, u)
}

/// The CSS timing curve through `(x1, y1)` and `(x2, y2)` at `x`: its parameter found by
/// bisection, which gives the same value on every target.
fn cubic_bezier(x1: f64, y1: f64, x2: f64, y2: f64, x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    let at = |p1: f64, p2: f64, s: f64| {
        let r = 1.0 - s;
        3.0 * r * r * s * p1 + 3.0 * r * s * s * p2 + s * s * s
    };
    let (mut lo, mut hi) = (0.0_f64, 1.0_f64);
    for _ in 0..48 {
        let mid = (lo + hi) / 2.0;
        if at(x1, x2, mid) < x {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    at(y1, y2, (lo + hi) / 2.0)
}

/// `from` and `into` composed `t` ms into `transition`.
///
/// # Errors
///
/// [`PlaybackError::SizeMismatch`] when the two pictures differ in size, and
/// [`PlaybackError::Draw`] when an item the composition makes is refused.
pub fn transition(
    from: &Frame,
    into: &Frame,
    transition: &Transition,
    t: u32,
) -> Result<Played, PlaybackError> {
    let bounds = into.list.bounds();
    if from.list.bounds() != bounds {
        return Err(PlaybackError::SizeMismatch);
    }
    let u = if transition.duration == 0 {
        1.0
    } else {
        (f64::from(t) / f64::from(transition.duration)).clamp(0.0, 1.0)
    };
    // The incoming slide keeps its keys; the outgoing one's are prefixed with `from/`.
    let mut list = DisplayList::new(bounds.width, bounds.height)?;
    let mut faces = Vec::new();
    let b_items = absorb(&mut list, &mut faces, &into.list, &into.faces, None)?;
    let a_items = absorb(&mut list, &mut faces, &from.list, &from.faces, Some(FROM))?;
    let (w, h) = (bounds.width, bounds.height);
    let mut approximated = Vec::new();
    if let TransitionKind::Morph(_) = transition.kind {
        approximated.push(Unplayed {
            target: None,
            what: "a morph composed without its slides' elements, drawn as a fade",
        });
    }
    if transition.random {
        approximated.push(Unplayed {
            target: None,
            what: "p:random, drawn as the transition the slide's key picks among those PowerPoint \
                   drew for it; PowerPoint picks anew on every run",
        });
    }
    if transition.approximated() {
        approximated.push(Unplayed {
            target: None,
            what: match transition.kind {
                TransitionKind::NotDrawn(_) => {
                    "a transition the playback does not draw yet, drawn as a fade"
                }
                TransitionKind::Fitted(_) => {
                    "a transition drawn by a model fitted to PowerPoint's frames, measured only"
                }
                _ => "a transition drawn with hard edges and fixed patterns",
            },
        });
    }
    let a = || Group::new(a_items.clone());
    let b = || Group::new(b_items.clone());
    let items = match transition.kind {
        TransitionKind::Cut { through_black } => {
            if through_black && u < 0.5 {
                vec![Item::Group(a())]
            } else if through_black && u < 1.0 {
                vec![black(bounds)?]
            } else {
                vec![Item::Group(b())]
            }
        }
        TransitionKind::Fade {
            through_black: false,
        }
        | TransitionKind::NotDrawn(_)
        | TransitionKind::Morph(_) => {
            let q = cosine(u);
            vec![Item::Group(a()), Item::Group(faded(b(), q)?)]
        }
        TransitionKind::Fade {
            through_black: true,
        } => {
            // Each half fades on a cosine of its own: A to black, then black to B.
            if u < 0.5 {
                vec![
                    black(bounds)?,
                    Item::Group(faded(a(), 1.0 - cosine(2.0 * u))?),
                ]
            } else {
                vec![
                    black(bounds)?,
                    Item::Group(faded(b(), cosine(2.0 * u - 1.0))?),
                ]
            }
        }
        TransitionKind::Push(d) => {
            let q = quadratic(u);
            let (dx, dy) = d.step();
            vec![
                Item::Group(moved(a(), dx * w * q, dy * h * q)),
                Item::Group(moved(b(), -dx * w * (1.0 - q), -dy * h * (1.0 - q))),
            ]
        }
        TransitionKind::Cover(d) => {
            let (dx, dy) = d.step();
            let q = cover_curve(dx != 0.0 && dy != 0.0, u);
            vec![
                Item::Group(a()),
                Item::Group(moved(b(), -dx * w * (1.0 - q), -dy * h * (1.0 - q))),
            ]
        }
        TransitionKind::Pull(d) => {
            let (dx, dy) = d.step();
            let q = if dx != 0.0 && dy != 0.0 {
                // Towards a corner: fitted to PowerPoint 16.114's movie (mean error 0.006).
                cubic_bezier(0.7821, -0.0739, 0.0829, 1.1215, passed(u, 0.1863, 0.9103))
            } else {
                slide_in(u)
            };
            vec![
                Item::Group(b()),
                Item::Group(moved(a(), dx * w * q, dy * h * q)),
            ]
        }
        TransitionKind::Wipe(d) => {
            let mut g = b();
            g.mask = Some(Box::new(soft_wipe(bounds, d, u)));
            vec![Item::Group(a()), Item::Group(g)]
        }
        TransitionKind::Split { horizontal, out } => {
            masked(a(), b(), soft::split(bounds, u, horizontal, out))
        }
        TransitionKind::Zoom { inward } => {
            // Neither slide is scaled: one is seen through a window about the centre, the
            // outgoing slide's shrinking (`dir="in"`) or the incoming slide's growing.
            let open = zoom_window(u);
            let (under, over, size) = if inward {
                (b(), a(), 1.0 - open)
            } else {
                (a(), b(), open)
            };
            vec![
                Item::Group(under),
                Item::Group(windowed(over, bounds, size)),
            ]
        }
        TransitionKind::Circle => masked(a(), b(), soft::circle(bounds, u)),
        TransitionKind::Diamond => masked(a(), b(), soft::diamond(bounds, u)),
        TransitionKind::Plus => masked(a(), b(), soft::plus(bounds, u)),
        TransitionKind::Wedge => masked(a(), b(), soft::wedge(bounds, u)),
        TransitionKind::Wheel(n) => masked(a(), b(), soft::wheel(bounds, u, n, true)),
        TransitionKind::WheelReverse(n) => masked(a(), b(), soft::wheel(bounds, u, n, false)),
        TransitionKind::Strips(d) => {
            // The strips leave the corner opposite the one they head for.
            let (dx, dy) = d.step();
            let from = (
                if dx < 0.0 { 1.0 } else { 0.0 },
                if dy < 0.0 { 1.0 } else { 0.0 },
            );
            masked(a(), b(), soft::strips(bounds, u, from))
        }
        TransitionKind::Blinds { horizontal } => flip::blinds(a(), b(), bounds, horizontal, u)?,
        TransitionKind::Checker { horizontal } => flip::checker(a(), b(), bounds, horizontal, u)?,
        TransitionKind::RandomBar { horizontal } => {
            let mut g = b();
            g.mask = Some(Box::new(picture_mask(
                &mut list,
                noise::bars_image(horizontal, u),
                bounds,
            )?));
            vec![Item::Group(a()), Item::Group(g)]
        }
        TransitionKind::Dissolve => {
            let mut g = b();
            g.mask = Some(Box::new(dissolve(bounds, u)));
            vec![Item::Group(a()), Item::Group(g)]
        }
        TransitionKind::Fitted(model) => fitted::compose(model, &a_items, &b_items, bounds, u)?,
        TransitionKind::Comb { horizontal } => comb(&a_items, &b_items, bounds, horizontal, u)?,
        TransitionKind::Newsflash => {
            // B grows from nothing to its size at one speed, turned clockwise by 7 radians at
            // first and turning back to none at one speed, and lets A through by the cube of what
            // is left of the transition (PowerPoint 16.114's movies of 1 s and 2 s, measured).
            let left = 1.0 - u;
            if u <= 1e-4 {
                vec![Item::Group(a())]
            } else {
                let (cx, cy) = (bounds.x + w / 2.0, bounds.y + h / 2.0);
                let mut g = b();
                g.transform = Affine::translate(cx, cy)
                    .then(Affine::rotate(NEWSFLASH_TURN.to_degrees() * left, 0.0, 0.0))
                    .then(Affine::scale(u, u))
                    .then(Affine::translate(-cx, -cy));
                vec![
                    Item::Group(a()),
                    Item::Group(faded(g, 1.0 - left * left * left)?),
                ]
            }
        }
    };
    list.items = items;
    Ok(Played {
        frame: Frame {
            list,
            faces,
            text_ranges: Vec::new(),
            graphic_parts: Vec::new(),
        },
        skipped: Vec::new(),
        approximated,
    })
}

/// The dissolve's cells over `bounds` at progress `u`, as an alpha mask: the cells shown whole
/// as one path, and the fading ones one path for each alpha they share. PowerPoint 16.114 puts
/// each cell edge on the nearest device pixel (the movie's edges at `round(k * 1920 / 54)`), so
/// the cells are drawn crisp.
fn dissolve(bounds: Rect, u: f64) -> Mask {
    let (cw, ch) = (
        bounds.width / noise::DISSOLVE_COLUMNS as f64,
        bounds.height / noise::DISSOLVE_ROWS as f64,
    );
    // Cells by alpha in 255ths, the whole ones under 255.
    let mut by_alpha: BTreeMap<u8, Vec<PathEl>> = BTreeMap::new();
    for (i, r) in noise::dissolve_cells().into_iter().enumerate() {
        // A share in 0..=1 scaled to a byte; the clamp keeps the cast in range.
        let level = libm::round(noise::dissolve_cell_alpha(r, u).clamp(0.0, 1.0) * 255.0) as u8;
        if level == 0 {
            continue;
        }
        let (column, row) = (i % noise::DISSOLVE_COLUMNS, i / noise::DISSOLVE_COLUMNS);
        let cell = Rect::new(
            bounds.x + column as f64 * cw,
            bounds.y + row as f64 * ch,
            cw,
            ch,
        );
        if let Ok(path) = Path::rect(cell) {
            by_alpha
                .entry(level)
                .or_default()
                .extend_from_slice(path.elements());
        }
    }
    let items = by_alpha
        .into_iter()
        .filter_map(|(level, els)| {
            let path = Path::new(els).ok()?;
            let mut cells = PathItem::filled(
                path,
                Fill {
                    paint: Paint::Solid(ResolvedColor::new(
                        Rgb::new(255, 255, 255),
                        f64::from(level) / 255.0,
                    )),
                    rule: FillRule::NonZero,
                },
            );
            cells.edges = EdgeMode::Crisp;
            Some(Item::Path(cells))
        })
        .collect();
    Mask {
        kind: MaskKind::Alpha,
        items,
    }
}

/// A, then B over it seen through `mask`.
fn masked(a: Group, b: Group, mask: Mask) -> Vec<Item> {
    let mut b = b;
    b.mask = Some(Box::new(mask));
    vec![Item::Group(a), Item::Group(b)]
}

/// How far the incoming slide of `p:newsflash` stands turned at first, in radians.
const NEWSFLASH_TURN: f64 = 7.0;

fn faded(mut g: Group, opacity: f64) -> Result<Group, PlaybackError> {
    g.opacity = Opacity::new(opacity.clamp(0.0, 1.0))?;
    Ok(g)
}

fn moved(mut g: Group, dx: f64, dy: f64) -> Group {
    g.transform = Affine::translate(dx, dy);
    g
}

pub(crate) fn black(bounds: Rect) -> Result<Item, PlaybackError> {
    Ok(Item::Path(PathItem::filled(
        Path::rect(bounds)?,
        Fill {
            paint: Paint::Solid(ResolvedColor::opaque(Rgb::new(0, 0, 0))),
            rule: FillRule::NonZero,
        },
    )))
}

/// Alpha stops following a cosine from `a0` at offset `o0` to `a1` at `o1`, in eight pieces.
fn cosine_stops(stops: &mut Vec<(f64, f64)>, o0: f64, a0: f64, o1: f64, a1: f64) {
    for i in 0..=8 {
        let s = f64::from(i) / 8.0;
        stops.push((o0 + (o1 - o0) * s, a0 + (a1 - a0) * cosine(s)));
    }
}

/// An alpha mask over `bounds` along the line `from` to `to`, by `points` (positions along
/// the line from `from`, in its units, and alphas, in order).
fn mask_along(bounds: Rect, from: Point, to: Point, points: &[(f64, f64)]) -> Mask {
    let length = libm::hypot(to.x - from.x, to.y - from.y);
    let alpha_at = |x: f64| -> f64 {
        let Some(first) = points.first() else {
            return 0.0;
        };
        if x <= first.0 {
            return first.1;
        }
        for w in points.windows(2) {
            if x <= w[1].0 {
                let span = w[1].0 - w[0].0;
                return if span > 0.0 {
                    w[0].1 + (w[1].1 - w[0].1) * (x - w[0].0) / span
                } else {
                    w[1].1
                };
            }
        }
        points[points.len() - 1].1
    };
    let stop = |offset: f64, alpha: f64| GradientStop {
        offset,
        color: ResolvedColor::new(Rgb::new(255, 255, 255), alpha.clamp(0.0, 1.0)),
    };
    let mut out = vec![stop(0.0, alpha_at(0.0))];
    for &(x, a) in points {
        if x > 0.0 && x < length {
            out.push(stop(x / length, a));
        }
    }
    out.push(stop(1.0, alpha_at(length)));
    let items = match (Stops::new(out), Path::rect(bounds)) {
        (Ok(stops), Ok(path)) if length > 0.0 => vec![Item::Path(PathItem::filled(
            path,
            Fill {
                paint: Paint::Linear(Box::new(LinearGradient {
                    start: from,
                    end: to,
                    stops,
                    spread: Spread::Pad,
                    transform: Affine::IDENTITY,
                })),
                rule: FillRule::NonZero,
            },
        ))],
        _ => Vec::new(),
    };
    Mask {
        kind: MaskKind::Alpha,
        items,
    }
}

/// The start and end of the slide's extent along a move towards `d`.
fn span(bounds: Rect, d: Toward) -> (Point, Point, f64) {
    let (x0, y0, x1, y1) = (bounds.x, bounds.y, bounds.right(), bounds.bottom());
    match d {
        Toward::Right | Toward::RightUp | Toward::RightDown => {
            (Point::new(x0, y0), Point::new(x1, y0), bounds.width)
        }
        Toward::Left | Toward::LeftUp | Toward::LeftDown => {
            (Point::new(x1, y0), Point::new(x0, y0), bounds.width)
        }
        Toward::Down => (Point::new(x0, y0), Point::new(x0, y1), bounds.height),
        Toward::Up => (Point::new(x0, y1), Point::new(x0, y0), bounds.height),
    }
}

/// When PowerPoint 16.114's zoom window moves, as shares of the transition: its edge's middle
/// runs at a steady rate from the slide's sides at [`ZOOM_FROM`] to the centre at [`ZOOM_TO`]
/// (or back, opening), and the slides hold still before and after
/// (`testing/vrt/cases/playback-transitions`, both directions within a frame).
const ZOOM_FROM: f64 = 0.256;
const ZOOM_TO: f64 = 0.737;

/// The zoom window's edge is soft over this share of the slide's width across and of its
/// height down, the alpha rising linearly across it, the edge in its middle (the movie's 10 to
/// 90 per cent rise is 42 px of 1920 across and 24 of 1080 down).
const ZOOM_EDGE: f64 = 0.0275;

/// How far open the zoom window is at `u`: its size over the slide's, `ZOOM_FROM` and `ZOOM_TO`
/// marking where its edge's middle meets the centre and the slide's sides. It runs on at the
/// same rate until its soft edge has left the slide, from `-ZOOM_EDGE` to `1 + ZOOM_EDGE`, so
/// it starts and ends showing one slide whole.
fn zoom_window(u: f64) -> f64 {
    ((u - ZOOM_FROM) / (ZOOM_TO - ZOOM_FROM)).clamp(-ZOOM_EDGE, 1.0 + ZOOM_EDGE)
}

/// `g` seen through a window about the centre of `bounds`, `size` of the slide's size, its
/// edge soft over [`ZOOM_EDGE`] of each side: one mask across and one down, multiplied.
fn windowed(g: Group, bounds: Rect, size: f64) -> Group {
    let across = |extent: f64| {
        let (half, edge) = (size * extent / 2.0, ZOOM_EDGE * extent);
        let centre = extent / 2.0;
        vec![
            (centre - half - edge / 2.0, 0.0),
            (centre - half + edge / 2.0, 1.0),
            (centre + half - edge / 2.0, 1.0),
            (centre + half + edge / 2.0, 0.0),
        ]
    };
    let shrunk = |points: Vec<(f64, f64)>| {
        // A window narrower than its edge peaks below 1, where its two ramps cross, and one
        // whose edge has passed the centre shows nothing.
        if points[1].0 <= points[2].0 {
            return points;
        }
        let mid = (points[0].0 + points[3].0) / 2.0;
        let rise = points[1].0 - points[0].0;
        let peak = if rise > 0.0 {
            (mid - points[0].0) / rise
        } else {
            0.0
        };
        if peak <= 0.0 {
            return vec![(mid, 0.0)];
        }
        vec![points[0], (mid, peak), points[3]]
    };
    let (from, to, width) = span(bounds, Toward::Right);
    let (top, bottom, height) = span(bounds, Toward::Down);
    let mut inner = g;
    inner.mask = Some(Box::new(mask_along(
        bounds,
        from,
        to,
        &shrunk(across(width)),
    )));
    let mut outer = Group::new(vec![Item::Group(inner)]);
    outer.mask = Some(Box::new(mask_along(
        bounds,
        top,
        bottom,
        &shrunk(across(height)),
    )));
    outer
}

/// The wipe's mask at `u`: a band as wide as the extent, B's alpha falling on a cosine from 1
/// behind it to 0 ahead, its leading edge moving steadily from the start to the extent past
/// the far side.
fn soft_wipe(bounds: Rect, d: Toward, u: f64) -> Mask {
    let (from, to, extent) = span(bounds, d);
    let band = extent;
    let lead = u * (extent + band);
    let mut points = Vec::new();
    cosine_stops(&mut points, lead - band, 1.0, lead, 0.0);
    mask_along(bounds, from, to, &points)
}

/// The comb, fitted to PowerPoint 16.114's movie (`testing/vrt/cases/playback-shaped`): the
/// slide in 7 bands across (horizontal) or 10 down, each band pushing A out and B in, the
/// bands alternating in direction. Across, the bands start one after another from the bottom,
/// `0.046 + 0.048 r` for the band `r` from the bottom, each taking 0.61 of the transition on
/// cubic-bezier(0.55, 0.0, 1.0, 0.92) (mean error 0.025); down, all start at 0.27 and take
/// 0.45 on cubic-bezier(0.55, 0.03, 1.0, 0.96) (mean error 0.018). Every band draws its own
/// copies of the two slides, their keys prefixed with the band's.
fn comb(
    a: &[Item],
    b: &[Item],
    bounds: Rect,
    horizontal: bool,
    u: f64,
) -> Result<Vec<Item>, PlaybackError> {
    let count: u32 = if horizontal { 7 } else { 10 };
    let mut items = Vec::new();
    for k in 0..count {
        let n = f64::from(count);
        let i = f64::from(k);
        let (band, q, sign) = if horizontal {
            let r = n - 1.0 - i;
            let q = cubic_bezier(
                0.5516,
                -0.004,
                0.9993,
                0.9176,
                (u - 0.0464 - 0.0477 * r) / 0.6072,
            );
            let band = Rect::new(
                bounds.x,
                bounds.y + i * bounds.height / n,
                bounds.width,
                bounds.height / n,
            );
            (band, q, if k % 2 == 0 { 1.0 } else { -1.0 })
        } else {
            let q = cubic_bezier(0.5528, 0.0297, 0.9989, 0.9634, (u - 0.2704) / 0.4477);
            let band = Rect::new(
                bounds.x + i * bounds.width / n,
                bounds.y,
                bounds.width / n,
                bounds.height,
            );
            (band, q, if k % 2 == 1 { 1.0 } else { -1.0 })
        };
        let (along, extent) = if horizontal {
            ((1.0, 0.0), bounds.width)
        } else {
            ((0.0, 1.0), bounds.height)
        };
        let prefix = format!("band{k}/");
        let copy = |items: &[Item], tag: &str| -> Result<Vec<Item>, PlaybackError> {
            if k == 0 {
                Ok(items.to_vec())
            } else {
                Ok(prefixed(items, &format!("{prefix}{tag}"))?)
            }
        };
        let shift = |by: f64| Affine::translate(along.0 * by * extent, along.1 * by * extent);
        let mut ga = Group::new(copy(a, "a/")?);
        ga.transform = shift(sign * q);
        let mut gb = Group::new(copy(b, "b/")?);
        gb.transform = shift(-sign * (1.0 - q));
        let g = Group {
            clip: Some(Reveal::clip(Path::rect(band)?)),
            ..Group::new(vec![Item::Group(ga), Item::Group(gb)])
        };
        items.push(Item::Group(g));
    }
    Ok(items)
}

/// The share of `[a, b]` that `u` has passed, clamped.
fn passed(u: f64, a: f64, b: f64) -> f64 {
    ((u - a) / (b - a)).clamp(0.0, 1.0)
}

/// The curve PowerPoint 16.114's cover follows, fitted to its movie
/// (`testing/vrt/cases/playback-transitions` and `playback-shaped`): from a side
/// cubic-bezier(0.71, 0.21, 0.17, 1.05) over [0, 0.97] (mean error 0.012 left, 0.009 up),
/// towards a corner cubic-bezier(0.54, 0.35, 0.12, 1.04) over [-0.09, 1.02] (mean error 0.011).
fn cover_curve(corner: bool, u: f64) -> f64 {
    if corner {
        cubic_bezier(0.5434, 0.3464, 0.1172, 1.0411, passed(u, -0.089, 1.0189))
    } else {
        cubic_bezier(0.7055, 0.2109, 0.1696, 1.0506, passed(u, -0.002, 0.966))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_curves_run_from_zero_to_one() {
        for f in [cosine, quadratic, slide_in] {
            assert!(f(0.0).abs() < 1e-9 && (f(1.0) - 1.0).abs() < 1e-9);
        }
        assert!(
            (cubic_bezier(0.0, 0.0, 1.0, 1.0, 0.3) - 0.3).abs() < 1e-9,
            "the straight curve"
        );
        assert!(
            slide_in(0.25) < 0.1 && slide_in(0.75) > 0.85,
            "slow to leave, fast through the middle"
        );
    }
}
