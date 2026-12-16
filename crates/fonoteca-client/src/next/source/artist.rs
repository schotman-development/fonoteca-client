//! The artists of the library, and one artist's page: their albums and songs, what is said about
//! them, and rating them.

use std::collections::HashMap;

use opensubsonic::{ArtistID3, ArtistWithAlbumsID3, Child};

use crate::next::source::Reply;
use crate::next::view::artist::Tile;

/// What an artist's page says beside their albums, where the server has it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ArtistNotes {
    /// Plain text or HTML; empty where nothing is said.
    pub biography: String,
    /// Who said it, such as "Last.fm"; empty with no `biography`.
    pub source: String,
    /// Where `biography` can be read on, empty where the server gives no address.
    pub source_url: String,
    pub born: String,
    pub country: String,
    pub similar: Vec<ArtistID3>,
    /// From 1 to 5 stars, 0 for none.
    pub rating: u8,
}

/// Who is in a band, the bands a person was in, what they did there and who covers them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Relations {
    pub members: Vec<Tile>,
    pub groups: Vec<Tile>,
    /// The releases the artist took part in, by the name of each group.
    pub group_releases: Vec<(String, Vec<Tile>)>,
    /// Albums that cover the artist's songs.
    pub covers: Vec<Tile>,
}

pub trait ArtistSource {
    /// Nothing where the server has none; it may take seconds, so a page never waits for it.
    fn artist_relations<'a>(&'a self, id: &'a str) -> Reply<'a, Relations>;
    fn artists(&self) -> Reply<'_, Vec<ArtistID3>>;
    /// Each artist's plays by id, counted from their albums: the standard has no such count.
    fn artist_plays(&self) -> Reply<'_, HashMap<String, i64>>;
    fn artist<'a>(&'a self, id: &'a str) -> Reply<'a, ArtistWithAlbumsID3>;
    fn artist_notes<'a>(&'a self, id: &'a str) -> Reply<'a, ArtistNotes>;
    /// The songs the artist is most played in.
    fn top_songs<'a>(&'a self, id: &'a str) -> Reply<'a, Vec<Child>>;
    /// Rates the artist from 1 to 5 stars, or takes the rating away with 0.
    fn rate_artist<'a>(&'a self, id: &'a str, stars: u8) -> Reply<'a, ()>;
}
