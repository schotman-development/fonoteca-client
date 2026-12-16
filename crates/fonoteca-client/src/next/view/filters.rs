//! The filters of a list page without a window: rules on the fields of the page's items, which the
//! person adds, sets and saves by name. A rule is a condition of the old app's Focus, so what a
//! field holds, how it compares, how a value is typed and read, and which items pass are the old
//! app's, and so are the filters it saved on this device.

use opensubsonic::{AlbumID3, Child, Composer, Composition, Playlist};

use crate::browse::fields::{
    ALBUM_FIELDS, ARTIST_FIELDS, ArtistFacts, COMPOSER_FIELDS, COMPOSITION_FIELDS, GROUPS,
    PLAYLIST_FIELDS, SONG_FIELDS,
};
use crate::browse::focus::apply_preset;
use crate::focus::words as say;
use crate::focus::{
    self as model, Condition, Counted, FAVOURITE, Field, Focus, Info, Kind, Tally, count, info_of,
    infos, matching, top_labels,
};
use crate::prefs::{self, SavedFilter};
use crate::rules::words::operator_label;
use crate::rules::{Entry, Matching, Now, Operator, TagNames, Value, today};

/// The longest name a saved set of filters has.
const LONGEST_NAME: usize = 60;
/// What a flag filter's value reads as when it says nothing.
const EITHER: &str = "either";
const PRESETS_LABEL: &str = "Presets";

/// What the filters offer to choose from next.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum Picker {
    #[default]
    Closed,
    ValuesOf {
        rule: usize,
    },
    PresetsOf {
        rule: usize,
    },
    FieldFor {
        rule: Option<usize>,
    },
    Saved,
}

/// What a page's filters are called and work on.
pub struct Setup<T: 'static> {
    /// The page's name in the saved preferences, which the old app uses too.
    pub key: &'static str,
    pub fields: &'static [Field<T>],
    /// "Albums that match", before how the rules combine.
    pub sentence: &'static str,
    /// What the box says while it has no rule.
    pub empty_line: &'static str,
}

/// An item a page lists, which the page's filters are on the fields of.
pub trait Filterable: Sized + 'static {
    fn setup() -> Setup<Self>;
}

pub struct Filters<T: 'static> {
    setup: Setup<T>,
    infos: Vec<Info>,
    focus: Focus,
    is_open: bool,
    picker: Picker,
    picker_search: String,
    saved: Vec<SavedFilter>,
    saved_name: String,
}

pub struct RuleLine {
    pub field: String,
    pub operator: String,
    pub value: String,
    pub is_typed: bool,
    pub hint: String,
    /// What the rule offers besides its value; empty for nothing.
    pub action: &'static str,
    pub is_valueless: bool,
}

pub struct Choice {
    pub label: String,
    pub is_heading: bool,
    pub is_checked: bool,
}

