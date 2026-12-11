//! The Albums page without a window: what the person has chosen so far, and what that shows.

use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::path::PathBuf;

use crate::next::source::Album;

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

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Field {
    Artist,
    Genre,
    Year,
}

impl Field {
    const ALL: [Field; 3] = [Field::Artist, Field::Genre, Field::Year];

    fn label(self) -> &'static str {
        match self {
            Field::Artist => "Artist",
            Field::Genre => "Genre",
            Field::Year => "Year",
        }
    }

    fn value_of(self, album: &Album) -> String {
        match self {
            Field::Artist => album.artist.clone(),
            Field::Genre => album.genre.clone(),
            Field::Year => album.year.to_string(),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Operator {
    Is,
    IsNot,
}

impl Operator {
    fn label(self) -> &'static str {
        match self {
            Operator::Is => "is",
            Operator::IsNot => "is not",
        }
    }

    fn flipped(self) -> Self {
        match self {
            Operator::Is => Operator::IsNot,
            Operator::IsNot => Operator::Is,
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
struct Rule {
    field: Field,
    operator: Operator,
    value: String,
}

impl Rule {
    /// A rule with no value yet says nothing, so every album passes it.
    fn is_set(&self) -> bool {
        !self.value.is_empty()
    }

    fn admits(&self, album: &Album) -> bool {
        (self.field.value_of(album) == self.value) == (self.operator == Operator::Is)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum Matching {
    #[default]
    All,
    Any,
}

/// What the filters offer to choose from next.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
enum Picker {
    #[default]
    Closed,
    ValuesOf {
        rule: usize,
    },
    FieldFor {
        rule: Option<usize>,
    },
}

#[derive(Default)]
pub struct State {
    sort: Sort,
    sort_open: bool,
    filter_text: String,
    favorites_only: bool,
    matching: Matching,
    rules: Vec<Rule>,
    filters_open: bool,
    picker: Picker,
    picker_search: String,
}

impl State {
    pub fn filter_text(&self) -> &str {
        &self.filter_text
    }

    pub fn picker_search(&self) -> &str {
        &self.picker_search
    }

    pub fn set_filter_text(&mut self, text: String) {
        self.filter_text = text;
    }

    pub fn set_picker_search(&mut self, text: String) {
        self.picker_search = text;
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

    pub fn open_filters(&mut self) {
        self.filters_open = true;
    }

    pub fn close_filters(&mut self) {
        self.filters_open = false;
        self.close_picker();
    }

    pub fn clear_filters(&mut self) {
        self.favorites_only = false;
        self.matching = Matching::All;
        self.rules.clear();
        self.close_picker();
    }

    pub fn set_favorites_only(&mut self, chosen: bool) {
        self.favorites_only = chosen;
    }

    pub fn toggle_matching(&mut self) {
        self.matching = match self.matching {
            Matching::All => Matching::Any,
            Matching::Any => Matching::All,
        };
    }

    pub fn add_rule(&mut self) {
        self.open_picker(Picker::FieldFor { rule: None });
    }

    pub fn remove_rule(&mut self, rule: usize) {
        if rule < self.rules.len() {
            self.rules.remove(rule);
        }
        self.close_picker();
    }

    pub fn open_field_choices(&mut self, rule: usize) {
        self.open_picker(Picker::FieldFor { rule: Some(rule) });
    }

    pub fn open_value_choices(&mut self, rule: usize) {
        self.open_picker(Picker::ValuesOf { rule });
    }

    pub fn flip_operator(&mut self, rule: usize) {
        if let Some(rule) = self.rules.get_mut(rule) {
            rule.operator = rule.operator.flipped();
        }
    }

    pub fn type_value(&mut self, rule: usize, text: String) {
        if let Some(rule) = self.rules.get_mut(rule) {
            rule.value = text;
        }
    }

    pub fn pick_field(&mut self, choice: usize) {
        let Some(&field) = self.matching_fields().get(choice) else {
            return;
        };
        match self.picker {
            Picker::FieldFor { rule: Some(rule) } => {
                if let Some(rule) = self.rules.get_mut(rule) {
                    *rule = Rule {
                        field,
                        operator: rule.operator,
                        value: String::new(),
                    };
                }
                self.close_picker();
            }
            Picker::FieldFor { rule: None } => {
                self.rules.push(Rule {
                    field,
                    operator: Operator::Is,
                    value: String::new(),
                });
                self.open_picker(Picker::ValuesOf {
                    rule: self.rules.len() - 1,
                });
            }
            _ => {}
        }
    }

    pub fn pick_value(&mut self, albums: &[Album], choice: usize) {
        let Picker::ValuesOf { rule } = self.picker else {
            return;
        };
        let Some(rule) = self.rules.get_mut(rule) else {
            return;
        };
        let options = value_options(albums, rule.field, &self.picker_search);
        if let Some((value, _)) = options.into_iter().nth(choice) {
            rule.value = value;
        }
        self.close_picker();
    }

    pub fn close_picker(&mut self) {
        self.open_picker(Picker::Closed);
    }

    /// Closes the topmost thing that is open. Returns false when nothing was.
    pub fn close_overlay(&mut self) -> bool {
        if self.picker != Picker::Closed {
            self.close_picker();
        } else if self.sort_open {
            self.sort_open = false;
        } else if self.filters_open {
            self.filters_open = false;
        } else {
            return false;
        }
        true
    }

    /// Closes what is open and keeps what the person chose.
    pub fn reset_overlays(&mut self) {
        self.sort_open = false;
        self.filters_open = false;
        self.close_picker();
    }

    fn open_picker(&mut self, picker: Picker) {
        self.picker = picker;
        self.picker_search.clear();
    }

    fn matching_fields(&self) -> Vec<Field> {
        let search = self.picker_search.to_lowercase();
        Field::ALL
            .into_iter()
            .filter(|field| field.label().to_lowercase().contains(&search))
            .collect()
    }

    fn filters_active(&self) -> bool {
        self.favorites_only || self.rules.iter().any(Rule::is_set)
    }

    fn admits(&self, album: &Album) -> bool {
        let text = format!("{} {}", album.title, album.artist).to_lowercase();
        let words_found = self
            .filter_text
            .to_lowercase()
            .split_whitespace()
            .all(|word| text.contains(word));
        let favorite_found = !self.favorites_only || album.favorite;
        words_found && favorite_found && self.rules_admit(album)
    }

    fn rules_admit(&self, album: &Album) -> bool {
        let mut set_rules = self.rules.iter().filter(|rule| rule.is_set()).peekable();
        if set_rules.peek().is_none() {
            return true;
        }
        match self.matching {
            Matching::All => set_rules.all(|rule| rule.admits(album)),
            Matching::Any => set_rules.any(|rule| rule.admits(album)),
        }
    }
}

/// The values a field takes in the library with how many albums have each, narrowed by the words
/// typed in the picker.
fn value_options(albums: &[Album], field: Field, search: &str) -> Vec<(String, usize)> {
    let search = search.to_lowercase();
    let mut counts = BTreeMap::new();
    for album in albums {
        *counts.entry(field.value_of(album)).or_insert(0) += 1;
    }
    counts
        .into_iter()
        .filter(|(value, _)| value.to_lowercase().contains(&search))
        .collect()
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

pub struct RuleLine {
    pub field: String,
    pub operator: String,
    pub value: String,
}

pub struct ValueChoice {
    pub label: String,
    pub count: String,
    pub picked: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PickerShown {
    Nothing,
    Values,
    Fields,
}

pub struct View {
    pub count: String,
    pub tiles: Vec<Tile>,
    pub sort_label: &'static str,
    pub sort_open: bool,
    pub sort_choices: Vec<Choice>,
    pub filters_active: bool,
    pub filters_open: bool,
    pub match_label: &'static str,
    pub favorites_only: bool,
    pub rules: Vec<RuleLine>,
    pub picker: PickerShown,
    pub picker_title: &'static str,
    pub picker_placeholder: String,
    pub picker_values: Vec<ValueChoice>,
    pub field_choices: Vec<Choice>,
}

pub fn build(albums: &[Album], state: &State) -> View {
    let mut shown: Vec<&Album> = albums.iter().filter(|album| state.admits(album)).collect();
    shown.sort_by(|first, second| state.sort.compare(first, second));
    let editing = match state.picker {
        Picker::ValuesOf { rule } => state.rules.get(rule),
        Picker::FieldFor { rule } => rule.and_then(|rule| state.rules.get(rule)),
        Picker::Closed => None,
    };
    View {
        count: shown.len().to_string(),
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
        filters_active: state.filters_active(),
        filters_open: state.filters_open,
        match_label: match state.matching {
            Matching::All => "all",
            Matching::Any => "any",
        },
        favorites_only: state.favorites_only,
        rules: state.rules.iter().map(rule_line).collect(),
        picker: match state.picker {
            Picker::Closed => PickerShown::Nothing,
            Picker::ValuesOf { .. } => PickerShown::Values,
            Picker::FieldFor { .. } => PickerShown::Fields,
        },
        picker_title: editing.map_or("", |rule| rule.field.label()),
        picker_placeholder: editing.map_or_else(String::new, |rule| {
            format!("Search {}", rule.field.label().to_lowercase())
        }),
        picker_values: match (&state.picker, editing) {
            (Picker::ValuesOf { .. }, Some(rule)) => {
                value_options(albums, rule.field, &state.picker_search)
                    .into_iter()
                    .map(|(label, count)| ValueChoice {
                        picked: label == rule.value,
                        label,
                        count: count.to_string(),
                    })
                    .collect()
            }
            _ => Vec::new(),
        },
        field_choices: state
            .matching_fields()
            .into_iter()
            .map(|field| Choice {
                label: field.label().to_string(),
                checked: editing.is_some_and(|rule| rule.field == field),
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

fn rule_line(rule: &Rule) -> RuleLine {
    RuleLine {
        field: rule.field.label().to_string(),
        operator: rule.operator.label().to_string(),
        value: rule.value.clone(),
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
            titles(&build(&library(), &state)),
            ["amber", "Blue Hour", "Coda"]
        );
        state.pick_sort(1);
        assert_eq!(
            titles(&build(&library(), &state)),
            ["Blue Hour", "Coda", "amber"]
        );
        state.pick_sort(2);
        assert_eq!(
            titles(&build(&library(), &state)),
            ["amber", "Blue Hour", "Coda"]
        );
        state.pick_sort(4);
        assert_eq!(
            titles(&build(&library(), &state)),
            ["amber", "Coda", "Blue Hour"]
        );
    }

    #[test]
    fn the_filter_box_wants_every_word_in_the_title_or_artist() {
        let mut state = State::default();
        state.set_filter_text("ana hour".to_string());
        assert_eq!(titles(&build(&library(), &state)), ["Blue Hour"]);
        state.set_filter_text("nothing like it".to_string());
        assert!(build(&library(), &state).tiles.is_empty());
    }

    #[test]
    fn favorites_only_keeps_the_loved_albums() {
        let mut state = State::default();
        state.set_favorites_only(true);
        let view = build(&library(), &state);
        assert_eq!(titles(&view), ["Blue Hour"]);
        assert!(view.filters_active);
    }

    #[test]
    fn a_rule_picks_its_value_from_the_library_and_filters_by_it() {
        let albums = library();
        let mut state = State::default();
        state.open_filters();
        state.add_rule();
        state.pick_field(0);
        assert_eq!(build(&albums, &state).picker, PickerShown::Values);
        state.pick_value(&albums, 0);
        let view = build(&albums, &state);
        assert_eq!(titles(&view), ["Blue Hour", "Coda"]);
        assert_eq!(view.rules[0].value, "Ana");
        state.flip_operator(0);
        assert_eq!(titles(&build(&albums, &state)), ["amber"]);
    }

    #[test]
    fn matching_any_widens_what_matching_all_narrows() {
        let albums = library();
        let mut state = State::default();
        state.add_rule();
        state.pick_field(0);
        state.pick_value(&albums, 1);
        state.add_rule();
        state.pick_field(2);
        state.pick_value(&albums, 0);
        assert!(build(&albums, &state).tiles.is_empty());
        state.toggle_matching();
        assert_eq!(titles(&build(&albums, &state)), ["amber", "Coda"]);
    }

    #[test]
    fn a_rule_without_a_value_hides_nothing() {
        let mut state = State::default();
        state.add_rule();
        state.pick_field(1);
        state.close_picker();
        assert_eq!(build(&library(), &state).tiles.len(), 3);
        assert!(!build(&library(), &state).filters_active);
    }

    #[test]
    fn escape_closes_the_picker_then_the_menu_then_the_editor() {
        let mut state = State::default();
        state.open_filters();
        state.toggle_sort_menu();
        state.add_rule();
        assert!(state.close_overlay());
        assert_eq!(build(&[], &state).picker, PickerShown::Nothing);
        assert!(state.close_overlay());
        assert!(!build(&[], &state).sort_open);
        assert!(state.close_overlay());
        assert!(!build(&[], &state).filters_open);
        assert!(!state.close_overlay());
    }

    #[test]
    fn leaving_closes_everything_but_keeps_the_choices() {
        let mut state = State::default();
        state.set_favorites_only(true);
        state.open_filters();
        state.reset_overlays();
        let view = build(&library(), &state);
        assert!(!view.filters_open && view.favorites_only);
    }

    #[test]
    fn a_click_on_a_choice_that_is_gone_changes_nothing() {
        let mut state = State::default();
        state.pick_sort(99);
        state.remove_rule(3);
        state.pick_field(7);
        state.pick_value(&library(), 7);
        assert_eq!(build(&library(), &state).tiles.len(), 3);
    }
}
