//! The Albums page without a window: what the person has chosen so far, and what that shows.

use std::cmp::Ordering;
use std::path::PathBuf;

use crate::next::source::Album;
use crate::next::view::home::grouped;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Sort {
    #[default]
    Title,
    Artist,
    Newest,
    RecentlyAdded,
    MostPlayed,
}

impl Sort {
    const ALL: [Sort; 5] = [
        Sort::Title,
        Sort::Artist,
        Sort::Newest,
        Sort::RecentlyAdded,
        Sort::MostPlayed,
    ];

    /// The sort the old app kept as this number of its Sort menu, which lists Year after Recently
    /// added.
    pub fn from_saved(number: i32) -> Sort {
        match number {
            1 => Sort::Artist,
            2 => Sort::RecentlyAdded,
            3 => Sort::Newest,
            4 => Sort::MostPlayed,
            _ => Sort::Title,
        }
    }

    /// The number the old app keeps this sort as, and whether its Sort menu reads the order
    /// backwards: the ones from Recently added on put the most first.
    pub fn saved(self) -> (i32, bool) {
        match self {
            Sort::Title => (0, false),
            Sort::Artist => (1, false),
            Sort::RecentlyAdded => (2, true),
            Sort::Newest => (3, true),
            Sort::MostPlayed => (4, true),
        }
    }

    fn label(self) -> &'static str {
        match self {
            Sort::Title => "Title",
            Sort::Artist => "Artist",
            Sort::Newest => "Year, newest first",
            Sort::RecentlyAdded => "Recently added",
            Sort::MostPlayed => "Most played",
        }
    }

    fn compare(self, first: &Album, second: &Album) -> Ordering {
        let by_title = || first.title.to_lowercase().cmp(&second.title.to_lowercase());
        match self {
            Sort::Title => by_title(),
            Sort::Artist => first
                .artist
                .to_lowercase()
                .cmp(&second.artist.to_lowercase())
                .then_with(by_title),
            Sort::Newest => second.year.cmp(&first.year).then_with(by_title),
            Sort::RecentlyAdded => second.added.cmp(&first.added),
            Sort::MostPlayed => second.plays.cmp(&first.plays).then_with(by_title),
        }
    }
}

#[derive(Default)]
pub struct State {
    sort: Sort,
    sort_open: bool,
    filter_text: String,
}

impl State {
    pub fn filter_text(&self) -> &str {
        &self.filter_text
    }

    pub fn sort(&self) -> Sort {
        self.sort
    }

    pub fn set_sort(&mut self, sort: Sort) {
        self.sort = sort;
    }

    pub fn set_filter_text(&mut self, text: String) {
        self.filter_text = text;
    }

    pub fn toggle_sort_menu(&mut self) {
        self.sort_open = !self.sort_open;
    }

    pub fn pick_sort(&mut self, choice: usize) {
        if let Some(&sort) = Sort::ALL.get(choice) {
            self.sort = sort;
        }
        self.sort_open = false;
    }

    /// Closes the sort menu. Returns false when it was not open.
    pub fn close_overlay(&mut self) -> bool {
        std::mem::take(&mut self.sort_open)
    }

    fn admits(&self, album: &Album) -> bool {
        let text = format!("{} {}", album.title, album.artist).to_lowercase();
        self.filter_text
            .to_lowercase()
            .split_whitespace()
            .all(|word| text.contains(word))
    }
}

pub struct Tile {
    pub id: String,
    pub title: String,
    pub detail: String,
    pub cover: PathBuf,
}

pub struct Choice {
    pub label: String,
    pub checked: bool,
}

pub struct View {
    pub count: String,
    pub tiles: Vec<Tile>,
    pub sort_label: &'static str,
    pub sort_open: bool,
    pub sort_choices: Vec<Choice>,
}