pub struct ValueChoice {
    pub label: String,
    pub count: String,
    pub is_picked: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PickerShown {
    Nothing,
    Values,
    Presets,
    Fields,
    Saved,
}

pub struct View {
    pub is_open: bool,
    /// Whether any rule narrows the list.
    pub is_active: bool,
    pub sentence: &'static str,
    pub empty_line: &'static str,
    pub match_label: &'static str,
    pub is_favorites_offered: bool,
    pub is_favorites_only: bool,
    pub rules: Vec<RuleLine>,
    pub picker: PickerShown,
    pub picker_title: String,
    pub picker_placeholder: String,
    pub picker_values: Vec<ValueChoice>,
    pub preset_choices: Vec<Choice>,
    pub field_choices: Vec<Choice>,
    pub saved_choices: Vec<Choice>,
    /// What narrows the list, one chip each, the favorites' too.
    pub chips: Vec<String>,
}

impl Filterable for AlbumID3 {
    fn setup() -> Setup<Self> {
        Setup {
            key: "albums",
            fields: ALBUM_FIELDS,
            sentence: "Albums that match",
            empty_line: "No rules. Add one to narrow the albums.",
        }
    }
}

impl Filterable for Child {
    fn setup() -> Setup<Self> {
        Setup {
            key: "tracks",
            fields: SONG_FIELDS,
            sentence: "Tracks that match",
            empty_line: "No rules. Add one to narrow the tracks.",
        }
    }
}

impl Filterable for ArtistFacts {
    fn setup() -> Setup<Self> {
        Setup {
            key: "artists",
            fields: ARTIST_FIELDS,
            sentence: "Artists that match",
            empty_line: "No rules. Add one to narrow the artists.",
        }
    }
}

impl Filterable for Composer {
    fn setup() -> Setup<Self> {
        Setup {
            key: "composers",
            fields: COMPOSER_FIELDS,
            sentence: "Composers that match",
            empty_line: "No rules. Add one to narrow the composers.",
        }
    }
}

impl Filterable for Composition {
    fn setup() -> Setup<Self> {
        Setup {
            key: "compositions",
            fields: COMPOSITION_FIELDS,
            sentence: "Compositions that match",
            empty_line: "No rules. Add one to narrow the compositions.",
        }
    }
}

impl Filterable for Playlist {
    fn setup() -> Setup<Self> {
        Setup {
            key: "playlists",
            fields: PLAYLIST_FIELDS,
            sentence: "Playlists that match",
            empty_line: "No rules. Add one to narrow the playlists.",
        }
    }
}

fn with_now<R>(use_now: impl FnOnce(&Now) -> R) -> R {
    let tags = TagNames::new();
    use_now(&Now {
        today: today(prefs::now()),
        matching: Matching::Device,
        tags: &tags,
    })
}

impl<T: 'static> Filters<T> {
    pub fn new(setup: Setup<T>, saved: Vec<SavedFilter>) -> Self {
        Self {
            infos: infos(setup.fields),
            setup,
            focus: Focus::default(),
            is_open: false,
            picker: Picker::Closed,
            picker_search: String::new(),
            saved,
            saved_name: String::new(),
        }
    }

