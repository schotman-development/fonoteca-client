//! A smart playlist's rules and the songs they pick. The names follow the old app's smart
//! playlists, so a server's source can map the one onto the other.

use std::cmp::Ordering;
use std::time::{SystemTime, UNIX_EPOCH};

use opensubsonic::Child;

/// How many songs a smart playlist keeps when no limit is given.
pub const DEFAULT_LIMIT: usize = 500;
/// The most songs a smart playlist may keep.
pub const MOST_LIMIT: usize = 5000;
const SECONDS_PER_DAY: u64 = 86_400;
pub const YES: &str = "yes";
const NO: &str = "no";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Field {
    Title,
    Artist,
    Album,
    Genre,
    Format,
    Year,
    PlayCount,
    Added,
    LastPlayed,
    Favourite,
}

/// What a field holds, which decides how it compares.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Text,
    Number,
    Date,
    Flag,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Operator {
    Is,
    IsNot,
    Contains,
    NotContains,
    GreaterThan,
    LessThan,
    InTheLast,
    NotInTheLast,
    Never,
}

impl Field {
    pub const ALL: [Field; 10] = [
        Field::Title,
        Field::Artist,
        Field::Album,
        Field::Genre,
        Field::Format,
        Field::Year,
        Field::PlayCount,
        Field::Added,
        Field::LastPlayed,
        Field::Favourite,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Field::Title => "Title",
            Field::Artist => "Artist",
            Field::Album => "Album",
            Field::Genre => "Genre",
            Field::Format => "Format",
            Field::Year => "Year",
            Field::PlayCount => "Play count",
            Field::Added => "Added",
            Field::LastPlayed => "Last played",
            Field::Favourite => "Favourite",
        }
    }

    pub fn kind(self) -> Kind {
        match self {
            Field::Title | Field::Artist | Field::Album | Field::Genre | Field::Format => {
                Kind::Text
            }
            Field::Year | Field::PlayCount => Kind::Number,
            Field::Added | Field::LastPlayed => Kind::Date,
            Field::Favourite => Kind::Flag,
        }
    }

    /// The operators the field takes, the first being what a new rule has.
    pub fn operators(self) -> &'static [Operator] {
        use Operator::*;
        match self.kind() {
            Kind::Text => &[Is, IsNot, Contains, NotContains],
            Kind::Number => &[Is, IsNot, GreaterThan, LessThan],
            Kind::Date if self == Field::LastPlayed => &[InTheLast, NotInTheLast, Never],
            Kind::Date => &[InTheLast, NotInTheLast],
            Kind::Flag => &[Is],
        }
    }

    fn text_of(self, song: &Child) -> Option<&str> {
        match self {
            Field::Title => Some(&song.title),
            Field::Artist => song.artist.as_deref(),
            Field::Album => song.album.as_deref(),
            Field::Genre => song.genre.as_deref(),
            _ => song.suffix.as_deref(),
        }
    }
}

impl Operator {
    pub fn label(self) -> &'static str {
        match self {
            Operator::Is => "is",
            Operator::IsNot => "is not",
            Operator::Contains => "contains",
            Operator::NotContains => "does not contain",
            Operator::GreaterThan => "is above",
            Operator::LessThan => "is below",
            Operator::InTheLast => "in the last",
            Operator::NotInTheLast => "not in the last",
            Operator::Never => "never",
        }
    }
}

/// One rule, its value as the person typed it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Rule {
    pub field: Field,
    pub operator: Operator,
    pub value: String,
}

impl Rule {
    /// Whether the value reads as one the field can be compared with.
    pub fn is_complete(&self) -> bool {
        let value = self.value.trim();
        match (self.operator, self.field.kind()) {
            (Operator::Never, _) => true,
            (_, Kind::Text) => !value.is_empty(),
            (_, Kind::Number | Kind::Date) => value.parse::<i64>().is_ok(),
            (_, Kind::Flag) => value.eq_ignore_ascii_case(YES) || value.eq_ignore_ascii_case(NO),
        }
    }

