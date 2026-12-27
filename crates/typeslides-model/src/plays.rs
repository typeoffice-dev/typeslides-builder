//! How long PowerPoint counts an effect, which says where the group an effect 「after the previous
//! one」 opens begins (`docs/design/playback.md`, 「시작 묶음과 클립」).
//!
//! A group ends with the longest of its effects, each from its delay on through its passes: one for
//! every repeat, and as long again for the way back of an effect that reverses. The speed of an
//! effect and a length stated for its repeats (`spd`, `repeatDur`) move the moment it stops at and
//! are left out of the count, and repeats without an end count as one (PowerPoint 16.114,
//! `testing/powerpoint-probes/effect-options`). An effect whose pass itself has no end holds no group.

/// How the passes of an effect follow each other.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plays {
    /// Whether each pass is played back after it (`autoRev`).
    pub back: bool,
    /// How many times it plays (`repeatCount` in thousandths); `None` for one that repeats until
    /// something else ends it.
    pub count: Option<f64>,
}

impl Default for Plays {
    /// One pass forwards.
    fn default() -> Self {
        Self {
            back: false,
            count: Some(1.0),
        }
    }
}

impl Plays {
    /// How many passes are counted, the ways back among them. A count of 0 plays one pass, and
    /// repeats without an end count as one.
    #[must_use]
    pub fn passes(&self) -> f64 {
        let round = if self.back { 2.0 } else { 1.0 };
        match self.count {
            Some(n) if n > 0.0 => round * n,
            _ => round,
        }
    }
}

/// One pass, in milliseconds, of an effect the words or letters of its target play one after
/// another: each takes `play`, and starts `gap` after the one before it.
#[must_use]
pub fn pass_in_turns(play: f64, gap: f64, turns: usize) -> f64 {
    play + gap * turns.saturating_sub(1) as f64
}

/// `ms` in the whole milliseconds a file counts the start of a group in, a half going up.
#[must_use]
pub fn whole(ms: f64) -> f64 {
    (ms + 0.5).floor()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_way_back_counts_like_a_pass_and_repeats_of_none_or_without_an_end_like_one() {
        let passes = |back, count| Plays { back, count }.passes();
        assert_eq!(Plays::default().passes(), 1.0);
        assert_eq!(passes(false, Some(2.5)), 2.5);
        assert_eq!(passes(true, Some(3.0)), 6.0);
        assert_eq!(passes(true, Some(0.0)), 2.0);
        assert_eq!(passes(false, Some(0.0)), 1.0);
        assert_eq!(passes(false, None), 1.0);
        assert_eq!(passes(true, None), 2.0);
    }

    #[test]
    fn the_last_word_ends_a_pass() {
        assert_eq!(pass_in_turns(500.0, 50.0, 4), 650.0);
        assert_eq!(pass_in_turns(500.0, 50.0, 1), 500.0);
        assert_eq!(pass_in_turns(500.0, 50.0, 0), 500.0);
    }

    #[test]
    fn a_half_goes_up() {
        assert_eq!(whole(533.5), 534.0);
        assert_eq!(whole(533.4), 533.0);
        assert_eq!(whole(0.0), 0.0);
    }
}