    pub fn key(&self) -> &'static str {
        self.setup.key
    }

    pub fn picker_search(&self) -> &str {
        &self.picker_search
    }

    pub fn saved(&self) -> &[SavedFilter] {
        &self.saved
    }

    pub fn set_picker_search(&mut self, text: String) {
        self.picker_search = text;
    }

    pub fn set_saved(&mut self, saved: Vec<SavedFilter>) {
        self.saved = saved;
    }

    pub fn set_saved_name(&mut self, text: String) {
        self.saved_name = text;
    }

    pub fn open(&mut self) {
        self.is_open = true;
    }

    pub fn close(&mut self) {
        self.is_open = false;
        self.close_picker();
    }

    /// Takes every rule away.
    pub fn clear(&mut self) {
        self.focus = Focus::default();
        self.close_picker();
    }

    /// Closes the topmost thing that is open. Returns false when nothing was.
    pub fn close_overlay(&mut self) -> bool {
        if self.picker != Picker::Closed {
            self.close_picker();
        } else if self.is_open {
            self.is_open = false;
        } else {
            return false;
        }
        true
    }

    pub fn close_picker(&mut self) {
        self.open_picker(Picker::Closed);
    }

    fn open_picker(&mut self, picker: Picker) {
        self.picker = picker;
        self.picker_search.clear();
    }

    pub fn toggle_matching(&mut self) {
        self.focus.toggle_match_all(&[]);
    }

    pub fn set_favorites_only(&mut self, chosen: bool) {
        if self.focus.favourites() != chosen {
            self.focus.toggle_favourites();
        }
    }

    fn offers_favorites(&self) -> bool {
        info_of(&self.infos, FAVOURITE).is_some()
    }

    /// Where each rule is among the root group's entries: its conditions, but the favorites' one.
    fn slots(&self) -> Vec<usize> {
        self.focus
            .filters
            .rules
            .iter()
            .enumerate()
            .filter(|(_, entry)| match entry {
                Entry::Leaf(condition) => !is_favorites(condition),
                Entry::Group(_) => false,
            })
            .map(|(slot, _)| slot)
            .collect()
    }

    fn condition(&self, rule: usize) -> Option<&Condition> {
        let slot = *self.slots().get(rule)?;
        match self.focus.filters.rules.get(slot)? {
            Entry::Leaf(condition) => Some(condition),
            Entry::Group(_) => None,
        }
    }

    fn condition_mut(&mut self, rule: usize) -> Option<&mut Condition> {
        let slot = *self.slots().get(rule)?;
        self.focus.condition_mut(&[slot])
    }

    fn info_of_rule(&self, rule: usize) -> Option<Info> {
        let condition = self.condition(rule)?;
        info_of(&self.infos, &condition.field).copied()
    }

    pub fn add_rule(&mut self) {
        self.open_picker(Picker::FieldFor { rule: None });
    }

    pub fn remove_rule(&mut self, rule: usize) {
        if let Some(&slot) = self.slots().get(rule) {
            self.focus.remove(&[slot]);
        }
        self.close_picker();
    }

    pub fn open_field_choices(&mut self, rule: usize) {
        self.open_picker(Picker::FieldFor { rule: Some(rule) });
    }

    pub fn open_value_choices(&mut self, rule: usize) {
        self.open_picker(Picker::ValuesOf { rule });
    }

    pub fn open_presets(&mut self, rule: usize) {
        self.open_picker(Picker::PresetsOf { rule });
    }

    pub fn open_saved(&mut self) {
        self.open_picker(Picker::Saved);
    }

    /// Takes the next way the rule's field compares, which leaves the rule without a value.
    pub fn cycle_operator(&mut self, rule: usize) {
        let Some(info) = self.info_of_rule(rule) else {
            return;
        };
        let operators = info.kind.operators();
        let Some(condition) = self.condition_mut(rule) else {
            return;
        };
        let at = operators.iter().position(|&o| o == condition.operator);
        condition.operator = operators[at.map_or(0, |at| (at + 1) % operators.len())];
        condition.value = None;
        condition.typed = None;
        self.close_picker();
    }

    /// Reads what was typed as the rule's value; a rule that does not read yet wants everything.
    pub fn type_value(&mut self, rule: usize, text: &str) {
        let Some(info) = self.info_of_rule(rule) else {
            return;
        };
        let Some(condition) = self.condition_mut(rule) else {
            return;
        };
        let boxes = boxes_of(info.kind, condition.operator, text);
        condition.value = say::read(info.kind, condition.operator, &boxes);
        condition.typed = Some(boxes);
    }

    /// What pressing a rule's value does: a flag turns over, values open their list.
    pub fn press_value(&mut self, rule: usize) {
        let Some(info) = self.info_of_rule(rule) else {
            return;
        };
        let Some(condition) = self.condition_mut(rule) else {
            return;
        };
        if info.kind == Kind::Flag {
            let wanted = !matches!(condition.value, Some(Value::Flag(true)));
            condition.value = Some(Value::Flag(wanted));
        } else if say::picks_values(condition.operator) {
            self.open_value_choices(rule);
        }
    }

    pub fn pick_field(&mut self, choice: usize) {
        let Some(Menu::Field(info)) = self.field_menu().into_iter().nth(choice) else {
            return;
        };
        match self.picker {
            Picker::FieldFor { rule: Some(rule) } => {
                if let Some(condition) = self.condition_mut(rule) {
                    *condition = Condition::new(&info);
                }
                self.close_picker();
            }
            Picker::FieldFor { rule: None } => {
                self.focus.add(&[], Condition::new(&info));
                let rule = self.slots().len() - 1;
                if say::picks_values(info.kind.operators()[0]) {
                    self.open_picker(Picker::ValuesOf { rule });
                } else {
                    self.close_picker();
                }
            }
            _ => {}
        }
    }

    pub fn pick_value(&mut self, items: &[T], choice: usize) {
        let Picker::ValuesOf { rule } = self.picker else {
            return;
        };
        let Some(label) = self.value_options(items, rule).into_iter().nth(choice) else {
            return;
        };
        if let Some(&slot) = self.slots().get(rule) {
            self.focus.toggle(&[slot], &label.0);
        }
    }

    pub fn pick_preset(&mut self, items: &[T], choice: usize) {
        let Picker::PresetsOf { rule } = self.picker else {
            return;
        };
        let Some(info) = self.info_of_rule(rule) else {
            return;
        };
        let Some(label) = self.presets_for(&info, items.len()).into_iter().nth(choice) else {
            return;
        };
        let plays = self.plays_of(items);
        if let Some(condition) = self.condition_mut(rule) {
            apply_preset(condition, label, &plays);
        }
        self.close_picker();
    }

    /// Keeps the rules under the name typed, instead of any kept under it. True when something was
    /// kept, which the page writes to this device.
    pub fn save_as_named(&mut self) -> bool {
        let name: String = self.saved_name.trim().chars().take(LONGEST_NAME).collect();
        if name.is_empty() {
            return false;
        }
        self.saved.retain(|saved| saved.name != name);
        self.saved.push(SavedFilter {
            name,
            filters: self.focus.clone(),
        });
        self.saved_name.clear();
        self.close_picker();
        true
    }

    pub fn pick_saved(&mut self, choice: usize) {
        let Some(saved) = self.saved.get(choice) else {
            return;
        };
        self.focus = saved.filters.clone();
        self.focus.retain_known(&self.infos);
        self.close_picker();
    }

    /// Takes the rule a chip says off the list.
    pub fn remove_chip(&mut self, chip: usize) {
        let mut chips = self.chip_slots();
        if chip < chips.len() {
            self.focus.remove(&[chips.swap_remove(chip)]);
        }
    }

    /// Where the entry each chip says is among the root group's entries, in the order of the chips.
    fn chip_slots(&self) -> Vec<usize> {
        let rules = &self.focus.filters.rules;
        (0..rules.len())
            .filter(|&slot| match &rules[slot] {
                Entry::Leaf(condition) => condition.is_active(),
                Entry::Group(_) => false,
            })
            .collect()
    }

    /// Whether each item passes the rules, where any narrow the list.
    pub fn allowed(&self, items: &[T]) -> Option<Vec<bool>> {
        self.focus
            .is_narrowing()
            .then(|| with_now(|now| matching(items, self.setup.fields, &self.focus, now)))
    }

    pub fn is_narrowing(&self) -> bool {
        self.focus.is_narrowing()
    }

    /// The rules of a smart playlist the filters are, or which filter has none.
    pub fn smart_rules(&self) -> Result<crate::rules::Group<crate::smart::Rule>, String> {
        let title_of = |field: &str| {
            (self.infos.iter())
                .find(|info| info.key == field)
                .map_or_else(|| field.to_owned(), |info| info.title.to_owned())
        };
        crate::smart::from_focus::from_focus(&self.focus, &title_of)
    }

    fn plays_of(&self, items: &[T]) -> Vec<i64> {
        let Some(field) = self
            .setup
            .fields
            .iter()
            .find(|field| field.key == "playCount")
        else {
            return Vec::new();
        };
        with_now(|now| {
            (items.iter())
                .filter_map(|item| match (field.get)(item, now) {
                    crate::rules::FieldValue::Number(at) => at,
                    _ => None,
                })
                .collect()
        })
    }

    /// The steps that set a rule in one press: the most played of the plays, the time back of when
    /// things were added.
    fn presets_for(&self, info: &Info, items: usize) -> Vec<&'static str> {
        match (info.key, info.kind) {
            ("playCount", Kind::Number(_)) => top_labels(items),
            ("added", Kind::Date) => model::recent_steps()
                .into_iter()
                .map(|(label, _)| label)
                .collect(),
            _ => Vec::new(),
        }
    }

    /// The values of the rule's field, each with how many items have it under the other rules,
    /// narrowed by the words typed in the picker.
    fn value_options(&self, items: &[T], rule: usize) -> Vec<(String, usize)> {
        let Some(condition) = self.condition(rule) else {
            return Vec::new();
        };
        let counted: Counted = with_now(|now| count(items, self.setup.fields, &self.focus, now));
        let leaf = self
            .focus
            .filters
            .leaves()
            .iter()
            .position(|leaf| std::ptr::eq(*leaf, condition));
        let Some(Tally::Values(values)) = leaf.and_then(|leaf| counted.into_iter().nth(leaf))
        else {
            return Vec::new();
        };
        let search = self.picker_search.to_lowercase();
        (values.into_iter())
            .filter(|value| value.label.to_lowercase().contains(&search))
            .map(|value| (value.label, value.count))
            .collect()
    }

    /// The fields to choose from under their headings, narrowed by the words typed in the picker.
    fn field_menu(&self) -> Vec<Menu> {
        let search = self.picker_search.to_lowercase();
        let mut menu = Vec::new();
        for group in GROUPS {
            let fields: Vec<Info> = (self.infos.iter())
                .filter(|info| info.group == group && info.key != FAVOURITE)
                .filter(|info| info.title.to_lowercase().contains(&search))
                .copied()
                .collect();
            if fields.is_empty() {
                continue;
            }
            menu.push(Menu::Heading(group));
            menu.extend(fields.into_iter().map(Menu::Field));
        }
        menu
    }

    pub fn view(&self, items: &[T]) -> View {
        let editing = match self.picker {
            Picker::ValuesOf { rule } | Picker::PresetsOf { rule } => Some(rule),
            Picker::FieldFor { rule } => rule,
            Picker::Closed | Picker::Saved => None,
        };
        let editing_info = editing.and_then(|rule| self.info_of_rule(rule));
        let title = editing_info.map_or("", |info| info.title);
        View {
            is_open: self.is_open,
            is_active: self.is_narrowing(),
            sentence: self.setup.sentence,
            empty_line: self.setup.empty_line,
            match_label: if self.focus.filters.match_all {
                "all"
            } else {
                "any"
            },
            is_favorites_offered: self.offers_favorites(),
            is_favorites_only: self.focus.favourites(),
            rules: (0..self.slots().len())
                .filter_map(|rule| self.rule_line(rule))
                .collect(),
            picker: match self.picker {
                Picker::Closed => PickerShown::Nothing,
                Picker::ValuesOf { .. } => PickerShown::Values,
                Picker::PresetsOf { .. } => PickerShown::Presets,
                Picker::FieldFor { .. } => PickerShown::Fields,
                Picker::Saved => PickerShown::Saved,
            },
            picker_title: title.to_owned(),
            picker_placeholder: format!("Search {}", title.to_lowercase()),
            picker_values: self.value_choices(items),
            preset_choices: match (&self.picker, editing_info) {
                (Picker::PresetsOf { .. }, Some(info)) => self
                    .presets_for(&info, items.len())
                    .into_iter()
                    .map(|label| Choice {
                        label: label.to_owned(),
                        is_heading: false,
                        is_checked: false,
                    })
                    .collect(),
                _ => Vec::new(),
            },
            field_choices: self.field_choices(editing_info),
            saved_choices: (self.saved.iter())
                .map(|saved| Choice {
                    label: saved.name.clone(),
                    is_heading: false,
                    is_checked: saved.filters == self.focus,
                })
                .collect(),
            chips: self.chips(),
        }
    }

    fn value_choices(&self, items: &[T]) -> Vec<ValueChoice> {
        let Picker::ValuesOf { rule } = self.picker else {
            return Vec::new();
        };
        let picked = self.condition(rule).map(Condition::picked).unwrap_or(&[]);
        self.value_options(items, rule)
            .into_iter()
            .map(|(label, count)| ValueChoice {
                is_picked: picked.contains(&label),
                label,
                count: count.to_string(),
            })
            .collect()
    }

    fn field_choices(&self, editing: Option<Info>) -> Vec<Choice> {
        if !matches!(self.picker, Picker::FieldFor { .. }) {
            return Vec::new();
        }
        self.field_menu()
            .into_iter()
            .map(|entry| match entry {
                Menu::Heading(group) => Choice {
                    label: group.to_owned(),
                    is_heading: true,
                    is_checked: false,
                },
                Menu::Field(info) => Choice {
                    label: info.title.to_owned(),
                    is_heading: false,
                    is_checked: editing.is_some_and(|editing| editing.key == info.key),
                },
            })
            .collect()
    }

    fn rule_line(&self, rule: usize) -> Option<RuleLine> {
        let condition = self.condition(rule)?;
        let info = info_of(&self.infos, &condition.field)?;
        let operator = condition.operator;
        let is_valueless = !say::takes_value(operator);
        let is_typed = info.kind != Kind::Flag && !say::picks_values(operator);
        let has_presets = !self.presets_for(info, usize::MAX).is_empty();
        Some(RuleLine {
            field: info.title.to_owned(),
            operator: operator_label(operator).to_owned(),
            value: value_text(info.kind, condition),
            is_typed,
            hint: hint(info.kind, operator),
            action: if has_presets && !is_valueless {
                PRESETS_LABEL
            } else {
                ""
            },
            is_valueless,
        })
    }

    fn chips(&self) -> Vec<String> {
        let rules = &self.focus.filters.rules;
        (self.chip_slots().into_iter())
            .filter_map(|slot| match &rules[slot] {
                Entry::Leaf(condition) if is_favorites(condition) => Some("Favorites".to_owned()),
                Entry::Leaf(condition) => {
                    let info = info_of(&self.infos, &condition.field)?;
                    Some(say::describe(info.title, info.kind, condition))
                }
                Entry::Group(_) => None,
            })
            .collect()
    }
}

