//! The bounce a behaviour ends with (`p14:bounceEnd`, `docs/design/playback.md`, 「튕기며 끝나기」):
//! the change runs to its end in what the bounce leaves of its length and arrives at full speed;
//! a spring that starts with that speed then carries it past its end and back.

/// The damping ratio of the spring where the bounce takes none, a quarter, a half, three quarters
/// and all of the length, on a straight line between (PowerPoint 16.114,
/// `testing/powerpoint-probes/time-dials`).
const DAMPING: [f64; 5] = [0.474, 0.4213, 0.3779, 0.35, 0.2887];

/// How far the spring may still swing when the bounce ends, in the unit of what changes: degrees,
/// shares of the slide or factors of the size.
const SETTLED: f64 = 5.3e-4;

/// A bounce of a play: when the way to the end is over, and how long the spring then takes, both
/// in ms from the start of the play at the stated pace.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounce {
    pub from: f64,
    pub length: f64,
}

impl Bounce {
    /// The bounce over the last `share` of a play of `ms`; `None` when it takes nothing. The way
    /// to the end keeps a millisecond at the least.
    pub(crate) fn over(share: f64, ms: f64) -> Option<Self> {
        let from = ((1.0 - share.clamp(0.0, 1.0)) * ms).max(1.0);
        (from < ms).then_some(Self {
            from,
            length: ms - from,
        })
    }

    /// How long the play and its bounce last together.
    pub(crate) fn end(&self) -> f64 {
        self.from + self.length
    }

    /// How far past its end what arrives there changing by `rate` a second stands `ms` after it
    /// arrived.
    pub(crate) fn past(&self, rate: f64, ms: f64) -> f64 {
        if !(ms > 0.0 && ms < self.length && rate.is_finite()) || rate == 0.0 {
            return 0.0;
        }
        let (decay, damping) = self.spring(rate.abs());
        let natural = decay / damping;
        let swing = natural * libm::sqrt(1.0 - damping * damping);
        let t = ms / 1000.0;
        rate / natural * libm::exp(-decay * t) * libm::sin(swing * t)
    }

    /// The decay of the spring a second and its damping ratio. The decay grows from 1 step by step
    /// until the swing left at the end is [`SETTLED`].
    fn spring(&self, rate: f64) -> (f64, f64) {
        let damping = self.damping();
        let seconds = self.length / 1000.0;
        let mut decay = 1.0;
        // The swing left falls as the decay grows, and each step takes `decay * seconds` up by
        // more than a half once it is above 1, so the steps end.
        while rate * damping / decay * libm::exp(-decay * seconds) > SETTLED {
            decay += 1.0 / (seconds + 1.0 / decay);
        }
        (decay, damping)
    }

    fn damping(&self) -> f64 {
        let place = self.length / self.end() * (DAMPING.len() - 1) as f64;
        let k = (place as usize).min(DAMPING.len() - 2);
        DAMPING[k] + (DAMPING[k + 1] - DAMPING[k]) * (place - k as f64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Where a change of `by` over 6000 ms that bounces over the last `share` stands `ms` into it.
    fn at(share: f64, by: f64, ms: f64) -> f64 {
        let bounce = Bounce::over(share, 6000.0).expect("a bounce");
        let rate = by / (bounce.from / 1000.0);
        by * (ms / bounce.from).min(1.0) + bounce.past(rate, ms - bounce.from)
    }

    #[test]
    fn a_turn_swings_past_its_end_as_powerpoint_16_114_turned_a_dial() {
        // The angles read off the dials of `testing/powerpoint-probes/time-dials`, turned by 100
        // and by 10 degrees, at frames of the movie.
        for (share, by, ms, angle) in [
            (0.5, 100.0, 3169.0, 102.25),
            (0.5, 100.0, 3334.0, 100.69),
            (0.5, 100.0, 3630.0, 99.57),
            (0.2, 100.0, 4884.0, 100.76),
            (0.8, 100.0, 1484.0, 106.30),
            (0.8, 100.0, 1716.0, 99.51),
            (0.5, 10.0, 3168.0, 10.29),
            (0.5, 10.0, 3630.0, 9.95),
        ] {
            let stands = at(share, by, ms);
            assert!((stands - angle).abs() < 0.08, "{share} {by} {ms}: {stands}");
        }
    }

    #[test]
    fn a_smaller_change_swings_slower() {
        // The spring is as fast as it has to be for the swing to settle by the end, so what
        // changes by less in its own unit comes back later.
        let crosses = |by: f64| {
            (1..3000)
                .find(|ms| at(0.5, by, 3000.0 + f64::from(*ms)) < by)
                .expect("it comes back")
        };
        assert!(
            crosses(0.625) > crosses(100.0),
            "{} {}",
            crosses(0.625),
            crosses(100.0)
        );
    }

    #[test]
    fn the_way_to_the_end_keeps_a_millisecond() {
        let whole = Bounce::over(1.0, 6000.0).expect("a bounce");
        assert_eq!((whole.from, whole.length), (1.0, 5999.0));
        assert_eq!(Bounce::over(0.0, 6000.0), None);
        assert_eq!(Bounce::over(1.0, 1.0), None);
        assert_eq!(Bounce::over(0.5, 0.0), None);
    }

    #[test]
    fn a_change_of_any_size_settles() {
        for rate in [f64::MIN_POSITIVE, 1e300, f64::MAX, f64::INFINITY, f64::NAN] {
            let bounce = Bounce::over(1.0, 4e9).expect("a bounce");
            assert!(bounce.past(rate, 1.0).is_finite(), "{rate}");
            let short = Bounce::over(0.5, 1.001).expect("a bounce");
            assert!(short.past(rate, short.length / 2.0).is_finite(), "{rate}");
        }
    }
}
