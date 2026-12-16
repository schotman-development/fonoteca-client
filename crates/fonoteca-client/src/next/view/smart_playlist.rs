//! The smart playlist editor without a window: what has been typed and chosen, and what that shows.
//! The rules, their typing and their checks are the old app's (`crate::smart::draft`).

use opensubsonic::Child;

use crate::browse::smart::{NO_GROUPS_ON_SERVER, groups_line};
use crate::next::view::playlists::facts;
use crate::smart::draft::Draft;
use crate::smart::words::{SORTS, field_label, operator_label, value_hint};
use crate::smart::{Now, select};

/// How many of the songs found the preview names.
const PREVIEW_SONGS: usize = 5;

/// What the list of choices is open for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Choosing {
    Field(usize),
    Operator(usize),
    Order,
}

/// What a server must be able to do for the rules to be kept there.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Server {
    /// Whether the server takes rules in groups, the second version of its smart playlists.
    pub takes_groups: bool,
}

#[derive(Default)]
pub struct Editor {
    pub draft: Draft,
    pub server: Server,
    choosing: Option<Choosing>,
}

impl Editor {
    pub fn new(draft: Draft, server: Server) -> Self {
        Self {
            draft,
            server,
            choosing: None,
        }
    }

    pub fn toggle_matching(&mut self) {
        self.draft.match_all = !self.draft.match_all;
    }

    pub fn add_rule(&mut self) {
        self.draft.add_row();
        self.choosing = None;
    }

    pub fn remove_rule(&mut self, rule: usize) {
        self.draft.remove_row(rule);
        self.choosing = None;
    }

    pub fn type_value(&mut self, rule: usize, text: String) {
        self.draft.set_text(rule, &text);
    }

    /// Opens a list of choices, or closes it when it is the one open.
    pub fn choose(&mut self, choosing: Choosing) {
        self.choosing = (self.choosing != Some(choosing)).then_some(choosing);
    }

    pub fn pick(&mut self, choice: usize) {
        match self.choosing.take() {
            Some(Choosing::Field(at)) => self.draft.set_field(at, choice),
            Some(Choosing::Operator(at)) => self.draft.set_operator(at, choice),
            Some(Choosing::Order) if choice < SORTS.len() => self.draft.sort = choice,
            Some(Choosing::Order) | None => {}
        }
    }

    /// Closes the list of choices. Returns false when none was open.
    pub fn close_choices(&mut self) -> bool {
        self.choosing.take().is_some()
    }

    /// Whether the rules need groups and the server does not take them.
    fn is_refused_for_groups(&self) -> bool {
        let needs_groups = self.draft.rules().is_ok_and(|rules| rules.version() > 1);
        needs_groups && !self.server.takes_groups
    }

    /// What can be saved: every rule reads, the limit does, and the server takes the rules.
    pub fn rules_to_save(&self) -> Option<crate::smart::SmartRules> {
        let rules = self.draft.rules().ok()?;
        (!self.is_refused_for_groups()).then_some(rules)
    }

    pub fn view(&self, library: &[Child], now: &Now, seed: u64) -> View {
        let found = (self.draft.readable_rules()).map(|rules| select(library, &rules, now, seed));
        let (choices_title, choices) = self.choices();
        let problem = match self.is_refused_for_groups() {
            true => NO_GROUPS_ON_SERVER.to_owned(),
            false => self.draft.problem(),
        };
        View {
            match_label: if self.draft.match_all { "all" } else { "any" },
            rules: self.draft.rows.iter().map(rule_line).collect(),
            order_label: SORTS[self.draft.sort.min(SORTS.len() - 1)].0,
            preview_summary: found
                .as_deref()
                .map_or_else(|| "No rules to match yet".to_owned(), facts_of),
            preview_songs: found
                .iter()
                .flatten()
                .take(PREVIEW_SONGS)
                .map(|song| match &song.artist {
                    Some(artist) => format!("{} \u{b7} {artist}", song.title),
                    None => song.title.clone(),
                })
                .collect(),
            note: [groups_line(&self.draft), problem]
                .into_iter()
                .filter(|line| !line.is_empty())
                .collect::<Vec<_>>()
                .join(" "),
            can_save: !self.draft.name.trim().is_empty() && self.rules_to_save().is_some(),
            choices_title,
            choices,
        }
    }

