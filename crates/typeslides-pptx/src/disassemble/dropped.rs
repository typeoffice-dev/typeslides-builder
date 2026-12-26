//! What the deck has no place for, listed within a bound: a line names parts, so many short
//! relationships of a part with a long name would hold a multiple of the package's bytes.

/// The most bytes the lines listed hold together.
const LISTED_BYTES: usize = 4 << 20;

/// The lines listed, and how many are past the bound.
#[derive(Debug, Default)]
pub(super) struct Dropped {
    lines: Vec<String>,
    bytes: usize,
    more: usize,
}

impl Dropped {
    pub(super) fn push(&mut self, line: String) {
        if self.more > 0 || self.bytes + line.len() > LISTED_BYTES {
            self.more += 1;
            return;
        }
        self.bytes += line.len();
        self.lines.push(line);
    }

    /// The lines, the last one telling how many were not listed.
    pub(super) fn into_lines(mut self) -> Vec<String> {
        if self.more > 0 {
            self.lines.push(format!("and {} more", self.more));
        }
        self.lines
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lines_hold_a_bounded_number_of_bytes() {
        let mut dropped = Dropped::default();
        for i in 0..10_000 {
            dropped.push(format!("{i:0>1024}"));
        }
        let lines = dropped.into_lines();
        assert_eq!(lines.len(), LISTED_BYTES / 1024 + 1);
        assert_eq!(lines.last().map(String::as_str), Some("and 5904 more"));
    }
}
