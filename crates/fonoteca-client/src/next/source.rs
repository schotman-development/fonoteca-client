//! Where the library comes from. The pages ask a `Source` and never know whether it is a server or
//! sample data.

pub mod album;
pub mod artist;
pub mod composer;
pub mod downloads;
pub mod folders;
pub mod genres;
pub mod history;
pub mod home;
pub mod lyrics;
pub mod onboarding;
pub mod playlists;
pub mod radio;
pub mod search;
pub mod settings;
pub mod tags;
pub mod tracks;

use std::fmt;
use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;

use opensubsonic::AlbumID3;

use crate::next::source::album::AlbumSource;
use crate::next::source::artist::ArtistSource;
use crate::next::source::composer::ComposerSource;
use crate::next::source::downloads::DownloadsSource;
use crate::next::source::folders::FolderSource;
use crate::next::source::genres::GenreSource;
use crate::next::source::history::HistorySource;
use crate::next::source::home::HomeSource;
use crate::next::source::lyrics::LyricsSource;
use crate::next::source::onboarding::OnboardingSource;
use crate::next::source::playlists::PlaylistSource;
use crate::next::source::radio::RadioSource;
use crate::next::source::search::SearchSource;
use crate::next::source::settings::SettingsSource;
use crate::next::source::tags::TagSource;
use crate::next::source::tracks::TracksSource;

#[derive(Clone)]
pub struct Album {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub year: u16,
    pub genre: String,
    pub plays: u32,
    /// Higher is added later.
    pub added: u32,
    pub favorite: bool,
    pub cover: PathBuf,
    /// What the server says of the album, which the filters of the Albums page are on; none where
    /// the album is known by less.
    pub facts: Option<Box<AlbumID3>>,
}

impl Album {
    /// What the filters look at: the server's word on the album, or what the summary holds of it.
    pub fn facts(&self) -> AlbumID3 {
        if let Some(facts) = &self.facts {
            return (**facts).clone();
        }
        serde_json::from_value(serde_json::json!({
            "id": self.id,
            "name": self.title,
            "displayArtist": self.artist,
            "songCount": 0,
            "duration": 0,
            "created": "1970-01-01T00:00:00Z",
            "year": self.year,
            "genre": self.genre,
            "playCount": self.plays,
            "starred": self.favorite.then_some("1970-01-01T00:00:00Z"),
        }))
        .expect("the fields of an album are all that the model needs")
    }
}

#[derive(Debug)]
pub struct SourceError(pub String);

impl fmt::Display for SourceError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

pub type Reply<'a, Answer> = Pin<Box<dyn Future<Output = Result<Answer, SourceError>> + 'a>>;

pub trait Source:
    RadioSource
    + DownloadsSource
    + SettingsSource
    + LyricsSource
    + OnboardingSource
    + TracksSource
    + AlbumSource
    + ArtistSource
    + ComposerSource
    + HomeSource
    + SearchSource
    + GenreSource
    + TagSource
    + FolderSource
    + PlaylistSource
    + HistorySource
{
    fn albums(&self) -> Reply<'_, Vec<Album>>;
}
