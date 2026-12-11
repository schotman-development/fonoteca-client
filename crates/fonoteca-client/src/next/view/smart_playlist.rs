//! The smart playlist editor without a window: what has been typed and chosen, and what that shows.

use opensubsonic::Child;

use crate::next::smart::{
    DEFAULT_LIMIT, Field, Group, Kind, MOST_LIMIT, Operator, Order, Rule, SmartRules, YES,
};
use crate::next::view::playlists::facts;

/// How many of the songs found the preview names.
const PREVIEW_SONGS: usize = 5;

/// What the list of choices is open for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Choosing {
    Field(usize),
    Operator(usize),
    Order,
}

pub struct Draft {
    pub name: String,
    pub limit: String,
    match_all: bool,
    rules: Vec<Rule>,
    groups: Vec<Group>,
    order: Order,
    choosing: Option<Choosing>,
}

/// A new playlist: one rule waiting for its value.
impl Default for Draft {
    fn default() -> Self {
        Self {
            name: String::new(),
            limit: DEFAULT_LIMIT.to_string(),
            match_all: true,
            rules: vec![new_rule(Field::Genre)],
            groups: Vec::new(),
            order: Order::default(),
            choosing: None,
        }
    }
}

fn new_rule(field: Field) -> Rule {
    Rule {
        field,
        operator: field.operators()[0],
        value: match field.kind() {
            Kind::Flag => YES.to_owned(),
            _ => String::new(),
        },
    }
}

impl Draft {
    pub fn editing(name: &str, rules: SmartRules) -> Self {
        Self {
            name: name.to_owned(),
            limit: rules.limit.map(|l| l.to_string()).unwrap_or_default(),
            match_all: rules.match_all,
            rules: rules.rules,
            groups: rules.groups,
            order: rules.order,
            choosing: None,
        }
    }

    pub fn toggle_matching(&mut self) {
        self.match_all = !self.match_all;
    }

    pub fn add_rule(&mut self) {
        self.rules.push(new_rule(Field::Genre));
        self.choosing = None;
    }

    pub fn remove_rule(&mut self, rule: usize) {
        if rule < self.rules.len() {
            self.rules.remove(rule);
        }
        self.choosing = None;
    }

    pub fn type_value(&mut self, rule: usize, text: String) {
        if let Some(rule) = self.rules.get_mut(rule) {
            rule.value = text;
        }
    }

    /// Opens a list of choices, or closes it when it is the one open.
    pub fn choose(&mut self, choosing: Choosing) {
        self.choosing = (self.choosing != Some(choosing)).then_some(choosing);
    }

    pub fn pick(&mut self, choice: usize) {
        match self.choosing.take() {
            Some(Choosing::Field(at)) => {
                if let (Some(rule), Some(&field)) = (self.rules.get_mut(at), Field::ALL.get(choice))
                {
                    let value = std::mem::take(&mut rule.value);
                    let same_kind = rule.field.kind() == field.kind();
                    *rule = new_rule(field);
                    if same_kind {
                        rule.value = value;
                    }
                }
            }
            Some(Choosing::Operator(at)) => {
                if let Some(rule) = self.rules.get_mut(at)
                    && let Some(&operator) = rule.field.operators().get(choice)
                {
                    rule.operator = operator;
                }
            }
            Some(Choosing::Order) => {
                if let Some(&order) = Order::ALL.get(choice) {
                    self.order = order;
                }
            }
            None => {}
        }
    }

    /// Closes the list of choices. Returns false when none was open.
    pub fn close_choices(&mut self) -> bool {
        self.choosing.take().is_some()
    }

    /// What can be saved: every rule has its value and the limit reads.
    pub fn rules_to_save(&self) -> Option<SmartRules> {
        let limit: Option<usize> = match self.limit.trim() {
            "" => None,
            typed => Some(
                typed
                    .parse()
                    .ok()
                    .filter(|l| (1..=MOST_LIMIT).contains(l))?,
            ),
        };
        let has_rules = !self.rules.is_empty() || !self.groups.is_empty();
        let is_complete = has_rules && self.rules.iter().all(Rule::is_complete);
        is_complete.then(|| self.rules_of(self.rules.clone(), limit))
    }

    /// The rules that read, for a preview that follows what is typed; none while none does.
    fn readable_rules(&self) -> Option<SmartRules> {
        let rules: Vec<Rule> = self
            .rules
            .iter()
            .filter(|rule| rule.is_complete())
            .cloned()
            .collect();
        let limit: Option<usize> = self.limit.trim().parse().ok().filter(|&l| l > 0);
        (!rules.is_empty() || !self.groups.is_empty()).then(|| self.rules_of(rules, limit))
    }

    fn rules_of(&self, rules: Vec<Rule>, limit: Option<usize>) -> SmartRules {
        SmartRules {
            match_all: self.match_all,
            rules,
            groups: self.groups.clone(),
            order: self.order,
            limit,
        }
    }

