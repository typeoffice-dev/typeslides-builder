//! The lanes the clips of a step are drawn in (`docs/design/playback.md`, 「시작 묶음과 클립」).
//! A lane means nothing: it only keeps two clips that play at once from covering each other.

/// What a clip takes of the lanes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Taken {
    /// From when to when it shows, in ms from the start of its step.
    pub start: f64,
    pub end: f64,
    /// How many lanes under each other it takes: one, and one more for each part it is opened
    /// into.
    pub lanes: usize,
}

/// The top lane of each of `clips`, and how many lanes they take together. Each clip in turn takes
/// the first lanes that are free from its start on, so a clip keeps its lane whatever comes after
/// it in the timing. A clip of no length takes a millisecond, the least a file counts.
#[must_use]
pub fn pack(clips: impl IntoIterator<Item = Taken>) -> (Vec<usize>, usize) {
    // When each lane is free again.
    let mut free: Vec<f64> = Vec::new();
    let tops = clips
        .into_iter()
        .map(|clip| {
            let lanes = clip.lanes.max(1);
            let taken = |lane: usize| free.get(lane).is_some_and(|end| *end > clip.start + SAME);
            let mut top = 0;
            while let Some(under) = (top..top + lanes).rev().find(|lane| taken(*lane)) {
                top = under + 1;
            }
            if free.len() < top + lanes {
                free.resize(top + lanes, f64::NEG_INFINITY);
            }
            free[top..top + lanes].fill(clip.end.max(clip.start + 1.0));
            top
        })
        .collect();
    (tops, free.len())
}

/// Two times nearer than this, in ms, are one: a sum of fractions misses by less.
const SAME: f64 = 1e-6;

#[cfg(test)]
mod tests {
    use super::*;

    fn taken(start: f64, end: f64) -> Taken {
        Taken {
            start,
            end,
            lanes: 1,
        }
    }

    #[test]
    fn a_clip_takes_the_first_lane_free_from_its_start() {
        let (tops, lanes) = pack([
            taken(0.0, 500.0),
            taken(0.0, 400.0),
            taken(250.0, 750.0),
            taken(750.0, 1250.0),
            taken(750.0, 1550.0),
            taken(1550.0, 2550.0),
        ]);
        assert_eq!(tops, [0, 1, 2, 0, 1, 0]);
        assert_eq!(lanes, 3);
    }

    #[test]
    fn a_clip_added_at_the_end_moves_none_before_it() {
        let clips = [taken(0.0, 500.0), taken(100.0, 200.0), taken(300.0, 900.0)];
        let (before, _) = pack(clips);
        let (after, _) = pack(clips.into_iter().chain([taken(0.0, 1000.0)]));
        assert_eq!(after[..3], before[..]);
    }

    #[test]
    fn a_clip_opened_into_its_parts_keeps_the_lanes_under_it() {
        let opened = Taken {
            start: 100.0,
            end: 900.0,
            lanes: 3,
        };
        let (tops, lanes) = pack([
            taken(0.0, 200.0),
            opened,
            taken(200.0, 400.0),
            taken(200.0, 400.0),
        ]);
        assert_eq!(tops, [0, 1, 0, 4]);
        assert_eq!(lanes, 5);
    }

    #[test]
    fn two_clips_of_no_length_at_one_time_do_not_cover_each_other() {
        assert_eq!(pack([taken(5.0, 5.0), taken(5.0, 5.0)]), (vec![0, 1], 2));
        assert_eq!(pack([]), (Vec::new(), 0));
    }
}