enum Menu {
    Heading(&'static str),
    Field(Info),
}

fn is_favorites(condition: &Condition) -> bool {
    condition.field == FAVOURITE
        && condition.operator == Operator::Is
        && condition.value == Some(Value::Flag(true))
}

/// The one or two boxes a typed value is read from: a range is typed "from to to", or "from - to"
/// where its ends are numbers.
fn boxes_of(kind: Kind, operator: Operator, text: &str) -> [String; 2] {
    let single = [text.to_owned(), String::new()];
    if !say::is_range(operator) {
        return single;
    }
    let ends = match kind {
        Kind::Number(_) => text
            .split_once(" to ")
            .or_else(|| text.split_once(['-', '\u{2013}'])),
        _ => text.split_once(" to "),
    };
    ends.map_or(single, |(from, to)| {
        [from.trim().to_owned(), to.trim().to_owned()]
    })
}

fn value_text(kind: Kind, condition: &Condition) -> String {
    if kind == Kind::Flag {
        return match condition.value {
            Some(Value::Flag(true)) => "yes".to_owned(),
            Some(Value::Flag(false)) => "no".to_owned(),
            _ => EITHER.to_owned(),
        };
    }
    if say::picks_values(condition.operator) {
        return condition.picked().join(", ");
    }
    match say::typed(kind, condition) {
        [from, to] if to.is_empty() => from,
        [from, to] => format!("{from} to {to}"),
    }
}

fn hint(kind: Kind, operator: Operator) -> String {
    match (kind, say::is_range(operator)) {
        (Kind::Number(measure), true) if measure.unit() == "min:sec" => "3:00 - 4:30",
        (Kind::Number(_), true) => "10 - 20",
        (_, true) => "2026-01-01 to 2026-12-31",
        _ => say::hint(kind, operator, false),
    }
    .to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::focus::{date, flag, number, text, values};
    use crate::rules::FieldValue;
    use crate::rules::words::Measure;

    struct Song {
        title: &'static str,
        genre: &'static str,
        plays: i64,
        loved: bool,
        added: &'static str,
    }

    const FIELDS: &[Field<Song>] = &[
        text("title", "Title", "Basics", |song, _| {
            FieldValue::Texts(vec![song.title.to_owned()])
        }),
        values("genre", "Genres", "Music", |song, _| {
            FieldValue::Texts(vec![song.genre.to_owned()])
        }),
        number(
            "playCount",
            "Plays",
            "Plays and dates",
            Measure::Plays,
            |song, _| FieldValue::Number(Some(song.plays)),
        ),
        flag(FAVOURITE, "Favourite", "Plays and dates", |song, _| {
            FieldValue::Flag(song.loved)
        }),
        flag("public", "Public", "Basics", |song, _| {
            FieldValue::Flag(song.plays > 4)
        }),
        date("added", "Added", "Plays and dates", |song, _| {
            FieldValue::Day(crate::rules::day_number(song.added))
        }),
    ];

    fn library() -> Vec<Song> {
        vec![
            Song {
                title: "Dawn",
                genre: "Jazz",
                plays: 9,
                loved: true,
                added: "2020-01-01",
            },
            Song {
                title: "Dusk",
                genre: "Jazz",
                plays: 2,
                loved: false,
                added: "2020-02-01",
            },
            Song {
                title: "Noon",
                genre: "Blues",
                plays: 5,
                loved: false,
                added: "2020-03-01",
            },
        ]
    }

    fn filters() -> Filters<Song> {
        Filters::new(
            Setup {
                key: "songs",
                fields: FIELDS,
                sentence: "Songs that match",
                empty_line: "No rules.",
            },
            Vec::new(),
        )
    }

    fn passing(filters: &Filters<Song>) -> Vec<&'static str> {
        let songs = library();
        let allowed = filters.allowed(&songs);
        songs
            .iter()
            .enumerate()
            .filter(|(at, _)| allowed.as_ref().is_none_or(|allowed| allowed[*at]))
            .map(|(_, song)| song.title)
            .collect()
    }

