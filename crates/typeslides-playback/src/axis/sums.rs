//! Sums over a row of numbers that changes one number at a time: a change and a sum each touch as
//! many places as the row's length has binary digits.

/// The row's partial sums (a binary indexed tree): place `i` holds the sum of the numbers from
/// `i + 1 - (lowest set bit of i + 1)` to `i`.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Sums(Vec<f64>);

impl Sums {
    pub(super) fn new(values: impl IntoIterator<Item = f64>) -> Self {
        let mut tree: Vec<f64> = values.into_iter().collect();
        for i in 1..=tree.len() {
            let above = i + i.isolate_lowest_one();
            if above <= tree.len() {
                tree[above - 1] += tree[i - 1];
            }
        }
        Self(tree)
    }

    /// Adds `by` to the number at `index`.
    pub(super) fn add(&mut self, index: usize, by: f64) {
        let mut i = index + 1;
        while i <= self.0.len() {
            self.0[i - 1] += by;
            i += i.isolate_lowest_one();
        }
    }

    /// The sum of the first `count` numbers.
    pub(super) fn before(&self, count: usize) -> f64 {
        let mut i = count.min(self.0.len());
        let mut sum = 0.0;
        while i > 0 {
            sum += self.0[i - 1];
            i -= i.isolate_lowest_one();
        }
        sum
    }

    /// How many numbers from the start of the row sum to no more than `sum`.
    pub(super) fn within(&self, sum: f64) -> usize {
        let mut left = sum;
        let mut count = 0;
        let mut step = self
            .0
            .len()
            .checked_ilog2()
            .map_or(0, |bits| 1_usize << bits);
        while step > 0 {
            if let Some(part) = self.0.get(count + step - 1)
                && *part <= left
            {
                left -= *part;
                count += step;
            }
            step >>= 1;
        }
        count
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sums_follow_every_change() {
        let mut values = [3.0, 0.0, 5.0, 2.0, 7.0, 1.0, 4.0];
        let mut sums = Sums::new(values);
        for (index, value) in [(2, 9.0), (6, 0.5), (0, 0.0), (4, 7.25)] {
            sums.add(index, value - values[index]);
            values[index] = value;
            for count in 0..=values.len() {
                assert_eq!(sums.before(count), values[..count].iter().sum::<f64>());
            }
        }
    }

    #[test]
    fn a_sum_finds_the_number_it_ends_in() {
        let sums = Sums::new([3.0, 0.0, 5.0, 2.0]);
        let counts = [0.0, 2.9, 3.0, 7.9, 8.0, 9.9, 10.0, 99.0].map(|sum| sums.within(sum));
        assert_eq!(counts, [0, 0, 2, 2, 3, 3, 4, 4]);
        assert_eq!(Sums::default().within(1.0), 0);
        assert_eq!(Sums::default().before(3), 0.0);
    }
}
