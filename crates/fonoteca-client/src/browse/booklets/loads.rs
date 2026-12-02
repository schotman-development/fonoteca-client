//! Which booklet tiles' first pages to ask for: those in view, each once,
//! and a failed one again a little later.

use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::time::Duration;

/// How long to leave a tile that failed before asking again, one wait for
/// each retry.
const RETRY_AFTER: [Duration; 2] = [Duration::from_secs(2), Duration::from_secs(8)];

#[derive(Default)]
pub(super) struct TileLoads {
    /// The rows being asked for, waiting to be asked again, or shown.
    taken: HashSet<usize>,
    /// The rows that failed every time; each is left alone until it has been
    /// out of view.
    given_up: HashSet<usize>,
    failures: HashMap<usize, usize>,
}

impl TileLoads {
    /// The rows of those in view to ask for now.
    pub(super) fn take(&mut self, in_view: Range<usize>) -> Vec<usize> {
        self.given_up.retain(|row| in_view.contains(row));
        in_view
            .filter(|row| !self.given_up.contains(row) && self.taken.insert(*row))
            .collect()
    }

    /// Notes that `row` did not come, and says how long to wait before
    /// `again`, or nothing once it has failed too often.
    pub(super) fn failed(&mut self, row: usize) -> Option<Duration> {
        let failures = self.failures.entry(row).or_default();
        let wait = RETRY_AFTER.get(*failures).copied();
        *failures += 1;
        if wait.is_none() {
            self.failures.remove(&row);
            self.taken.remove(&row);
            self.given_up.insert(row);
        }
        wait
    }

    /// Lets `row` be taken once more, after its wait.
    pub(super) fn again(&mut self, row: usize) {
        self.taken.remove(&row);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_rows_in_view_are_asked_for_and_each_once() {
        let mut loads = TileLoads::default();
        assert_eq!(loads.take(0..2), [0, 1]);
        assert!(loads.take(0..2).is_empty());
        assert_eq!(loads.take(1..4), [2, 3]);
        assert!(loads.take(0..0).is_empty());
    }

    #[test]
    fn a_failed_row_is_asked_for_again_a_few_times_after_a_wait() {
        let mut loads = TileLoads::default();
        loads.take(0..1);
        for wait in RETRY_AFTER {
            assert_eq!(loads.failed(0), Some(wait));
            assert!(loads.take(0..1).is_empty(), "not before its wait is over");
            loads.again(0);
            assert_eq!(loads.take(0..1), [0]);
        }
        assert_eq!(loads.failed(0), None);
        assert!(
            loads.take(0..1).is_empty(),
            "given up while it stays in view"
        );
        assert!(loads.take(1..1).is_empty());
        assert_eq!(loads.take(0..1), [0], "back in view, it is tried afresh");
        assert_eq!(loads.failed(0), Some(RETRY_AFTER[0]));
    }

    #[test]
    fn a_row_scrolled_away_before_its_retry_waits_until_it_is_back() {
        let mut loads = TileLoads::default();
        loads.take(0..1);
        loads.failed(0);
        loads.again(0);
        assert_eq!(loads.take(1..2), [1]);
        assert_eq!(loads.take(0..1), [0]);
    }
}
