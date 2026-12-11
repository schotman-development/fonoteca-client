//! Looking for words in the library, the playlists and the radio directory.

use std::path::PathBuf;

use opensubsonic::SearchResult3;
use radiobrowser::Station;

use crate::next::source::Reply;

#[derive(Clone, PartialEq, Debug)]
pub struct PlaylistSummary {
    pub id: String,
    pub name: String,
    pub song_count: usize,
    /// The covers its picture is made of.
    pub covers: Vec<PathBuf>,
}

pub trait SearchSource {
    /// The server's artists, albums and songs that match `query`.
    fn search<'a>(&'a self, query: &'a str) -> Reply<'a, SearchResult3>;
    fn playlist_summaries(&self) -> Reply<'_, Vec<PlaylistSummary>>;
    /// The radio directory's stations whose name matches `query`.
    fn stations_named<'a>(&'a self, query: &'a str) -> Reply<'a, Vec<Station>>;
}