    /// The heading and lines of the open list; empty when none is.
    fn choices(&self) -> (&'static str, Vec<Choice>) {
        let row = |at: usize| self.draft.rows.get(at);
        match self.choosing {
            Some(Choosing::Field(at)) => (
                "Field",
                row(at).map_or_else(Vec::new, |row| {
                    let fields = row.fields();
                    let at = row.field_index();
                    (fields.into_iter().enumerate())
                        .map(|(index, field)| Choice {
                            label: field_label(field),
                            checked: index == at,
                        })
                        .collect()
                }),
            ),
            Some(Choosing::Operator(at)) => (
                "Compare",
                row(at).map_or_else(Vec::new, |row| {
                    (row.field.operators().iter())
                        .map(|&operator| Choice {
                            label: operator_label(operator),
                            checked: operator == row.operator,
                        })
                        .collect()
                }),
            ),
            Some(Choosing::Order) => (
                "Sorted by",
                (SORTS.iter().enumerate())
                    .map(|(index, (label, _))| Choice {
                        label,
                        checked: index == self.draft.sort,
                    })
                    .collect(),
            ),
            None => ("", Vec::new()),
        }
    }
}

fn facts_of(songs: &[&Child]) -> String {
    facts(&songs.iter().map(|song| (*song).clone()).collect::<Vec<_>>())
}

pub struct RuleLine {
    pub field: &'static str,
    pub operator: &'static str,
    pub value: String,
    pub placeholder: &'static str,
}

fn rule_line(row: &crate::smart::draft::Row) -> RuleLine {
    RuleLine {
        field: field_label(row.field),
        operator: operator_label(row.operator),
        value: row.text.clone(),
        placeholder: value_hint(row.field, row.operator),
    }
}

pub struct Choice {
    pub label: &'static str,
    pub checked: bool,
}

pub struct View {
    pub match_label: &'static str,
    pub rules: Vec<RuleLine>,
    pub order_label: &'static str,
    pub preview_summary: String,
    pub preview_songs: Vec<String>,
    /// What the editor says besides the rules: the groups it leaves alone and what stops a save.
    pub note: String,
    pub can_save: bool,
    pub choices_title: &'static str,
    pub choices: Vec<Choice>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::{Entry, Group, Matching};
    use crate::smart::{Field, Operator, Rule, SmartRules, Sort, SortKey, Value};
    use std::collections::HashMap;

    fn library() -> Vec<Child> {
        (0..8)
            .map(|number| Child {
                id: number.to_string(),
                title: format!("Song {number}"),
                artist: Some("Ana".into()),
                genre: Some("Jazz".into()),
                year: Some(2020),
                duration: Some(60),
                ..Child::default()
            })
            .collect()
    }

    fn server() -> Server {
        Server { takes_groups: true }
    }

    fn view_of(editor: &Editor, songs: &[Child]) -> View {
        let tags = HashMap::new();
        let now = Now {
            today: 0,
            matching: Matching::Device,
            tags: &tags,
        };
        editor.view(songs, &now, 0)
    }

    fn named(editor: &mut Editor) {
        editor.draft.name = "Quiet".into();
    }

    #[test]
    fn a_new_playlist_waits_for_a_name_and_a_value() {
        let mut editor = Editor::new(Draft::default(), server());
        let view = view_of(&editor, &library());
        assert_eq!(view.preview_summary, "No rules to match yet");
        assert!(!view.can_save);
        editor.type_value(0, "jazz".into());
        let view = view_of(&editor, &library());
        assert_eq!(view.preview_summary, "8 tracks · 8:00");
        assert_eq!(view.preview_songs.len(), PREVIEW_SONGS);
        assert!(!view.can_save);
        named(&mut editor);
        assert!(view_of(&editor, &library()).can_save);
        editor.add_rule();
        assert!(
            !view_of(&editor, &library()).can_save,
            "a rule without a value"
        );
        editor.remove_rule(1);
        editor.remove_rule(0);
        assert!(!view_of(&editor, &library()).can_save, "no rules at all");
    }

