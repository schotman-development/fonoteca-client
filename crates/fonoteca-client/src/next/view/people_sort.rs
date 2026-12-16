//! The order of the artists and composers pages, by the old app's rules: by name or by how often
//! their albums or compositions were played, either way round.

use crate::browse::{by_name, by_plays};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct PeopleSort {
    pub is_by_plays: bool,
    pub is_descending: bool,
}

/// The menu's entries, as the old app's Sort menu has them: the most played first counts as
/// descending.
pub const CHOICES: [PeopleSort; 4] = [
    PeopleSort::new(false, false),
    PeopleSort::new(false, true),
    PeopleSort::new(true, true),
    PeopleSort::new(true, false),
];

/// The saved number of the most played entry, as the old app numbers them.
const MOST_PLAYED: i32 = 1;

impl PeopleSort {
    const fn new(is_by_plays: bool, is_descending: bool) -> Self {
        Self {
            is_by_plays,
            is_descending,
        }
    }

    pub fn saved(sort: i32, is_descending: bool) -> Self {
        Self::new(sort == MOST_PLAYED, is_descending)
    }

    /// The number this is saved as.
    pub fn number(self) -> i32 {
        if self.is_by_plays { MOST_PLAYED } else { 0 }
    }

    pub fn label(self) -> &'static str {
        match (self.is_by_plays, self.is_descending) {
            (false, false) => "Name",
            (false, true) => "Name, Z to A",
            (true, true) => "Most played",
            (true, false) => "Least played",
        }
    }

    /// `view`, indexes into a list in name order, in this order; ties by name.
    pub fn arrange(self, view: Vec<usize>, plays: impl Fn(usize) -> i64) -> Vec<usize> {
        if self.is_by_plays {
            by_plays(view, self.is_descending, plays)
        } else {
            by_name(view, self.is_descending)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_entry_orders_as_it_says() {
        let plays = |at: usize| [2, 9, 9][at];
        let ordered: Vec<_> = CHOICES
            .iter()
            .map(|sort| sort.arrange(vec![0, 1, 2], plays))
            .collect();
        assert_eq!(ordered[0], [0, 1, 2]);
        assert_eq!(ordered[1], [2, 1, 0]);
        assert_eq!(ordered[2], [1, 2, 0]);
        assert_eq!(ordered[3], [0, 1, 2]);
    }

    #[test]
    fn what_is_saved_comes_back() {
        for sort in CHOICES {
            assert_eq!(PeopleSort::saved(sort.number(), sort.is_descending), sort);
        }
    }
}