    /// The menu's choice of the field titled `title`.
    fn menu_choice(filters: &Filters<Song>, title: &str) -> usize {
        filters
            .view(&library())
            .field_choices
            .iter()
            .position(|choice| choice.label == title)
            .unwrap()
    }

    fn add_rule_on(filters: &mut Filters<Song>, title: &str) {
        filters.add_rule();
        filters.pick_field(menu_choice(filters, title));
    }

    #[test]
    fn a_new_rule_wants_everything_until_it_has_a_value() {
        let mut filters = filters();
        add_rule_on(&mut filters, "Plays");
        assert_eq!(passing(&filters), ["Dawn", "Dusk", "Noon"]);
        assert!(!filters.view(&library()).is_active);
    }

    #[test]
    fn the_fields_are_listed_under_the_headings_of_the_old_app() {
        let mut filters = filters();
        filters.add_rule();
        let view = filters.view(&library());
        let labels: Vec<_> = (view.field_choices.iter())
            .map(|choice| (choice.label.as_str(), choice.is_heading))
            .collect();
        assert_eq!(
            labels,
            [
                ("Basics", true),
                ("Title", false),
                ("Public", false),
                ("Music", true),
                ("Genres", false),
                ("Plays and dates", true),
                ("Plays", false),
                ("Added", false),
            ]
        );
        filters.set_picker_search("gen".into());
        assert_eq!(filters.view(&library()).field_choices.len(), 2);
    }

