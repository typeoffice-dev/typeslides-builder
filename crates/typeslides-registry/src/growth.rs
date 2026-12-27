//! How the time of a piece of work grows with its size, for tests that say it does not grow with
//! the square of it.

use std::time::{Duration, Instant};

/// How long `work` takes, the shortest of three runs.
pub(crate) fn time_of(mut work: impl FnMut()) -> Duration {
    (0..3)
        .map(|_| {
            let at = Instant::now();
            work();
            at.elapsed()
        })
        .min()
        .unwrap_or_default()
}

/// Checks that three times as much of `what` takes about three times as long, where work that grows
/// with the square takes nine times. `measure` answers the time for a count. The least of all rounds
/// is compared: a busy machine only adds to a time.
pub(crate) fn grows_with_its_size(what: &str, mut measure: impl FnMut(u32) -> Duration) {
    let mut least = [Duration::MAX; 2];
    for _ in 0..5 {
        least = [least[0].min(measure(2000)), least[1].min(measure(6000))];
        if least[1] < least[0] * 5 {
            return;
        }
    }
    panic!(
        "{what}: three times as many took {:?} after {:?}",
        least[1], least[0]
    );
}