/// The albums that pass the words typed and the filters (`allowed` says it of each album, in the
/// order of `albums`), in the sort's order.
pub fn build(albums: &[Album], state: &State, allowed: Option<&[bool]>) -> View {
    let mut shown: Vec<&Album> = (albums.iter().enumerate())
        .filter(|(at, album)| allowed.is_none_or(|allowed| allowed[*at]) && state.admits(album))
        .map(|(_, album)| album)
        .collect();
    shown.sort_by(|first, second| state.sort.compare(first, second));
    View {
        count: grouped(shown.len()),
        tiles: shown.into_iter().map(tile_of).collect(),
        sort_label: state.sort.label(),
        sort_open: state.sort_open,
        sort_choices: Sort::ALL
            .into_iter()
            .map(|sort| Choice {
                label: sort.label().to_string(),
                checked: sort == state.sort,
            })
            .collect(),
    }
}

fn tile_of(album: &Album) -> Tile {
    Tile {
        id: album.id.clone(),
        title: album.title.clone(),
        detail: format!("{} \u{b7} {}", album.artist, album.year),
        cover: album.cover.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn album(title: &str, artist: &str, year: u16, plays: u32, favorite: bool) -> Album {
        Album {
            id: title.to_string(),
            title: title.to_string(),
            artist: artist.to_string(),
            year,
            genre: "Jazz".to_string(),
            plays,
            added: year as u32,
            favorite,
            cover: PathBuf::new(),
            facts: None,
        }
    }

    fn library() -> Vec<Album> {
        vec![
            album("Blue Hour", "Ana", 2018, 5, true),
            album("amber", "Ben", 2021, 9, false),
            album("Coda", "Ana", 2015, 7, false),
        ]
    }

    fn titles(view: &View) -> Vec<&str> {
        view.tiles.iter().map(|tile| tile.title.as_str()).collect()
    }

    #[test]
    fn sorts_by_title_ignoring_case_unless_told_otherwise() {
        let mut state = State::default();
        assert_eq!(
            titles(&build(&library(), &state, None)),
            ["amber", "Blue Hour", "Coda"]
        );
        state.pick_sort(1);
        assert_eq!(
            titles(&build(&library(), &state, None)),
            ["Blue Hour", "Coda", "amber"]
        );
        state.pick_sort(2);
        assert_eq!(
            titles(&build(&library(), &state, None)),
            ["amber", "Blue Hour", "Coda"]
        );
        state.pick_sort(4);
        assert_eq!(
            titles(&build(&library(), &state, None)),
            ["amber", "Coda", "Blue Hour"]
        );
    }

    #[test]
    fn the_filter_box_wants_every_word_in_the_title_or_artist() {
        let mut state = State::default();
        state.set_filter_text("ana hour".to_string());
        assert_eq!(titles(&build(&library(), &state, None)), ["Blue Hour"]);
        state.set_filter_text("nothing like it".to_string());
        assert!(build(&library(), &state, None).tiles.is_empty());
    }

    #[test]
    fn the_filters_leave_out_the_albums_they_do_not_allow() {
        let state = State::default();
        let allowed = [true, false, true];
        assert_eq!(
            titles(&build(&library(), &state, Some(&allowed))),
            ["Blue Hour", "Coda"]
        );
    }

    #[test]
    fn escape_closes_the_sort_menu_once() {
        let mut state = State::default();
        state.toggle_sort_menu();
        assert!(build(&[], &state, None).sort_open);
        assert!(state.close_overlay());
        assert!(!build(&[], &state, None).sort_open);
        assert!(!state.close_overlay());
    }

    #[test]
    fn a_click_on_a_choice_that_is_gone_changes_nothing() {
        let mut state = State::default();
        state.pick_sort(99);
        assert_eq!(build(&library(), &state, None).tiles.len(), 3);
    }

    #[test]
    fn a_sort_is_kept_as_the_old_app_keeps_it() {
        for sort in Sort::ALL {
            assert_eq!(Sort::from_saved(sort.saved().0), sort);
        }
        assert_eq!(Sort::from_saved(40), Sort::Title);
        assert_eq!(Sort::Newest.saved(), (3, true));
    }
}