    #[test]
    fn picking_values_counts_what_each_leaves_and_filters_by_the_picks() {
        let mut filters = filters();
        add_rule_on(&mut filters, "Genres");
        let view = filters.view(&library());
        assert_eq!(view.picker, PickerShown::Values);
        let counts: Vec<_> = (view.picker_values.iter())
            .map(|value| (value.label.as_str(), value.count.as_str()))
            .collect();
        assert_eq!(counts, [("Jazz", "2"), ("Blues", "1")]);
        filters.pick_value(&library(), 1);
        assert_eq!(passing(&filters), ["Noon"]);
        filters.pick_value(&library(), 0);
        assert_eq!(passing(&filters), ["Dawn", "Dusk", "Noon"]);
        assert_eq!(filters.view(&library()).rules[0].value, "Blues, Jazz");
    }

    #[test]
    fn the_comparison_of_a_rule_goes_round_the_ones_its_field_takes() {
        let mut filters = filters();
        add_rule_on(&mut filters, "Plays");
        filters.type_value(0, "5");
        assert_eq!(filters.view(&library()).rules[0].operator, "between");
        filters.cycle_operator(0);
        assert_eq!(filters.view(&library()).rules[0].operator, "is");
        filters.type_value(0, "5");
        assert_eq!(passing(&filters), ["Noon"]);
        filters.cycle_operator(0);
        filters.cycle_operator(0);
        filters.type_value(0, "5");
        assert_eq!(filters.view(&library()).rules[0].operator, "more than");
        assert_eq!(passing(&filters), ["Dawn"]);
    }

