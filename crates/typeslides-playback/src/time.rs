//! The time of one node of a timing tree: when it starts, how one play maps to its progress
//! and what it leaves when it ends (ECMA-376 Part 1, 19.5; SMIL's timing model, which the
//! standard follows).
//!
//! Times are milliseconds from the start of the step or trigger sequence the node plays in.

use std::f64::consts::PI;
use std::sync::Arc;

/// Whether a node's value outlasts its active time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fill {
    /// The end value holds (`hold`, `freeze`).
    Hold,
    /// The value goes when the node ends (`remove`, `transition`).
    Remove,
}

/// How many times a node plays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Repeat {
    /// This many plays, fractions allowed.
    Count(f64),
    /// Until something ends it: the next click, or the slide.
    Indefinite,
}

/// A node's time: its start and the shape of its plays.
#[derive(Clone, Debug, PartialEq)]
pub struct Timing {
    /// The start, in ms.
    pub begin: f64,
    /// One play's length (`dur`); `None` for `indefinite`.
    pub simple: Option<f64>,
    pub repeat: Repeat,
    /// The most the repeats may last (`repeatDur`), in the node's own time.
    pub repeat_dur: Option<f64>,
    /// Whether each play runs forwards then backwards (`autoRev`).
    pub auto_rev: bool,
    /// The share of a play spent speeding up (`accel`) and slowing down (`decel`).
    pub accel: f64,
    pub decel: f64,
    /// The speed (`spd`): 1 plays at the stated pace.
    pub speed: f64,
    pub fill: Fill,
    /// The end an ancestor imposes, and whether the values it cuts hold after it.
    pub cut: Option<(f64, Fill)>,
    /// The acceleration of an ancestor (`accel`, `decel` on an effect's `p:par`, as
    /// PowerPoint writes them for a motion path), which reshapes the time its children see.
    pub warp: Option<Warp>,
    /// The repeats of an ancestor (`repeatCount`, `repeatDur` on an effect's `p:par`, as
    /// PowerPoint writes them for a repeated effect), which play its children again.
    pub looped: Option<Loop>,
    /// The node's time filter (`tmFilter`), which bends each play's progress.
    pub filter: Option<TimeFilter>,
    /// An ancestor's time filter (`tmFilter` on an effect's `p:par`), which bends the time its
    /// children see.
    pub bend: Option<Bend>,
}

/// An ancestor's time filter: over `length` ms from `begin`, its children see the time
/// `begin + length * filter((t - begin) / length)`.
#[derive(Clone, Debug, PartialEq)]
pub struct Bend {
    pub begin: f64,
    pub length: f64,
    pub filter: TimeFilter,
}

impl Bend {
    /// The time the children see at `t`.
    #[must_use]
    pub fn apply(&self, t: f64) -> f64 {
        if self.length <= 0.0 || t <= self.begin || t >= self.begin + self.length {
            return t;
        }
        self.begin + self.length * self.filter.apply((t - self.begin) / self.length)
    }
}

/// A time filter (`tmFilter`): points `(time, progress)` across one play, both 0 to 1, in
/// order of time; the progress at a time lies on the straight line between the two points
/// around it.
#[derive(Clone, Debug, PartialEq)]
pub struct TimeFilter(Arc<[(f64, f64)]>);

impl TimeFilter {
    /// The filter `text` writes as `time,progress` pairs separated by `;`; `None` when a pair
    /// does not read, a number is outside 0 to 1, the times go back, or fewer than two pairs
    /// are given.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let mut points = Vec::new();
        for pair in text.split(';') {
            let pair = pair.trim();
            if pair.is_empty() {
                continue;
            }
            let (t, p) = pair.split_once(',')?;
            let (t, p) = (t.trim().parse::<f64>().ok()?, p.trim().parse::<f64>().ok()?);
            if !(0.0..=1.0).contains(&t) || !(0.0..=1.0).contains(&p) {
                return None;
            }
            if points.last().is_some_and(|&(last, _)| t < last) {
                return None;
            }
            points.push((t, p));
        }
        (points.len() >= 2).then(|| Self(points.into()))
    }

    /// The progress at `u` through a play.
    #[must_use]
    pub fn apply(&self, u: f64) -> f64 {
        let points = &self.0;
        let Some(&(first_t, first_p)) = points.first() else {
            return u;
        };
        if u <= first_t {
            return first_p;
        }
        for pair in points.windows(2) {
            let ((t0, p0), (t1, p1)) = (pair[0], pair[1]);
            if u <= t1 {
                return if t1 > t0 {
                    p0 + (p1 - p0) * (u - t0) / (t1 - t0)
                } else {
                    p1
                };
            }
        }
        points.last().map_or(u, |&(_, p)| p)
    }
}