    /// Whether the song passes, `today` being days since 1970. A song with no value for the
    /// field fails every rule on it but the negative ones.
    fn admits(&self, song: &Child, today: i64) -> bool {
        use Operator::*;
        let typed = self.value.trim().to_lowercase();
        let number = typed.parse::<i64>().ok();
        let negated = matches!(self.operator, IsNot | NotContains | NotInTheLast);
        let found = match self.field.kind() {
            Kind::Text => self.field.text_of(song).is_some_and(|text| {
                let text = text.to_lowercase();
                match self.operator {
                    Contains | NotContains => text.contains(&typed),
                    _ => text == typed,
                }
            }),
            Kind::Number => {
                let held = match self.field {
                    Field::Year => song.year,
                    _ => Some(song.play_count.unwrap_or(0)),
                };
                held.zip(number)
                    .is_some_and(|(held, wanted)| match self.operator {
                        GreaterThan => held > wanted,
                        LessThan => held < wanted,
                        _ => held == wanted,
                    })
            }
            Kind::Date => {
                let held = match self.field {
                    Field::Added => song.created.as_deref(),
                    _ => song.played.as_deref(),
                };
                match self.operator {
                    Never => held.is_none(),
                    _ => held
                        .and_then(day_of)
                        .zip(number)
                        .is_some_and(|(day, days)| day >= today.saturating_sub(days)),
                }
            }
            Kind::Flag => song.starred.is_some() == (typed == YES),
        };
        found != negated
    }
}

/// Rules inside the rules, which the editor leaves as they are.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Group {
    pub match_all: bool,
    pub rules: Vec<Rule>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Order {
    Title,
    Artist,
    NewestYear,
    #[default]
    RecentlyAdded,
    RecentlyPlayed,
    MostPlayed,
}

impl Order {
    pub const ALL: [Order; 6] = [
        Order::Title,
        Order::Artist,
        Order::NewestYear,
        Order::RecentlyAdded,
        Order::RecentlyPlayed,
        Order::MostPlayed,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Order::Title => "Title A-Z",
            Order::Artist => "Artist A-Z",
            Order::NewestYear => "Newest year first",
            Order::RecentlyAdded => "Recently added",
            Order::RecentlyPlayed => "Recently played",
            Order::MostPlayed => "Most played",
        }
    }

    fn compare(self, first: &Child, second: &Child) -> Ordering {
        let lower = |text: &Option<String>| text.as_deref().unwrap_or_default().to_lowercase();
        match self {
            Order::Title => first.title.to_lowercase().cmp(&second.title.to_lowercase()),
            Order::Artist => lower(&first.artist).cmp(&lower(&second.artist)),
            Order::NewestYear => second.year.cmp(&first.year),
            Order::RecentlyAdded => second.created.cmp(&first.created),
            Order::RecentlyPlayed => second.played.cmp(&first.played),
            Order::MostPlayed => second.play_count.cmp(&first.play_count),
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SmartRules {
    pub match_all: bool,
    pub rules: Vec<Rule>,
    pub groups: Vec<Group>,
    pub order: Order,
    /// None keeps `DEFAULT_LIMIT` songs.
    pub limit: Option<usize>,
}

impl SmartRules {
    fn admits(&self, song: &Child, today: i64) -> bool {
        let rule = |rule: &Rule| rule.admits(song, today);
        let group = |group: &Group| {
            if group.match_all {
                group.rules.iter().all(rule)
            } else {
                group.rules.iter().any(rule)
            }
        };
        if self.match_all {
            self.rules.iter().all(rule) && self.groups.iter().all(group)
        } else {
            self.rules.iter().any(rule) || self.groups.iter().any(group)
        }
    }

    /// The songs the rules pick, in their order, as many as their limit keeps.
    pub fn select(&self, songs: &[Child], today: i64) -> Vec<Child> {
        let mut found: Vec<Child> = songs
            .iter()
            .filter(|song| self.admits(song, today))
            .cloned()
            .collect();
        found.sort_by(|first, second| self.order.compare(first, second));
        found.truncate(self.limit.unwrap_or(DEFAULT_LIMIT));
        found
    }
}

/// Today as days since 1970.
pub fn today() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| (since.as_secs() / SECONDS_PER_DAY) as i64)
}