    #[test]
    fn a_range_is_typed_as_one_text() {
        let mut filters = filters();
        add_rule_on(&mut filters, "Plays");
        filters.type_value(0, "2 - 5");
        assert_eq!(passing(&filters), ["Dusk", "Noon"]);
        assert_eq!(filters.view(&library()).rules[0].value, "2 to 5");
        filters.type_value(0, "5 - 2");
        assert_eq!(passing(&filters), ["Dawn", "Dusk", "Noon"]);
    }

    #[test]
    fn a_comparison_that_takes_no_value_has_no_value_box() {
        let mut filters = filters();
        add_rule_on(&mut filters, "Title");
        for _ in 0..5 {
            filters.cycle_operator(0);
        }
        let view = filters.view(&library());
        let rule = &view.rules[0];
        assert_eq!(rule.operator, "is empty");
        assert!(rule.is_valueless);
        assert_eq!(passing(&filters), Vec::<&str>::new());
    }

    #[test]
    fn a_flag_turns_over_when_pressed_and_the_heart_is_not_among_the_fields() {
        let mut filters = filters();
        filters.set_favorites_only(true);
        assert_eq!(passing(&filters), ["Dawn"]);
        let view = filters.view(&library());
        assert!(view.rules.is_empty());
        assert_eq!(view.chips, ["Favorites"]);
        filters.set_favorites_only(false);
        add_rule_on(&mut filters, "Public");
        assert_eq!(filters.view(&library()).rules[0].value, EITHER);
        filters.press_value(0);
        assert_eq!(passing(&filters), ["Dawn", "Noon"]);
        filters.press_value(0);
        assert_eq!(passing(&filters), ["Dusk"]);
    }