/// An ancestor's repeats: from `begin`, its children see the time within the current play
/// of `period` ms, until `until` (the last play's end; `None` repeats until something else ends
/// it).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Loop {
    pub begin: f64,
    pub period: f64,
    pub until: Option<f64>,
}

impl Loop {
    /// The time the children see at `t`; a time ending a play is seen as that play's end.
    #[must_use]
    pub fn apply(&self, t: f64) -> f64 {
        if t <= self.begin || self.period <= 0.0 {
            return t;
        }
        let t = self.until.map_or(t, |u| t.min(u));
        let elapsed = t - self.begin;
        let within = elapsed % self.period;
        if within == 0.0 {
            self.begin + self.period
        } else {
            self.begin + within
        }
    }
}

/// An ancestor's acceleration: over `length` ms from `begin`, its children see the time
/// `begin + length * ease((t - begin) / length)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Warp {
    pub begin: f64,
    pub length: f64,
    pub accel: f64,
    pub decel: f64,
}

impl Warp {
    /// The time the children see at `t`.
    #[must_use]
    pub fn apply(&self, t: f64) -> f64 {
        if self.length <= 0.0 || t <= self.begin || t >= self.begin + self.length {
            return t;
        }
        let u = (t - self.begin) / self.length;
        self.begin + self.length * ease(u, self.accel, self.decel)
    }
}

/// Where a node stands at a time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase {
    /// Not started.
    Before,
    /// Playing, at this progress through its play (0 to 1, after `accel` and `decel`).
    Active(f64),
    /// Ended, holding this progress.
    Held(f64),
    /// Ended, its value gone.
    Gone,
}

impl Phase {
    /// The progress the node gives a value at, if it gives one.
    #[cfg(test)]
    #[must_use]
    pub fn progress(self) -> Option<f64> {
        match self {
            Self::Active(p) | Self::Held(p) => Some(p),
            Self::Before | Self::Gone => None,
        }
    }
}

impl Timing {
    /// A node starting at `begin` that plays once for `simple` ms and holds.
    #[cfg(test)]
    #[must_use]
    pub fn once(begin: f64, simple: f64) -> Self {
        Self {
            begin,
            simple: Some(simple),
            repeat: Repeat::Count(1.0),
            repeat_dur: None,
            auto_rev: false,
            accel: 0.0,
            decel: 0.0,
            speed: 1.0,
            fill: Fill::Hold,
            cut: None,
            warp: None,
            looped: None,
            filter: None,
            bend: None,
        }
    }

    /// One play's length with its reverse half, in the node's own time.
    fn iteration(&self) -> Option<f64> {
        self.simple.map(|d| if self.auto_rev { 2.0 * d } else { d })
    }