/// The day of a server's time stamp, such as "2026-01-31T09:00:00Z", as days since 1970.
fn day_of(stamp: &str) -> Option<i64> {
    let mut parts = stamp.get(..10)?.split('-').map(str::parse::<i64>);
    let (year, month, day) = (
        parts.next()?.ok()?,
        parts.next()?.ok()?,
        parts.next()?.ok()?,
    );
    // Counted in years that start in March, so the leap day is the last one.
    let year = if month <= 2 { year - 1 } else { year };
    let (era, year_of_era) = (year.div_euclid(400), year.rem_euclid(400));
    let day_of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    Some(era * 146_097 + day_of_era - 719_468)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(field: Field, operator: Operator, value: &str) -> Rule {
        Rule {
            field,
            operator,
            value: value.into(),
        }
    }

    fn song(id: &str, genre: &str, plays: i64, played: Option<&str>) -> Child {
        Child {
            id: id.into(),
            title: id.into(),
            genre: Some(genre.into()),
            play_count: Some(plays),
            played: played.map(String::from),
            ..Child::default()
        }
    }

    fn picked(rules: &SmartRules, today: i64) -> Vec<String> {
        let songs = [
            song("c", "Jazz", 1, None),
            song("a", "Folk", 9, Some("2026-12-01T10:00:00Z")),
            song("b", "Jazz", 5, Some("2026-01-01T10:00:00Z")),
        ];
        rules
            .select(&songs, today)
            .into_iter()
            .map(|s| s.id)
            .collect()
    }

    fn rules(match_all: bool, rules: Vec<Rule>) -> SmartRules {
        SmartRules {
            match_all,
            rules,
            groups: Vec::new(),
            order: Order::Title,
            limit: None,
        }
    }

    #[test]
    fn a_stamp_is_counted_from_1970() {
        assert_eq!(day_of("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(day_of("2000-03-01"), Some(11_017));
        assert_eq!(day_of("soon"), None);
    }

    #[test]
    fn all_narrows_and_any_widens() {
        let both = vec![
            rule(Field::Genre, Operator::Is, "jazz"),
            rule(Field::PlayCount, Operator::GreaterThan, "3"),
        ];
        assert_eq!(picked(&rules(true, both.clone()), 0), ["b"]);
        assert_eq!(picked(&rules(false, both), 0), ["a", "b", "c"]);
    }

    #[test]
    fn a_group_counts_as_one_rule_and_the_limit_cuts_after_the_order() {
        let mut wanted = rules(true, vec![rule(Field::Title, Operator::IsNot, "c")]);
        wanted.groups.push(Group {
            match_all: false,
            rules: vec![
                rule(Field::Genre, Operator::Is, "Folk"),
                rule(Field::Genre, Operator::Contains, "az"),
            ],
        });
        wanted.order = Order::MostPlayed;
        wanted.limit = Some(1);
        assert_eq!(picked(&wanted, 0), ["a"]);
    }

    #[test]
    fn dates_count_back_from_today_and_never_played_has_none() {
        let today = day_of("2026-12-10").unwrap();
        let on = |operator, value| rules(true, vec![rule(Field::LastPlayed, operator, value)]);
        assert_eq!(picked(&on(Operator::InTheLast, "30"), today), ["a"]);
        assert_eq!(picked(&on(Operator::NotInTheLast, "30"), today), ["b", "c"]);
        assert_eq!(picked(&on(Operator::Never, ""), today), ["c"]);
    }

    #[test]
    fn a_value_has_to_read_as_what_the_field_holds() {
        assert!(!rule(Field::Year, Operator::Is, "soon").is_complete());
        assert!(!rule(Field::Genre, Operator::Is, " ").is_complete());
        assert!(!rule(Field::Favourite, Operator::Is, "maybe").is_complete());
        assert!(rule(Field::Favourite, Operator::Is, "No").is_complete());
        assert!(rule(Field::LastPlayed, Operator::Never, "").is_complete());
    }
}
