//! What Home shows beyond the library's own lists: what was played and rated, the listening
//! rankings and the playlists made for the person.

use std::path::PathBuf;

use crate::next::source::{Album, Reply};

/// The time the listening rankings look back over.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Period {
    Week,
    Month,
    #[default]
    Year,
    AllTime,
}

/// One line of a ranking.
#[derive(Clone, PartialEq, Debug)]
pub struct Ranked {
    /// The album's or artist's id; a genre's name.
    pub id: String,
    pub title: String,
    /// The album's artist; empty for the other rankings.
    pub detail: String,
    pub plays: u32,
    /// Empty for a genre.
    pub cover: PathBuf,
}

/// What was listened to most, each list from the most played.
#[derive(Clone, Default, Debug)]
pub struct Listening {
    pub albums: Vec<Ranked>,
    pub artists: Vec<Ranked>,
    pub genres: Vec<Ranked>,
}

/// The kind of a playlist made for the person, which its banner is coloured by.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    WeeklyJams,
    WeeklyExploration,
    DailyJams,
}

#[derive(Clone, PartialEq, Debug)]
pub struct CreatedPlaylist {
    pub kind: Kind,
    pub title: String,
    /// When it was made for.
    pub detail: String,
    pub cover: PathBuf,
}

pub trait HomeSource {
    /// The albums played last, the latest first.
    fn played_albums(&self) -> Reply<'_, Vec<Album>>;
    /// The albums rated highest, the best first.
    fn top_rated_albums(&self) -> Reply<'_, Vec<Album>>;
    fn listening(&self, period: Period) -> Reply<'_, Listening>;
    fn created_for_you(&self) -> Reply<'_, Vec<CreatedPlaylist>>;
}
