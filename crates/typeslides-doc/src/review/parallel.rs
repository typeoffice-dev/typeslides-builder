//! Work spread over a bounded set of threads, its answers in the order of the work.

use std::sync::atomic::{AtomicUsize, Ordering};

/// The most threads a reading measures with: each holds its own font chain or measuring
/// caches, so the count is bounded for memory as well as for the cores.
pub(super) const MAX_WORKERS: usize = 8;

/// How many workers take `items` pieces of work, each piece at least `per` items' worth.
pub(super) fn workers_for(items: usize, per: usize) -> usize {
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
    cores
        .min(MAX_WORKERS)
        .min(items.div_ceil(per.max(1)))
        .max(1)
}

/// `answer` of every item, each worker of `workers` taking the next item and holding its own
/// state; the answers in the order of `items`, whatever order the workers finish in.
pub(super) fn in_order<S: Send, T: Sync, R: Send>(
    workers: Vec<S>,
    items: &[T],
    answer: impl Fn(&mut S, &T) -> R + Sync,
) -> Vec<R> {
    let next = AtomicUsize::new(0);
    let answer = &answer;
    let next = &next;
    let done: Vec<Vec<(usize, R)>> = std::thread::scope(|scope| {
        let handles: Vec<_> = workers
            .into_iter()
            .map(|mut state| {
                scope.spawn(move || {
                    let mut out = Vec::new();
                    loop {
                        let at = next.fetch_add(1, Ordering::Relaxed);
                        let Some(item) = items.get(at) else {
                            break;
                        };
                        out.push((at, answer(&mut state, item)));
                    }
                    out
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|h| {
                h.join()
                    .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
            })
            .collect()
    });
    let mut done: Vec<(usize, R)> = done.into_iter().flatten().collect();
    done.sort_unstable_by_key(|(at, _)| *at);
    done.into_iter().map(|(_, r)| r).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_answers_come_in_the_order_of_the_work_whatever_worker_takes_it() {
        let items: Vec<u64> = (0..200).collect();
        // Later items finish first, so the workers return them out of order.
        let answers = in_order(vec![0_u64; 4], &items, |taken, item| {
            *taken += 1;
            std::thread::sleep(std::time::Duration::from_micros(200 - item));
            item * 2
        });
        assert_eq!(answers, items.iter().map(|i| i * 2).collect::<Vec<_>>());
    }
}
