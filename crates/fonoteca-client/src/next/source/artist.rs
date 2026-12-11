//! The artists of the library, and one artist's page: their albums and songs, what is said about
//! them, and rating them.

use opensubsonic::{ArtistID3, ArtistWithAlbumsID3, Child};

use crate::next::source::Reply;

/// What an artist's page says beside their albums, where the server has it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ArtistNotes {
    /// Plain text or HTML; empty where nothing is said.
    pub biography: String,
    /// Who said it, such as "Last.fm"; empty with no `biography`.
    pub source: String,
    pub born: String,
    pub country: String,
    pub similar: Vec<ArtistID3>,
    /// From 1 to 5 stars, 0 for none.
    pub rating: u8,
}

pub trait ArtistSource {
    fn artists(&self) -> Reply<'_, Vec<ArtistID3>>;
    fn artist<'a>(&'a self, id: &'a str) -> Reply<'a, ArtistWithAlbumsID3>;
    fn artist_notes<'a>(&'a self, id: &'a str) -> Reply<'a, ArtistNotes>;
    /// The songs the artist is most played in.
    fn top_songs<'a>(&'a self, id: &'a str) -> Reply<'a, Vec<Child>>;
    /// Rates the artist from 1 to 5 stars, or takes the rating away with 0.
    fn rate_artist<'a>(&'a self, id: &'a str, stars: u8) -> Reply<'a, ()>;
}
