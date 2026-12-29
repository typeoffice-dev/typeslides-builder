//! The transitions that carry each slide as a card along a course of its own: `p14:flip`,
//! `p14:switch` and `p14:ferris` (`docs/design/playback.md`, 「카드의 진행」).
//!
//! The poses of the cards are read from every frame of PowerPoint 16.114's movies of 4 s
//! (`testing/powerpoint-probes/transition-geometry`) through the camera the other transitions of
//! planes stand before. The courses of the flip and the switch are curves of a few numbers fitted to
//! them; that of the ferris goes through marks of equal steps by a curve without kinks.

use typecore_draw::Rect;

use crate::ease::{Ease, Swing};
use crate::solid::Point3;

/// Where a card stands before the camera.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Pose {
    /// How far its middle has gone from the slide's to the right, down and away from the viewer,
    /// in slide heights.
    pub gone: [f64; 3],
    /// How far it is turned, in degrees: in its own plane clockwise, then its lower side away, then
    /// its right side away.
    pub turned: [f64; 3],
    /// The share of its light left.
    pub light: f64,
}

impl Pose {
    /// The corners of the slide `r` in this pose, as [`crate::layers::flat`] orders them, its size
    /// kept.
    pub(crate) fn corners(&self, r: Rect) -> [Point3; 4] {
        let [roll, lean, turn] = self.turned.map(|a| libm::sincos(a.to_radians()));
        let (cx, cy) = (r.x + r.width / 2.0, r.y + r.height / 2.0);
        let (hw, hh) = (r.width / 2.0, r.height / 2.0);
        [(-hw, -hh), (hw, -hh), (hw, hh), (-hw, hh)].map(|(x, y)| {
            let (x, y) = (x * roll.1 - y * roll.0, x * roll.0 + y * roll.1);
            let (y, depth) = (y * lean.1, y * lean.0);
            let (x, depth) = (x * turn.1 - depth * turn.0, x * turn.0 + depth * turn.1);
            let [right, down, away] = self.gone.map(|g| g * r.height);
            Point3::new(cx + x + right, cy + y + down, -(depth + away))
        })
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
        gone: [0.0, 0.0, mixed(|t, u| t.away.at(u))],
        turned: [0.0, 0.0, if incoming { -leaned } else { leaned }],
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
        gone: [side * aside, 0.0, SWITCH_BACK * away],
        turned: [0.0, 0.0, turn],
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

/// The courses of the ferris in 14 steps of a 24th of the length, those of the outgoing slide from the
/// start and those of the incoming one to the end: how far each has gone to the right, down and
/// away, in slide heights, and how far it is turned as [`Pose::turned`] has it. The outgoing slide
/// passes under the viewer, the incoming one comes from above.
const FERRIS_OUT: [[f64; 15]; 6] = [
    [
        0.0000, 0.0003, 0.0031, 0.0085, 0.0163, 0.0269, 0.0382, 0.0518, 0.0662, 0.0830, 0.0964,
        0.1200, 0.1324, 0.1109, 0.0372,
    ],
    [
        0.0000, 0.0067, 0.0293, 0.0656, 0.1145, 0.1746, 0.2411, 0.3133, 0.3867, 0.4582, 0.5238,
        0.5780, 0.5966, 0.5616, 0.4533,
    ],
    [
        0.0000, -0.0077, -0.0306, -0.0684, -0.1198, -0.1833, -0.2612, -0.3496, -0.4481, -0.5586,
        -0.6687, -0.7785, -0.9351, -1.1081, -1.2697,
    ],
    [
        0.00, 0.07, 0.20, 0.41, 0.73, 1.12, 1.57, 2.02, 2.44, 2.95, 3.44, 4.38, 5.63, 6.77, 7.54,
    ],
    [
        0.00, -0.41, -1.75, -3.66, -6.04, -8.90, -12.32, -15.88, -19.29, -22.60, -24.80, -29.74,
        -37.35, -49.26, -67.25,
    ],
    [
        0.00, 0.10, -0.12, -0.37, -0.68, -1.09, -1.47, -1.88, -2.42, -2.74, -2.17, 0.50, 2.95,
        2.87, -1.30,
    ],
];
const FERRIS_IN: [[f64; 15]; 6] = [
    [
        -1.0489, -0.8822, -0.7814, -0.7111, -0.5789, -0.5060, -0.4167, -0.3124, -0.2266, -0.1514,
        -0.0927, -0.0508, -0.0226, -0.0068, 0.0000,
    ],
    [
        -1.5237, -1.3603, -1.2207, -1.0903, -0.9413, -0.7965, -0.6640, -0.5245, -0.3938, -0.2779,
        -0.1799, -0.1015, -0.0437, -0.0088, 0.0000,
    ],
    [
        0.9826, 0.8682, 0.8646, 0.9077, 0.8621, 0.8580, 0.8096, 0.6969, 0.5687, 0.4265, 0.2909,
        0.1693, 0.0780, 0.0144, 0.0000,
    ],
    [
        -34.28, -33.39, -30.35, -26.19, -22.88, -18.82, -14.76, -11.55, -8.64, -6.11, -3.99, -2.28,
        -0.98, -0.21, 0.00,
    ],
    [
        12.75, 21.97, 24.32, 22.52, 21.46, 20.54, 12.58, 9.74, 7.46, 5.34, 3.50, 1.92, 1.36, 0.20,
        0.00,
    ],
    [
        50.47, 51.14, 46.05, 38.17, 36.89, 28.43, 20.99, 16.64, 11.87, 8.20, 5.22, 2.74, 1.23,
        0.01, 0.00,
    ],
];
/// The share of the length each slide of the ferris is seen for.
const FERRIS_SEEN: f64 = 14.0 / 24.0;

/// Where the outgoing and the incoming slide of the ferris stand at `u`, each while it is seen.
pub(crate) fn ferris(u: f64) -> [Option<Pose>; 2] {
    let pose = |marks: &[[f64; 15]; 6], way: f64| {
        let [right, down, away, roll, lean, turn] = marks.each_ref().map(|m| through(m, way));
        Pose {
            gone: [right, down, away],
            turned: [roll, lean, turn],
            light: 1.0,
        }
    };
    let into = 1.0 - (1.0 - u) / FERRIS_SEEN;
    [
        (u < FERRIS_SEEN).then(|| pose(&FERRIS_OUT, u / FERRIS_SEEN)),
        (into > 0.0).then(|| pose(&FERRIS_IN, into)),
    ]
}

/// The value at `u` of the curve through `marks` at equal steps from 0 to 1: a cubic between two
/// marks, each passed at the slope between its neighbours.
fn through<const N: usize>(marks: &[f64; N], u: f64) -> f64 {
    let last = N - 1;
    let at = u.clamp(0.0, 1.0) * last as f64;
    let i = (at as usize).min(last.saturating_sub(1));
    let t = at - i as f64;
    let slope = |k: usize| {
        let (lo, hi) = (k.saturating_sub(1), (k + 1).min(last));
        (marks[hi] - marks[lo]) / (hi - lo) as f64
    };
    let (a, b) = (marks[i], marks[i + 1]);
    let (t2, t3) = (t * t, t * t * t);
    (2.0 * t3 - 3.0 * t2 + 1.0) * a
        + (t3 - 2.0 * t2 + t) * slope(i)
        + (3.0 * t2 - 2.0 * t3) * b
        + (t3 - t2) * slope(i + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_course_passes_its_marks_and_bends_without_a_kink() {
        let marks = [0.0, 1.0, 1.0, 0.0];
        for (i, mark) in marks.iter().enumerate() {
            assert!((through(&marks, i as f64 / 3.0) - mark).abs() < 1e-12);
        }
        // Over the middle it goes past the two equal marks, by the same slope on each side.
        assert!((through(&marks, 0.5) - 1.125).abs() < 1e-12);
        assert!((through(&marks, 2.0) - 0.0).abs() < 1e-12);
    }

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
        let still = |p: &Pose| p.gone.iter().chain(&p.turned).all(|v| v.abs() < 1e-9);
        let (flipped, incoming) = flip(1.0, 1.5);
        assert!(incoming && still(&flipped));
        let ([_, into], swapped) = switch(1.0, 1.5);
        assert!(swapped && still(&into));
        let [out, into] = ferris(1.0);
        assert!(out.is_none() && into.is_some_and(|p| still(&p)));
    }

    #[test]
    fn a_turned_card_leans_its_right_and_lower_side_away() {
        let r = Rect::new(0.0, 0.0, 200.0, 100.0);
        let turned = |turned: [f64; 3]| {
            Pose {
                turned,
                ..Pose::default()
            }
            .corners(r)
        };
        let [left, right, ..] = turned([0.0, 0.0, 90.0]);
        assert!((left.z - 100.0).abs() < 1e-9 && (right.z + 100.0).abs() < 1e-9);
        let [top, _, _, bottom] = turned([0.0, 90.0, 0.0]);
        assert!((top.z - 50.0).abs() < 1e-9 && (bottom.z + 50.0).abs() < 1e-9);
        // Clockwise: the upper left corner goes up to the upper right.
        let [corner, ..] = turned([90.0, 0.0, 0.0]);
        assert!((corner.x - 150.0).abs() < 1e-9 && (corner.y + 50.0).abs() < 1e-9);
    }
}
