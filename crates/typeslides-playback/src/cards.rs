//! The transitions that carry each slide as a card along a course of its own: `p14:flip` and
//! `p14:switch` (`docs/design/playback.md`, 「카드의 진행」).
//!
//! The poses of the cards are read from every frame of PowerPoint 16.114's movies of 4 s
//! (`testing/powerpoint-probes/transition-geometry`) through the camera the other transitions of
//! planes stand before, and each course is a curve of a few numbers fitted to them.

use typecore_draw::Rect;

use crate::ease::{Ease, Swing};
use crate::solid::Point3;

/// Where a card stands before the camera.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Pose {
    /// How far its middle has gone from the slide's to the right and away from the viewer, in slide
    /// heights.
    pub aside: f64,
    pub away: f64,
    /// How far its right side is turned away about its upright middle line, in degrees.
    pub turned: f64,
    /// The share of its light left.
    pub light: f64,
}

impl Pose {
    /// The corners of the slide `r` in this pose, as [`crate::layers::flat`] orders them, its size
    /// kept.
    pub(crate) fn corners(&self, r: Rect) -> [Point3; 4] {
        let (sin, cos) = libm::sincos(self.turned.to_radians());
        let middle = r.x + r.width / 2.0 + self.aside * r.height;
        let (half, away) = (r.width / 2.0, self.away * r.height);
        [
            (-half, r.y),
            (half, r.y),
            (half, r.bottom()),
            (-half, r.bottom()),
        ]
        .map(|(x, y)| Point3::new(middle + x * cos, y, -(x * sin + away)))
    }
}

/// The flip on one shape of slide: how far the card has turned, a share of half a turn, and how far
/// away it stands.
struct Turning {
    turn: Ease,
    away: Swing,
}

/// The flip on slides of 16:9 (within 2.4 degrees and 0.015 of the poses read) and of 4:3 (1.6 and
/// 0.028).
const FLIP_WIDE: Turning = Turning {
    turn: Ease {
        over: (0.062, 0.885),
        bend: [0.669, 0.0, 0.269, 1.0],
    },
    away: Swing {
        most: 0.385,
        bend: [0.673, 0.122, 0.241, 0.982],
    },
};
const FLIP_NARROW: Turning = Turning {
    turn: Ease {
        over: (0.026, 0.935),
        bend: [0.681, 0.0, 0.257, 1.0],
    },
    away: Swing {
        most: 0.229,
        bend: [0.361, 0.003, 0.498, 1.004],
    },
};

/// The light left on the flip's card when it leans by `degrees` from facing the viewer (within 0.01).
fn flip_light(degrees: f64) -> f64 {
    0.708 + 0.277 * libm::pow(libm::cos(degrees.to_radians()).max(0.0), 1.58)
}

/// The flip's card at `u` on slides `aspect` times as wide as high, its right side going away, and
/// whether it shows the incoming slide. Between the two shapes of slide measured the courses mix
/// evenly, past them the nearer one stands.
pub(crate) fn flip(u: f64, aspect: f64) -> (Pose, bool) {
    let (narrow, wide) = (4.0 / 3.0, 16.0 / 9.0);
    let mix = ((aspect - narrow) / (wide - narrow)).clamp(0.0, 1.0);
    let mixed = |value: fn(&Turning, f64) -> f64| {
        value(&FLIP_NARROW, u) * (1.0 - mix) + value(&FLIP_WIDE, u) * mix
    };
    let turn = mixed(|t, u| 180.0 * t.turn.at(u));
    let incoming = turn >= 90.0;
    let leaned = if incoming { 180.0 - turn } else { turn };
    let pose = Pose {
        aside: 0.0,
        away: mixed(|t, u| t.away.at(u)),
        turned: if incoming { -leaned } else { leaned },
        light: flip_light(leaned),
    };
    (pose, incoming)
}

/// How far the cards of the switch go aside on slides of 16:9, in slide heights, the outgoing one to
/// the right and the incoming one as far to the left (within 0.005 of the poses read). It grows
/// with the slide's width; how far away they stand goes by its height.
const SWITCH_ASIDE: Swing = Swing {
    most: 0.878,
    bend: [0.348, 0.033, 0.718, 0.993],
};
/// How far the right side of the outgoing card is turned away and that of the incoming one, in degrees
/// (within 0.25).
const SWITCH_TURN: [Swing; 2] = [
    Swing {
        most: -16.63,
        bend: [0.31, 0.004, 0.699, 0.929],
    },
    Swing {
        most: 14.10,
        bend: [0.439, 0.099, 0.65, 0.944],
    },
];
/// How far away the card behind stands, and how the outgoing card goes there and the incoming one
/// leaves it (within 0.005).
const SWITCH_BACK: f64 = 0.33;
const SWITCH_AWAY: Ease = Ease {
    over: (0.11, 0.863),
    bend: [0.835, 0.344, 0.641, 0.654],
};
const SWITCH_NEARER: Ease = Ease {
    over: (0.229, 0.964),
    bend: [0.001, 0.116, 0.808, 1.0],
};
/// When the incoming card comes to stand before the outgoing one.
const SWITCHED: f64 = 0.585;

/// The light left on a card of the switch turned by `degrees` (within 0.011).
fn switch_light(degrees: f64) -> f64 {
    0.98 - 0.067 * libm::pow(degrees.abs() / 16.8, 2.47)
}

/// The two cards of the switch at `u` on slides `aspect` times as wide as high, the outgoing one
/// first, and whether the incoming one is in front.
pub(crate) fn switch(u: f64, aspect: f64) -> ([Pose; 2], bool) {
    let aside = SWITCH_ASIDE.at(u) * aspect * 9.0 / 16.0;
    let card = |side: f64, away: f64, turn: f64| Pose {
        aside: side * aside,
        away: SWITCH_BACK * away,
        turned: turn,
        light: switch_light(turn),
    };
    let [out, into] = SWITCH_TURN.each_ref().map(|t| t.at(u));
    (
        [
            card(1.0, SWITCH_AWAY.at(u), out),
            card(-1.0, 1.0 - SWITCH_NEARER.at(u), into),
        ],
        u >= SWITCHED,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_card_at_rest_covers_the_slide() {
        let r = Rect::new(10.0, 20.0, 1600.0, 900.0);
        let rest = Pose::default().corners(r);
        for (found, expected) in
            rest.iter()
                .zip([(10.0, 20.0), (1610.0, 20.0), (1610.0, 920.0), (10.0, 920.0)])
        {
            assert!((found.x - expected.0).abs() < 1e-9 && (found.y - expected.1).abs() < 1e-9);
            assert!(found.z.abs() < 1e-9);
        }
        // Every course ends at rest.
        let still = |p: &Pose| [p.aside, p.away, p.turned].iter().all(|v| v.abs() < 1e-9);
        let (flipped, incoming) = flip(1.0, 1.5);
        assert!(incoming && still(&flipped), "{flipped:?}");
        let ([_, into], swapped) = switch(1.0, 1.5);
        assert!(swapped && still(&into), "{into:?}");
    }

    #[test]
    fn a_turned_card_leans_its_right_side_away() {
        let r = Rect::new(0.0, 0.0, 200.0, 100.0);
        let card = Pose {
            aside: 0.5,
            away: 0.2,
            turned: 90.0,
            light: 1.0,
        };
        let [left, right, ..] = card.corners(r);
        assert!((left.x - 150.0).abs() < 1e-9 && (right.x - 150.0).abs() < 1e-9);
        assert!((left.z - 80.0).abs() < 1e-9 && (right.z + 120.0).abs() < 1e-9);
    }
}
