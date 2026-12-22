//! The one selection every page shares: the songs, works, albums, artists, composers, playlists,
//! folders and queue entries the person picked. It stays through sorting, filtering and moving
//! between pages, and is let go only when the person lets it go or signs out.
//!
//! A page tells the selection what each of its rows stands for, in the order drawn, so that a row
//! picked on screen is known by its place alone, and a Shift range can run between two places.

use std::collections::HashSet;
use std::hash::{Hash, Hasher};

use opensubsonic::Child;

use crate::next::ui::PickList;
use crate::next::view::playback::Picked;

/// One thing the person picked.
#[derive(Clone, Debug)]
pub enum Pick {
    Song(Box<Child>),
    Album(String),
    Artist(String),
    Composer(String),
    /// A composition, which stands for one performance of it.
    Work(String),
    /// A composition as recorded on one album.
    Recording {
        work: String,
        album: String,
    },
    Playlist(String),
    PlaylistFolder(String),
    /// A folder of the server's files.
    Folder(String),
    QueueEntry(Picked),
}

/// What tells two picks apart: their kind and id, never the details a song was listed with.
#[derive(PartialEq, Eq, Hash)]
enum Key<'a> {
    Song(&'a str),
    Album(&'a str),
    Artist(&'a str),
    Composer(&'a str),
    Work(&'a str),
    Recording(&'a str, &'a str),
    Playlist(&'a str),
    PlaylistFolder(&'a str),
    Folder(&'a str),
    QueueEntry(&'a Picked),
}

impl Pick {
    fn key(&self) -> Key<'_> {
        match self {
            Pick::Song(song) => Key::Song(&song.id),
            Pick::Album(id) => Key::Album(id),
            Pick::Artist(id) => Key::Artist(id),
            Pick::Composer(id) => Key::Composer(id),
            Pick::Work(id) => Key::Work(id),
            Pick::Recording { work, album } => Key::Recording(work, album),
            Pick::Playlist(id) => Key::Playlist(id),
            Pick::PlaylistFolder(id) => Key::PlaylistFolder(id),
            Pick::Folder(id) => Key::Folder(id),
            Pick::QueueEntry(picked) => Key::QueueEntry(picked),
        }
    }

    pub fn song(song: &Child) -> Self {
        Pick::Song(Box::new(song.clone()))
    }
}

impl PartialEq for Pick {
    fn eq(&self, other: &Self) -> bool {
        self.key() == other.key()
    }
}

impl Eq for Pick {}

impl Hash for Pick {
    fn hash<State: Hasher>(&self, state: &mut State) {
        self.key().hash(state);
    }
}

/// What each row of a list stands for: most rows one pick, a work's heading all its movements,
/// and a row that cannot be picked, such as a heading, none.
pub type Rows = Vec<Vec<Pick>>;

#[derive(Default)]
pub struct Selection {
    /// In the order they were picked.
    picked: Vec<Pick>,
    lookup: HashSet<Pick>,
    /// Where a Shift range starts: the pick last picked or let go on its own.
    anchor: Option<Pick>,
    /// The rows of each list as last drawn, a list's sections in their order.
    lists: Vec<(PickList, Vec<Rows>)>,
}

impl Selection {
    /// Publishes the rows of one section, and tells of each whether it shows as selected.
    pub fn marks(&mut self, list: PickList, section: usize, rows: Rows) -> Vec<bool> {
        let marks = rows.iter().map(|row| self.is_row_selected(row)).collect();
        self.publish(list, section, rows);
        marks
    }

    /// Tells what the rows of one section of a list stand for, in the order they are drawn.
    pub fn publish(&mut self, list: PickList, section: usize, rows: Rows) {
        let at = match self.lists.iter().position(|(known, _)| *known == list) {
            Some(at) => at,
            None => {
                self.lists.push((list, Vec::new()));
                self.lists.len() - 1
            }
        };
        let sections = &mut self.lists[at].1;
        if sections.len() <= section {
            sections.resize_with(section + 1, Vec::new);
        }
        sections[section] = rows;
    }

    /// The row at `row` of a list's `section` was picked: with `range`, every row from the
    /// anchor's to it is added; otherwise the row is toggled and becomes the anchor. A list, section
    /// or row not drawn does nothing.
    pub fn pick(&mut self, list: PickList, section: i32, row: i32, range: bool) {
        let (Ok(section), Ok(row)) = (usize::try_from(section), usize::try_from(row)) else {
            return;
        };
        let Some((_, sections)) = self.lists.iter().find(|(known, _)| *known == list) else {
            return;
        };
        let Some(clicked) = sections.get(section).and_then(|rows| rows.get(row)) else {
            return;
        };
        let at = sections[..section].iter().map(Vec::len).sum::<usize>() + row;
        let all: Vec<&Vec<Pick>> = sections.iter().flatten().collect();
        let start = self
            .anchor
            .as_ref()
            .filter(|_| range)
            .and_then(|anchor| all.iter().position(|picks| picks.contains(anchor)));
        if let Some(start) = start {
            let ranged: Vec<Pick> = all[start.min(at)..=start.max(at)]
                .iter()
                .flat_map(|picks| picks.iter().cloned())
                .collect();
            self.add(ranged);
            return;
        }
        // A row that stands for nothing toggles nothing, but a range may still end on it.
        let clicked = clicked.clone();
        self.toggle(&clicked);
    }

    /// Lets every pick of a row go when all are picked, and otherwise picks those missing. The row
    /// becomes where a range starts.
    pub fn toggle(&mut self, row: &[Pick]) {
        let Some(first) = row.first() else { return };
        self.anchor = Some(first.clone());
        if self.is_row_selected(row) {
            self.lookup.retain(|pick| !row.contains(pick));
            self.picked.retain(|pick| !row.contains(pick));
        } else {
            self.add(row.to_vec());
        }
    }

    fn add(&mut self, picks: Vec<Pick>) {
        for pick in picks {
            if self.lookup.insert(pick.clone()) {
                self.picked.push(pick);
            }
        }
    }

    /// Whether every pick a row stands for is picked. A row that stands for nothing never is.
    pub fn is_row_selected(&self, row: &[Pick]) -> bool {
        !row.is_empty() && row.iter().all(|pick| self.lookup.contains(pick))
    }

    pub fn contains(&self, pick: &Pick) -> bool {
        self.lookup.contains(pick)
    }

    pub fn picks(&self) -> &[Pick] {
        &self.picked
    }

    pub fn len(&self) -> usize {
        self.picked.len()
    }

    pub fn is_empty(&self) -> bool {
        self.picked.is_empty()
    }

    /// Whether every pick is an entry of the queue, which the queue's own actions are for.
    pub fn is_all_queue(&self) -> bool {
        !self.is_empty()
            && self
                .picked
                .iter()
                .all(|pick| matches!(pick, Pick::QueueEntry(_)))
    }

    /// Lets go of the picks `keeps` says no to, as entries that left the queue.
    pub fn retain(&mut self, keeps: impl Fn(&Pick) -> bool) {
        self.picked.retain(&keeps);
        self.lookup.retain(&keeps);
        if self.anchor.as_ref().is_some_and(|anchor| !keeps(anchor)) {
            self.anchor = None;
        }
    }

    pub fn clear(&mut self) {
        self.picked.clear();
        self.lookup.clear();
        self.anchor = None;
    }
}

/// What the selection bar says, and empty when nothing is picked, which hides it.
pub fn count_label(picked: usize) -> String {
    if picked == 0 {
        String::new()
    } else {
        format!("{picked} selected")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song(id: &str) -> Pick {
        Pick::Song(Box::new(Child {
            id: id.into(),
            ..Child::default()
        }))
    }

    fn rows(ids: &[&str]) -> Rows {
        ids.iter().map(|id| vec![song(id)]).collect()
    }

    fn ids(selection: &Selection) -> Vec<String> {
        selection
            .picks()
            .iter()
            .map(|pick| match pick {
                Pick::Song(song) => song.id.clone(),
                Pick::Album(id) => format!("album:{id}"),
                other => format!("{other:?}"),
            })
            .collect()
    }

    fn tracks(ids: &[&str]) -> Selection {
        let mut selection = Selection::default();
        selection.publish(PickList::Tracks, 0, rows(ids));
        selection
    }

    #[test]
    fn a_pick_toggles_its_row_in_the_order_picked() {
        let mut selection = tracks(&["a", "b", "c"]);
        selection.pick(PickList::Tracks, 0, 2, false);
        selection.pick(PickList::Tracks, 0, 0, false);
        assert_eq!(ids(&selection), ["c", "a"]);
        selection.pick(PickList::Tracks, 0, 2, false);
        assert_eq!(ids(&selection), ["a"]);
        assert_eq!(count_label(selection.len()), "1 selected");
    }

    #[test]
    fn a_shift_pick_adds_every_row_from_the_anchor_either_way_and_lets_none_go() {
        let mut selection = tracks(&["a", "b", "c", "d", "e"]);
        selection.pick(PickList::Tracks, 0, 3, false);
        selection.pick(PickList::Tracks, 0, 1, true);
        assert_eq!(ids(&selection), ["d", "b", "c"]);
        selection.pick(PickList::Tracks, 0, 4, true);
        assert_eq!(ids(&selection), ["d", "b", "c", "e"]);
    }

    #[test]
    fn a_shift_pick_without_an_anchor_in_the_list_toggles() {
        let mut selection = tracks(&["a", "b"]);
        selection.pick(PickList::Tracks, 0, 1, true);
        assert_eq!(ids(&selection), ["b"]);
        selection.publish(PickList::Albums, 0, vec![vec![Pick::Album("x".into())]]);
        selection.pick(PickList::Albums, 0, 0, true);
        assert_eq!(ids(&selection), ["b", "album:x"]);
    }

    #[test]
    fn a_range_follows_the_rows_as_last_drawn_after_a_sort() {
        let mut selection = tracks(&["a", "b", "c", "d"]);
        selection.pick(PickList::Tracks, 0, 0, false);
        selection.publish(PickList::Tracks, 0, rows(&["d", "c", "b", "a"]));
        assert_eq!(ids(&selection), ["a"]);
        selection.pick(PickList::Tracks, 0, 1, true);
        assert_eq!(ids(&selection), ["a", "c", "b"]);
    }

    #[test]
    fn a_range_runs_across_the_sections_of_a_list() {
        let mut selection = Selection::default();
        selection.publish(PickList::ArtistReleases, 1, rows(&["c", "d"]));
        selection.publish(PickList::ArtistReleases, 0, rows(&["a", "b"]));
        selection.pick(PickList::ArtistReleases, 0, 1, false);
        selection.pick(PickList::ArtistReleases, 1, 0, true);
        assert_eq!(ids(&selection), ["b", "c"]);
    }

    #[test]
    fn a_work_heading_picks_and_lets_go_of_all_its_movements() {
        let mut selection = Selection::default();
        let work = vec![song("m1"), song("m2")];
        selection.publish(
            PickList::AlbumEntries,
            0,
            vec![work.clone(), vec![song("m1")], vec![song("m2")]],
        );
        selection.pick(PickList::AlbumEntries, 0, 1, false);
        assert!(!selection.is_row_selected(&work));
        selection.pick(PickList::AlbumEntries, 0, 0, false);
        assert_eq!(ids(&selection), ["m1", "m2"]);
        assert!(selection.is_row_selected(&work));
        selection.pick(PickList::AlbumEntries, 0, 0, false);
        assert!(selection.is_empty());
    }

    #[test]
    fn a_place_that_is_not_drawn_changes_nothing() {
        let mut selection = tracks(&["a", "b"]);
        selection.pick(PickList::Tracks, 0, 0, false);
        for (list, section, row) in [
            (PickList::Tracks, 0, 2),
            (PickList::Tracks, 0, -1),
            (PickList::Tracks, 1, 0),
            (PickList::Tracks, i32::MIN, i32::MAX),
            (PickList::Albums, 0, 0),
        ] {
            selection.pick(list, section, row, false);
            selection.pick(list, section, row, true);
        }
        assert_eq!(ids(&selection), ["a"]);
        selection.pick(PickList::Tracks, 0, 1, true);
        assert_eq!(ids(&selection), ["a", "b"]);
    }

    #[test]
    fn a_range_may_end_on_a_row_that_stands_for_nothing() {
        let mut selection = Selection::default();
        let mut drawn = rows(&["a", "b"]);
        drawn.push(Vec::new());
        selection.publish(PickList::Queue, 0, drawn);
        selection.pick(PickList::Queue, 0, 2, false);
        assert!(selection.is_empty(), "the row itself picks nothing");
        selection.pick(PickList::Queue, 0, 0, false);
        selection.pick(PickList::Queue, 0, 2, true);
        assert_eq!(ids(&selection), ["a", "b"]);
    }

    #[test]
    fn the_same_song_in_two_lists_is_one_pick_and_survives_other_pages() {
        let mut selection = tracks(&["a", "b"]);
        selection.publish(PickList::PlaylistSongs, 0, rows(&["b", "b", "c"]));
        selection.pick(PickList::Tracks, 0, 1, false);
        selection.pick(PickList::PlaylistSongs, 0, 0, true);
        selection.publish(PickList::Tracks, 0, Vec::new());
        assert_eq!(ids(&selection), ["b"]);
        assert!(selection.is_row_selected(&[song("b")]));
    }
}