    pub fn view(&self, library: &[Child], today: i64) -> View {
        let found = self
            .readable_rules()
            .map(|rules| rules.select(library, today));
        let (choices_title, choices) = self.choices();
        View {
            match_label: if self.match_all { "all" } else { "any" },
            rules: self.rules.iter().map(rule_line).collect(),
            order_label: self.order.label(),
            preview_summary: found
                .as_deref()
                .map_or_else(|| "No rules to match yet".to_owned(), facts),
            preview_songs: found
                .iter()
                .flatten()
                .take(PREVIEW_SONGS)
                .map(|song| match &song.artist {
                    Some(artist) => format!("{} \u{b7} {artist}", song.title),
                    None => song.title.clone(),
                })
                .collect(),
            kept_note: match self.groups.len() {
                0 => String::new(),
                1 => "1 group of rules kept as they are.".to_owned(),
                count => format!("{count} groups of rules kept as they are."),
            },
            can_save: !self.name.trim().is_empty() && self.rules_to_save().is_some(),
            choices_title,
            choices,
        }
    }

    /// The heading and lines of the open list; empty when none is.
    fn choices(&self) -> (&'static str, Vec<Choice>) {
        let choice = |label: &'static str, checked: bool| Choice { label, checked };
        match self.choosing {
            Some(Choosing::Field(at)) => (
                "Field",
                Field::ALL
                    .into_iter()
                    .map(|f| choice(f.label(), self.rules.get(at).is_some_and(|r| r.field == f)))
                    .collect(),
            ),
            Some(Choosing::Operator(at)) => (
                "Compare",
                self.rules.get(at).map_or_else(Vec::new, |rule| {
                    let operators = rule.field.operators().iter();
                    operators
                        .map(|&o| choice(o.label(), o == rule.operator))
                        .collect()
                }),
            ),
            Some(Choosing::Order) => (
                "Sorted by",
                Order::ALL
                    .into_iter()
                    .map(|o| choice(o.label(), o == self.order))
                    .collect(),
            ),
            None => ("", Vec::new()),
        }
    }
}

pub struct RuleLine {
    pub field: &'static str,
    pub operator: &'static str,
    pub value: String,
    pub placeholder: &'static str,
}

fn rule_line(rule: &Rule) -> RuleLine {
    RuleLine {
        field: rule.field.label(),
        operator: rule.operator.label(),
        value: rule.value.clone(),
        placeholder: match (rule.operator, rule.field.kind()) {
            (Operator::Never, _) => "",
            (_, Kind::Text) => "text",
            (_, Kind::Number) => "number",
            (_, Kind::Date) => "days",
            (_, Kind::Flag) => "yes or no",
        },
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
    pub kept_note: String,
    pub can_save: bool,
    pub choices_title: &'static str,
    pub choices: Vec<Choice>,
}

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn a_new_playlist_waits_for_a_name_and_a_value() {
        let mut draft = Draft::default();
        let view = draft.view(&library(), 0);
        assert_eq!(view.preview_summary, "No rules to match yet");
        assert!(!view.can_save);
        draft.type_value(0, "jazz".into());
        let view = draft.view(&library(), 0);
        assert_eq!(view.preview_summary, "8 tracks · 8:00");
        assert_eq!(view.preview_songs.len(), PREVIEW_SONGS);
        assert!(!view.can_save);
        draft.name = "Quiet".into();
        assert!(draft.view(&library(), 0).can_save);
        draft.add_rule();
        assert!(
            !draft.view(&library(), 0).can_save,
            "a rule without a value"
        );
        draft.remove_rule(1);
        draft.remove_rule(0);
        assert!(!draft.view(&library(), 0).can_save, "no rules at all");
    }

    #[test]
    fn a_limit_that_does_not_read_stops_the_save() {
        let mut draft = Draft::default();
        draft.type_value(0, "Jazz".into());
        for typed in ["0", "many", "5001"] {
            draft.limit = typed.into();
            assert!(draft.rules_to_save().is_none(), "{typed}");
        }
        draft.limit = String::new();
        assert_eq!(draft.rules_to_save().unwrap().limit, None);
    }

    #[test]
    fn another_field_of_the_same_kind_keeps_what_was_typed() {
        let mut draft = Draft::default();
        draft.type_value(0, "Ana".into());
        draft.choose(Choosing::Field(0));
        assert_eq!(draft.view(&[], 0).choices.len(), Field::ALL.len());
        draft.pick(1);
        let line = &draft.view(&[], 0).rules[0];
        assert_eq!((line.field, line.value.as_str()), ("Artist", "Ana"));
        draft.choose(Choosing::Field(0));
        draft.pick(5);
        let line = &draft.view(&[], 0).rules[0];
        assert_eq!((line.value.as_str(), line.placeholder), ("", "number"));
        draft.choose(Choosing::Operator(0));
        draft.pick(2);
        assert_eq!(draft.view(&[], 0).rules[0].operator, "is above");
    }

    #[test]
    fn a_list_closes_on_a_second_press_and_on_escape() {
        let mut draft = Draft::default();
        draft.choose(Choosing::Order);
        draft.choose(Choosing::Order);
        assert!(draft.view(&[], 0).choices.is_empty());
        draft.choose(Choosing::Order);
        assert!(draft.close_choices());
        assert!(!draft.close_choices());
        draft.pick(99);
        assert_eq!(draft.view(&[], 0).order_label, "Recently added");
    }

    #[test]
    fn groups_are_kept_through_an_edit() {
        let mut rules = Draft::default().rules_of(Vec::new(), Some(9));
        rules.groups.push(Group {
            match_all: false,
            rules: Vec::new(),
        });
        let draft = Draft::editing("Focus", rules.clone());
        assert_eq!(draft.rules_to_save(), Some(rules));
        assert_eq!(
            draft.view(&[], 0).kept_note,
            "1 group of rules kept as they are."
        );
    }
}
