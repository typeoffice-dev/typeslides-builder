//! How far a slide has gone in the transitions that slide it whole: the cover, the pull and the
//! comb (`docs/design/playback.md`, 「덮기, 당기기와 빗의 진행」), read at the moving edge in PowerPoint
//! 16.114's movies of 4 s and stated by curves of a few numbers.

use crate::ease::Ease;

const fn ease(from: f64, to: f64, bend: [f64; 4]) -> Ease {
    Ease {
        over: (from, to),
        bend,
    }
}

/// The cover towards a side, across and down (at most 0.008 of the way from the movie).
const COVER: [Ease; 2] = [
    ease(0.052, 0.915, [0.683, -0.028, 0.358, 1.0]),
    ease(0.134, 0.907, [0.617, 0.114, 0.332, 1.0]),
];
/// The cover towards a corner (at most 0.016).
const CORNER_COVER: [Ease; 2] = [
    ease(0.06, 0.894, [0.441, 0.655, 0.249, 0.959]),
    ease(0.053, 0.889, [0.449, 0.655, 0.253, 0.956]),
];
/// The pull towards a side (at most 0.007).
const PULL: [Ease; 2] = [
    ease(-0.001, 0.976, [0.685, 0.001, 0.349, 1.043]),
    ease(0.043, 0.911, [0.691, 0.0, 0.365, 1.0]),
];
/// The pull towards a corner, over the share [`CORNER_PULL_LASTS`] of the length (at most 0.007).
const CORNER_PULL: [Ease; 2] = [
    ease(0.027, 0.925, [0.698, 0.0, 0.358, 0.889]),
    ease(0.018, 0.957, [0.69, 0.0, 0.341, 0.893]),
];
const CORNER_PULL_LASTS: f64 = 23.0 / 47.0;

/// The shares of the way done at `u` along `course`, across and down. Past its place the slide stands.
fn at(course: &[Ease; 2], u: f64) -> (f64, f64) {
    let [across, down] = course.each_ref().map(|e| e.at(u).clamp(0.0, 1.0));
    (across, down)
}

/// How far the incoming slide has come at `u`, across and down, in shares of the slide, towards a
/// side or, `corner`, a corner.
pub(crate) fn cover(corner: bool, u: f64) -> (f64, f64) {
    at(if corner { &CORNER_COVER } else { &COVER }, u)
}

/// How far the outgoing slide has gone at `u`, as [`cover`] gives it.
pub(crate) fn pull(corner: bool, u: f64) -> (f64, f64) {
    if corner {
        at(&CORNER_PULL, u / CORNER_PULL_LASTS)
    } else {
        at(&PULL, u)
    }
}

/// The bands a comb across or down has, when the first of them starts, how far apart they start and
/// how long each takes (at most 0.001 of the way from the movie). The bands across start one after
/// another from the lowest, those down all at once.
const ACROSS: (u32, f64, f64, f64) = (7, 0.020, 0.0476, 0.6287);
const DOWN: (u32, f64, f64, f64) = (10, 0.162, 0.0, 0.4716);

/// How many bands a comb has.
pub(crate) fn comb_bands(across: bool) -> u32 {
    if across { ACROSS.0 } else { DOWN.0 }
}

/// How far the band `rank`, counted from the first to start, has gone at `u`: it speeds up evenly
/// from rest until it is off the slide.
pub(crate) fn comb(across: bool, rank: u32, u: f64) -> f64 {
    let (_, start, apart, length) = if across { ACROSS } else { DOWN };
    let passed = ((u - start - apart * f64::from(rank)) / length).clamp(0.0, 1.0);
    passed * passed
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(found: (f64, f64), expected: (f64, f64)) {
        assert!(
            (found.0 - expected.0).abs() < 0.01 && (found.1 - expected.1).abs() < 0.01,
            "{found:?}, {expected:?} expected"
        );
    }

    #[test]
    fn a_cover_and_a_pull_pass_the_middle_together() {
        near(cover(false, 0.5), (0.5012, 0.5228));
        near(pull(false, 0.5), (0.5180, 0.5162));
    }

    #[test]
    fn a_corner_pull_is_over_at_half_the_length_and_a_corner_cover_leads() {
        near(pull(true, 0.25), (0.5093, 0.4989));
        near(pull(true, 0.49), (1.0, 1.0));
        near(cover(true, 0.25), (0.4123, 0.4193));
    }

    #[test]
    fn every_course_runs_from_the_edge_to_the_place() {
        for corner in [false, true] {
            near(cover(corner, 0.0), (0.0, 0.0));
            near(cover(corner, 1.0), (1.0, 1.0));
            near(pull(corner, 0.0), (0.0, 0.0));
            near(pull(corner, 1.0), (1.0, 1.0));
        }
    }

    #[test]
    fn a_combs_band_speeds_up_until_it_is_off_the_slide() {
        assert!((comb(false, 0, 0.5) - 0.5138).abs() < 1e-3);
        assert_eq!(comb(false, 9, 0.64), 1.0);
        assert!((comb(true, 0, 0.5) - 0.5829).abs() < 1e-3);
        assert!((comb(true, 6, 0.5) - 0.0956).abs() < 1e-3);
        assert_eq!(comb(true, 6, 0.94), 1.0);
    }
}