    #[test]
    fn a_limit_that_does_not_read_stops_the_save() {
        let mut editor = Editor::new(Draft::default(), server());
        editor.type_value(0, "Jazz".into());
        for typed in ["0", "many", "5001"] {
            editor.draft.limit = typed.into();
            assert!(editor.rules_to_save().is_none(), "{typed}");
        }
        editor.draft.limit = String::new();
        assert_eq!(editor.rules_to_save().unwrap().limit, None);
    }

    #[test]
    fn every_field_comparison_and_order_of_the_old_editor_is_offered() {
        let mut editor = Editor::new(Draft::default(), server());
        editor.choose(Choosing::Field(0));
        let fields = view_of(&editor, &[]).choices;
        assert_eq!(fields.len(), 19, "twenty fields, but moods are not offered");
        assert!(fields.iter().any(|field| field.label == "Album artist"));
        assert!(fields.iter().any(|field| field.label == "Sample rate (Hz)"));
        editor.choose(Choosing::Order);
        assert_eq!(view_of(&editor, &[]).choices.len(), 19);
        editor.pick(1);
        assert_eq!(view_of(&editor, &[]).order_label, "Most played");
        editor.choose(Choosing::Field(0));
        editor.pick(
            fields
                .iter()
                .position(|field| field.label == "Year")
                .unwrap(),
        );
        editor.choose(Choosing::Operator(0));
        let operators: Vec<_> = view_of(&editor, &[])
            .choices
            .iter()
            .map(|choice| choice.label)
            .collect();
        assert_eq!(
            operators,
            ["is", "is not", "more than", "less than", "between"]
        );
        editor.pick(4);
        editor.type_value(0, "1990 - 1999".into());
        let line = &view_of(&editor, &[]).rules[0];
        assert_eq!(
            (line.operator, line.value.as_str()),
            ("between", "1990 - 1999")
        );
        assert!(editor.draft.rows[0].rule().is_some());
    }

    #[test]
    fn another_field_of_the_same_kind_keeps_what_was_typed() {
        let mut editor = Editor::new(Draft::default(), server());
        editor.type_value(0, "Ana".into());
        editor.choose(Choosing::Field(0));
        editor.pick(1);
        let line = &view_of(&editor, &[]).rules[0];
        assert_eq!((line.field, line.value.as_str()), ("Artist", "Ana"));
        editor.choose(Choosing::Field(0));
        let year = (view_of(&editor, &[]).choices.iter())
            .position(|choice| choice.label == "Year")
            .unwrap();
        editor.pick(year);
        let line = &view_of(&editor, &[]).rules[0];
        assert_eq!((line.value.as_str(), line.placeholder), ("", "number"));
    }

    #[test]
    fn a_list_closes_on_a_second_press_and_on_escape() {
        let mut editor = Editor::new(Draft::default(), server());
        editor.choose(Choosing::Order);
        editor.choose(Choosing::Order);
        assert!(view_of(&editor, &[]).choices.is_empty());
        editor.choose(Choosing::Order);
        assert!(editor.close_choices());
        assert!(!editor.close_choices());
        editor.choose(Choosing::Order);
        editor.pick(99);
        assert_eq!(view_of(&editor, &[]).order_label, "Recently added");
    }

    fn rules_with_a_group() -> SmartRules {
        let genre = |name: &str| {
            Entry::Leaf(Rule {
                field: Field::Genre,
                operator: Operator::Is,
                value: Some(Value::Text(name.into())),
            })
        };
        SmartRules {
            root: Group {
                match_all: true,
                rules: vec![
                    genre("Blues"),
                    Entry::Group(Group {
                        match_all: false,
                        rules: vec![genre("Folk"), genre("Jazz")],
                    }),
                ],
            },
            sort: Sort {
                by: SortKey::PlayCount,
                descending: true,
            },
            limit: Some(9),
        }
    }

    #[test]
    fn groups_are_kept_through_an_edit_and_need_a_server_that_takes_them() {
        let rules = rules_with_a_group();
        let draft = Draft::editing("p", "Focus", &rules);
        let mut editor = Editor::new(draft, server());
        assert_eq!(editor.rules_to_save(), Some(rules));
        let view = view_of(&editor, &[]);
        assert!(view.note.starts_with("1 group of rules kept as they are."));
        assert_eq!(view.order_label, "Most played");
        editor.server.takes_groups = false;
        assert!(editor.rules_to_save().is_none());
        assert!(view_of(&editor, &[]).note.contains("keeps flat rules only"));
    }
}