    /// The active duration in the node's own time; `None` when it has no end of its own.
    fn active_local(&self) -> Option<f64> {
        let iteration = self.iteration()?;
        let repeated = match self.repeat {
            Repeat::Count(n) => Some(iteration * n.max(0.0)),
            Repeat::Indefinite => None,
        };
        match (repeated, self.repeat_dur) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (Some(a), None) => Some(a),
            (None, b) => b,
        }
    }

    /// When the node's active time ends, cut by its ancestors; `None` when nothing ends it.
    #[must_use]
    pub fn end(&self) -> Option<f64> {
        let own = match self.looped {
            Some(l) => l.until,
            None => self
                .active_local()
                .map(|a| self.begin + a / self.speed.max(f64::MIN_POSITIVE)),
        };
        match (own, self.cut) {
            (Some(a), Some((c, _))) => Some(a.min(c)),
            (Some(a), None) => Some(a),
            (None, Some((c, _))) => Some(c),
            (None, None) => None,
        }
    }

    /// The node's phase at `t`.
    #[must_use]
    pub fn phase(&self, t: f64) -> Phase {
        // An ancestor's cut is in the ancestor's time, before its repeats and acceleration. A
        // node stopped by the next click holds where a whole play leaves it.
        if let Some((cut, fill)) = self.cut
            && t >= cut
        {
            let at = if cut.is_finite() {
                cut
            } else {
                self.begin + self.simple.unwrap_or(0.0) / self.speed.max(f64::MIN_POSITIVE)
            };
            return match (self.inner_phase(at), fill) {
                (Phase::Before, _) => Phase::Before,
                (_, Fill::Remove) => Phase::Gone,
                (Phase::Active(p) | Phase::Held(p), Fill::Hold) => Phase::Held(p),
                (Phase::Gone, Fill::Hold) => Phase::Gone,
            };
        }
        self.inner_phase(t)
    }

    /// The phase at `t` past the ancestors' repeats and acceleration.
    fn inner_phase(&self, t: f64) -> Phase {
        let t = self.looped.map_or(t, |l| l.apply(t));
        let t = match self.warp {
            Some(w) if t.is_finite() => w.apply(t),
            _ => t,
        };
        let t = match &self.bend {
            Some(b) if t.is_finite() => b.apply(t),
            _ => t,
        };
        if t < self.begin {
            return Phase::Before;
        }
        self.phase_uncut(t)
    }

    fn phase_uncut(&self, t: f64) -> Phase {
        let local = (t - self.begin) * self.speed;
        let active = self.active_local();
        if let Some(a) = active
            && local >= a
        {
            return match self.fill {
                Fill::Remove => Phase::Gone,
                Fill::Hold => Phase::Held(self.progress_at(a, true)),
            };
        }
        Phase::Active(self.progress_at(local, false))
    }

    /// The progress `local` ms into the node's active time; `at_end` for the value it ends
    /// on, where a whole number of plays ends at the end of the last one.
    fn progress_at(&self, local: f64, at_end: bool) -> f64 {
        let (Some(simple), Some(iteration)) = (self.simple, self.iteration()) else {
            return 0.0;
        };
        if simple <= 0.0 {
            return 1.0;
        }
        let mut within = local % iteration;
        if at_end && within == 0.0 && local > 0.0 {
            within = iteration;
        }
        let mut u = within / simple;
        if self.auto_rev && u > 1.0 {
            u = 2.0 - u;
        }
        self.eased(u.clamp(0.0, 1.0))
    }

    fn eased(&self, u: f64) -> f64 {
        let eased = ease(u, self.accel, self.decel);
        self.filter.as_ref().map_or(eased, |f| f.apply(eased))
    }
}

