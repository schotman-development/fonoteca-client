//! The History page without a window: one page of listens, the latest first.

use std::ops::Range;

use crate::browse::listens::ago;
use crate::next::source::history::Listen;

pub const PAGE_SIZE: usize = 25;

#[derive(Debug, PartialEq)]
pub struct Entry {
    pub title: String,
    pub artist: String,
    pub album: String,
    /// How long ago.
    pub when: String,
    pub cover: String,
    pub in_library: bool,
    pub is_loved: bool,
}

pub struct Shown {
    pub entries: Vec<Entry>,
    pub has_previous: bool,
    pub has_next: bool,
}

/// Which listens the page at `page`, counted from 0, shows.
pub fn range(listens: usize, page: usize) -> Range<usize> {
    let start = (page * PAGE_SIZE).min(listens);
    start..(start + PAGE_SIZE).min(listens)
}

pub fn build(listens: &[Listen], page: usize, now: i64) -> Shown {
    let range = range(listens.len(), page);
    Shown {
        has_previous: page > 0,
        has_next: range.end < listens.len(),
        entries: listens[range]
            .iter()
            .map(|listen| {
                let song = &listen.song;
                Entry {
                    title: song.title.clone(),
                    artist: song.artist.clone().unwrap_or_default(),
                    album: song.album.clone().unwrap_or_default(),
                    when: ago(listen.listened_at, now),
                    cover: song.cover_art.clone().unwrap_or_default(),
                    in_library: listen.in_library,
                    is_loved: song.starred.is_some(),
                }
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use opensubsonic::Child;

    use super::*;

    fn listens(count: usize) -> Vec<Listen> {
        (0..count)
            .map(|at| Listen {
                song: Child {
                    title: at.to_string(),
                    ..Child::default()
                },
                listened_at: 1_000_000 - at as i64 * 3600,
                in_library: true,
            })
            .collect()
    }

    #[test]
    fn a_page_holds_its_share_and_says_where_it_can_go() {
        let listens = listens(PAGE_SIZE + 2);
        let first = build(&listens, 0, 1_000_000);
        assert_eq!(first.entries.len(), PAGE_SIZE);
        assert!(!first.has_previous && first.has_next);
        assert_eq!(first.entries[1].when, "1h");
        let last = build(&listens, 1, 1_000_000);
        assert_eq!(last.entries.len(), 2);
        assert!(last.has_previous && !last.has_next);
    }

    #[test]
    fn no_listens_make_an_empty_page() {
        assert!(build(&[], 0, 0).entries.is_empty());
        assert_eq!(range(3, 9), 3..3);
    }
}
