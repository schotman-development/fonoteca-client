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
    /// What can be paged through, each by its title and pages: the documents, and all the
    /// scanned pictures as one.
    pub booklets: Vec<String>,
}

pub trait AlbumSource {
    fn album<'a>(&'a self, id: &'a str) -> Reply<'a, AlbumID3WithSongs>;
    /// The album's motion cover `pixels` wide, the bytes of an animated WebP. None where there is
    /// none to show.
    fn album_motion<'a>(&'a self, id: &'a str, pixels: u32) -> Reply<'a, Option<Vec<u8>>>;
    fn album_notes<'a>(&'a self, id: &'a str) -> Reply<'a, AlbumNotes>;
    /// How many pages the booklet at `entry` of the album with `id` has.
    fn booklet_pages<'a>(&'a self, id: &'a str, entry: usize) -> Reply<'a, usize>;
    /// The picture of a booklet page, counted from 0. Fails where it cannot be drawn.
    fn booklet_page<'a>(&'a self, id: &'a str, entry: usize, number: usize) -> Reply<'a, PathBuf>;
    /// Albums like the one with `id`, never itself.
    fn similar_albums<'a>(&'a self, id: &'a str) -> Reply<'a, Vec<Album>>;
    /// Rates a song, album or artist from 1 to 5 stars; 0 takes the rating back.
    fn set_rating<'a>(&'a self, id: &'a str, stars: u8) -> Reply<'a, ()>;
}
