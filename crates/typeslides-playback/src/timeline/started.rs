//! The children of a container that have started, as it plays them out in the order they start.

use std::cmp::Ordering;
use std::collections::BinaryHeap;

use super::Behaviour;
use super::reader::stop;
use crate::ends::NodeTime;
use crate::time::Fill;

/// A child that has started in its container: its time and what it changes.
pub(super) struct Play {
    pub time: NodeTime,
    pub fill: Fill,
    pub behaviours: Vec<Behaviour>,
}

impl Play {
    /// Whether the child still plays at `at`.
    pub fn plays_at(&self, at: f64) -> bool {
        self.time.end.is_none_or(|end| end > at)
    }

    /// Stops the child at `at` where it stands, its `fill` keeping or removing what it changed.
    fn stop(&mut self, at: f64) {
        self.time.end = Some(at);
        stop(&mut self.behaviours, at, self.fill);
    }
}

/// The end a child had when it started for the `start`-th time in its container.
#[derive(Debug)]
struct End {
    at: Option<f64>,
    child: usize,
    start: usize,
}

impl Ord for End {
    /// One that does not end comes after every one that does.
    fn cmp(&self, other: &Self) -> Ordering {
        let at = match (self.at, other.at) {
            (Some(a), Some(b)) => a.total_cmp(&b),
            (a, b) => a.is_none().cmp(&b.is_none()),
        };
        at.then_with(|| self.start.cmp(&other.start))
    }
}

impl PartialOrd for End {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for End {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for End {}

/// The children of one container by their places in it. A start costs no more in a container of many
/// children than the logarithm of their number.
pub(super) struct Started {
    /// Each child's last start: which start of the container's it was, and what it plays.
    plays: Vec<Option<(usize, Play)>>,
    /// The ends of the starts so far, those of a start a later one took the place of among them until
    /// they come to the top.
    ends: BinaryHeap<End>,
    starts: usize,
    /// The child started last.
    latest: Option<usize>,
}

impl Started {
    pub fn among(children: usize) -> Self {
        Self {
            plays: (0..children).map(|_| None).collect(),
            ends: BinaryHeap::new(),
            starts: 0,
            latest: None,
        }
    }

    /// Whether no child has started.
    pub fn is_empty(&self) -> bool {
        self.starts == 0
    }

    pub fn of(&self, child: usize) -> Option<&Play> {
        self.plays[child].as_ref().map(|(_, play)| play)
    }

    /// Whether a child still plays at `at`.
    pub fn any_plays_at(&mut self, at: f64) -> bool {
        while let Some(end) = self.ends.peek() {
            let last = self.plays[end.child].as_ref().map(|(start, _)| *start);
            if last == Some(end.start) {
                return end.at.is_none_or(|end| end > at);
            }
            self.ends.pop();
        }
        false
    }

    /// Starts `child`, taking what it played before away.
    pub fn start(&mut self, child: usize, play: Play) {
        self.ends.push(End {
            at: play.time.end,
            child,
            start: self.starts,
        });
        self.plays[child] = Some((self.starts, play));
        self.starts += 1;
        self.latest = Some(child);
    }

    /// Stops the child started last at `at`, unless that is `child`. In a container that plays one
    /// at a time and starts them in the order of time, no other can still play.
    pub fn stop_before(&mut self, child: usize, at: f64) {
        let Some(latest) = self.latest.filter(|latest| *latest != child) else {
            return;
        };
        if let Some((start, play)) = self.plays[latest].as_mut().filter(|(_, p)| p.plays_at(at)) {
            play.stop(at);
            // Its new end counts, and the one it had does not. It is still the last to have started.
            *start = self.starts;
            self.ends.push(End {
                at: Some(at),
                child: latest,
                start: self.starts,
            });
            self.starts += 1;
        }
    }

    /// What the children play, in the order they started last.
    pub fn in_order(self) -> Vec<Play> {
        let mut plays: Vec<(usize, Play)> = self.plays.into_iter().flatten().collect();
        plays.sort_by_key(|(start, _)| *start);
        plays.into_iter().map(|(_, play)| play).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn play(begin: f64, end: Option<f64>) -> Play {
        Play {
            time: NodeTime { begin, end },
            fill: Fill::Hold,
            behaviours: Vec::new(),
        }
    }

    /// Twelve children started over and over, one at a time or side by side: the answers are those of
    /// going through all of them.
    #[test]
    fn the_children_that_play_and_their_order_are_those_of_a_look_at_each() {
        for alone in [false, true] {
            let mut started = Started::among(12);
            let mut ends: Vec<(usize, f64, Option<f64>)> = Vec::new();
            let mut number: u32 = 7;
            for step in 0..4000 {
                number = number.wrapping_mul(1_103_515_245).wrapping_add(12345);
                let drawn = number >> 16;
                let (child, at) = (drawn as usize % 12, f64::from(step));
                let plays = ends
                    .iter()
                    .any(|(_, _, end)| end.is_none_or(|end| end > at));
                assert_eq!(started.any_plays_at(at), plays, "{step}");
                if alone {
                    started.stop_before(child, at);
                    for (other, _, end) in &mut ends {
                        if *other != child && end.is_none_or(|end| end > at) {
                            *end = Some(at);
                        }
                    }
                }
                let lasts = drawn / 12 % 9;
                let end = (lasts < 8 || step % 500 != 0).then(|| at + f64::from(lasts) / 2.0);
                started.start(child, play(at, end));
                ends.retain(|(other, _, _)| *other != child);
                ends.push((child, at, end));
            }
            let order: Vec<_> = started
                .in_order()
                .iter()
                .map(|p| (p.time.begin, p.time.end))
                .collect();
            let plain: Vec<_> = ends.iter().map(|(_, begin, end)| (*begin, *end)).collect();
            assert_eq!(order, plain);
        }
    }

    /// Going through all of them at each start would be 90 thousand million looks.
    #[test]
    fn a_start_among_300000_children_does_not_go_through_them() {
        const CHILDREN: u32 = 300_000;
        let mut started = Started::among(CHILDREN as usize);
        for child in 0..CHILDREN {
            let at = f64::from(child);
            assert!(!started.any_plays_at(at));
            started.stop_before(child as usize, at);
            started.start(child as usize, play(at, Some(at + 0.5)));
        }
        assert_eq!(started.in_order().len(), CHILDREN as usize);
    }
}