/// `u` through PowerPoint's acceleration and deceleration: the speed rises over the first `a`
/// of the play and falls over the last `b` as a raised cosine (`(1 - cos)/2`), steady between,
/// at the peak that ends the play at 1. `a` is capped at 1 and `b` at `1 - a`.
///
/// PowerPoint 16.114 eases every time node this way, not with SMIL's steady acceleration: in
/// the speeding ramp the progress is `v/2 * (u - a/pi * sin(pi u / a))`, in the middle
/// `v a/2 + v (u - a)`, and the slowing ramp mirrors the first, with `v = 1 / (1 - (a + b)/2)`
/// Measured on a motion path
/// played by word with `accel` and `decel` of 50 % over 600 ms: PowerPoint's movie frames at
/// 175, 179, 188, 205, 231, 266, 309, 358 and 410 px, this ease within 0.6 px of each.
fn ease(u: f64, a: f64, b: f64) -> f64 {
    let a = a.clamp(0.0, 1.0);
    let b = b.clamp(0.0, 1.0 - a);
    if a <= 0.0 && b <= 0.0 {
        return u;
    }
    let u = u.clamp(0.0, 1.0);
    let v = 1.0 / (1.0 - (a + b) / 2.0);
    let ramp = |x: f64, len: f64| v / 2.0 * (x - len / PI * libm::sin(PI * x / len));
    let p = if u < a {
        ramp(u, a)
    } else if u <= 1.0 - b {
        v * a / 2.0 + v * (u - a)
    } else {
        1.0 - ramp(1.0 - u, b)
    };
    p.clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_play_runs_from_its_begin_and_holds_its_end() {
        let t = Timing::once(100.0, 500.0);
        assert_eq!(t.phase(50.0), Phase::Before);
        assert_eq!(t.phase(100.0), Phase::Active(0.0));
        assert_eq!(t.phase(350.0), Phase::Active(0.5));
        assert_eq!(t.phase(600.0), Phase::Held(1.0));
        assert_eq!(t.end(), Some(600.0));
        let removed = Timing {
            fill: Fill::Remove,
            ..t
        };
        assert_eq!(removed.phase(600.0), Phase::Gone);
    }

    #[test]
    fn repeats_reverses_and_speed_shape_the_progress() {
        let t = Timing {
            repeat: Repeat::Count(2.5),
            auto_rev: true,
            ..Timing::once(0.0, 100.0)
        };
        assert_eq!(t.end(), Some(500.0));
        assert_eq!(t.phase(150.0), Phase::Active(0.5));
        assert_eq!(t.phase(250.0), Phase::Active(0.5));
        // Two and a half plays of a reversing node end at the top of the third.
        assert_eq!(t.phase(500.0), Phase::Held(1.0));
        let fast = Timing {
            speed: 2.0,
            ..Timing::once(0.0, 100.0)
        };
        assert_eq!(fast.end(), Some(50.0));
        assert_eq!(fast.phase(25.0), Phase::Active(0.5));
        let forever = Timing {
            repeat: Repeat::Indefinite,
            ..Timing::once(0.0, 100.0)
        };
        assert_eq!(forever.end(), None);
        assert_eq!(forever.phase(1_050.0), Phase::Active(0.5));
    }

    #[test]
    fn acceleration_is_a_raised_cosine_ease() {
        let t = Timing {
            accel: 0.5,
            decel: 0.5,
            ..Timing::once(0.0, 1000.0)
        };
        let p = |ms| t.phase(ms).progress().expect("plays");
        assert_eq!(p(0.0), 0.0);
        // v = 2: the speeding ramp gives (0.25 - 0.5/pi * sin(pi/2)) at a quarter.
        let quarter = 0.25 - 0.5 / PI;
        assert!((p(250.0) - quarter).abs() < 1e-12, "{}", p(250.0));
        assert!((p(500.0) - 0.5).abs() < 1e-12);
        assert!((p(750.0) - (1.0 - quarter)).abs() < 1e-12);
        assert_eq!(t.phase(1000.0), Phase::Held(1.0));
        // The motion path by word PowerPoint played (accel = decel = 50 % on the effect, each word
        // 175 to 655 px in 600 ms): its word edge in the movie frames every 33 ms from 33 ms
        // (p4-animtext's playback deck), to the pixel.
        let path = Timing {
            accel: 0.5,
            decel: 0.5,
            ..Timing::once(0.0, 600.0)
        };
        let measured = [
            175.0, 179.0, 188.0, 205.0, 231.0, 266.0, 309.0, 358.0, 410.0,
        ];
        for (k, px) in measured.iter().enumerate() {
            let ms = 33.0 * (k as f64 + 1.0);
            let edge = 175.0 + 480.0 * path.phase(ms).progress().expect("plays");
            assert!((edge - px).abs() < 0.6, "{ms} ms: {edge} against {px}");
        }
    }

    #[test]
    fn acceleration_and_deceleration_are_capped() {
        // accel past 100 % is 100 %; decel is cut to what accel leaves.
        let over = Timing {
            accel: 1.5,
            decel: 0.0,
            ..Timing::once(0.0, 1000.0)
        };
        let whole = Timing {
            accel: 1.0,
            ..Timing::once(0.0, 1000.0)
        };
        assert_eq!(over.phase(400.0), whole.phase(400.0));
        let both = Timing {
            accel: 0.7,
            decel: 0.7,
            ..Timing::once(0.0, 1000.0)
        };
        let cut = Timing {
            accel: 0.7,
            decel: 0.3,
            ..Timing::once(0.0, 1000.0)
        };
        for ms in [100.0, 500.0, 900.0] {
            assert_eq!(both.phase(ms), cut.phase(ms));
        }
        assert_eq!(both.phase(1000.0), Phase::Held(1.0));
    }

    #[test]
    fn an_ancestors_acceleration_reshapes_its_childrens_time() {
        let t = Timing {
            warp: Some(Warp {
                begin: 0.0,
                length: 1000.0,
                accel: 0.5,
                decel: 0.5,
            }),
            ..Timing::once(0.0, 1000.0)
        };
        let p = |ms| t.phase(ms).progress().expect("plays");
        assert!((p(250.0) - (0.25 - 0.5 / PI)).abs() < 1e-12);
        assert!((p(500.0) - 0.5).abs() < 1e-12);
        assert_eq!(t.phase(1000.0), Phase::Held(1.0));
    }

    #[test]
    fn an_ancestor_cuts_and_holds_or_removes() {
        let held = Timing {
            cut: Some((300.0, Fill::Hold)),
            ..Timing::once(0.0, 1000.0)
        };
        assert_eq!(held.end(), Some(300.0));
        assert_eq!(held.phase(500.0), Phase::Held(0.3));
        let gone = Timing {
            cut: Some((300.0, Fill::Remove)),
            ..held
        };
        assert_eq!(gone.phase(500.0), Phase::Gone);
    }
}