    #[test]
    fn a_preset_sets_the_rule_in_one_press() {
        let mut filters = filters();
        add_rule_on(&mut filters, "Plays");
        assert_eq!(filters.view(&library()).rules[0].action, PRESETS_LABEL);
        filters.open_presets(0);
        assert!(filters.view(&library()).preset_choices.is_empty());
        let songs: Vec<Song> = (0..30)
            .map(|at| Song {
                title: "x",
                genre: "Jazz",
                plays: at + 1,
                loved: false,
                added: "2020-01-01",
            })
            .collect();
        let choices = filters.view(&songs).preset_choices;
        assert_eq!(choices[0].label, "Top 25");
        filters.pick_preset(&songs, 0);
        let allowed = filters.allowed(&songs).unwrap();
        assert_eq!(allowed.iter().filter(|&&yes| yes).count(), 25);
    }

    #[test]
    fn saved_rules_come_back_under_their_name() {
        let mut filters = filters();
        add_rule_on(&mut filters, "Genres");
        filters.pick_value(&library(), 1);
        filters.set_saved_name("  Blues only  ".into());
        assert!(filters.save_as_named());
        assert_eq!(filters.saved()[0].name, "Blues only");
        filters.clear();
        assert_eq!(passing(&filters), ["Dawn", "Dusk", "Noon"]);
        filters.pick_saved(0);
        assert_eq!(passing(&filters), ["Noon"]);
        filters.set_saved_name("   ".into());
        assert!(!filters.save_as_named());
    }

    #[test]
    fn a_chip_lets_its_rule_go() {
        let mut filters = filters();
        add_rule_on(&mut filters, "Genres");
        filters.pick_value(&library(), 0);
        add_rule_on(&mut filters, "Title");
        filters.type_value(1, "dusk");
        assert_eq!(filters.view(&library()).chips.len(), 2);
        filters.remove_chip(1);
        assert_eq!(passing(&filters), ["Dawn", "Dusk"]);
        assert_eq!(filters.view(&library()).rules.len(), 1);
    }

    #[test]
    fn escape_closes_the_picker_then_the_editor() {
        let mut filters = filters();
        filters.open();
        filters.add_rule();
        assert!(filters.close_overlay());
        assert_eq!(filters.view(&[]).picker, PickerShown::Nothing);
        assert!(filters.close_overlay());
        assert!(!filters.view(&[]).is_open);
        assert!(!filters.close_overlay());
    }

    #[test]
    fn a_click_on_a_choice_that_is_gone_changes_nothing() {
        let mut filters = filters();
        filters.remove_rule(3);
        filters.cycle_operator(2);
        filters.type_value(2, "x");
        filters.press_value(2);
        filters.pick_field(99);
        filters.pick_value(&library(), 4);
        filters.pick_saved(1);
        filters.remove_chip(7);
        assert_eq!(passing(&filters), ["Dawn", "Dusk", "Noon"]);
    }
}
