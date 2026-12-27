//! Whether the numbers a walk took out of a document's index and the ones it put in are the same,
//! told as the walk goes, so no step of it reads the numbers of the whole document.

use std::collections::HashMap;
use std::collections::hash_map::Entry;

use typecore_registry::node::{FastBuild, Source};

/// The numbers one element states, by where it is written; in order, by their bits.
type Stated = (Source, Vec<u64>);

/// The elements whose numbers were taken out of an index and not put back (counted below 0), or put
/// in and not there before (above 0).
///
/// Bound: one entry per element that states numbers of the children walked anew.
#[derive(Default)]
pub(super) struct Restated(HashMap<Stated, i64, FastBuild>);

impl Restated {
    /// Counts the elements of `numbers`, taken out of the index.
    pub(super) fn take_out<'n>(
        &mut self,
        numbers: impl IntoIterator<Item = &'n (Source, Vec<f64>)>,
    ) {
        self.count(numbers, -1);
    }

    /// Counts the elements of `numbers`, put into the index.
    pub(super) fn put_in<'n>(&mut self, numbers: impl IntoIterator<Item = &'n (Source, Vec<f64>)>) {
        self.count(numbers, 1);
    }

    /// Whether what was put in states the same numbers at the same sources as what was taken out,
    /// in any order.
    pub(super) fn same(&self) -> bool {
        self.0.is_empty()
    }

    fn count<'n>(&mut self, numbers: impl IntoIterator<Item = &'n (Source, Vec<f64>)>, by: i64) {
        for (source, stated) in numbers {
            // An element that states none is asked for none, wherever it stands.
            if stated.is_empty() {
                continue;
            }
            let mut bits: Vec<u64> = stated.iter().map(|n| n.to_bits()).collect();
            bits.sort_unstable();
            match self.0.entry((source.clone(), bits)) {
                Entry::Occupied(mut held) => {
                    *held.get_mut() += by;
                    if *held.get() == 0 {
                        held.remove();
                    }
                }
                Entry::Vacant(free) => {
                    free.insert(by);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(line: u32, numbers: &[f64]) -> (Source, Vec<f64>) {
        let source = Source {
            file: "slide.tsx".into(),
            line,
            column: 1,
            end_line: line,
            end_column: 9,
        };
        (source, numbers.to_vec())
    }

    #[test]
    fn numbers_put_back_in_any_order_are_the_same() {
        let mut restated = Restated::default();
        assert!(restated.same());
        restated.take_out(&[at(1, &[24.0, 8.0]), at(2, &[8.0]), at(3, &[])]);
        assert!(!restated.same());
        restated.put_in(&[at(2, &[8.0])]);
        assert!(!restated.same());
        restated.put_in(&[at(1, &[8.0, 24.0]), at(4, &[])]);
        assert!(restated.same());
    }

    #[test]
    fn each_element_at_a_source_counts() {
        let mut restated = Restated::default();
        restated.put_in(&[at(1, &[8.0]), at(1, &[8.0])]);
        restated.take_out(&[at(1, &[8.0])]);
        assert!(!restated.same());
        restated.take_out(&[at(1, &[8.0])]);
        assert!(restated.same());
        // The same number of two elements at one source is not one element's two.
        restated.put_in(&[at(1, &[8.0, 8.0])]);
        restated.take_out(&[at(1, &[8.0]), at(1, &[8.0])]);
        assert!(!restated.same());
    }
}
