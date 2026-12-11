//! One album: its songs, what is said about it, what is like it, and rating it.

use std::path::PathBuf;

use opensubsonic::AlbumID3WithSongs;

use crate::next::source::{Album, Reply};

/// What an album's page says beside its songs, where the server has it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AlbumNotes {
    /// Empty where nothing is said.
    pub about: String,
    /// Who said it, such as "Last.fm"; empty with no `about`.
    pub source: String,
    pub has_booklet: bool,
}

pub trait AlbumSource {
    fn album<'a>(&'a self, id: &'a str) -> Reply<'a, AlbumID3WithSongs>;
    fn album_notes<'a>(&'a self, id: &'a str) -> Reply<'a, AlbumNotes>;
    /// How many pages the booklet of the album with `id` has.
    fn booklet_pages<'a>(&'a self, id: &'a str) -> Reply<'a, usize>;
    /// The picture of a booklet page, counted from 0. Fails where it cannot be drawn.
    fn booklet_page<'a>(&'a self, id: &'a str, number: usize) -> Reply<'a, PathBuf>;
    /// Albums like the one with `id`, never itself.
    fn similar_albums<'a>(&'a self, id: &'a str) -> Reply<'a, Vec<Album>>;
    /// Rates the album from 1 to 5 stars, or takes the rating away with 0.
    fn rate_album<'a>(&'a self, id: &'a str, stars: u8) -> Reply<'a, ()>;
}
